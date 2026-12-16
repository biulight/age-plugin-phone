//! One native observation window, with interface-scoped subscriptions.
#[cfg(all(target_os = "macos", feature = "macos-bonjour-session"))]
pub(crate) mod session;
use super::{
    Backend, Browse, DISCOVERY_QUERY_BYTES, DISCOVERY_RESPONSE_BYTES, Event, Failure, Host, Link,
    MAX_TARGETS, Route, Service, Target, Watch, WatchId,
};
use age_plugin_phone_platform_storage::discovery::{
    self, BrowseRecord, Channel, Interface, Kind, Query, StreamError, Value,
};
use std::{
    collections::{BTreeMap, BTreeSet},
    io,
    net::SocketAddrV4,
    time::{Duration, Instant},
};

const SERVICE: &str = "_lumekey._udp.local";
const MAX_LINKS: usize = 16;

fn local(_: io::Error) -> Failure {
    Failure::Local
}
fn native(link: Link) -> Interface {
    Interface {
        index: link.index,
        address: link.local,
        mask: link.mask,
    }
}

fn links() -> Result<BTreeSet<Link>, Failure> {
    let mut links = BTreeSet::new();
    for i in discovery::interfaces().map_err(local)? {
        let mask = u32::from(i.mask);
        if !i.address.is_private() {
            continue;
        }
        if i.index == 0
            || !(1..=30).contains(&mask.leading_ones())
            || mask.leading_ones() != mask.count_ones()
        {
            return Err(Failure::Local);
        }
        links.insert(Link {
            index: i.index,
            local: i.address,
            mask: i.mask,
        });
    }
    if links.len() > MAX_LINKS {
        return Err(Failure::Incomplete);
    }
    Ok(links)
}

fn watch_query(watch: &Watch) -> Result<Query, Failure> {
    match watch {
        Watch::Srv(service) => Query::new(
            service.link.index,
            &format!("{}.{SERVICE}", service.instance_label()),
            Kind::Service,
        ),
        Watch::A(service, host) => {
            let label = std::str::from_utf8(host.label()).map_err(|_| Failure::Incomplete)?;
            Query::new(service.link.index, &format!("{label}.local"), Kind::Address)
        }
    }
    .map_err(local)
}

fn labels(name: &str) -> Vec<&[u8]> {
    name.split('.').map(str::as_bytes).collect()
}

fn browse(link: Link, records: Vec<BrowseRecord>) -> Result<Event, Failure> {
    let service = |name: &str| Service::from_labels(link, &labels(name)).ok_or(Failure::Incomplete);
    let host = |name: &str| Host::from_labels(&labels(name)).ok_or(Failure::Incomplete);
    let mut batch = Browse {
        link,
        pointers: Vec::new(),
        services: Vec::new(),
        addresses: Vec::new(),
    };
    for record in records {
        match record {
            BrowseRecord::Pointer(name, expiry) => batch.pointers.push((service(&name)?, expiry)),
            BrowseRecord::Service(owner, target, port, expiry) => {
                batch
                    .services
                    .push((service(&owner)?, host(&target)?, port, expiry));
            }
            BrowseRecord::Address(owner, ip, expiry) => {
                batch.addresses.push((host(&owner)?, ip, expiry));
            }
        }
    }
    Ok(Event::Browse(batch))
}

enum Owner {
    Browse(Link),
    Resolve(WatchId, Watch),
}
struct Subscription {
    owner: Owner,
    query: Query,
}

impl Subscription {
    fn read(&mut self, times: &mut Timings) -> Result<Option<Event>, Failure> {
        let Some(record) = self.query.try_next().map_err(|e| times.stream_failure(e))? else {
            return Ok(None);
        };
        self.decode(record)
            .map(Some)
            .inspect_err(|_| times.issue = Some(DnsIssue::Decode))
    }

    fn decode(&self, record: discovery::Record) -> Result<Event, Failure> {
        let expires = record.expires;
        let event = match (&self.owner, record.value) {
            (Owner::Browse(link), Value::Browse(records)) => browse(*link, records)?,
            (Owner::Browse(link), Value::Pointer(instance)) => Event::Ptr {
                service: Service::from_labels(*link, &labels(&instance))
                    .ok_or(Failure::Incomplete)?,
                expires,
            },
            (Owner::Resolve(id, Watch::Srv(service)), Value::Service(host, port)) => Event::Srv {
                id: *id,
                service: *service,
                host: Host::from_labels(&labels(&host)).ok_or(Failure::Incomplete)?,
                port,
                expires,
            },
            (Owner::Resolve(id, Watch::A(service, host)), Value::Address(peer)) => Event::Address {
                id: *id,
                service: *service,
                host: host.clone(),
                peer,
                expires,
                more: record.more,
            },
            _ => return Err(Failure::Incomplete),
        };
        Ok(event)
    }
}

