use super::{
    BrowseRecord, Ingress, Interface, Kind, Record, Stream, StreamError, Value, ascii_name,
    expiration, invalid, local_name,
};
use std::{
    collections::BTreeMap,
    ffi::c_void,
    io,
    mem::size_of,
    net::{Ipv4Addr, SocketAddrV4, UdpSocket},
    os::windows::io::AsRawSocket,
    ptr,
    sync::{
        Mutex, MutexGuard,
        atomic::{AtomicUsize, Ordering},
    },
    time::Instant,
};
use windows_sys::Win32::{
    NetworkManagement::{
        Dns::{
            DNS_QUERY_REQUEST_VERSION1, DNS_QUERY_RESULT, DNS_RECORDA, DNS_TYPE_ANY, DNSREC_DELETE,
            DnsFree, DnsFreeRecordList, DnsStartMulticastQuery, DnsStopMulticastQuery,
            MDNS_QUERY_HANDLE, MDNS_QUERY_REQUEST,
        },
        IpHelper::{
            FreeMibTable, GetBestRoute2, GetIfEntry2, GetUnicastIpAddressTable,
            IF_TYPE_ETHERNET_CSMACD, IF_TYPE_IEEE80211, MIB_IF_ROW2, MIB_IPFORWARD_ROW2,
            MIB_UNICASTIPADDRESS_TABLE,
        },
        Ndis::{IfOperStatusUp, TUNNEL_TYPE_NONE},
    },
    Networking::WinSock::{self as ws, AF_INET, SOCKADDR_IN, SOCKADDR_INET},
};

// Windows may invoke callbacks during start or stop. Pass a never-reused
// integer cookie, never a pointer to caller memory. Late records are freed.
static STREAMS: Mutex<BTreeMap<usize, Stream>> = Mutex::new(BTreeMap::new());
static NEXT: AtomicUsize = AtomicUsize::new(1);
fn streams() -> io::Result<MutexGuard<'static, BTreeMap<usize, Stream>>> {
    STREAMS.lock().map_err(|_| invalid())
}

unsafe fn dns_text(p: *const u8, flags: u32) -> io::Result<String> {
    if p.is_null() {
        return Err(invalid());
    }
    // DNS_RECORD_FLAGS has a two-bit charset field after Section and Delete.
    let charset = (flags >> 3) & 3;
    if charset == 1 {
        let mut units = Vec::new();
        for i in 0..=254 {
            // SAFETY: the DNS client supplies a terminated UTF-16 string.
            let unit = unsafe { p.add(i * 2).cast::<u16>().read_unaligned() };
            if unit == 0 {
                return String::from_utf16(&units).map_err(|_| invalid());
            }
            units.push(unit);
        }
        return Err(invalid());
    }
    if !matches!(charset, 2 | 3) {
        return Err(invalid());
    }
    let mut bytes = Vec::new();
    for i in 0..=254 {
        // SAFETY: the client supplies a terminated UTF-8 or ANSI string.
        let byte = unsafe { *p.add(i) };
        if byte == 0 {
            return String::from_utf8(bytes).map_err(|_| invalid());
        }
        // Never guess the active ANSI code page.
        if charset == 3 && !byte.is_ascii() {
            return Err(invalid());
        }
        bytes.push(byte);
    }
    Err(invalid())
}

// A PTR callback can contain SRVs for other DNS-SD services. Only classify
// an unambiguous local service suffix. Never use the instance text as a
// route or require a positive PTR alongside a standalone withdrawal.
fn other_service(stream: &Stream, name: &str) -> bool {
    let watched = match stream.kind {
        Kind::Pointer => stream.owner.as_str(),
        Kind::Service => match stream.owner.split_once('.') {
            Some((_, service)) => service,
            None => return false,
        },
        Kind::Address => return false,
    };
    let name = name.strip_suffix('.').unwrap_or(name);
    let mut labels = name.rsplitn(4, '.');
    let (Some(domain), Some(protocol), Some(service), Some(instance)) =
        (labels.next(), labels.next(), labels.next(), labels.next())
    else {
        return false;
    };
    domain.eq_ignore_ascii_case("local")
        && (protocol.eq_ignore_ascii_case("_tcp") || protocol.eq_ignore_ascii_case("_udp"))
        && service.strip_prefix('_').is_some_and(|label| {
            (1..=62).contains(&label.len())
                && label
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-')
        })
        && (1..=63).contains(&instance.len())
        && !instance.contains('\\')
        && !instance.chars().any(char::is_control)
        && !name[instance.len() + 1..].eq_ignore_ascii_case(watched)
}

