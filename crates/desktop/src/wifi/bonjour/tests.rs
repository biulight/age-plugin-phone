use super::*;
use crate::wifi::{DISCOVERY_RESPONSE, DISCOVERY_SIGNATURE_DOMAIN};
use p256::ecdsa::{Signature, SigningKey, signature::Signer as _};
use rand_chacha::{ChaCha20Rng, rand_core::SeedableRng};
use std::{collections::VecDeque, time::Duration};

const LINK: Link = Link {
    index: 1,
    local: Ipv4Addr::new(192, 168, 1, 2),
    mask: Ipv4Addr::new(255, 255, 255, 0),
};
const SERVICE: Service = Service {
    link: LINK,
    instance: [1; 16],
};
const OTHER: Service = Service {
    instance: [2; 16],
    ..SERVICE
};
const PHONE: Ipv4Addr = Ipv4Addr::new(192, 168, 1, 3);
const SECOND: Ipv4Addr = Ipv4Addr::new(192, 168, 1, 4);

fn host() -> Host {
    Host::from_labels(&[b"Phone", b"local"]).unwrap()
}

struct Sent {
    target: Target,
    bytes: [u8; DISCOVERY_QUERY_BYTES],
}

enum Step {
    Input(Event),
    Answer(usize),
    Fail(Failure),
}

struct Script {
    now: Instant,
    start: Instant,
    steps: VecDeque<(Instant, Step)>,
    sent: Vec<Sent>,
    route_override: Option<Route>,
    route_delay_ms: u64,
    links: BTreeSet<Link>,
    startup_ms: u64,
    address_started: Option<Instant>,
    phone: SigningKey,
}

impl Script {
    fn new() -> Self {
        let start = Instant::now();
        Self {
            now: start,
            start,
            steps: VecDeque::new(),
            sent: Vec::new(),
            route_override: None,
            route_delay_ms: 0,
            links: BTreeSet::from([LINK]),
            startup_ms: 0,
            address_started: None,
            phone: SigningKey::from_slice(&[1; 32]).unwrap(),
        }
    }

    fn at(&self, ms: u64) -> Instant {
        self.start + Duration::from_millis(ms)
    }

    fn push(&mut self, ms: u64, step: Step) {
        let at = self.at(ms);
        assert!(self.steps.back().is_none_or(|(t, _)| *t <= at));
        self.steps.push_back((at, step));
    }

    fn ptr(&mut self, ms: u64, service: Service, expiry: Option<u64>) {
        self.push(
            ms,
            Step::Input(Event::Ptr {
                service,
                expires: expiry.map(|t| self.at(t)),
            }),
        );
    }

    fn srv(&mut self, ms: u64, service: Service, id: u32, expiry: Option<u64>) {
        self.push(
            ms,
            Step::Input(Event::Srv {
                service,
                id: WatchId(id),
                host: host(),
                port: WIFI_DISCOVERY_PORT,
                expires: expiry.map(|t| self.at(t)),
            }),
        );
    }

    fn address(&mut self, ms: u64, service: Service, id: u32, peer: Ipv4Addr, expiry: Option<u64>) {
        self.push(
            ms,
            Step::Input(Event::Address {
                service,
                id: WatchId(id),
                peer,
                host: host(),
                expires: expiry.map(|t| self.at(t)),
                more: false,
            }),
        );
    }

    fn announce(&mut self, ms: u64, service: Service, srv: u32, peer: Ipv4Addr) {
        self.ptr(ms, service, Some(6000));
        self.srv(ms, service, srv, Some(6000));
        self.address(ms, service, srv + 1, peer, Some(6000));
    }

    fn candidate() -> Self {
        let mut s = Self::new();
        s.announce(0, SERVICE, 1, PHONE);
        s
    }

    fn stub(&self) -> PublicIdentityStub {
        PublicIdentityStub {
            desktop_id: [3; 16],
            identity_id: [4; 16],
            recipient: String::new(),
            desktop_signing_public_key: [0; 33],
            desktop_selection_public_key: [0; 33],
            phone_signing_public_key: self
                .phone
                .verifying_key()
                .to_encoded_point(true)
                .as_bytes()
                .try_into()
                .unwrap(),
            offer_digest: [0; 32],
            transcript_fingerprint: [0; 32],
        }
    }

    fn execute(&mut self) -> Result<Observation, Failure> {
        let stub = self.stub();
        run(self, &stub, &mut ChaCha20Rng::from_seed([1; 32]))
    }
}

