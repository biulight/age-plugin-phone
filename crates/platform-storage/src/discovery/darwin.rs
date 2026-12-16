use super::{Ingress, Interface, Kind, Record, Stream, StreamError, Value, invalid, local_name};
use std::{
    cell::RefCell,
    ffi::{CStr, CString, c_char, c_void},
    io,
    mem::{size_of, zeroed},
    net::{Ipv4Addr, SocketAddrV4, UdpSocket},
    os::fd::{AsRawFd, FromRawFd, OwnedFd},
    ptr,
    rc::Rc,
    time::Instant,
};

type Ref = *mut c_void;
type Reply =
    unsafe extern "C" fn(Ref, u32, u32, i32, *const c_char, u16, u16, u16, *const u8, u32, Ref);
unsafe extern "C" {
    fn DNSServiceQueryRecord(
        out: *mut Ref,
        flags: u32,
        index: u32,
        name: *const c_char,
        kind: u16,
        class: u16,
        callback: Reply,
        context: Ref,
    ) -> i32;
    fn DNSServiceRefSockFD(service: Ref) -> i32;
    fn DNSServiceProcessResult(service: Ref) -> i32;
    fn DNSServiceRefDeallocate(service: Ref);
}

// RDATA contains uncompressed length-prefixed labels. Reject embedded dots,
// compression pointers, missing roots and trailing data.
fn decode_name(mut bytes: &[u8]) -> io::Result<String> {
    let mut name = String::new();
    while let Some((&len, rest)) = bytes.split_first() {
        if len == 0 && rest.is_empty() {
            return local_name(&name);
        }
        if !(1..=63).contains(&len) || name.len() > 253 {
            return Err(invalid());
        }
        let (label, tail) = rest
            .split_at_checked(usize::from(len))
            .ok_or_else(invalid)?;
        if label.contains(&b'.') {
            return Err(invalid());
        }
        if !name.is_empty() {
            name.push('.');
        }
        name.push_str(std::str::from_utf8(label).map_err(|_| invalid())?);
        bytes = tail;
    }
    Err(invalid())
}

fn decode(kind: Kind, data: &[u8]) -> io::Result<Value> {
    match kind {
        Kind::Address => Ok(Value::Address(Ipv4Addr::from(
            <[u8; 4]>::try_from(data).map_err(|_| invalid())?,
        ))),
        Kind::Pointer => decode_name(data).map(Value::Pointer),
        Kind::Service => {
            let (prefix, host) = data.split_at_checked(6).ok_or_else(invalid)?;
            Ok(Value::Service(
                decode_name(host)?,
                u16::from_be_bytes([prefix[4], prefix[5]]),
            ))
        }
    }
}

struct Context {
    index: u32,
    stream: Stream,
}

unsafe extern "C" fn receive(
    _: Ref,
    flags: u32,
    index: u32,
    error: i32,
    name: *const c_char,
    kind: u16,
    class: u16,
    len: u16,
    data: *const u8,
    ttl: u32,
    context: Ref,
) {
    // SAFETY: a private ref dispatches only synchronously from ProcessResult.
    // Query retains the shared allocation until after deallocation of that ref.
    let cell = unsafe { &*context.cast::<RefCell<Context>>() };
    let state = &mut *cell.borrow_mut();
    let s = &mut state.stream;
    if error != 0
        || state.index != index
        || kind != s.kind as u16
        || class != 1
        || name.is_null()
        || data.is_null()
        || len > 512
    {
        s.fail(StreamError::Callback);
        return;
    }
    // SAFETY: dns_sd.h guarantees the C string and len bytes for this callback.
    let owner = unsafe { CStr::from_ptr(name) }
        .to_str()
        .ok()
        .and_then(|v| local_name(v).ok());
    let rdata = unsafe { std::slice::from_raw_parts(data, usize::from(len)) };
    match decode(s.kind, rdata) {
        Ok(value) if owner.as_ref() == Some(&s.owner) => {
            s.push(value, if flags & 2 != 0 { ttl } else { 0 }, flags & 1 != 0);
        }
        _ => s.fail(StreamError::Record),
    }
}

