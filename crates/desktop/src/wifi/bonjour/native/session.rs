//! An untrusted route for one macOS identity-v1 exchange. Never serialize it.

use super::{Link, Native, Target, discovery, links, native};
use crate::{
    pairing::PublicIdentityStub,
    transport::TransportLimits,
    wifi::{
        WIFI_UNWRAP_PORT, WifiError, WifiSession,
        bonjour::{Decision, Failure, collect},
    },
};
use rand_core::OsRng;
use socket2::{Domain, Protocol, Socket, Type};
use std::{
    collections::BTreeSet,
    io,
    net::{SocketAddrV4, TcpStream},
    num::NonZeroU32,
    time::{Duration, Instant},
};

pub(crate) struct BonjourRoute {
    selected: Target,
    expires: Instant,
    snapshot: BTreeSet<Link>,
}

impl BonjourRoute {
    pub(crate) fn discover(stub: &PublicIdentityStub) -> Result<Self, &'static str> {
        let mut backend = Native::default();
        let result = collect(&mut backend, stub, &mut OsRng);
        Self::from_observation(result, backend.links)
    }

    fn from_observation(
        result: Result<Decision, Failure>,
        snapshot: BTreeSet<Link>,
    ) -> Result<Self, &'static str> {
        let decision = result.map_err(|error| match error {
            Failure::Incomplete => "Bonjour discovery incomplete",
            Failure::Local => "local network unavailable for Bonjour discovery",
            Failure::Cancelled => "Bonjour discovery cancelled",
        })?;
        match decision {
            Decision::Unique(selected, expires) => Ok(Self {
                selected,
                expires,
                snapshot,
            }),
            Decision::NoMatch => Err("no matching Bonjour phone responded"),
            Decision::Ambiguous => Err("multiple matching Bonjour targets"),
        }
    }

    pub(crate) fn connect(
        self,
        connect_timeout: Duration,
        message_timeout: Duration,
        request_expiry: u64,
    ) -> Result<WifiSession, WifiError> {
        let deadline = Instant::now() + connect_timeout;
        let stream = self
            .connect_checked(
                |route| route.inspect(deadline, request_expiry),
                || self.open_socket(deadline.min(self.expires)),
            )
            .map_err(|err| match err.kind() {
                io::ErrorKind::TimedOut => WifiError::ConnectionTimeout,
                _ => WifiError::Unavailable,
            })?;
        WifiSession::from_connected_stream(
            stream,
            message_timeout,
            TransportLimits::default(),
            &mut OsRng,
        )
    }

    // The stream cannot reach the protocol writer until the second check passes.
    fn connect_checked<S>(
        &self,
        mut inspect: impl FnMut(&Self) -> io::Result<()>,
        connect: impl FnOnce() -> io::Result<S>,
    ) -> io::Result<S> {
        inspect(self)?;
        let stream = connect()?;
        inspect(self)?;
        Ok(stream)
    }

    fn inspect(&self, deadline: Instant, request_expiry: u64) -> io::Result<()> {
        let current = links().map_err(|_| io::Error::other("interface unavailable"))?;
        let Target { link, peer } = self.selected;
        self.check(
            &current,
            discovery::direct(native(link), peer, deadline.min(self.expires))?,
        )?;
        let wall = crate::unwrap::now_unix().map_err(|_| io::Error::other("clock unavailable"))?;
        self.check_time(Instant::now(), deadline, wall, request_expiry)
    }

    // DNS validity and the connect timeout use a monotonic clock. The signed
    // request uses inclusive Unix seconds, including after a slow age callback.
    fn check_time(
        &self,
        now: Instant,
        deadline: Instant,
        wall: u64,
        request_expiry: u64,
    ) -> io::Result<()> {
        if now >= deadline.min(self.expires) || wall > request_expiry {
            return Err(io::ErrorKind::TimedOut.into());
        }
        Ok(())
    }

    fn check(&self, current: &BTreeSet<Link>, direct: bool) -> io::Result<()> {
        let Target { link, peer } = self.selected;
        if current != &self.snapshot
            || !current.contains(&link)
            || !link.accepts(peer)
            || current.iter().any(|l| l.local == peer)
            || !direct
        {
            return Err(io::Error::other("unavailable Bonjour route"));
        }
        Ok(())
    }

    fn open_socket(&self, deadline: Instant) -> io::Result<TcpStream> {
        let Target { link, peer } = self.selected;
        let index = NonZeroU32::new(link.index).ok_or(io::ErrorKind::InvalidInput)?;
        let endpoint = SocketAddrV4::new(peer, WIFI_UNWRAP_PORT);
        let socket = Socket::new(Domain::IPV4, Type::STREAM, Some(Protocol::TCP))?;
        socket.bind_device_by_index_v4(Some(index))?;
        socket.bind(&SocketAddrV4::new(link.local, 0).into())?;
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            return Err(io::ErrorKind::TimedOut.into());
        }
        socket.connect_timeout(&endpoint.into(), remaining)?;
        if socket.device_index_v4()? != Some(index)
            || socket
                .local_addr()?
                .as_socket_ipv4()
                .is_none_or(|a| *a.ip() != link.local)
            || socket.peer_addr()?.as_socket_ipv4() != Some(endpoint)
        {
            return Err(io::Error::other("unexpected Bonjour endpoint"));
        }
        Ok(socket.into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::{Ipv4Addr, TcpListener, TcpStream};

    fn selected() -> BonjourRoute {
        let link = Link {
            index: 2,
            local: Ipv4Addr::new(192, 168, 7, 3),
            mask: Ipv4Addr::new(255, 255, 255, 0),
        };
        BonjourRoute {
            expires: Instant::now() + Duration::from_secs(60),
            selected: Target {
                link,
                peer: Ipv4Addr::new(192, 168, 7, 4),
            },
            snapshot: BTreeSet::from([link]),
        }
    }

    #[test]
    fn only_a_final_unique_decision_can_prepare_a_connection() {
        for result in [
            Ok(Decision::NoMatch),
            Ok(Decision::Ambiguous),
            Err(Failure::Incomplete),
            Err(Failure::Local),
            Err(Failure::Cancelled),
        ] {
            assert!(BonjourRoute::from_observation(result, selected().snapshot).is_err());
        }
        let r = selected();
        let route = BonjourRoute::from_observation(
            Ok(Decision::Unique(r.selected, r.expires)),
            r.snapshot.clone(),
        )
        .unwrap();
        assert!(route.selected == r.selected && route.snapshot == r.snapshot);
    }

    #[test]
    fn stale_observation_or_request_stops_a_delayed_connection() {
        let route = selected();
        let before = route.expires.checked_sub(Duration::from_secs(1)).unwrap();
        let later = route.expires + Duration::from_secs(1);
        for (now, deadline, wall) in [
            (route.expires, later, 10),
            (before, later, 11),
            (before, before, 10),
        ] {
            let result = route.connect_checked::<()>(
                |r| r.check_time(now, deadline, wall, 10),
                || panic!("expired route reached connect"),
            );
            assert!(result.is_err());
        }
    }

    #[test]
    fn expiry_during_connect_prevents_handoff_to_the_writer() {
        let r = selected();
        let before = r.expires.checked_sub(Duration::from_secs(1)).unwrap();
        let deadline = r.expires + Duration::from_secs(1);
        for (after, wall, success) in [
            (before, 10, true),
            (r.expires, 10, false),
            (before, 11, false),
        ] {
            let mut inspections = [(before, 9), (after, wall)].into_iter();
            let result = r.connect_checked(
                |route| {
                    let (now, unix) = inspections.next().unwrap();
                    route.check_time(now, deadline, unix, 10)
                },
                || Ok(()),
            );
            assert!(inspections.next().is_none());
            assert_eq!(result.is_ok(), success);
        }
    }

    #[test]
    fn a_failed_connection_is_not_retried() {
        let route = selected();
        let mut attempts = 0;
        let result = route.connect_checked::<()>(
            |r| r.check(&route.snapshot, true),
            || {
                attempts += 1;
                Err(io::ErrorKind::TimedOut.into())
            },
        );
        assert_eq!(result.unwrap_err().kind(), io::ErrorKind::TimedOut);
        assert_eq!(attempts, 1);
    }

    #[test]
    fn changes_before_connect_cannot_start_a_session() {
        let r = selected();
        let l = r.selected.link;
        let other = Link { index: 3, ..l };
        for current in [
            BTreeSet::new(),
            BTreeSet::from([other]),
            BTreeSet::from([l, other]),
            BTreeSet::from([Link {
                local: Ipv4Addr::new(192, 168, 7, 5),
                ..l
            }]),
            BTreeSet::from([Link {
                mask: Ipv4Addr::new(255, 255, 0, 0),
                ..l
            }]),
        ] {
            assert!(
                r.connect_checked::<()>(
                    |q| q.check(&current, true),
                    || panic!("unexpected connect")
                )
                .is_err()
            );
        }
        assert!(
            r.connect_checked::<()>(|q| q.check(&r.snapshot, false), || panic!("indirect"))
                .is_err()
        );
    }

    #[test]
    fn changed_after_connect_closes_without_sending() {
        let r = selected();
        for case in 0..4 {
            let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
            let mut calls = 0;
            let returned = r.connect_checked(
                |q| {
                    calls += 1;
                    let mut current = r.snapshot.clone();
                    if calls == 2 && case == 1 {
                        current.clear();
                    }
                    if calls == 2 && case == 2 {
                        current.insert(Link {
                            index: 3,
                            ..q.selected.link
                        });
                    }
                    q.check(&current, !(calls == 2 && case == 3))
                },
                || TcpStream::connect(listener.local_addr()?),
            );
            let (mut peer, _) = listener.accept().unwrap();
            peer.set_read_timeout(Some(Duration::from_secs(1))).unwrap();
            assert_eq!(calls, 2);
            let mut buf = [0u8; 1];
            if let Ok(mut stream) = returned {
                stream.write_all(b"x").unwrap();
            }
            assert_eq!(peer.read(&mut buf).unwrap(), usize::from(case == 0));
        }
    }
}
