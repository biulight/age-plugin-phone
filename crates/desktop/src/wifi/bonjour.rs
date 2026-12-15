//! Bounded Bonjour discovery for existing pairings.
//!
//! Only an ordered, continuous record stream can support a complete observation. In
//! particular a one-shot resolve returning a single IP is not an address subscription.

use super::{
    DEFAULT_DISCOVERY_TIMEOUT, DISCOVERY_QUERY, DISCOVERY_QUERY_BYTES, DISCOVERY_RESPONSE_BYTES,
    DISCOVERY_RETRY_INTERVAL, DiscoveryPurpose, DiscoveryQuery, WIFI_DISCOVERY_PORT,
    encode_discovery, valid_discovery_response,
};
use crate::pairing::PublicIdentityStub;
use p256::ecdsa::VerifyingKey;
use rand_core::{CryptoRngCore, OsRng};
use std::{
    collections::{BTreeMap, BTreeSet},
    net::{Ipv4Addr, SocketAddrV4},
    time::Instant,
};

mod batch;
pub use batch::Browse;
#[cfg(test)]
mod tests;

#[cfg(any(
    all(feature = "bonjour-diagnostics", any(windows, target_os = "macos")),
    all(target_os = "macos", feature = "macos-bonjour-session")
))]
pub mod native;

const MAX_INSTANCES: usize = 16;
const MAX_PENDING: usize = 4;
const MAX_TARGETS: usize = 8;
const MAX_EVENTS: usize = 256;
const MAX_SENDS: u8 = 15;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Failure {
    Cancelled,
    Local,
    Incomplete,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Observation {
    Unique,
    NoMatch,
    Ambiguous,
}

// Only the native session adapter may retain a route. Public diagnostics
// discard it even when compiled together with the session feature.
enum Decision {
    Unique(Target, Instant),
    NoMatch,
    Ambiguous,
}

/// Interface snapshot for one directly attached private network.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Link {
    pub index: u32,
    pub local: Ipv4Addr,
    pub mask: Ipv4Addr,
}

impl Link {
    fn accepts(self, peer: Ipv4Addr) -> bool {
        let mask = u32::from(self.mask);
        let network = u32::from(self.local) & mask;
        let host = |ip: Ipv4Addr| {
            let bits = u32::from(ip);
            ip.is_private()
                && bits & mask == network
                && bits != network
                && bits != (network | !mask)
        };
        self.index != 0
            && (1..=30).contains(&mask.leading_ones())
            && mask.leading_ones() == mask.count_ones()
            && peer != self.local
            && host(self.local)
            && host(peer)
    }
}

/// Parsed instance label of the specific `_lumekey._udp.local.` service.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Service {
    pub link: Link,
    instance: [u8; 16],
}

impl Service {
    /// Accept decoded DNS labels, excluding the root. Never split an escaped
    /// presentation name on dots. The instance is random, not a phone identifier.
    #[must_use]
    pub fn from_labels(link: Link, labels: &[&[u8]]) -> Option<Self> {
        let [name, service, transport, domain] = labels else {
            return None;
        };
        if !service.eq_ignore_ascii_case(b"_lumekey")
            || !transport.eq_ignore_ascii_case(b"_udp")
            || !domain.eq_ignore_ascii_case(b"local")
            || name.len() != 32
            || !name.iter().all(u8::is_ascii_hexdigit)
        {
            return None;
        }
        let instance = u128::from_str_radix(std::str::from_utf8(name).ok()?, 16).ok()?;
        Some(Self {
            link,
            instance: instance.to_be_bytes(),
        })
    }

    #[must_use]
    pub fn instance_label(self) -> String {
        format!("{:032x}", u128::from_be_bytes(self.instance))
    }
}

/// A single DNS label under `local.`, normalized for SRV target and A owner equality.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Host(Vec<u8>);

impl Host {
    #[must_use]
    pub fn from_labels(labels: &[&[u8]]) -> Option<Self> {
        let [label, domain] = labels else { return None };
        if !domain.eq_ignore_ascii_case(b"local") {
            return None;
        }
        (!label.is_empty() && label.len() <= 63 && !label.contains(&0))
            .then(|| Self(label.to_ascii_lowercase()))
    }