pub struct Query {
    service: Ref,
    context: Rc<RefCell<Context>>,
}

impl Query {
    pub fn new(index: u32, owner: &str, kind: Kind) -> io::Result<Self> {
        if index == 0 {
            return Err(invalid());
        }
        let state = Context {
            index,
            stream: Stream::new(owner, kind)?,
        };
        let name = CString::new(format!("{}.", state.stream.owner)).map_err(|_| invalid())?;
        let context = Rc::new(RefCell::new(state));
        let mut service = ptr::null_mut();
        // SAFETY: the owner is copied synchronously. The stable context and ref
        // have one owner and no dispatch queue or shared connection.
        let rc = unsafe {
            DNSServiceQueryRecord(
                &raw mut service,
                0,
                index,
                name.as_ptr(),
                kind as u16,
                1,
                receive,
                Rc::as_ptr(&context).cast_mut().cast(),
            )
        };
        if rc != 0 || service.is_null() {
            return Err(invalid());
        }
        Ok(Self { service, context })
    }

    pub fn try_next(&mut self) -> Result<Option<Record>, StreamError> {
        if let Some(record) = self.context.borrow_mut().stream.pop()? {
            return Ok(Some(record));
        }
        // SAFETY: self owns the live reference. Only process a readable descriptor.
        let fd = unsafe { DNSServiceRefSockFD(self.service) };
        if fd < 0 {
            return Err(StreamError::Read);
        }
        if readable(fd)? && unsafe { DNSServiceProcessResult(self.service) } != 0 {
            return Err(StreamError::Read);
        }
        self.context.borrow_mut().stream.pop()
    }

    pub fn pending(&self) -> io::Result<bool> {
        // SAFETY: ref is live for the duration of this nonblocking check.
        let fd = unsafe { DNSServiceRefSockFD(self.service) };
        if fd < 0 {
            return Err(invalid());
        }
        Ok(self.context.borrow().stream.pending() || readable(fd)?)
    }
}

fn readable(fd: i32) -> io::Result<bool> {
    let mut item = libc::pollfd {
        fd,
        events: libc::POLLIN,
        revents: 0,
    };
    // SAFETY: one valid pollfd and no waiting.
    let n = unsafe { libc::poll(&raw mut item, 1, 0) };
    if n < 0 || item.revents & !libc::POLLIN != 0 {
        return Err(invalid());
    }
    Ok(n == 1)
}

impl Drop for Query {
    fn drop(&mut self) {
        // SAFETY: the unshared ref is released once before the context is dropped.
        unsafe {
            DNSServiceRefDeallocate(self.service);
        }
    }
}

pub fn interfaces() -> io::Result<Vec<Interface>> {
    Ok(crate::macos::network::ipv4_interfaces()?
        .into_iter()
        .map(|i| Interface {
            index: i.index,
            address: i.address,
            mask: i.mask,
        })
        .collect())
}