pub(super) fn next_order() -> Option<usize> {
    static ORDER: AtomicUsize = AtomicUsize::new(1);
    ORDER
        .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |n| n.checked_add(1))
        .ok()
}

unsafe fn copy_records(stream: &mut Stream, mut records: *const DNS_RECORDA) -> io::Result<()> {
    let mut batch = Vec::new();
    let now = Instant::now();
    for _ in 0..64 {
        if records.is_null() {
            break;
        }
        // SAFETY: DNS_QUERY_RESULT owns the list until the callback frees it.
        let rr = unsafe { &*records };
        records = rr.pNext;
        if !matches!(rr.wType, 1 | 12 | 33)
            || (stream.kind != Kind::Pointer && rr.wType != stream.kind as u16)
        {
            continue;
        }
        // SAFETY: copy only the variant selected by the system record type.
        unsafe {
            let flags = rr.Flags.DW;
            let name = dns_text(rr.pName, flags)?;
            if rr.wType == 33 && other_service(stream, &name) {
                continue;
            }
            // PTRs in a mixed reply can belong to another domain. Only an
            // exact match to this already-local subscription can supply data.
            let owner = if rr.wType == 12 {
                ascii_name(&name)?
            } else {
                local_name(&name)?
            };
            if (stream.kind != Kind::Pointer || rr.wType == 12) && owner != stream.owner {
                continue;
            }
            let ttl = if flags & DNSREC_DELETE != 0 {
                0
            } else {
                rr.dwTtl
            };
            let expires = expiration(now, ttl);
            match rr.wType {
                12 => batch.push(BrowseRecord::Pointer(
                    local_name(&dns_text(rr.Data.PTR.pNameHost, flags)?)?,
                    expires,
                )),
                33 => {
                    let host = local_name(&dns_text(rr.Data.SRV.pNameTarget, flags)?)?;
                    let port = rr.Data.SRV.wPort;
                    if stream.kind == Kind::Pointer {
                        batch.push(BrowseRecord::Service(owner, host, port, expires));
                    } else {
                        stream.push(Value::Service(host, port), ttl, false);
                    }
                }
                1 if rr.wDataLength == 4 => {
                    let ip = rr.Data.A.IpAddress.to_ne_bytes().into();
                    if stream.kind == Kind::Pointer {
                        batch.push(BrowseRecord::Address(owner, ip, expires));
                    } else {
                        stream.push(Value::Address(ip), ttl, false);
                    }
                }
                _ => return Err(invalid()),
            }
        }
    }
    if !records.is_null() {
        stream.fail(StreamError::Overflow);
        return Err(invalid());
    }
    if !batch.is_empty() {
        // A batch has no TTL of its own. Each child has an absolute expiry.
        stream.push(Value::Browse(batch), 0, false);
    }
    Ok(())
}

unsafe extern "system" fn callback(
    ctx: *const c_void,
    _: *mut MDNS_QUERY_HANDLE,
    result: *mut DNS_QUERY_RESULT,
) {
    // SAFETY: results and the record chain are borrowed for this callback.
    let result = unsafe { result.as_ref() };
    if let Ok(mut map) = streams()
        && let Some(stream) = map.get_mut(&(ctx as usize))
    {
        if let Some(r) = result {
            if r.QueryStatus != 0 {
                stream.fail(StreamError::Callback);
            } else if unsafe { copy_records(stream, r.pQueryRecords) }.is_err() {
                stream.fail(StreamError::Record);
            }
        } else {
            stream.fail(StreamError::Callback);
        }
    }
    if let Some(r) = result
        && !r.pQueryRecords.is_null()
    {
        // SAFETY: MDNS_QUERY_CALLBACK transfers the record list once.
        unsafe {
            DnsFree(r.pQueryRecords.cast(), DnsFreeRecordList);
        }
    }
}

