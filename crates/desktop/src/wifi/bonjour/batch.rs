//! Additional records in one PTR callback can start probes. Only the
//! independently scoped watches can complete the observation.
use super::{Address, Attempt, Binding, Failure, Host, Link, Service, WIFI_DISCOVERY_PORT};
use std::{
    collections::BTreeMap,
    net::Ipv4Addr,
    time::{Duration, Instant},
};

// Isolated Windows measurements: simultaneous instance and host queries
// often lost one callback. Keep the instance watch and UDP probes running.
const ADDRESS_WATCH_DELAY: Duration = Duration::from_millis(1200);
const CONFIRMED_DELAY: Duration = Duration::from_millis(1050);

impl Binding {
    pub(super) fn address_watch_at(&self, deadline: Instant) -> Option<Instant> {
        let start = self.address_delay_start?;
        // Preserve the original stagger while SRV is outstanding. Once it
        // confirms, leave more time for A if the normal delay would consume
        // over half the remaining window. Always measure from the first hint.
        let delay = if self.srv_confirmed
            && deadline.saturating_duration_since(start) < ADDRESS_WATCH_DELAY * 2
        {
            CONFIRMED_DELAY
        } else {
            ADDRESS_WATCH_DELAY
        };
        Some(start + delay)
    }
}

pub struct Browse {
    pub(super) link: Link,
    pub(super) pointers: Vec<(Service, Option<Instant>)>,
    pub(super) services: Vec<(Service, Host, u16, Option<Instant>)>,
    pub(super) addresses: Vec<(Host, Ipv4Addr, Option<Instant>)>,
}

impl Browse {
    pub(super) fn len(&self) -> usize {
        self.pointers.len() + self.services.len() + self.addresses.len()
    }
}

// DNS record order within a callback has no generation semantics. Do not
// collapse a withdrawal and reappearance into one continuous lifetime.
fn insert<K: Ord>(
    map: &mut BTreeMap<K, Option<Instant>>,
    key: K,
    expiry: Option<Instant>,
) -> Result<(), Failure> {
    if let Some(previous) = map.get(&key) {
        if previous.is_some() != expiry.is_some() {
            return Err(Failure::Incomplete);
        }
        map.insert(key, (*previous).min(expiry));
    } else {
        map.insert(key, expiry);
    }
    Ok(())
}

struct Updates {
    link: Link,
    pointers: BTreeMap<Service, Option<Instant>>,
    services: BTreeMap<(Service, Host), Option<Instant>>,
    addresses: BTreeMap<(Host, Ipv4Addr), Option<Instant>>,
}

impl Browse {
    fn normalize(self, now: Instant) -> Result<Updates, Failure> {
        let live = |expiry: Option<Instant>| expiry.filter(|t| *t > now);
        let mut pointers = BTreeMap::new();
        let mut services = BTreeMap::new();
        let mut addresses = BTreeMap::new();
        for (service, expires) in self.pointers {
            if service.link != self.link {
                return Err(Failure::Local);
            }
            insert(&mut pointers, service, live(expires))?;
        }
        for (service, host, port, expires) in self.services {
            if service.link != self.link || port != WIFI_DISCOVERY_PORT {
                return Err(Failure::Incomplete);
            }
            insert(&mut services, (service, host), live(expires))?;
        }
        for (host, peer, expires) in self.addresses {
            if self.link.accepts(peer) {
                insert(&mut addresses, (host, peer), live(expires))?;
            }
        }

        Ok(Updates {
            link: self.link,
            pointers,
            services,
            addresses,
        })
    }
}

impl Attempt {
    pub(super) fn browse(
        &mut self,
        batch: Browse,
        now: Instant,
        deadline: Instant,
    ) -> Result<(), Failure> {
        let Updates {
            link,
            pointers,
            services,
            addresses,
        } = batch.normalize(now)?;
        // Negative evidence stands alone. Never let a cached positive from
        // the other source keep a withdrawn route or its nonce alive.
        for (&service, &expires) in &pointers {
            self.records.ptr(service, expires)?;
        }
        for ((service, host), expires) in &services {
            if expires.is_none()
                && let Some(instance) = self.records.live.get(service)
            {
                self.records.srv(
                    *service,
                    instance.srv,
                    host.clone(),
                    WIFI_DISCOVERY_PORT,
                    None,
                    false,
                )?;
            }
        }
        for (service, instance) in &mut self.records.live {
            if service.link == link
                && let Some(binding) = &mut instance.binding
            {
                binding.records.retain(|peer, _| {
                    !matches!(addresses.get(&(binding.host.clone(), *peer)), Some(None))
                });
            }
        }
        // A new instance in the same callback may reuse the last removed
        // address. Retire the old challenge before adding any new reference.
        let still_live = self.records.targets();
        self.challenges
            .retain(|target, _| still_live.contains(target));

        // A positive hint needs the whole chain on this link in this batch.
        // Do not stitch together partial answers from different callbacks.
        for ((service, host), expiry) in services {
            let Some(srv_expiry) = expiry else { continue };
            if self
                .records
                .live
                .get(&service)
                .and_then(|i| i.binding.as_ref())
                .is_some_and(|binding| binding.host != host)
            {
                return Err(Failure::Incomplete);
            }
            if !matches!(pointers.get(&service), Some(Some(_))) {
                continue;
            }
            let id = self.records.live[&service].srv;
            let new_binding = self.records.live[&service].binding.is_none();
            self.records.srv(
                service,
                id,
                host.clone(),
                WIFI_DISCOVERY_PORT,
                Some(srv_expiry),
                false,
            )?;
            let binding = self
                .records
                .live
                .get_mut(&service)
                .and_then(|i| i.binding.as_mut())
                .ok_or(Failure::Incomplete)?;
            for ((owner, peer), expires) in &addresses {
                if owner == &host
                    && let Some(expires) = *expires
                {
                    binding.records.entry(*peer).or_insert(Address {
                        expires,
                        confirmed: false,
                    });
                }
            }
            // Defer once per new, fully hinted binding. Never slide the timer
            // on refresh, postpone an existing watch, or extend the window.
            if new_binding && !binding.records.is_empty() && now + ADDRESS_WATCH_DELAY < deadline {
                binding.address_delay_start = Some(now);
            }
        }
        // Partial callbacks can disclose another live route even without a
        // complete chain. Never silently omit such a route from uniqueness.
        for (service, instance) in &self.records.live {
            if service.link != link {
                continue;
            }
            if let Some(binding) = &instance.binding
                && addresses.iter().any(|((owner, peer), expiry)| {
                    owner == &binding.host
                        && expiry.is_some()
                        && !binding.records.contains_key(peer)
                })
            {
                return Err(Failure::Incomplete);
            }
        }
        Ok(())
    }
}