#[test]
fn only_complete_live_chains_can_extend_the_selected_targets_expiry() {
    for level in 0..3 {
        for shared in [false, true] {
            let mut s = Script::candidate();
            s.push(10, Step::Answer(0));
            match level {
                0 => s.ptr(20, SERVICE, Some(3500)),
                1 => s.srv(20, SERVICE, 1, Some(3500)),
                _ => s.address(20, SERVICE, 2, PHONE, Some(3500)),
            }
            s.announce(30, OTHER, 3, if shared { PHONE } else { SECOND });
            let stub = s.stub();
            let decision = collect(&mut s, &stub, &mut ChaCha20Rng::from_seed([1; 32])).unwrap();
            let Decision::Unique(target, expires) = decision else {
                panic!("expected one verified route");
            };
            assert_eq!(target.peer, PHONE);
            assert_eq!(expires, s.at(if shared { 6000 } else { 3500 }));
        }
    }
}

fn answer(sent: &Sent, phone: &SigningKey) -> Event {
    let mut bytes = [0; DISCOVERY_RESPONSE_BYTES + 1];
    bytes[..DISCOVERY_QUERY_BYTES].copy_from_slice(&sent.bytes);
    bytes[6] = DISCOVERY_RESPONSE;
    let mut msg = DISCOVERY_SIGNATURE_DOMAIN.to_vec();
    msg.push(0);
    msg.extend_from_slice(&bytes[..DISCOVERY_QUERY_BYTES]);
    let signature: Signature = phone.sign(&msg);
    let signature = signature.normalize_s().unwrap_or(signature);
    bytes[DISCOVERY_QUERY_BYTES..DISCOVERY_RESPONSE_BYTES].copy_from_slice(&signature.to_bytes());
    Event::Reply {
        source: SocketAddrV4::new(sent.target.peer, WIFI_DISCOVERY_PORT),
        interface: sent.target.link.index,
        destination: sent.target.link.local,
        bytes,
        len: DISCOVERY_RESPONSE_BYTES,
    }
}

impl Backend for Script {
    fn now(&self) -> Instant {
        self.now
    }
    fn start(&mut self, deadline: Instant) -> Result<BTreeSet<Link>, Failure> {
        assert_eq!(deadline, self.at(3000));
        self.now = self.at(self.startup_ms);
        Ok(self.links.clone())
    }
    fn poll(
        &mut self,
        watches: &BTreeMap<WatchId, Watch>,
        until: Instant,
    ) -> Result<Option<Event>, Failure> {
        assert!(until <= self.at(3000));
        assert!(watches.len() <= MAX_INSTANCES * 2);
        if watches.values().any(|w| matches!(w, Watch::A(..))) {
            self.address_started.get_or_insert(self.now);
        }
        if self.steps.front().is_none_or(|(t, _)| *t >= until) {
            self.now = until;
            return Ok(None);
        }
        let (at, step) = self.steps.pop_front().unwrap();
        assert!(at >= self.now);
        self.now = at;
        match step {
            Step::Input(event) => Ok(Some(event)),
            Step::Answer(i) => Ok(Some(answer(&self.sent[i], &self.phone))),
            Step::Fail(reason) => Err(reason),
        }
    }

    fn route(&mut self, target: Target, deadline: Instant) -> Result<Route, Failure> {
        assert!(deadline <= self.at(3000));
        self.now += Duration::from_millis(self.route_delay_ms);
        Ok(self
            .route_override
            .take()
            .unwrap_or(Route::OnLink(target.link)))
    }

    fn send(
        &mut self,
        target: Target,
        port: u16,
        bytes: &[u8; DISCOVERY_QUERY_BYTES],
        deadline: Instant,
    ) -> Result<(), Failure> {
        assert!(deadline <= self.at(3000));
        assert!(self.now < deadline);
        assert_eq!(port, WIFI_DISCOVERY_PORT);
        assert_eq!(bytes[..8], *b"APWD\0\x01\x01\x02");
        self.sent.push(Sent {
            target,
            bytes: *bytes,
        });
        Ok(())
    }
}

#[test]
fn delayed_answer_stops_retries_but_does_not_shorten_observation() {
    let mut s = Script::candidate();
    s.push(470, Step::Answer(0));
    s.push(480, Step::Answer(1));
    assert_eq!(s.execute(), Ok(Observation::Unique));
    assert_eq!(s.now, s.at(3000));
    assert_eq!(s.sent.len(), 3);
    assert!(s.sent.iter().all(|q| q.bytes == s.sent[0].bytes));
}