// Ask the routing table about this specific destination, without adding or
// changing routes. Do not let a policy route via a VPN pass a subnet-only check.
pub fn direct(link: Interface, peer: Ipv4Addr, deadline: Instant) -> io::Result<bool> {
    #[repr(C)]
    struct Request {
        header: libc::rt_msghdr,
        address: libc::sockaddr_in,
    }
    // SAFETY: socket creates an owned descriptor. RTM_GET has no payload pointers.
    let raw = unsafe { libc::socket(libc::PF_ROUTE, libc::SOCK_RAW, libc::AF_INET) };
    if raw < 0 {
        return Err(io::Error::last_os_error());
    }
    let _fd = unsafe { OwnedFd::from_raw_fd(raw) };
    // SAFETY: zeroed C integer fields and padding are suitable for the kernel.
    let mut ask: Request = unsafe { zeroed() };
    ask.header.rtm_msglen = u16::try_from(size_of::<Request>()).map_err(|_| invalid())?;
    ask.header.rtm_version = u8::try_from(libc::RTM_VERSION).map_err(|_| invalid())?;
    ask.header.rtm_type = u8::try_from(libc::RTM_GET).map_err(|_| invalid())?;
    ask.header.rtm_addrs = libc::RTA_DST;
    ask.header.rtm_seq = raw;
    ask.address.sin_len = u8::try_from(size_of::<libc::sockaddr_in>()).map_err(|_| invalid())?;
    ask.address.sin_family = u8::try_from(libc::AF_INET).map_err(|_| invalid())?;
    ask.address.sin_addr.s_addr = u32::from_ne_bytes(peer.octets());
    // SAFETY: descriptor is exclusively owned and the request spans the exact byte count.
    if unsafe { libc::fcntl(raw, libc::F_SETFL, libc::O_NONBLOCK) } < 0
        || unsafe { libc::write(raw, ptr::from_ref(&ask).cast(), size_of::<Request>()) }
            != isize::try_from(size_of::<Request>()).map_err(|_| invalid())?
    {
        return Err(io::Error::last_os_error());
    }
    let mut buffer = [0u8; 2048];
    while Instant::now() < deadline {
        // SAFETY: the response is copied out only after verifying header length.
        let n = unsafe { libc::read(raw, buffer.as_mut_ptr().cast(), buffer.len()) };
        if n < 0 {
            let err = io::Error::last_os_error();
            if err.kind() == io::ErrorKind::WouldBlock {
                std::thread::yield_now();
                continue;
            }
            return Err(err);
        }
        if usize::try_from(n).unwrap_or_default() < size_of::<libc::rt_msghdr>() {
            return Err(invalid());
        }
        let h = unsafe { buffer.as_ptr().cast::<libc::rt_msghdr>().read_unaligned() };
        if h.rtm_pid != unsafe { libc::getpid() }
            || h.rtm_seq != raw
            || h.rtm_type != ask.header.rtm_type
        {
            continue;
        }
        let invalid_flags = libc::RTF_GATEWAY
            | libc::RTF_REJECT
            | libc::RTF_BLACKHOLE
            | libc::RTF_LOCAL
            | libc::RTF_BROADCAST;
        return Ok(h.rtm_errno == 0
            && h.rtm_flags & (invalid_flags | libc::RTF_UP) == libc::RTF_UP
            && u32::from(h.rtm_index) == link.index);
    }
    Err(io::ErrorKind::TimedOut.into())
}

pub struct Channel(pub(crate) UdpSocket);
impl Channel {
    pub fn new(link: Interface, peer: SocketAddrV4) -> io::Result<Self> {
        let socket = UdpSocket::bind((link.address, 0))?;
        socket.set_nonblocking(true)?;
        for (level, key, value) in [
            (libc::IPPROTO_IP, libc::IP_BOUND_IF, link.index),
            (libc::IPPROTO_IP, libc::IP_PKTINFO, 1),
            (libc::SOL_SOCKET, libc::SO_DONTROUTE, 1),
        ] {
            // SAFETY: every option takes a 32-bit integer. Keep binding through receive.
            if unsafe {
                libc::setsockopt(
                    socket.as_raw_fd(),
                    level,
                    key,
                    ptr::from_ref(&value).cast(),
                    4,
                )
            } != 0
            {
                return Err(io::Error::last_os_error());
            }
        }
        socket.connect(peer)?;
        Ok(Self(socket))
    }