// On the NUC, SRV-only watches sometimes delivered no callback within the
// window. Ask for all types at this exact instance name (RFC 6762 §6.5).
// The stream must still filter by SRV type and owner in copy_records.
fn query_type(kind: Kind) -> u16 {
    match kind {
        Kind::Service => DNS_TYPE_ANY,
        Kind::Pointer | Kind::Address => kind as u16,
    }
}

pub struct Query {
    cookie: usize,
    handle: Box<MDNS_QUERY_HANDLE>,
    _name: Vec<u16>,
    _request: Box<MDNS_QUERY_REQUEST>,
}
impl Query {
    pub fn new(index: u32, owner: &str, kind: Kind) -> io::Result<Self> {
        if index == 0 {
            return Err(invalid());
        }
        let stream = Stream::new(owner, kind)?;
        let name: Vec<_> = stream.owner.encode_utf16().chain([0]).collect();
        let cookie = NEXT
            .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |n| n.checked_add(1))
            .map_err(|_| invalid())?;
        let req = Box::new(MDNS_QUERY_REQUEST {
            Version: DNS_QUERY_REQUEST_VERSION1,
            Query: name.as_ptr(),
            QueryType: query_type(kind),
            InterfaceIndex: index,
            pQueryCallback: Some(callback),
            pQueryContext: cookie as *mut c_void,
            ..Default::default()
        });
        let mut handle = Box::<MDNS_QUERY_HANDLE>::default();
        streams()?.insert(cookie, stream);
        // SAFETY: query name, request and handle keep stable addresses until Stop.
        let rc = unsafe { DnsStartMulticastQuery(&raw const *req, &raw mut *handle) };
        if rc != 0 {
            streams()?.remove(&cookie);
            return Err(io::Error::from_raw_os_error(rc));
        }
        Ok(Self {
            cookie,
            handle,
            _request: req,
            _name: name,
        })
    }

    /// Preserve callback order across the browse and independent watches.
    /// All producers use this same lock. Only the caller can pop these queues.
    pub fn earliest<'a>(
        queries: impl Iterator<Item = &'a Self>,
    ) -> Result<Option<usize>, StreamError> {
        let map = streams()?;
        Self::first_queued(queries.map(|q| map.get(&q.cookie)))
    }

    fn first_queued<'a>(
        queues: impl Iterator<Item = Option<&'a Stream>>,
    ) -> Result<Option<usize>, StreamError> {
        let mut next = None;
        for (i, item) in queues.enumerate() {
            let stream = item.ok_or_else(invalid)?;
            if let Some(cause) = stream.failure {
                return Err(cause);
            }
            if let Some(record) = stream.queue.front()
                && next.is_none_or(|(order, _)| record.order < order)
            {
                next = Some((record.order, i));
            }
        }
        Ok(next.map(|(_, i)| i))
    }

    pub fn try_next(&mut self) -> Result<Option<Record>, StreamError> {
        streams()?.get_mut(&self.cookie).ok_or_else(invalid)?.pop()
    }
    pub fn pending(&self) -> io::Result<bool> {
        Ok(streams()?.get(&self.cookie).ok_or_else(invalid)?.pending())
    }
}
impl Drop for Query {
    fn drop(&mut self) {
        if let Ok(mut map) = streams() {
            map.remove(&self.cookie);
        }
        // SAFETY: only a successfully started query is stored. Stop outside the lock.
        unsafe {
            DnsStopMulticastQuery(&raw mut *self.handle);
        }
    }
}

fn ipv4(address: &SOCKADDR_INET) -> io::Result<Ipv4Addr> {
    // SAFETY: si_family is common to the union. Read only the IPv4 variant.
    unsafe {
        if address.si_family != AF_INET {
            return Err(invalid());
        }
        Ok(address.Ipv4.sin_addr.S_un.S_addr.to_ne_bytes().into())
    }
}