#[test]
fn only_a_finished_empty_or_sufficiently_probed_window_can_be_no_match() {
    let mut empty = Script::new();
    assert_eq!(empty.execute(), Ok(Observation::NoMatch));
    assert_eq!(empty.now, empty.at(3000));
    let mut s = Script::candidate();
    s.push(3000, Step::Answer(0));
    assert_eq!(s.execute(), Ok(Observation::NoMatch));
    assert_eq!(s.sent.len(), 15);
    assert_eq!(s.steps.len(), 1);
    for (ms, reason) in [
        (2600, Ok(Observation::NoMatch)),
        (2601, Err(Failure::Incomplete)),
        (2900, Err(Failure::Incomplete)),
    ] {
        let mut s = Script::new();
        s.announce(ms, SERVICE, 1, PHONE);
        assert_eq!(s.execute(), reason);
    }
}

#[test]
fn different_addresses_or_links_are_independent_even_after_withdrawal() {
    for overlap in [false, true] {
        let mut s = Script::candidate();
        s.push(10, Step::Answer(0));
        if overlap {
            s.links.insert(Link { index: 2, ..LINK });
            s.announce(
                50,
                Service {
                    link: Link { index: 2, ..LINK },
                    ..SERVICE
                },
                3,
                PHONE,
            );
        } else {
            s.address(50, SERVICE, 2, SECOND, Some(5000));
        }
        s.ptr(60, SERVICE, None);
        if !overlap {
            s.announce(70, SERVICE, 3, SECOND);
        }
        s.push(250, Step::Answer(if overlap { 1 } else { 2 }));
        assert_eq!(s.execute(), Ok(Observation::Ambiguous));
        assert!(!s.sent[0].bytes.eq(&s.sent[1].bytes));
    }
}

#[test]
fn shared_address_keeps_its_nonce_until_the_last_reference_is_gone() {
    let mut s = Script::candidate();
    s.address(1, SERVICE, 2, PHONE, Some(6000));
    s.announce(2, OTHER, 3, PHONE);
    s.push(15, Step::Answer(0));
    s.ptr(30, SERVICE, None);
    assert_eq!(s.execute(), Ok(Observation::Unique));
    assert_eq!(s.sent.len(), 1);
}

#[test]
fn overlapping_instances_after_reconnect_require_complete_address_watches() {
    for second_resolved in [false, true] {
        let mut s = Script::candidate();
        s.push(10, Step::Answer(0));
        // The original PTR can outlive the disconnect. The same SRV host
        // does not satisfy the new instance's independent address watch.
        s.ptr(20, OTHER, Some(6000));
        s.srv(21, OTHER, 3, Some(6000));
        s.address(22, SERVICE, 2, PHONE, Some(6000));
        if second_resolved {
            s.address(23, OTHER, 4, PHONE, Some(6000));
        }
        assert_eq!(
            s.execute(),
            if second_resolved {
                Ok(Observation::Unique)
            } else {
                Err(Failure::Incomplete)
            }
        );
        assert_eq!(s.sent.len(), 1);
        assert_eq!(s.now, s.at(3000));
    }
}

#[test]
fn withdrawal_or_expiration_at_each_level_invalidates_the_signature() {
    for level in 0..3 {
        for expiry in [None, Some(3000)] {
            let mut s = Script::candidate();
            s.push(15, Step::Answer(0));
            match level {
                0 => s.ptr(20, SERVICE, expiry),
                1 => s.srv(20, SERVICE, 1, expiry),
                _ => s.address(20, SERVICE, 2, PHONE, expiry),
            }
            assert_eq!(s.execute(), Err(Failure::Incomplete));
        }
    }
}

#[test]
fn expired_address_reappearance_has_to_answer_a_fresh_nonce() {
    for fresh in [false, true] {
        let mut s = Script::candidate();
        s.push(10, Step::Answer(0));
        s.address(20, SERVICE, 2, PHONE, Some(100));
        s.address(100, SERVICE, 2, PHONE, Some(5000));
        s.push(110, Step::Answer(0));
        if fresh {
            s.push(230, Step::Answer(1));
        }
        assert_eq!(
            s.execute(),
            if fresh {
                Ok(Observation::Unique)
            } else {
                Err(Failure::Incomplete)
            }
        );
        assert!(!s.sent[0].bytes.eq(&s.sent[1].bytes));
    }
}

#[test]
fn cold_start_on_the_same_address_needs_a_new_reply_after_ptr_loss() {
    for fresh in [false, true] {
        let mut s = Script::candidate();
        s.push(10, Step::Answer(0));
        s.ptr(20, SERVICE, None);
        s.announce(30, OTHER, 3, PHONE);
        s.push(240, Step::Answer(0));
        if fresh {
            s.push(250, Step::Answer(1));
        }
        assert_eq!(
            s.execute(),
            if fresh {
                Ok(Observation::Unique)
            } else {
                Err(Failure::Incomplete)
            }
        );
        assert!(!s.sent[0].bytes.eq(&s.sent[1].bytes));
    }
}