    #[must_use]
    pub fn label(&self) -> &[u8] {
        &self.0
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Target {
    pub link: Link,
    pub peer: Ipv4Addr,
}

/// Native route lookup for this destination. On-link means a directly reachable
/// neighbor, excluding local addresses on *any* interface and routes via gateways.
pub enum Route {
    OnLink(Link),
    NotDirect,
}

/// Unique within a single attempt. A replacement must not reuse the previous subscription.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct WatchId(u32);

#[derive(Clone, PartialEq, Eq)]
pub enum Watch {
    Srv(Service),
    A(Service, Host),
}

/// Records have absolute expiration times. None is a withdrawal. Only the current
/// watch may update its record set. A multi-record change remains pending until its last event.
pub enum Event {
    Browse(Browse),
    Ptr {
        service: Service,
        expires: Option<Instant>,
    },
    Srv {
        id: WatchId,
        service: Service,
        host: Host,
        port: u16,
        expires: Option<Instant>,
    },
    Address {
        id: WatchId,
        service: Service,
        host: Host,
        peer: Ipv4Addr,
        expires: Option<Instant>,
        more: bool,
    },
    Reply {
        // Read these from the received datagram, not from the candidate table.
        source: SocketAddrV4,
        destination: Ipv4Addr,
        interface: u32,
        // One extra byte makes oversized datagrams distinguishable.
        bytes: [u8; DISCOVERY_RESPONSE_BYTES + 1],
        len: usize,
    },
}

/// One owned backend per attempt. Start enumeration lazily inside the deadline.
/// Diff the watch set by ID, retaining live subscriptions and cancelling obsolete ones.
/// Deliver only exact DNS owners on the requested interface, in order, with live
/// additions and removals. Never synthesize a complete record set from a single resolve.
///
/// All operations must be bounded. Return Incomplete on loss, truncation, incomplete
/// interface coverage or a pending batch at cutoff. Return Local for I/O or policy
/// failure, unavailable ingress metadata or a change of link, even after a valid reply.
/// Drop must invalidate callbacks even on cancellation and early errors.
pub trait Backend {
    fn now(&self) -> Instant;
    /// Record timing only, after the first complete APWD signature check.
    fn verified(&mut self) {}

    /// Start all eligible interface watches. Never report an empty observation
    /// when enumeration failed or when no interface could actually be observed.
    fn start(&mut self, deadline: Instant) -> Result<BTreeSet<Link>, Failure>;

    /// None means the timer fired after draining earlier events, including at cutoff.
    fn poll(
        &mut self,
        watches: &BTreeMap<WatchId, Watch>,
        until: Instant,
    ) -> Result<Option<Event>, Failure>;

    /// Query the active route, independently of the advertised subnet.
    fn route(&mut self, target: Target, deadline: Instant) -> Result<Route, Failure>;

    /// Bind both directions to this interface and local address. Deliver actual
    /// ingress metadata in Reply. Never send via a gateway or after the deadline.
    fn send(
        &mut self,
        target: Target,
        port: u16,
        bytes: &[u8; DISCOVERY_QUERY_BYTES],
        deadline: Instant,
    ) -> Result<(), Failure>;
}

struct Instance {
    expires: Instant,
    srv: WatchId,
    binding: Option<Binding>,
}

struct Binding {
    host: Host,
    expires: Instant,
    addresses: WatchId,
    address_delay_start: Option<Instant>,
    srv_confirmed: bool,
    records: BTreeMap<Ipv4Addr, Address>,
    more: bool,
}

struct Address {
    expires: Instant,
    confirmed: bool,
}

#[derive(Default)]
struct Records {
    generation: u32,
    seen: BTreeSet<Service>,
    live: BTreeMap<Service, Instance>,
}

impl Records {
    fn expire(&mut self, now: Instant) {
        self.live.retain(|_, instance| instance.expires > now);
        for instance in self.live.values_mut() {
            if let Some(binding) = &mut instance.binding {
                if binding.expires <= now {
                    instance.binding = None;
                } else {
                    binding.records.retain(|_, address| address.expires > now);
                }
            }
        }
    }

    fn ptr(&mut self, service: Service, expires: Option<Instant>) -> Result<(), Failure> {
        if let Some(expires) = expires {
            self.seen.insert(service);
            if self.seen.len() > MAX_INSTANCES {
                return Err(Failure::Incomplete);
            }
            self.live
                .entry(service)
                .or_insert_with(|| {
                    self.generation += 1;
                    Instance {
                        expires,
                        srv: WatchId(self.generation),
                        binding: None,
                    }
                })
                .expires = expires;
        } else {
            self.live.remove(&service);
        }
        Ok(())
    }

    fn srv(
        &mut self,
        service: Service,
        id: WatchId,
        host: Host,
        port: u16,
        expires: Option<Instant>,
        confirmed: bool,
    ) -> Result<(), Failure> {
        let Some(instance) = self.live.get_mut(&service).filter(|s| s.srv == id) else {
            return Ok(());
        };
        if port != WIFI_DISCOVERY_PORT {
            return Err(Failure::Incomplete);
        }
        if let Some(expires) = expires {
            if let Some(binding) = &mut instance.binding {
                if binding.host != host {
                    // Conflicting live SRV targets must not be resolved by arrival order.
                    return Err(Failure::Incomplete);
                }
                // Provisional observations must never extend confirmed evidence.
                if confirmed || !binding.srv_confirmed {
                    binding.expires = expires;
                    binding.srv_confirmed = confirmed;
                }
            } else {
                self.generation += 1;
                instance.binding = Some(Binding {
                    host,
                    expires,
                    addresses: WatchId(self.generation),
                    address_delay_start: None,
                    srv_confirmed: confirmed,
                    records: BTreeMap::new(),
                    more: true,
                });
            }
        } else if instance.binding.as_ref().is_some_and(|b| b.host == host) {
            instance.binding = None;
        }
        Ok(())
    }

    fn watches(
        &mut self,
        now: Instant,
        deadline: Instant,
        until: &mut Instant,
    ) -> BTreeMap<WatchId, Watch> {
        let mut watches = BTreeMap::new();
        for (&service, instance) in &mut self.live {
            watches.insert(instance.srv, Watch::Srv(service));
            if let Some(binding) = &mut instance.binding {
                if let Some(at) = binding.address_watch_at(deadline)
                    && now < at
                {
                    *until = (*until).min(at);
                    continue;
                }
                binding.address_delay_start = None;
                watches.insert(binding.addresses, Watch::A(service, binding.host.clone()));
            }
        }
        watches
    }

    fn pending(&self) -> usize {
        self.live
            .values()
            .filter(|instance| {
                instance.binding.as_ref().is_none_or(|b| {
                    !b.srv_confirmed
                        || b.more
                        || b.records.is_empty()
                        || b.records.values().any(|a| !a.confirmed)
                })
            })
            .count()
    }

    fn wake_at(&self, mut until: Instant) -> Instant {
        for instance in self.live.values() {
            until = until.min(instance.expires);
            if let Some(binding) = &instance.binding {
                until = until.min(binding.expires);
                for address in binding.records.values() {
                    until = until.min(address.expires);
                }
            }
        }
        until
    }

    // A reference lasts only as long as its shortest-lived record. Other
    // complete references to the same scoped address can keep it alive.
    fn target_expiry(&self, target: Target) -> Option<Instant> {
        self.live
            .iter()
            .filter(|(service, _)| service.link == target.link)
            .filter_map(|(_, instance)| {
                let binding = instance.binding.as_ref()?;
                let address = binding.records.get(&target.peer)?;
                (binding.srv_confirmed && address.confirmed && !binding.more)
                    .then(|| instance.expires.min(binding.expires).min(address.expires))
            })
            .max()
    }

    fn targets(&self) -> BTreeSet<Target> {
        let mut targets = BTreeSet::new();
        for (service, instance) in &self.live {
            if let Some(binding) = &instance.binding {
                for &peer in binding.records.keys() {
                    targets.insert(Target {
                        link: service.link,
                        peer,
                    });
                }
            }
        }
        targets
    }
}

// Neither withdrawal nor a new instance name resets the per-route send budget.
struct Budget {
    next: Instant,
    sent: u8,
}

struct Challenge {
    query: DiscoveryQuery,
    sends: u8,
    observed_until: Option<Instant>,
    verified: bool,
}

#[derive(Default)]
struct Attempt {
    records: Records,
    challenges: BTreeMap<Target, Challenge>,
    budgets: BTreeMap<Target, Budget>,
    matched: BTreeSet<Target>,
}

impl Attempt {
    fn reconcile(
        &mut self,
        stub: &PublicIdentityStub,
        now: Instant,
        random: &mut impl CryptoRngCore,
    ) -> Result<(), Failure> {
        if self.records.pending() > MAX_PENDING {
            return Err(Failure::Incomplete);
        }
        let targets = self.records.targets();
        self.challenges.retain(|target, _| targets.contains(target));
        for target in targets {
            self.budgets
                .entry(target)
                .or_insert(Budget { next: now, sent: 0 });
            if self.budgets.len() > MAX_TARGETS {
                return Err(Failure::Incomplete);
            }
            if let std::collections::btree_map::Entry::Vacant(entry) = self.challenges.entry(target)
            {
                let mut nonce = [0; 32];
                random
                    .try_fill_bytes(&mut nonce)
                    .map_err(|_| Failure::Local)?;
                entry.insert(Challenge {
                    query: DiscoveryQuery {
                        purpose: DiscoveryPurpose::Unwrap,
                        desktop_id: stub.desktop_id,
                        identity_id: stub.identity_id,
                        nonce,
                    },
                    sends: 0,
                    observed_until: None,
                    verified: false,
                });
            }
        }
        Ok(())
    }

    fn update(
        &mut self,
        event: Event,
        now: Instant,
        deadline: Instant,
        key: &VerifyingKey,
    ) -> Result<(), Failure> {
        match event {
            Event::Browse(batch) => self.browse(batch, now, deadline)?,
            Event::Ptr { service, expires } => {
                self.records.ptr(service, expires.filter(|t| *t > now))?;
            }
            Event::Srv {
                service,
                id,
                host,
                port,
                expires,
            } => {
                self.records
                    .srv(service, id, host, port, expires.filter(|t| *t > now), true)?;
            }
            Event::Address {
                service,
                id,
                host,
                peer,
                expires,
                more,
            } => {
                let Some(binding) = self
                    .records
                    .live
                    .get_mut(&service)
                    .and_then(|s| s.binding.as_mut())
                    .filter(|b| {
                        b.addresses == id && b.host == host && b.address_delay_start.is_none()
                    })
                else {
                    return Ok(());
                };
                binding.more = more;
                if let Some(expires) = expires.filter(|t| *t > now && service.link.accepts(peer)) {
                    binding.records.insert(
                        peer,
                        Address {
                            expires,
                            confirmed: true,
                        },
                    );
                } else {
                    binding.records.remove(&peer);
                }
            }
            Event::Reply {
                source,
                interface,
                destination,
                bytes,
                len,
            } => {
                let Some((&target, challenge)) = self.challenges.iter_mut().find(|(target, _)| {
                    target.link.index == interface
                        && target.link.local == destination
                        && target.peer == *source.ip()
                }) else {
                    return Ok(());
                };
                if source.port() == WIFI_DISCOVERY_PORT
                    && len == DISCOVERY_RESPONSE_BYTES
                    && challenge.sends > 0
                    && !challenge.verified
                    && valid_discovery_response(&bytes[..len], &challenge.query, Some(key))
                {
                    self.matched.insert(target);
                    challenge.verified = true;
                }
            }
        }
        Ok(())
    }

    fn finish(&self, deadline: Instant) -> Result<Decision, Failure> {
        if self.records.pending() != 0
            || self
                .challenges
                .values()
                .any(|c| !c.verified && c.observed_until.is_none_or(|end| end > deadline))
        {
            return Err(Failure::Incomplete);
        }
        match self.matched.first() {
            Some(target) if self.challenges.get(target).is_some_and(|c| c.verified) => {
                let expires = self
                    .records
                    .target_expiry(*target)
                    .filter(|expiry| *expiry > deadline)
                    .ok_or(Failure::Incomplete)?;
                Ok(Decision::Unique(*target, expires))
            }
            Some(_) => Err(Failure::Incomplete),
            None => Ok(Decision::NoMatch),
        }
    }

    fn send_due(
        &mut self,
        backend: &mut impl Backend,
        deadline: Instant,
    ) -> Result<Instant, Failure> {
        let valid_until = self.records.wake_at(deadline);
        let mut until = valid_until;
        for (&target, challenge) in &mut self.challenges {
            let budget = self.budgets.get_mut(&target).ok_or(Failure::Incomplete)?;
            if challenge.verified || budget.sent == MAX_SENDS {
                continue;
            }
            let now = backend.now();
            if now >= until {
                break;
            }
            if now >= budget.next {
                let route = backend.route(target, valid_until)?;
                if !matches!(route, Route::OnLink(link) if link == target.link) {
                    return Err(Failure::Local);
                }
                if backend.now() >= valid_until {
                    return Err(Failure::Incomplete);
                }
                let bytes = encode_discovery(&challenge.query, DISCOVERY_QUERY);
                backend.send(target, WIFI_DISCOVERY_PORT, &bytes, valid_until)?;
                budget.next = backend.now() + DISCOVERY_RETRY_INTERVAL;
                budget.sent += 1;
                challenge.sends += 1;
                // An unanswered target needs two actual sends and a full reply
                // interval after the second, even if a later retry was delayed.
                if challenge.sends == 2 {
                    challenge.observed_until = Some(budget.next);
                }
            }
            until = until.min(budget.next);
        }
        Ok(until)
    }
}

/// Check the selected public pairing over a single, complete observation window.
/// The observation contains no reusable endpoint, authorization, or signed packet.
pub fn diagnose(
    mut backend: impl Backend,
    stub: &PublicIdentityStub,
) -> Result<Observation, Failure> {
    run(&mut backend, stub, &mut OsRng)
}

fn run(
    backend: &mut impl Backend,
    stub: &PublicIdentityStub,
    random: &mut impl CryptoRngCore,
) -> Result<Observation, Failure> {
    collect(backend, stub, random).map(|decision| match decision {
        Decision::Unique(_target, _expires) => Observation::Unique,
        Decision::NoMatch => Observation::NoMatch,
        Decision::Ambiguous => Observation::Ambiguous,
    })
}

fn collect(
    backend: &mut impl Backend,
    stub: &PublicIdentityStub,
    random: &mut impl CryptoRngCore,
) -> Result<Decision, Failure> {
    let deadline = backend.now() + DEFAULT_DISCOVERY_TIMEOUT;
    let key = VerifyingKey::from_sec1_bytes(&stub.phone_signing_public_key)
        .map_err(|_| Failure::Local)?;
    let links = backend.start(deadline)?;
    if links.is_empty() {
        return Err(Failure::Local);
    }
    if backend.now() >= deadline {
        return Err(Failure::Incomplete);
    }
    let mut attempt = Attempt::default();
    let mut events = 0;
    loop {
        let mut until = attempt.send_due(backend, deadline)?;
        let watches = attempt.records.watches(backend.now(), deadline, &mut until);
        let event = backend.poll(&watches, until)?;
        let now = backend.now();
        // Drop expired references before any refresh. Reappearance after a gap
        // starts a fresh challenge even when the IP and instance are unchanged.
        attempt.records.expire(now.min(deadline));
        attempt.reconcile(stub, now, random)?;
        if now >= deadline {
            if event.is_some() || until != deadline {
                return Err(Failure::Incomplete);
            }
            return attempt.finish(deadline);
        }
        if let Some(event) = event {
            if matches!(&event, Event::Ptr { service, .. } if !links.contains(&service.link)) {
                return Err(Failure::Local);
            }
            if let Event::Browse(batch) = &event {
                if !links.contains(&batch.link) {
                    return Err(Failure::Local);
                }
                events += batch.len().max(1);
            } else {
                events += 1;
            }
            if events > MAX_EVENTS {
                return Err(Failure::Incomplete);
            }
            let first = attempt.matched.is_empty();
            attempt.update(event, now, deadline, &key)?;
            if first && !attempt.matched.is_empty() {
                backend.verified();
            }
            if backend.now() >= deadline {
                return Err(Failure::Incomplete);
            }
            if attempt.matched.len() > 1 {
                return Ok(Decision::Ambiguous);
            }
            attempt.reconcile(stub, now, random)?;
        } else if now < until {
            return Err(Failure::Local);
        }
    }
}