#[derive(Default)]
struct Native {
    times: Timings,
    links: BTreeSet<Link>,
    subscriptions: Vec<Subscription>,
    channels: BTreeMap<Target, Channel>,
    cursor: usize,
    next_check: Option<Instant>,
}

#[derive(Default)]
pub struct Timings {
    pub browse_watch: Option<Instant>,
    pub srv_watch: Option<Instant>,
    pub address_watch: Option<Instant>,
    pub browse: Option<Instant>,
    pub probe: Option<Instant>,
    pub srv: Option<Instant>,
    pub address: Option<Instant>,
    pub verified: Option<Instant>,
    pub issue: Option<DnsIssue>,
}

/// Only fixed, non-identifying categories reach the diagnostic output.
#[derive(Clone, Copy, Debug, thiserror::Error)]
pub enum DnsIssue {
    #[error("subscribe")]
    Subscribe,
    #[error(transparent)]
    Stream(StreamError),
    #[error("decode")]
    Decode,
    #[error("pending")]
    Pending,
}

impl Timings {
    fn stream_failure(&mut self, error: StreamError) -> Failure {
        self.issue = Some(DnsIssue::Stream(error));
        Failure::Incomplete
    }
}

pub fn observe(
    stub: &crate::pairing::PublicIdentityStub,
) -> (Result<super::Observation, Failure>, Timings) {
    let mut backend = Native::default();
    let result = super::run(&mut backend, stub, &mut super::OsRng);
    (result, backend.times)
}

impl Native {
    fn check_links(&self) -> Result<(), Failure> {
        if links()? != self.links {
            return Err(Failure::Local);
        }
        Ok(())
    }

    fn sync(&mut self, watches: &BTreeMap<WatchId, Watch>) -> Result<(), Failure> {
        self.subscriptions.retain(|s| match &s.owner {
            Owner::Browse(_) => true,
            Owner::Resolve(id, _) => watches.contains_key(id),
        });
        for (id, watch) in watches {
            if !self
                .subscriptions
                .iter()
                .any(|s| matches!(s.owner,Owner::Resolve(key,_) if key==*id))
            {
                let query = watch_query(watch)
                    .inspect_err(|_| self.times.issue = Some(DnsIssue::Subscribe))?;
                match watch {
                    Watch::Srv(_) => &mut self.times.srv_watch,
                    Watch::A(_, _) => &mut self.times.address_watch,
                }
                .get_or_insert_with(Instant::now);
                self.subscriptions.push(Subscription {
                    owner: Owner::Resolve(*id, watch.clone()),
                    query,
                });
            }
        }
        Ok(())
    }

    fn read_one(&mut self) -> Result<Option<Event>, Failure> {
        #[cfg(windows)]
        let ready = Query::earliest(self.subscriptions.iter().map(|s| &s.query))
            .map_err(|e| self.times.stream_failure(e))?;
        #[cfg(windows)]
        if let Some(index) = ready {
            self.cursor = index;
        }
        let n = self.subscriptions.len() + self.channels.len();
        for _ in 0..n {
            let i = self.cursor % n;
            self.cursor = (i + 1) % n;
            if let Some(sub) = self.subscriptions.get_mut(i) {
                #[cfg(windows)]
                if Some(i) != ready {
                    continue;
                }
                if let Some(event) = sub.read(&mut self.times)? {
                    match event {
                        Event::Browse(ref batch) => {
                            if batch.pointers.iter().any(|(_, e)| e.is_some()) {
                                self.times.browse.get_or_insert_with(Instant::now);
                            }
                        }
                        Event::Ptr {
                            expires: Some(_), ..
                        } => {
                            self.times.browse.get_or_insert_with(Instant::now);
                        }
                        Event::Srv {
                            expires: Some(_), ..
                        } => {
                            self.times.srv.get_or_insert_with(Instant::now);
                        }
                        Event::Address {
                            expires: Some(_), ..
                        } => {
                            self.times.address.get_or_insert_with(Instant::now);
                        }
                        _ => {}
                    }
                    return Ok(Some(event));
                }
            } else {
                let channel = self
                    .channels
                    .values()
                    .nth(i - self.subscriptions.len())
                    .ok_or(Failure::Local)?;
                let mut bytes = [0; DISCOVERY_RESPONSE_BYTES + 1];
                match channel.receive(&mut bytes) {
                    Ok(info) => {
                        return Ok(Some(Event::Reply {
                            source: info.source,
                            destination: info.destination,
                            interface: info.interface,
                            bytes,
                            len: info.len,
                        }));
                    }
                    Err(e) if e.kind() == io::ErrorKind::WouldBlock => {}
                    Err(e)
                        if matches!(
                            e.kind(),
                            io::ErrorKind::ConnectionRefused | io::ErrorKind::ConnectionReset
                        ) => {}
                    Err(_) => return Err(Failure::Local),
                }
            }
        }
        Ok(None)
    }
}