#[test]
fn retired_srv_and_address_callbacks_cannot_recreate_targets() {
    let mut s = Script::candidate();
    s.ptr(10, SERVICE, None);
    s.ptr(20, SERVICE, Some(6000));
    s.srv(21, SERVICE, 1, Some(6000));
    s.srv(30, SERVICE, 3, Some(6000));
    s.address(31, SERVICE, 2, PHONE, Some(6000));
    s.srv(32, SERVICE, 3, None);
    s.srv(33, SERVICE, 3, Some(6000));
    s.address(34, SERVICE, 4, PHONE, Some(6000));
    s.address(35, SERVICE, 5, SECOND, Some(6000));
    s.push(40, Step::Answer(1));
    assert_eq!(s.execute(), Ok(Observation::Unique));
    assert_eq!(s.sent.len(), 2);
    assert_eq!(s.sent[1].target.peer, SECOND);
}

#[test]
fn unresolved_truncated_or_late_second_target_cannot_produce_success() {
    for case in 0..5 {
        let mut s = Script::candidate();
        s.push(10, Step::Answer(0));
        match case {
            0 => s.ptr(45, OTHER, Some(5000)),
            1 => s.push(
                60,
                Step::Input(Event::Address {
                    service: SERVICE,
                    id: WatchId(2),
                    host: host(),
                    peer: PHONE,
                    expires: Some(s.at(6000)),
                    more: true,
                }),
            ),
            2 => s.push(300, Step::Fail(Failure::Incomplete)),
            3 => s.address(2900, SERVICE, 2, SECOND, Some(6000)),
            _ => s.announce(2900, OTHER, 3, SECOND),
        }
        assert_eq!(s.execute(), Err(Failure::Incomplete));
    }
}

#[test]
fn cancellation_and_backend_errors_override_an_earlier_match() {
    for reason in [Failure::Cancelled, Failure::Local] {
        let mut s = Script::candidate();
        s.push(10, Step::Answer(0));
        s.push(2999, Step::Fail(reason));
        assert_eq!(s.execute(), Err(reason));
    }
}

#[test]
fn malformed_replayed_wrong_key_or_wrong_ingress_replies_do_not_count() {
    let mut s = Script::candidate();
    let mut baseline = Script::candidate();
    assert_eq!(baseline.execute(), Ok(Observation::NoMatch));
    let query = &baseline.sent[0];
    for case in 0..12 {
        let mut event = answer(query, &s.phone);
        let Event::Reply {
            source,
            destination,
            interface,
            bytes,
            len,
        } = &mut event
        else {
            unreachable!()
        };
        match case {
            0 => source.set_port(WIFI_DISCOVERY_PORT - 1),
            1 => *interface += 1,
            2 => *destination = SECOND,
            3 => source.set_ip(SECOND),
            4 => *len += 1,
            5 => *len -= 1,
            6 => bytes[5] += 1,
            7 => bytes[7] = 1,
            8 => bytes[8] ^= 1,
            9 => bytes[40] ^= 1,
            10 => event = answer(query, &SigningKey::from_slice(&[2; 32]).unwrap()),
            _ => {
                let sig = Signature::from_slice(&bytes[DISCOVERY_QUERY_BYTES..*len]).unwrap();
                let high =
                    Signature::from_scalars(sig.r().to_bytes(), (-sig.s()).to_bytes()).unwrap();
                bytes[DISCOVERY_QUERY_BYTES..*len].copy_from_slice(&high.to_bytes());
            }
        }
        s.push(10, Step::Input(event));
    }
    assert_eq!(s.execute(), Ok(Observation::NoMatch));
    assert!(query.bytes.eq(&s.sent[0].bytes));
}

#[test]
fn rejects_non_local_and_special_targets_before_sending() {
    for peer in [
        Ipv4Addr::LOCALHOST,
        LINK.local,
        Ipv4Addr::BROADCAST,
        Ipv4Addr::UNSPECIFIED,
        Ipv4Addr::new(192, 168, 1, 255),
        Ipv4Addr::new(192, 168, 1, 0),
        Ipv4Addr::new(10, 0, 0, 1),
        Ipv4Addr::new(169, 254, 0, 1),
        Ipv4Addr::new(224, 0, 0, 251),
        Ipv4Addr::new(8, 8, 8, 8),
    ] {
        let mut s = Script::new();
        s.announce(10, SERVICE, 1, peer);
        assert_eq!(s.execute(), Err(Failure::Incomplete));
        assert!(s.sent.is_empty());
    }
    assert!(Host::from_labels(&[&[b'a'; 64], b"local"]).is_none());
    assert!(Host::from_labels(&[b"phone", b"LOCAL"]) == Some(host()));
}