    pub fn receive(&self, bytes: &mut [u8]) -> io::Result<Ingress> {
        // SAFETY: msg points to live buffers through recvmsg. The u64 array
        // aligns ancillary headers and all lengths are checked before reads.
        unsafe {
            let mut source: libc::sockaddr_in = zeroed();
            let mut control = [0u64; 16];
            let mut iov = libc::iovec {
                iov_base: bytes.as_mut_ptr().cast(),
                iov_len: bytes.len(),
            };
            let mut msg: libc::msghdr = zeroed();
            msg.msg_name = ptr::from_mut(&mut source).cast();
            msg.msg_namelen = size_of::<libc::sockaddr_in>()
                .try_into()
                .map_err(|_| invalid())?;
            msg.msg_iov = &raw mut iov;
            msg.msg_iovlen = 1;
            msg.msg_control = control.as_mut_ptr().cast();
            msg.msg_controllen = 128;
            let n = libc::recvmsg(self.0.as_raw_fd(), &raw mut msg, 0);
            if n < 0 {
                return Err(io::Error::last_os_error());
            }
            if msg.msg_flags & libc::MSG_CTRUNC != 0
                || i32::from(source.sin_family) != libc::AF_INET
                || msg.msg_controllen > 128
            {
                return Err(invalid());
            }
            let c = libc::CMSG_FIRSTHDR(&raw const msg);
            if c.is_null()
                || (*c).cmsg_level != libc::IPPROTO_IP
                || (*c).cmsg_type != libc::IP_PKTINFO
                || (*c).cmsg_len > msg.msg_controllen
                || (*c).cmsg_len
                    < libc::CMSG_LEN(
                        size_of::<libc::in_pktinfo>()
                            .try_into()
                            .map_err(|_| invalid())?,
                    )
            {
                return Err(invalid());
            }
            let info = libc::CMSG_DATA(c)
                .cast::<libc::in_pktinfo>()
                .read_unaligned();
            Ok(Ingress {
                source: SocketAddrV4::new(
                    source.sin_addr.s_addr.to_ne_bytes().into(),
                    u16::from_be(source.sin_port),
                ),
                destination: info.ipi_addr.s_addr.to_ne_bytes().into(),
                interface: info.ipi_ifindex,
                len: if msg.msg_flags & libc::MSG_TRUNC != 0 {
                    bytes.len()
                } else {
                    usize::try_from(n).map_err(|_| invalid())?
                },
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn address_context() -> RefCell<Context> {
        RefCell::new(Context {
            index: 4,
            stream: Stream::new("phone.local", Kind::Address).unwrap(),
        })
    }

    fn deliver(context: &RefCell<Context>, flags: u32, index: u32, name: &CStr, ttl: u32) {
        let data = [192, 168, 1, 3];
        // SAFETY: the callback borrows these inputs only during this call.
        unsafe {
            receive(
                ptr::null_mut(),
                flags,
                index,
                0,
                name.as_ptr(),
                Kind::Address as u16,
                1,
                4,
                data.as_ptr(),
                ttl,
                ptr::from_ref(context).cast_mut().cast(),
            );
        }
    }

    #[test]
    fn address_batch_preserves_pending_and_removal_even_with_positive_ttl() {
        let context = address_context();
        deliver(&context, 3, 4, c"Phone.LOCAL.", 120);
        let mut state = context.borrow_mut();
        let add = state.stream.pop().unwrap().unwrap();
        assert!(add.more && add.expires.is_some() && state.stream.pending());
        drop(state);

        deliver(&context, 0, 4, c"phone.local.", 120);
        let mut state = context.borrow_mut();
        let remove = state.stream.pop().unwrap().unwrap();
        assert!(!remove.more && remove.expires.is_none() && !state.stream.pending());
    }

    #[test]
    fn bad_callback_invalidates_an_already_queued_address() {
        for (index, name, error) in [
            (5, c"phone.local.", StreamError::Callback),
            (4, c"other.local.", StreamError::Record),
        ] {
            let context = address_context();
            deliver(&context, 3, 4, c"phone.local.", 120);
            deliver(&context, 2, index, name, 120);
            let mut state = context.borrow_mut();
            assert_eq!(state.stream.pop().err(), Some(error));
            assert!(state.stream.pending());
        }
    }

    #[test]
    fn checked_dns_labels() {
        assert_eq!(decode_name(b"\x04Test\x05local\0").unwrap(), "test.local");
        for bad in [
            &b"\x04Test\x05local"[..],
            b"\x04Test\x05local\0x",
            b"\xc0\x0c",
            b"\x03a.b\x05local\0",
        ] {
            assert!(decode_name(bad).is_err());
        }
        assert!(decode(Kind::Service, &[0; 5]).is_err());
        assert!(decode(Kind::Address, &[0; 5]).is_err());
    }
}