pub fn interfaces() -> io::Result<Vec<Interface>> {
    struct Table(*mut MIB_UNICASTIPADDRESS_TABLE);
    impl Drop for Table {
        fn drop(&mut self) {
            // SAFETY: the table is returned by GetUnicastIpAddressTable.
            unsafe {
                FreeMibTable(self.0.cast());
            }
        }
    }
    let mut table_ptr = ptr::null_mut();
    // SAFETY: out-pointer is writable. Check success before reading rows.
    if unsafe { GetUnicastIpAddressTable(AF_INET, &raw mut table_ptr) } != 0 || table_ptr.is_null()
    {
        return Err(invalid());
    }
    let table = Table(table_ptr);
    let count = unsafe { (*table.0).NumEntries } as usize;
    if count > 4096 {
        return Err(invalid());
    }
    // SAFETY: the native allocation contains NumEntries rows and outlives this slice.
    let rows = unsafe { std::slice::from_raw_parts(ptr::addr_of!((*table.0).Table).cast(), count) };
    let mut result = Vec::new();
    for row in rows {
        let row: &windows_sys::Win32::NetworkManagement::IpHelper::MIB_UNICASTIPADDRESS_ROW = row;
        if row.SkipAsSource || row.DadState != ws::IpDadStatePreferred {
            continue;
        }
        let address = ipv4(&row.Address)?;
        if !address.is_private() {
            continue;
        }
        let mut info = MIB_IF_ROW2 {
            InterfaceIndex: row.InterfaceIndex,
            ..Default::default()
        };
        // SAFETY: index selects a single caller-allocated row.
        if unsafe { GetIfEntry2(&raw mut info) } != 0 {
            return Err(invalid());
        }
        if info.OperStatus != IfOperStatusUp
            || info.TunnelType != TUNNEL_TYPE_NONE
            || !matches!(info.Type, IF_TYPE_ETHERNET_CSMACD | IF_TYPE_IEEE80211)
        {
            continue;
        }
        if !(1..=30).contains(&row.OnLinkPrefixLength) {
            return Err(invalid());
        }
        result.push(Interface {
            index: row.InterfaceIndex,
            address,
            mask: (u32::MAX << (32 - row.OnLinkPrefixLength)).into(),
        });
    }
    Ok(result)
}

pub fn direct(link: Interface, peer: Ipv4Addr, _: Instant) -> io::Result<bool> {
    let mut dest = SOCKADDR_IN {
        sin_family: AF_INET,
        ..Default::default()
    };
    dest.sin_addr.S_un.S_addr = u32::from_ne_bytes(peer.octets());
    let dest = SOCKADDR_INET { Ipv4: dest };
    let mut route = MIB_IPFORWARD_ROW2::default();
    let mut source = SOCKADDR_INET::default();
    // SAFETY: leave the lookup unpinned to detect VPN or more-specific routes.
    if unsafe {
        GetBestRoute2(
            ptr::null(),
            0,
            ptr::null(),
            &raw const dest,
            0,
            &raw mut route,
            &raw mut source,
        )
    } != 0
    {
        return Err(invalid());
    }
    Ok(!route.Loopback
        && route.InterfaceIndex == link.index
        && ipv4(&source)? == link.address
        && ipv4(&route.NextHop)?.is_unspecified())
}

pub struct Channel(pub(crate) UdpSocket, ws::LPFN_WSARECVMSG);

fn last_error() -> io::Error {
    // SAFETY: thread-local status, no arguments.
    io::Error::from_raw_os_error(unsafe { ws::WSAGetLastError() })
}

impl Channel {
    pub fn new(link: Interface, peer: SocketAddrV4) -> io::Result<Self> {
        let socket = UdpSocket::bind((link.address, 0))?;
        socket.set_nonblocking(true)?;
        let raw = usize::try_from(socket.as_raw_socket()).map_err(|_| invalid())?;
        for (key, value) in [(ws::IP_UNICAST_IF, link.index.to_be()), (ws::IP_PKTINFO, 1)] {
            // SAFETY: each option is a DWORD. Ingress is verified via WSARecvMsg.
            if unsafe { ws::setsockopt(raw, ws::IPPROTO_IP, key, ptr::from_ref(&value).cast(), 4) }
                != 0
            {
                return Err(last_error());
            }
        }
        socket.connect(peer)?;
        let mut f: ws::LPFN_WSARECVMSG = None;
        let mut bytes = 0;
        // SAFETY: obtain the provider-specific function for this live socket.
        if unsafe {
            ws::WSAIoctl(
                raw,
                ws::SIO_GET_EXTENSION_FUNCTION_POINTER,
                ptr::from_ref(&ws::WSAID_WSARECVMSG).cast(),
                16,
                ptr::from_mut(&mut f).cast(),
                u32::try_from(size_of::<ws::LPFN_WSARECVMSG>()).map_err(|_| invalid())?,
                &raw mut bytes,
                ptr::null_mut(),
                None,
            )
        } != 0
            || f.is_none()
        {
            return Err(last_error());
        }
        Ok(Self(socket, f))
    }