#[test]
fn cumulative_limits_cannot_be_reset_by_removals() {
    for case in 0..4 {
        let mut s = Script::new();
        for i in 0..17_u8 {
            let svc = Service {
                instance: [i; 16],
                ..SERVICE
            };
            match case {
                0 => {
                    s.ptr(0, svc, Some(6000));
                    s.ptr(0, svc, None);
                }
                1 => s.ptr(0, svc, Some(6000)),
                2 => {
                    s.announce(
                        0,
                        svc,
                        u32::from(i) * 2 + 1,
                        Ipv4Addr::new(192, 168, 1, 10 + i),
                    );
                    s.ptr(0, svc, None);
                }
                _ => {
                    s.announce(0, svc, u32::from(i) * 2 + 1, PHONE);
                    s.ptr(0, svc, None);
                }
            }
        }
        assert_eq!(s.execute(), Err(Failure::Incomplete));
        assert!(s.sent.len() <= 15);
    }
}

#[test]
fn labels_must_name_the_declared_local_service_and_host() {
    let instance = b"0123456789aBCDEF0123456789aBCDEF";
    let parsed = Service::from_labels(LINK, &[instance, b"_LUMEkEy", b"_udp", b"LOCAL"]).unwrap();
    assert_eq!(parsed.instance_label(), "0123456789abcdef0123456789abcdef");
    for labels in [
        &[&instance[..31], b"_lumekey", b"_udp", b"local"][..],
        &[&[b'z'; 32], b"_lumekey", b"_udp", b"local"],
        &[instance, b"_other", b"_udp", b"local"],
        &[instance, b"_lumekey", b"_tcp", b"local"],
        &[instance, b"_lumekey", b"_udp", b"remote"],
        &[instance, b"_lumekey", b"_udp", b"local", b"example"],
    ] {
        assert!(Service::from_labels(LINK, labels).is_none());
    }
    assert!(Host::from_labels(&[b"phone", b"extra", b"local"]).is_none());
    assert!(Host::from_labels(&[b"phone", b"example"]).is_none());
}

#[test]
fn same_subnet_does_not_establish_a_direct_route() {
    for route in [
        Route::NotDirect,
        Route::OnLink(Link { index: 2, ..LINK }),
        Route::OnLink(Link {
            local: SECOND,
            ..LINK
        }),
    ] {
        let mut s = Script::candidate();
        s.route_override = Some(route);
        assert_eq!(s.execute(), Err(Failure::Local));
        assert!(s.sent.is_empty());
    }
    for delay in [100, 3000] {
        let mut s = Script::new();
        s.ptr(0, SERVICE, Some(delay));
        s.srv(0, SERVICE, 1, Some(6000));
        s.address(0, SERVICE, 2, PHONE, Some(6000));
        s.route_delay_ms = delay;
        assert_eq!(s.execute(), Err(Failure::Incomplete));
        assert!(s.sent.is_empty());
    }
}

#[test]
fn wrong_srv_port_and_conflicting_service_targets_fail_closed() {
    for conflict in [false, true] {
        let mut s = Script::new();
        s.ptr(0, SERVICE, Some(6000));
        if conflict {
            s.srv(1, SERVICE, 1, Some(6000));
        }
        s.push(
            2,
            Step::Input(Event::Srv {
                id: WatchId(1),
                service: SERVICE,
                host: Host::from_labels(&[b"other", b"local"]).unwrap(),
                port: if conflict { WIFI_DISCOVERY_PORT } else { 47140 },
                expires: Some(s.at(6000)),
            }),
        );
        assert_eq!(s.execute(), Err(Failure::Incomplete));
        assert!(s.sent.is_empty());
    }
}

#[test]
fn a_record_requires_exact_owner_interface_and_watch() {
    let mut s = Script::new();
    s.ptr(0, SERVICE, Some(6000));
    s.srv(1, SERVICE, 1, Some(6000));
    s.address(
        2,
        Service {
            link: Link { index: 2, ..LINK },
            ..SERVICE
        },
        2,
        PHONE,
        Some(6000),
    );
    s.address(3, SERVICE, 99, PHONE, Some(6000));
    s.push(
        4,
        Step::Input(Event::Address {
            id: WatchId(2),
            service: SERVICE,
            host: Host::from_labels(&[b"other", b"local"]).unwrap(),
            peer: PHONE,
            expires: Some(s.at(6000)),
            more: false,
        }),
    );
    assert_eq!(s.execute(), Err(Failure::Incomplete));
    assert!(s.sent.is_empty());
}

