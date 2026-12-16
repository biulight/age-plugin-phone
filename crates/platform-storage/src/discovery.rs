//! Native, interface-scoped DNS record subscriptions and unicast datagrams.
//! The caller owns record correlation, timing, packet validation and authorization.

use std::{
    collections::VecDeque,
    io,
    net::{Ipv4Addr, SocketAddrV4},
    time::{Duration, Instant},
};

#[cfg(target_os = "macos")]
#[path = "discovery/darwin.rs"]
mod native;
#[cfg(windows)]
#[path = "discovery/windows.rs"]
mod native;
pub use native::{Channel, Query, direct, interfaces};

impl Channel {
    pub fn send(&self, bytes: &[u8]) -> io::Result<()> {
        if self.0.send(bytes)? != bytes.len() {
            return Err(invalid());
        }
        Ok(())
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Interface {
    pub index: u32,
    pub address: Ipv4Addr,
    pub mask: Ipv4Addr,
}

#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(u16)]
pub enum Kind {
    Address = 1,
    Pointer = 12,
    Service = 33,
}

pub enum Value {
    Pointer(String),
    Service(String, u16),
    Address(Ipv4Addr),
    /// One Windows PTR callback. Preserve record owners, TTLs and deletions
    /// together, including standalone withdrawals without a PTR in the list.
    Browse(Vec<BrowseRecord>),
}

pub enum BrowseRecord {
    Pointer(String, Option<Instant>),
    Service(String, String, u16, Option<Instant>),
    Address(String, Ipv4Addr, Option<Instant>),
}

pub struct Record {
    pub value: Value,
    pub expires: Option<Instant>,
    pub more: bool,
    #[cfg(windows)]
    order: usize,
}

pub struct Ingress {
    pub source: SocketAddrV4,
    pub destination: Ipv4Addr,
    pub interface: u32,
    pub len: usize,
}

fn invalid() -> io::Error {
    io::ErrorKind::InvalidData.into()
}

// Normalize the unescaped ASCII subset before comparing DNS owners.
// Only an exact owner check or local_name can admit a record.
fn ascii_name(name: &str) -> io::Result<String> {
    let name = name.strip_suffix('.').unwrap_or(name);
    if name.len() > 253
        || !name.split('.').all(|label| {
            !label.is_empty()
                && label.len() <= 63
                && label
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
        })
    {
        return Err(invalid());
    }
    Ok(name.to_ascii_lowercase())
}

fn local_name(name: &str) -> io::Result<String> {
    let name = ascii_name(name)?;
    match name.rsplit_once('.') {
        Some((_, "local")) => Ok(name),
        _ => Err(invalid()),
    }
}

/// Fixed categories only. Native errors can contain names or addresses.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum StreamError {
    #[error("callback")]
    Callback,
    #[error("record")]
    Record,
    #[error("overflow")]
    Overflow,
    #[error("read")]
    Read,
}

impl From<io::Error> for StreamError {
    fn from(_: io::Error) -> Self {
        Self::Read
    }
}

struct Stream {
    owner: String,
    kind: Kind,
    queue: VecDeque<Record>,
    failure: Option<StreamError>,
    more: bool,
}

impl Stream {
    fn new(owner: &str, kind: Kind) -> io::Result<Self> {
        Ok(Self {
            owner: local_name(owner)?,
            kind,
            queue: VecDeque::new(),
            failure: None,
            more: false,
        })
    }

    fn fail(&mut self, cause: StreamError) {
        self.failure.get_or_insert(cause);
    }

    fn push(&mut self, value: Value, ttl: u32, more: bool) {
        if self.queue.len() >= 32 {
            self.fail(StreamError::Overflow);
            return;
        }
        self.more = more;
        let expires = expiration(Instant::now(), ttl);
        #[cfg(windows)]
        let Some(order) = native::next_order() else {
            self.fail(StreamError::Overflow);
            return;
        };
        self.queue.push_back(Record {
            value,
            expires,
            more,
            #[cfg(windows)]
            order,
        });
    }

    fn pop(&mut self) -> Result<Option<Record>, StreamError> {
        if let Some(cause) = self.failure {
            return Err(cause);
        }
        Ok(self.queue.pop_front())
    }

    fn pending(&self) -> bool {
        self.failure.is_some() || self.more || !self.queue.is_empty()
    }
}

fn expiration(now: Instant, ttl: u32) -> Option<Instant> {
    (ttl != 0).then(|| now + Duration::from_secs(u64::from(ttl.min(86400))))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn local_labels_and_bounded_batches() {
        assert_eq!(local_name("My-Phone.LOCAL.").unwrap(), "my-phone.local");
        for name in [
            "a..local",
            "a.local.net",
            "host\\.local",
            "phone.local..",
            ".local",
        ] {
            assert!(local_name(name).is_err());
        }
        let mut s = Stream::new("test.local", Kind::Address).unwrap();
        s.push(Value::Address(Ipv4Addr::LOCALHOST), 1, true);
        assert!(s.pop().unwrap().unwrap().expires.is_some());
        assert!(s.pending());
        s.push(Value::Address(Ipv4Addr::LOCALHOST), 0, false);
        assert!(s.pop().unwrap().unwrap().expires.is_none());
        assert!(!s.pending());
        for _ in 0..33 {
            s.push(Value::Address(Ipv4Addr::LOCALHOST), 10, false);
        }
        s.fail(StreamError::Callback);
        assert!(matches!(s.pop(), Err(StreamError::Overflow)));
        assert!(s.pending());
    }
}