    pub fn receive(&self, bytes: &mut [u8]) -> io::Result<Ingress> {
        let mut source = SOCKADDR_IN::default();
        let mut data = ws::WSABUF {
            buf: bytes.as_mut_ptr(),
            len: u32::try_from(bytes.len()).map_err(|_| invalid())?,
        };
        let mut control = [0u64; 16];
        let mut msg = ws::WSAMSG {
            name: ptr::from_mut(&mut source).cast(),
            namelen: i32::try_from(size_of::<SOCKADDR_IN>()).map_err(|_| invalid())?,
            lpBuffers: &raw mut data,
            dwBufferCount: 1,
            Control: ws::WSABUF {
                buf: control.as_mut_ptr().cast(),
                len: 128,
            },
            dwFlags: 0,
        };
        let mut n = 0;
        let recv = self.1.ok_or_else(invalid)?;
        // SAFETY: synchronous receive, caller owns all buffers and validates control lengths.
        if unsafe {
            recv(
                usize::try_from(self.0.as_raw_socket()).map_err(|_| invalid())?,
                &raw mut msg,
                &raw mut n,
                ptr::null_mut(),
                None,
            )
        } != 0
        {
            return Err(last_error());
        }
        let header = size_of::<ws::CMSGHDR>();
        let length = msg.Control.len as usize;
        if source.sin_family != AF_INET
            || msg.dwFlags & (ws::MSG_CTRUNC | ws::MSG_TRUNC) != 0
            || length > 128
            || length < header + size_of::<ws::IN_PKTINFO>()
        {
            return Err(invalid());
        }
        // SAFETY: control is aligned for CMSGHDR. WSA_CMSG_DATA follows the aligned header.
        unsafe {
            let c = &*control.as_ptr().cast::<ws::CMSGHDR>();
            if c.cmsg_type != ws::IP_PKTINFO
                || c.cmsg_level != ws::IPPROTO_IP
                || c.cmsg_len > length
                || c.cmsg_len < header + size_of::<ws::IN_PKTINFO>()
            {
                return Err(invalid());
            }
            let info = control
                .as_ptr()
                .cast::<u8>()
                .add(header)
                .cast::<ws::IN_PKTINFO>()
                .read_unaligned();
            Ok(Ingress {
                source: SocketAddrV4::new(
                    source.sin_addr.S_un.S_addr.to_ne_bytes().into(),
                    u16::from_be(source.sin_port),
                ),
                destination: info.ipi_addr.S_un.S_addr.to_ne_bytes().into(),
                interface: info.ipi_ifindex,
                len: n as usize,
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_instance_queries_request_all_record_types() {
        assert_eq!(query_type(Kind::Pointer), 12);
        assert_eq!(query_type(Kind::Service), 255);
        assert_eq!(query_type(Kind::Address), 1);
        assert_eq!(Kind::Service as u16, 33);
    }

    #[test]
    fn ptr_scope_skips_unrelated_reverse_records_but_checks_the_watched_target() {
        let mut stream = Stream::new("_test._udp.local", Kind::Pointer).unwrap();
        let mut reverse = b"1.2.0.192.in-addr.arpa.\0".to_vec();
        let mut service = b"_TEST._UDP.LOCAL.\0".to_vec();
        let mut instance = b"abc._test._udp.local.\0".to_vec();
        let mut watched = DNS_RECORDA {
            pName: service.as_mut_ptr(),
            wType: 12,
            dwTtl: 0,
            ..Default::default()
        };
        watched.Flags.DW = 16;
        let foreign = DNS_RECORDA {
            pName: reverse.as_mut_ptr(),
            pNext: &raw mut watched,
            ..watched
        };
        watched.Data.PTR.pNameHost = instance.as_mut_ptr();
        // SAFETY: the reverse pointer has no target. Only the watched one may be read.
        unsafe { copy_records(&mut stream, &raw const foreign) }.unwrap();
        let Value::Browse(batch) = stream.pop().unwrap().unwrap().value else {
            panic!()
        };
        assert!(matches!(batch.as_slice(), [BrowseRecord::Pointer(s, None)]
            if s == "abc._test._udp.local"));
        watched.Data.PTR.pNameHost = reverse.as_mut_ptr();
        // SAFETY: the target remains terminated but is outside the local domain.
        assert!(unsafe { copy_records(&mut stream, &raw const watched) }.is_err());
        assert!(!stream.pending());
    }

    #[test]
    fn srv_scope_skips_foreign_owners_before_reading_their_targets() {
        let mut browse = Stream::new("_test._udp.local", Kind::Pointer).unwrap();
        let mut instance = Stream::new("abc._test._udp.local", Kind::Service).unwrap();
        for owner in [
            "Control:Test._demo._tcp.local.",
            "Office Printer._test._TCP.LOCAL",
            "打印机._other._udp.local.",
            "ABC._other._udp.local",
        ] {
            let mut wide: Vec<_> = owner.encode_utf16().chain([0]).collect();
            let mut utf8 = format!("{owner}\0").into_bytes();
            for (name, flags) in [(wide.as_mut_ptr().cast(), 8), (utf8.as_mut_ptr(), 16)] {
                let mut record = DNS_RECORDA {
                    pName: name,
                    wType: 33,
                    dwTtl: 120,
                    ..Default::default()
                };
                record.Flags.DW = flags;
                // SAFETY: both owners are terminated. The unused target is null.
                for stream in [&mut browse, &mut instance] {
                    unsafe { copy_records(stream, &raw const record) }.unwrap();
                    assert!(!stream.pending());
                }
            }
        }
    }

    #[test]
    fn srv_scope_rejects_invalid_owners_and_in_scope_targets() {
        let mut stream = Stream::new("_test._udp.local", Kind::Pointer).unwrap();
        let mut host = b"phone.local.\0".to_vec();
        for name in [
            "Control:Test._TEST._UDP.LOCAL.",
            "打印机._test._udp.local",
            "Bad Name._other._tcp.local.evil",
            "Bad Name._other._tcp.local..",
            "Bad Name._other._tcp.local\\.",
        ] {
            let mut utf8 = format!("{name}\0").into_bytes();
            let mut record = DNS_RECORDA {
                pName: utf8.as_mut_ptr(),
                wType: 33,
                ..Default::default()
            };
            record.Flags.DW = 16;
            record.Data.SRV.pNameTarget = host.as_mut_ptr();
            // SAFETY: the owner and target are terminated and live through the copy.
            assert!(unsafe { copy_records(&mut stream, &raw const record) }.is_err());
        }
        let mut name = b"ABC._test._udp.local.\0".to_vec();
        let mut record = DNS_RECORDA {
            pName: name.as_mut_ptr(),
            wType: 33,
            ..Default::default()
        };
        record.Flags.DW = 16;
        // SAFETY: terminated owner and a null SRV target, rejected before use.
        assert!(unsafe { copy_records(&mut stream, &raw const record) }.is_err());
        assert!(!stream.pending());
    }

    #[test]
    fn srv_scope_never_skips_encoding_errors_or_bypasses_the_list_limit() {
        let mut stream = Stream::new("_test._udp.local", Kind::Pointer).unwrap();
        let mut bytes = b"\xff._demo._tcp.local.\0".to_vec();
        let mut record = DNS_RECORDA {
            pName: bytes.as_mut_ptr(),
            wType: 33,
            ..Default::default()
        };
        for flags in [0, 16, 24] {
            record.Flags.DW = flags;
            // SAFETY: terminated bytes with unsupported or invalid encoding.
            assert!(unsafe { copy_records(&mut stream, &raw const record) }.is_err());
        }
        bytes[0] = b'a';
        record.Flags.DW = 16;
        record.pNext = &raw mut record;
        // SAFETY: the self-linked record stays live for the bounded traversal.
        assert!(unsafe { copy_records(&mut stream, &raw const record) }.is_err());
        assert_eq!(stream.failure, Some(StreamError::Overflow));
    }

    #[test]
    fn srv_scope_keeps_standalone_withdrawals_in_mixed_batches() {
        let mut stream = Stream::new("_test._udp.local", Kind::Pointer).unwrap();
        let mut other = b"Printer._print._tcp.local.\0".to_vec();
        let mut name = b"ABC._TEST._UDP.LOCAL.\0".to_vec();
        let mut host = b"phone.local.\0".to_vec();
        let mut removed = DNS_RECORDA {
            pName: name.as_mut_ptr(),
            wType: 33,
            dwTtl: 120,
            ..Default::default()
        };
        removed.Flags.DW = 16 | DNSREC_DELETE;
        removed.Data.SRV.pNameTarget = host.as_mut_ptr();
        removed.Data.SRV.wPort = 47141;
        let mut foreign = DNS_RECORDA {
            pName: other.as_mut_ptr(),
            pNext: &raw mut removed,
            ..removed
        };
        foreign.Flags.DW = 16;
        // SAFETY: both records and their names remain live for this copy.
        unsafe { copy_records(&mut stream, &raw const foreign) }.unwrap();
        let Value::Browse(batch) = stream.pop().unwrap().unwrap().value else {
            panic!()
        };
        assert!(
            matches!(batch.as_slice(), [BrowseRecord::Service(s, h, 47141, None)]
            if s == "abc._test._udp.local" && h == "phone.local")
        );
    }

    #[test]
    fn instance_watch_accepts_only_its_own_srv_and_tracks_removal() {
        let mut name = b"ABC._test._udp.local.\0".to_vec();
        let mut other = b"DEF._test._udp.local.\0".to_vec();
        let mut host = b"Phone.local.\0".to_vec();
        let mut stream = Stream::new("abc._test._udp.local", Kind::Service).unwrap();
        let mut record = DNS_RECORDA {
            pName: name.as_mut_ptr(),
            dwTtl: 120,
            ..Default::default()
        };
        record.Flags.DW = 16;
        for kind in [1, 12, 16, 28] {
            record.wType = kind;
            // SAFETY: one owned record. The non-SRV data must never be read.
            unsafe { copy_records(&mut stream, &raw const record) }.unwrap();
        }
        record.wType = 33;
        record.Data.SRV.pNameTarget = host.as_mut_ptr();
        record.Data.SRV.wPort = 47141;
        record.pName = other.as_mut_ptr();
        // SAFETY: the record and both names live through this copy.
        unsafe { copy_records(&mut stream, &raw const record) }.unwrap();
        assert!(!stream.pending());
        record.pName = name.as_mut_ptr();
        for (ttl, flags, live) in [
            (120, 16, true),
            (0, 16, false),
            (120, 16 | DNSREC_DELETE, false),
        ] {
            record.dwTtl = ttl;
            record.Flags.DW = flags;
            // SAFETY: the record and both names live through each copy.
            unsafe { copy_records(&mut stream, &raw const record) }.unwrap();
            let event = stream.pop().unwrap().unwrap();
            assert!(matches!(event.value, Value::Service(h, 47141) if h == "phone.local"));
            assert_eq!(event.expires.is_some(), live);
        }
    }

    #[test]
    fn a_queued_withdrawal_precedes_later_refreshes_across_watches() {
        let mut browse = Stream::new("_test._udp.local", Kind::Pointer).unwrap();
        let mut lookup = Stream::new("host.local", Kind::Address).unwrap();
        let peer = Ipv4Addr::new(192, 168, 1, 2);
        lookup.push(Value::Address(peer), 10, false);
        browse.push(
            Value::Browse(vec![BrowseRecord::Address("host.local".into(), peer, None)]),
            0,
            false,
        );
        lookup.push(Value::Address(peer), 10, false);
        for expected in [1, 0, 1] {
            let index = Query::first_queued([Some(&browse), Some(&lookup)].into_iter())
                .unwrap()
                .unwrap();
            assert_eq!(index, expected);
            [&mut browse, &mut lookup][index].pop().unwrap().unwrap();
        }
        browse.fail(StreamError::Callback);
        assert_eq!(
            Query::first_queued([Some(&lookup), Some(&browse)].into_iter()),
            Err(StreamError::Callback)
        );
    }

    #[test]
    fn ptr_batch_copies_reordered_records_and_standalone_removals() {
        let mut service = b"_test._udp.local.\0".to_vec();
        let mut instance = b"ABC._test._udp.local.\0".to_vec();
        let mut host = b"PHONE.local.\0".to_vec();
        let mut stream = Stream::new("_test._udp.local", Kind::Pointer).unwrap();
        let mut pointer = DNS_RECORDA {
            pName: service.as_mut_ptr(),
            wType: 12,
            dwTtl: 100,
            ..Default::default()
        };
        pointer.Flags.DW = 16;
        pointer.Data.PTR.pNameHost = instance.as_mut_ptr();
        let mut srv = DNS_RECORDA {
            pName: instance.as_mut_ptr(),
            pNext: &raw mut pointer,
            wType: 33,
            ..pointer
        };
        srv.Data.SRV.pNameTarget = host.as_mut_ptr();
        srv.Data.SRV.wPort = 47141;
        let mut address = DNS_RECORDA {
            pName: host.as_mut_ptr(),
            pNext: &raw mut srv,
            wType: 1,
            wDataLength: 4,
            ..pointer
        };
        address.Data.A.IpAddress = u32::from_ne_bytes([192, 168, 1, 3]);
        // SAFETY: all three records and their terminated names live through the copy.
        unsafe { copy_records(&mut stream, &raw const address) }.unwrap();
        let Value::Browse(batch) = stream.pop().unwrap().unwrap().value else {
            panic!()
        };
        assert!(matches!(batch.as_slice(), [
            BrowseRecord::Address(a, _, Some(_)),
            BrowseRecord::Service(s, h, 47141, Some(_)),
            BrowseRecord::Pointer(p, Some(_))
        ] if a == "phone.local" && a == h && p == s));
        address.pNext = ptr::null_mut();
        address.Flags.DW = 16 | DNSREC_DELETE;
        // SAFETY: one valid record with no successor.
        unsafe { copy_records(&mut stream, &raw const address) }.unwrap();
        let Value::Browse(batch) = stream.pop().unwrap().unwrap().value else {
            panic!()
        };
        assert!(matches!(
            batch.as_slice(),
            [BrowseRecord::Address(_, _, None)]
        ));
        address.wDataLength = 3;
        // SAFETY: the backing allocation is intact even for an invalid reported length.
        assert!(unsafe { copy_records(&mut stream, &raw const address) }.is_err());
    }

    #[test]
    fn multicasts_retain_each_address_and_its_own_withdrawal() {
        let mut name: Vec<u16> = "Phone.local.".encode_utf16().chain([0]).collect();
        let mut stream = Stream::new("phone.local", Kind::Address).unwrap();
        let mut record = DNS_RECORDA {
            pName: name.as_mut_ptr().cast(),
            wType: Kind::Address as u16,
            wDataLength: 4,
            dwTtl: 20,
            ..Default::default()
        };
        let first = [192, 168, 1, 20];
        let second = [192, 168, 1, 21];
        for (ip, flags) in [(first, 8), (second, 8), (first, 8 | DNSREC_DELETE)] {
            record.Flags.DW = flags;
            record.Data.A.IpAddress = u32::from_ne_bytes(ip);
            // SAFETY: one terminated UTF-16 name and an owned, single DNS A record.
            unsafe { copy_records(&mut stream, &raw const record) }.unwrap();
        }
        for (ip, live) in [(first, true), (second, true), (first, false)] {
            let event = stream.pop().unwrap().unwrap();
            assert!(matches!(event.value, Value::Address(a) if a.octets() == ip));
            assert_eq!(event.expires.is_some(), live);
        }
        assert!(!stream.pending());
    }

    #[test]
    fn late_callback_cannot_fail_a_replacement_stream() {
        // NEXT never issues zero. Use a reserved test entry and a retired cookie.
        streams()
            .unwrap()
            .insert(0, Stream::new("target.local", Kind::Address).unwrap());
        // SAFETY: a null result is an error for a live subscription only.
        unsafe {
            callback(
                usize::MAX as *const c_void,
                ptr::null_mut(),
                ptr::null_mut(),
            );
        }
        assert!(streams().unwrap().get(&0).unwrap().failure.is_none());
        let mut error = DNS_QUERY_RESULT {
            QueryStatus: 1,
            ..Default::default()
        };
        // SAFETY: a live test cookie with no records to free.
        unsafe {
            callback(ptr::null(), ptr::null_mut(), &raw mut error);
        }
        assert_eq!(
            streams().unwrap().remove(&0).unwrap().failure,
            Some(StreamError::Callback)
        );
    }
}