#[test]
fn single_service_with_two_live_addresses_checks_both() {
    for both in [false, true] {
        let mut s = Script::candidate();
        s.push(10, Step::Answer(0));
        s.address(100, SERVICE, 2, SECOND, Some(6000));
        if both {
            s.push(110, Step::Answer(1));
        }
        assert_eq!(
            s.execute(),
            Ok(if both {
                Observation::Ambiguous
            } else {
                Observation::Unique
            })
        );
        assert_eq!(s.sent[1].target.peer, SECOND);
        assert!(!s.sent[0].bytes.eq(&s.sent[1].bytes));
    }
}

#[test]
fn address_flapping_never_accelerates_or_replenishes_probes() {
    let mut s = Script::candidate();
    for i in 1..=20 {
        s.address(i * 2, SERVICE, 2, PHONE, None);
        s.address(i * 2 + 1, SERVICE, 2, PHONE, Some(6000));
    }
    assert_eq!(s.execute(), Ok(Observation::NoMatch));
    assert_eq!(s.sent.len(), 15);
    assert!(!s.sent[0].bytes.eq(&s.sent[1].bytes));
}

#[test]
fn event_flood_is_incomplete_even_after_a_valid_reply() {
    let mut s = Script::candidate();
    s.push(10, Step::Answer(0));
    for _ in 0..MAX_EVENTS {
        s.ptr(15, SERVICE, Some(6000));
    }
    assert_eq!(s.execute(), Err(Failure::Incomplete));
    assert_eq!(s.sent.len(), 1);
}

#[test]
fn enumeration_time_and_changes_belong_to_the_same_window() {
    let mut s = Script::new();
    s.startup_ms = 3000;
    assert_eq!(s.execute(), Err(Failure::Incomplete));

    let mut s = Script::new();
    s.links.clear();
    assert_eq!(s.execute(), Err(Failure::Local));

    let mut s = Script::new();
    s.startup_ms = 2850;
    s.announce(2900, SERVICE, 1, PHONE);
    assert_eq!(s.execute(), Err(Failure::Incomplete));
    assert_eq!(s.now, s.at(3000));

    let mut s = Script::candidate();
    s.push(10, Step::Answer(0));
    s.ptr(
        20,
        Service {
            link: Link { index: 2, ..LINK },
            ..SERVICE
        },
        Some(6000),
    );
    assert_eq!(s.execute(), Err(Failure::Local));
}

#[test]
fn a_withdrawn_address_cannot_answer_on_behalf_of_its_replacement() {
    let mut s = Script::candidate();
    s.address(40, SERVICE, 2, PHONE, None);
    s.address(50, SERVICE, 2, SECOND, Some(5000));
    s.push(60, Step::Answer(0));
    s.push(70, Step::Answer(1));
    assert_eq!(s.execute(), Ok(Observation::Unique));
    assert_eq!(s.sent.len(), 2);
    assert_eq!(s.sent[1].target.peer, SECOND);
}

fn bundle(s: &Script) -> Browse {
    let expiry = Some(s.at(6000));
    Browse {
        link: LINK,
        pointers: vec![(SERVICE, expiry)],
        services: vec![(SERVICE, host(), WIFI_DISCOVERY_PORT, expiry)],
        addresses: vec![(host(), PHONE, expiry)],
    }
}

#[test]
fn early_probe_requires_both_independent_confirmations_in_either_order() {
    for (srv, address) in [(10, 1300), (1500, 1300), (0, 1300), (10, 0), (0, 0)] {
        for signed in [false, true] {
            let mut s = Script::new();
            s.push(0, Step::Input(Event::Browse(bundle(&s))));
            if signed {
                s.push(1, Step::Answer(0));
            }
            for ms in [10, 1300, 1500] {
                if srv == ms {
                    s.srv(ms, SERVICE, 1, Some(6000));
                }
                if address == ms {
                    s.address(ms, SERVICE, 2, PHONE, Some(6000));
                }
            }
            let expected = if srv == 0 || address == 0 {
                Err(Failure::Incomplete)
            } else if signed {
                Ok(Observation::Unique)
            } else {
                Ok(Observation::NoMatch)
            };
            assert_eq!(s.execute(), expected);
            assert_eq!(s.sent.len(), if signed { 1 } else { 15 });
        }
    }
}

#[test]
fn a_subset_cannot_confirm_another_address_and_an_extra_match_is_ambiguous() {
    for both in [false, true] {
        let mut s = Script::new();
        let mut batch = bundle(&s);
        batch.addresses.push((host(), SECOND, Some(s.at(5000))));
        s.push(0, Step::Input(Event::Browse(batch)));
        s.push(1, Step::Answer(0));
        s.srv(10, SERVICE, 1, Some(5000));
        if both {
            s.push(30, Step::Answer(1));
        }
        s.address(1300, SERVICE, 2, PHONE, Some(5000));
        assert_eq!(
            s.execute(),
            if both {
                Ok(Observation::Ambiguous)
            } else {
                Err(Failure::Incomplete)
            }
        );
        assert_ne!(s.sent[0].target.peer, s.sent[1].target.peer);
    }
}