impl Backend for Native {
    fn verified(&mut self) {
        self.times.verified.get_or_insert_with(Instant::now);
    }
    fn now(&self) -> Instant {
        Instant::now()
    }

    fn start(&mut self, deadline: Instant) -> Result<BTreeSet<Link>, Failure> {
        self.links = links()?;
        for &link in &self.links {
            if Instant::now() >= deadline {
                return Err(Failure::Incomplete);
            }
            let query = Query::new(link.index, SERVICE, Kind::Pointer)
                .inspect_err(|_| self.times.issue = Some(DnsIssue::Subscribe))
                .map_err(local)?;
            self.times.browse_watch.get_or_insert_with(Instant::now);
            self.subscriptions.push(Subscription {
                owner: Owner::Browse(link),
                query,
            });
        }
        Ok(self.links.clone())
    }

    fn poll(
        &mut self,
        watches: &BTreeMap<WatchId, Watch>,
        until: Instant,
    ) -> Result<Option<Event>, Failure> {
        self.sync(watches)?;
        loop {
            let now = Instant::now();
            if self.next_check.is_none_or(|next| now >= next) || now >= until {
                self.check_links()?;
                self.next_check = Some(now + Duration::from_millis(100));
            }
            if let Some(event) = self.read_one()? {
                return Ok(Some(event));
            }
            if Instant::now() >= until {
                for sub in &self.subscriptions {
                    if sub.query.pending().map_err(|e| {
                        self.times.issue = Some(DnsIssue::Stream(e.into()));
                        Failure::Local
                    })? {
                        self.times.issue = Some(DnsIssue::Pending);
                        return Err(Failure::Incomplete);
                    }
                }
                return Ok(None);
            }
            std::thread::sleep(
                until
                    .saturating_duration_since(Instant::now())
                    .min(Duration::from_millis(2)),
            );
        }
    }

    fn route(&mut self, target: Target, deadline: Instant) -> Result<Route, Failure> {
        self.check_links()?;
        if self.links.iter().any(|link| link.local == target.peer)
            || !discovery::direct(native(target.link), target.peer, deadline).map_err(local)?
        {
            return Ok(Route::NotDirect);
        }
        Ok(Route::OnLink(target.link))
    }

    fn send(
        &mut self,
        target: Target,
        port: u16,
        bytes: &[u8; DISCOVERY_QUERY_BYTES],
        deadline: Instant,
    ) -> Result<(), Failure> {
        if !self.channels.contains_key(&target) {
            if self.channels.len() >= MAX_TARGETS {
                return Err(Failure::Incomplete);
            }
            let channel = Channel::new(native(target.link), SocketAddrV4::new(target.peer, port))
                .map_err(local)?;
            self.channels.insert(target, channel);
        }
        if Instant::now() >= deadline {
            return Err(Failure::Incomplete);
        }
        self.channels[&target].send(bytes).map_err(local)?;
        self.times.probe.get_or_insert_with(Instant::now);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stream_errors_are_incomplete_and_do_not_expose_native_details() {
        let mut times = Timings::default();
        for (error, code) in [
            (StreamError::Callback, "callback"),
            (StreamError::Record, "record"),
            (StreamError::Overflow, "overflow"),
            (io::Error::other("private-name.local").into(), "read"),
        ] {
            assert_eq!(times.stream_failure(error), Failure::Incomplete);
            assert_eq!(times.issue.unwrap().to_string(), code);
        }
    }
}