#[test]
fn browse_withdrawal_invalidates_confirmed_records_and_reappearance_needs_a_new_nonce() {
    for level in 0..3 {
        for fresh in [false, true] {
            let mut s = Script::candidate();
            s.push(1, Step::Answer(0));
            let mut removed = Browse {
                link: LINK,
                pointers: vec![],
                services: vec![],
                addresses: vec![],
            };
            match level {
                0 => removed.pointers.push((SERVICE, None)),
                1 => removed
                    .services
                    .push((SERVICE, host(), WIFI_DISCOVERY_PORT, None)),
                _ => removed.addresses.push((host(), PHONE, None)),
            }
            s.push(10, Step::Input(Event::Browse(removed)));
            s.push(20, Step::Input(Event::Browse(bundle(&s))));
            s.srv(21, SERVICE, if level == 0 { 3 } else { 1 }, Some(6000));
            s.push(205, Step::Answer(0));
            if fresh {
                s.push(220, Step::Answer(1));
            }
            s.address(1300, SERVICE, 4 - level, PHONE, Some(6000));
            assert_eq!(
                s.execute(),
                if fresh {
                    Ok(Observation::Unique)
                } else {
                    Err(Failure::Incomplete)
                }
            );
            assert!(!s.sent[0].bytes.eq(&s.sent[1].bytes));
        }
    }
}

#[test]
fn repeated_hints_do_not_keep_confirmations_alive_or_override_a_withdrawal() {
    for expire in [false, true] {
        let mut s = Script::candidate();
        s.push(1, Step::Answer(0));
        s.address(2, SERVICE, 2, PHONE, expire.then_some(100));
        s.push(50, Step::Input(Event::Browse(bundle(&s))));
        s.push(220, Step::Answer(0));
        assert_eq!(s.execute(), Err(Failure::Incomplete));
        if expire {
            assert_eq!(s.sent.len(), 1);
        } else {
            assert!(!s.sent[0].bytes.eq(&s.sent[1].bytes));
        }
    }
}

#[test]
fn incomplete_or_cross_owner_batches_cannot_supply_a_hint() {
    for case in 0..7 {
        let mut s = Script::new();
        let mut batch = bundle(&s);
        match case {
            0 => batch.services.clear(),
            1 => batch.addresses.clear(),
            2 => batch.services[0].0 = OTHER,
            3 => batch.addresses[0].0 = Host::from_labels(&[b"other", b"local"]).unwrap(),
            4 => batch.services[0].2 = 47140,
            5 => batch.addresses.push((host(), PHONE, None)),
            _ => batch.addresses = vec![(host(), PHONE, Some(s.at(6000))); MAX_EVENTS],
        }
        s.push(1, Step::Input(Event::Browse(batch)));
        assert_eq!(s.execute(), Err(Failure::Incomplete));
        assert!(s.sent.is_empty());
    }
}

#[test]
fn provisional_signature_does_not_survive_cancellation_or_truncation() {
    for reason in [Failure::Cancelled, Failure::Incomplete, Failure::Local] {
        let mut s = Script::new();
        s.push(1, Step::Input(Event::Browse(bundle(&s))));
        s.push(10, Step::Answer(0));
        s.push(20, Step::Fail(reason));
        assert_eq!(s.execute(), Err(reason));
    }
}

#[test]
fn replacing_the_last_instance_in_one_callback_cannot_reuse_its_challenge() {
    let mut s = Script::candidate();
    s.push(2, Step::Answer(0));
    let mut replacement = bundle(&s);
    replacement.pointers[0].0 = OTHER;
    replacement.services[0].0 = OTHER;
    replacement.pointers.push((SERVICE, None));
    s.push(10, Step::Input(Event::Browse(replacement)));
    s.srv(11, OTHER, 3, Some(6000));
    s.push(220, Step::Answer(0));
    s.address(1300, OTHER, 4, PHONE, Some(6000));
    assert_eq!(s.execute(), Err(Failure::Incomplete));
    assert!(!s.sent[0].bytes.eq(&s.sent[1].bytes));
}

#[test]
fn a_partial_update_cannot_hide_a_new_address_or_conflicting_target() {
    for address in [true, false] {
        let mut s = Script::candidate();
        s.push(1, Step::Answer(0));
        let mut partial = bundle(&s);
        partial.pointers.clear();
        if address {
            partial.services.clear();
            partial.addresses[0].1 = SECOND;
        } else {
            partial.services[0].1 = Host::from_labels(&[b"different", b"local"]).unwrap();
        }
        s.push(2, Step::Input(Event::Browse(partial)));
        assert_eq!(s.execute(), Err(Failure::Incomplete));
        assert_eq!(s.sent.len(), 1);
    }
}

#[test]
fn stagger_only_the_first_complete_hint_without_moving_the_deadline() {
    for confirmed in [false, true] {
        let mut s = Script::new();
        s.push(10, Step::Input(Event::Browse(bundle(&s))));
        s.push(11, Step::Answer(0));
        s.srv(100, SERVICE, 1, Some(5000));
        s.address(200, SERVICE, 2, PHONE, Some(5000)); // watch has not started
        s.push(900, Step::Input(Event::Browse(bundle(&s))));
        if confirmed {
            s.address(1250, SERVICE, 2, PHONE, Some(5000));
        }
        assert_eq!(
            s.execute(),
            if confirmed {
                Ok(Observation::Unique)
            } else {
                Err(Failure::Incomplete)
            }
        );
        assert_eq!(s.address_started, Some(s.at(1210)));
        assert_eq!(s.now, s.at(3000));
        assert_eq!(s.sent.len(), 1);
    }
    let mut late = Script::new();
    late.push(2200, Step::Input(Event::Browse(bundle(&late))));
    late.push(2230, Step::Answer(0));
    late.srv(2250, SERVICE, 1, Some(5000));
    late.address(3000, SERVICE, 2, PHONE, Some(5000));
    assert_eq!(late.execute(), Err(Failure::Incomplete));
    assert_eq!(late.address_started, Some(late.at(2200)));
    assert_eq!(late.now, late.at(3000));
}

#[test]
fn a_late_complete_hint_leaves_time_for_independent_address_confirmation() {
    // Allow 1.1 s after the expected subscription. At the exact deadline
    // an otherwise valid confirmation is too late.
    for (hint, start) in [
        (600, 1800),
        (601, 1651),
        (800, 1850),
        (850, 1900),
        (1800, 1800),
    ] {
        let mut s = Script::new();
        s.push(hint, Step::Input(Event::Browse(bundle(&s))));
        s.push(hint + 40, Step::Answer(0));
        s.srv(hint + 100, SERVICE, 1, Some(5000));
        s.push(hint + 200, Step::Input(Event::Browse(bundle(&s))));
        s.address(start + 1100, SERVICE, 2, PHONE, Some(5000));
        let result = s.execute();
        assert_eq!(s.address_started, Some(s.at(start)));
        assert_eq!(s.now, s.at(3000));
        assert_eq!(s.sent.len(), 1);
        assert_eq!(
            result,
            if start + 1100 < 3000 {
                Ok(Observation::Unique)
            } else {
                Err(Failure::Incomplete)
            }
        );
    }
}

#[test]
fn only_a_live_independent_srv_can_shorten_a_pending_address_delay() {
    for (srv, expected) in [(None, 2000), (Some(1790), 1850), (Some(1930), 1930)] {
        let mut s = Script::new();
        s.push(800, Step::Input(Event::Browse(bundle(&s))));
        s.push(850, Step::Answer(0));
        s.srv(900, SERVICE, 99, Some(5000)); // retired watch
        s.push(1000, Step::Input(Event::Browse(bundle(&s))));
        if let Some(ms) = srv {
            s.srv(ms, SERVICE, 1, Some(5000));
        }
        s.address(1950, SERVICE, 2, PHONE, Some(5000));
        let result = s.execute();
        assert_eq!(s.address_started, Some(s.at(expected)));
        assert_eq!(s.now, s.at(3000));
        assert_eq!(
            result,
            if srv.is_some() {
                Ok(Observation::Unique)
            } else {
                Err(Failure::Incomplete)
            }
        );
    }
}

#[test]
fn withdrawal_cancels_the_timer_and_partial_hints_start_resolution_immediately() {
    let mut s = Script::new();
    s.push(0, Step::Input(Event::Browse(bundle(&s))));
    s.push(1, Step::Answer(0));
    s.ptr(500, SERVICE, None);
    assert_eq!(s.execute(), Err(Failure::Incomplete));
    assert!(s.address_started.is_none());

    let mut partial = Script::new();
    let mut b = bundle(&partial);
    b.addresses.clear();
    partial.push(1, Step::Input(Event::Browse(b)));
    partial.srv(5, SERVICE, 1, Some(5000));
    partial.address(8, SERVICE, 2, PHONE, Some(5000));
    partial.push(10, Step::Answer(0));
    assert_eq!(partial.execute(), Ok(Observation::Unique));
    assert_eq!(partial.address_started, Some(partial.at(1)));
}
