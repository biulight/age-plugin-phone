//! Standard age `identity-v1` adapter for one-shot phone unwraps.

use std::{collections::HashMap, ffi::OsString, io, net::SocketAddr, path::PathBuf};

#[cfg(all(target_os = "macos", feature = "macos-bonjour-session"))]
use crate::wifi::bonjour::native::session::BonjourRoute;

use crate::transport::{DesktopTransport, SessionPurpose, TransportError, TransportLimits};
use age_core::format::{FileKey, Stanza};
use age_plugin::{
    Callbacks,
    identity::{self, IdentityPluginV1},
};
use age_plugin_phone_core::protocol::{
    DEFAULT_REPLAY_CAPACITY, FileReplayGuard, PairingRecord, ReplayRole, ReplayScope,
    fragment_qr_message,
};
use age_plugin_phone_core::recipient::{
    PairedRecipient, Recipient, STANZA_TAG, STANZA_TAG_V2, TaggedStanza, matches_stanza_v2, tag,
    validate_stanza,
};
use rand_core::OsRng;
use zeroize::Zeroizing;

use crate::{
    adb::{
        AdbError, AdbExchangeError, AdbReverseSession, DEFAULT_CONNECT_TIMEOUT,
        DEFAULT_MESSAGE_TIMEOUT, SystemAdb,
    },
    locator::{PairingLocator, default_config_root, open_pairing_locator},
    pairing::{DesktopKeyState, PublicIdentityStub},
    qr_scanner::{DEFAULT_SCAN_TIMEOUT, ScanError, ScannerHandle},
    qr_terminal::render_terminal_frame,
    transport_policy::{
        TransportChoice, TransportHints, TransportKind, TransportOperation, TransportRoute,
        resolve_transport,
    },
    unwrap::{DesktopUnwrapSession, UnwrapDisplay, now_unix},
    wifi::{DEFAULT_DISCOVERY_TIMEOUT, WifiError, WifiSession, discover_unwrap_endpoint},
};

const QR_CHUNK_BYTES: usize = 600;

#[derive(Default)]
pub struct PhoneIdentityPlugin {
    identities: Vec<(usize, PublicIdentityStub)>,
    config_root: Option<PathBuf>,
}

impl PhoneIdentityPlugin {
    #[cfg(all(test, not(windows)))]
    fn with_config_root(config_root: PathBuf) -> Self {
        Self {
            identities: Vec::new(),
            config_root: Some(config_root),
        }
    }

    fn config_root(&self) -> Result<PathBuf, identity::Error> {
        self.config_root.clone().map_or_else(
            || default_config_root().map_err(|_| internal("configuration unavailable")),
            Ok,
        )
    }
}

impl IdentityPluginV1 for PhoneIdentityPlugin {
    fn add_identity(
        &mut self,
        index: usize,
        plugin_name: &str,
        bytes: &[u8],
    ) -> Result<(), identity::Error> {
        if plugin_name != age_plugin_phone_core::recipient::PLUGIN_NAME {
            return Err(identity::Error::Identity {
                index,
                message: "identity was routed to the wrong plugin".into(),
            });
        }
        let stub = PublicIdentityStub::decode(bytes).map_err(|_| identity::Error::Identity {
            index,
            message: "malformed or unsupported public phone identity stub".into(),
        })?;
        self.identities.push((index, stub));
        Ok(())
    }

    fn unwrap_file_keys(
        &mut self,
        files: Vec<Vec<Stanza>>,
        mut callbacks: impl Callbacks<identity::Error>,
    ) -> io::Result<HashMap<usize, Result<FileKey, Vec<identity::Error>>>> {
        let messages_enabled = identity_messages_enabled();
        unwrap_with_prepared_exchange(
            &self.identities,
            files,
            || self.config_root(),
            |stub, locator| {
                prepare_route(
                    stub,
                    locator.transport,
                    std::env::var_os("AGE_PLUGIN_PHONE_TRANSPORT"),
                    std::env::var_os("AGE_PLUGIN_PHONE_ADB_SERIAL"),
                    std::env::var_os("AGE_PLUGIN_PHONE_WIFI_ADDRESS"),
                )
            },
            |route, request, display| {
                exchange_identity_transport(
                    route,
                    request,
                    display,
                    messages_enabled,
                    &mut callbacks,
                )
            },
        )
    }
}

enum PreparedRoute {
    Standard(TransportRoute),
    #[cfg(all(target_os = "macos", feature = "macos-bonjour-session"))]
    Bonjour(BonjourRoute),
}

fn identity_messages_enabled() -> bool {
    std::env::var("AGE_PLUGIN_PHONE_MESSAGES").is_ok_and(|value| parse_message_setting(&value))
}

fn parse_message_setting(value: &str) -> bool {
    matches!(
        value.trim().to_ascii_lowercase().as_str(),
        "1" | "true" | "yes" | "on"
    )
}

// Keep this invocation-only override out of the CLI, setup and locator schema.
fn prepare_route(
    stub: &PublicIdentityStub,
    saved: TransportChoice,
    selection: Option<OsString>,
    serial: Option<OsString>,
    address: Option<OsString>,
) -> Result<PreparedRoute, identity::Error> {
    #[cfg(all(target_os = "macos", feature = "macos-bonjour-session"))]
    if selection.as_deref() == Some(std::ffi::OsStr::new("wifi-bonjour")) {
        if serial.is_some() || address.is_some() {
            return Err(internal(
                "wifi-bonjour conflicts with an ADB serial or Wi-Fi address",
            ));
        }
        return BonjourRoute::discover(stub)
            .map(PreparedRoute::Bonjour)
            .map_err(internal);
    }
    let transport = selection
        .map(|s| {
            s.to_str()
                .and_then(|v| v.parse().ok())
                .ok_or_else(|| internal("unsupported phone transport selection"))
        })
        .transpose()?
        .unwrap_or(saved);
    let adb_serial = serial
        .map(OsString::into_string)
        .transpose()
        .map_err(|_| internal("ADB device selection is malformed"))?;
    let mut wifi_address = address
        .map(|value| {
            value
                .to_str()
                .and_then(|v| v.parse::<SocketAddr>().ok())
                .ok_or_else(|| internal("Wi-Fi endpoint selection is malformed"))
        })
        .transpose()?;
    if adb_serial.is_none()
        && wifi_address.is_none()
        && matches!(transport, TransportChoice::Auto | TransportChoice::Wifi)
    {
        match discover_unwrap_endpoint(
            stub.desktop_id,
            stub.identity_id,
            &stub.phone_signing_public_key,
            DEFAULT_DISCOVERY_TIMEOUT,
            &mut OsRng,
        ) {
            Ok(discovered) => wifi_address = Some(discovered),
            Err(WifiError::DiscoveryUnavailable) if transport == TransportChoice::Auto => {}
            Err(error) => return Err(wifi_discovery_error(&error)),
        }
    }
    resolve_transport(
        transport,
        TransportOperation::Unwrap,
        TransportHints {
            adb_serial,
            wifi_address,
        },
    )
    .map(PreparedRoute::Standard)
    .map_err(|_| internal("phone transport selection is unavailable or inconsistent"))
}

fn wifi_discovery_error(error: &WifiError) -> identity::Error {
    let next = match error {
        WifiError::DiscoveryUnavailable => {
            "Keep the paired phone app in the foreground with Wi-Fi auto-listen ready, then retry"
        }
        WifiError::DiscoveryAmbiguous => {
            "Pause other matching listeners or specify the intended phone's Wi-Fi address"
        }
        _ => "Check the local network and retry discovery",
    };
    internal(&format!("phone Wi-Fi discovery failed: {error}. {next}."))
}

fn exchange_identity_transport(
    prepared: PreparedRoute,
    request: &[u8],
    display: &UnwrapDisplay,
    messages_enabled: bool,
    callbacks: &mut impl Callbacks<identity::Error>,
) -> io::Result<Result<Zeroizing<Vec<u8>>, ExchangeError>> {
    #[cfg(not(all(target_os = "macos", feature = "macos-bonjour-session")))]
    let PreparedRoute::Standard(route) = prepared;
    #[cfg(all(target_os = "macos", feature = "macos-bonjour-session"))]
    let route = match prepared {
        PreparedRoute::Standard(route) => route,
        PreparedRoute::Bonjour(route) => {
            return exchange_identity_wifi(
                || {
                    route.connect(
                        DEFAULT_CONNECT_TIMEOUT,
                        DEFAULT_MESSAGE_TIMEOUT,
                        display.expires_at_unix,
                    )
                },
                request,
                display,
                messages_enabled,
                callbacks,
            );
        }
    };
    match route.kind() {
        TransportKind::Adb => exchange_identity_adb(
            || {
                AdbReverseSession::connect(
                    SystemAdb::default(),
                    route.adb_serial(),
                    SessionPurpose::Unwrap,
                    DEFAULT_CONNECT_TIMEOUT,
                    DEFAULT_MESSAGE_TIMEOUT,
                    TransportLimits::default(),
                    &mut OsRng,
                )
            },
            request,
            display,
            messages_enabled,
            callbacks,
        ),
        TransportKind::Wifi => exchange_identity_wifi(
            || {
                WifiSession::connect(
                    route.wifi_address().expect("validated Wi-Fi endpoint"),
                    DEFAULT_CONNECT_TIMEOUT,
                    DEFAULT_MESSAGE_TIMEOUT,
                    TransportLimits::default(),
                    &mut OsRng,
                )
            },
            request,
            display,
            messages_enabled,
            callbacks,
        ),
        TransportKind::Qr => exchange_identity_qr(request, display, callbacks),
        TransportKind::Ble => {
            unreachable!("unimplemented BLE is rejected before request creation")
        }
    }
}

fn exchange_identity_adb(
    connect: impl FnOnce() -> Result<AdbReverseSession<SystemAdb>, AdbError>,
    request: &[u8],
    display: &UnwrapDisplay,
    messages_enabled: bool,
    callbacks: &mut impl Callbacks<identity::Error>,
) -> io::Result<Result<Zeroizing<Vec<u8>>, ExchangeError>> {
    if messages_enabled {
        let prompt = format!(
            "The paired phone app will open for Developer USB approval.\nRequest fingerprint: {}\nADB is an untrusted transport; phone verification and protocol authentication remain required.",
            display.request_fingerprint,
        );
        let Ok(()) = callbacks.message(&prompt)? else {
            return Ok(Err(ExchangeError::MessageUnavailable));
        };
    }
    let mut session = match connect() {
        Ok(session) => session,
        Err(error) => return Ok(Err(ExchangeError::usb_connect(&error))),
    };
    Ok(session
        .exchange_checked(SessionPurpose::Unwrap, request)
        .map_err(|error| ExchangeError::usb_exchange(&error)))
}

fn exchange_identity_wifi(
    connect: impl FnOnce() -> Result<WifiSession, WifiError>,
    request: &[u8],
    display: &UnwrapDisplay,
    messages_enabled: bool,
    callbacks: &mut impl Callbacks<identity::Error>,
) -> io::Result<Result<Zeroizing<Vec<u8>>, ExchangeError>> {
    if messages_enabled {
        let prompt = format!(
            "Enable Wi-Fi auto-listen and keep the paired phone app in the foreground before continuing.\nRequest fingerprint: {}\nThe LAN route is untrusted; phone verification and protocol authentication remain required.",
            display.request_fingerprint,
        );
        let Ok(()) = callbacks.message(&prompt)? else {
            return Ok(Err(ExchangeError::MessageUnavailable));
        };
    }
    let mut session = match connect() {
        Ok(session) => session,
        Err(WifiError::ConnectionTimeout) => return Ok(Err(ExchangeError::WifiConnectTimeout)),
        Err(_) => return Ok(Err(ExchangeError::ConnectionFailed)),
    };
    Ok(session
        .exchange(SessionPurpose::Unwrap, request)
        .map_err(|error| ExchangeError::from_wifi(&error)))
}

fn exchange_identity_qr(
    request: &[u8],
    display: &UnwrapDisplay,
    callbacks: &mut impl Callbacks<identity::Error>,
) -> io::Result<Result<Zeroizing<Vec<u8>>, ExchangeError>> {
    let prompt = match render_request_prompt(request, display) {
        Ok(prompt) => prompt,
        Err(error) => return Ok(Err(error)),
    };
    let Ok(()) = callbacks.message(&prompt)? else {
        return Ok(Err(ExchangeError::MessageUnavailable));
    };
    let scanner = ScannerHandle::start_default_camera(DEFAULT_SCAN_TIMEOUT);
    Ok(scanner.wait().map_err(|error| match error {
        ScanError::Cancelled => ExchangeError::Cancelled,
        ScanError::InvalidTransfer => ExchangeError::InvalidResponse,
        ScanError::Timeout => ExchangeError::QrTimeout,
        ScanError::CameraUnavailable | ScanError::UnsupportedFrame => ExchangeError::Failed,
    }))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ExchangeError {
    Cancelled,
    MessageUnavailable,
    ConnectionFailed,
    WifiConnectTimeout,
    WifiNoResponse,
    WifiInvalidFrame,
    UsbUnavailable,
    UsbSelectionRequired,
    UsbRuleConflict,
    UsbConnectionFailed,
    UsbConnectTimeout,
    UsbNoResponse,
    UsbInvalidFrame,
    UsbDeviceCheck,
    UsbCleanup,
    QrTimeout,
    InvalidResponse,
    Failed,
}

impl ExchangeError {
    fn usb_connect(error: &AdbError) -> Self {
        match error {
            AdbError::NoDevice | AdbError::DeviceUnavailable | AdbError::Unavailable => {
                Self::UsbUnavailable
            }
            AdbError::DeviceSelectionRequired => Self::UsbSelectionRequired,
            AdbError::Cleanup => Self::UsbCleanup,
            AdbError::ReverseRuleExists => Self::UsbRuleConflict,
            AdbError::ConnectionTimeout => Self::UsbConnectTimeout,
            AdbError::ReverseRule
            | AdbError::AppLaunch
            | AdbError::InvalidPeer
            | AdbError::Transport => Self::UsbConnectionFailed,
        }
    }

    fn usb_exchange(error: &AdbExchangeError) -> Self {
        match error {
            AdbExchangeError::DeviceCheck => Self::UsbDeviceCheck,
            AdbExchangeError::Cleanup => Self::UsbCleanup,
            AdbExchangeError::Stream(TransportError::Io | TransportError::SessionClosed) => {
                Self::UsbNoResponse
            }
            AdbExchangeError::Stream(
                TransportError::InvalidFrame | TransportError::MessageTooLarge,
            ) => Self::UsbInvalidFrame,
        }
    }

    fn from_wifi(error: &TransportError) -> Self {
        match error {
            TransportError::Io | TransportError::SessionClosed => Self::WifiNoResponse,
            TransportError::InvalidFrame | TransportError::MessageTooLarge => {
                Self::WifiInvalidFrame
            }
        }
    }

    fn message(self) -> &'static str {
        match self {
            Self::Cancelled => {
                "QR scan cancelled on this computer. Start a new decryption to try again."
            }
            Self::MessageUnavailable => {
                "The age client could not display the phone prompt. Use an interactive client and start a new decryption."
            }
            Self::UsbUnavailable => {
                "Developer USB device unavailable. Check ADB, the cable and USB debugging authorization, then start a new decryption."
            }
            Self::UsbSelectionRequired => {
                "Developer USB needs one device. Select the intended phone with AGE_PLUGIN_PHONE_ADB_SERIAL and start a new decryption."
            }
            Self::UsbRuleConflict => {
                "Developer USB reverse port already in use. Check existing ADB reverse rules before starting a new decryption."
            }
            Self::UsbConnectionFailed => {
                "Developer USB connection unavailable. Check ADB and the phone app, then start a new decryption."
            }
            Self::UsbConnectTimeout => {
                "Developer USB connection timed out. Open the phone app, check ADB and start a new decryption."
            }
            Self::UsbNoResponse => {
                "no complete phone response received over Developer USB. Check the last request on the phone and the USB connection, then start a new decryption."
            }
            Self::UsbInvalidFrame => {
                "invalid phone Developer USB response frame. Check the selected device and start a new decryption."
            }
            Self::UsbDeviceCheck => {
                "Developer USB device check failed. Verify the selected phone and ADB authorization, then start a new decryption."
            }
            Self::UsbCleanup => {
                "Developer USB cleanup could not be confirmed. Check the selected phone's ADB reverse rules before starting a new decryption."
            }
            Self::WifiConnectTimeout => {
                "phone Wi-Fi connection timed out. Check the network and wait for the phone to resume listening before retrying."
            }
            Self::ConnectionFailed => {
                "phone Wi-Fi connection unavailable. Check the address and wait for the phone to resume listening before retrying."
            }
            Self::WifiNoResponse => {
                "no complete phone response received over Wi-Fi. Check the last request on the phone and start a new decryption when listening resumes."
            }
            Self::WifiInvalidFrame => {
                "invalid phone Wi-Fi response frame. Check the intended phone and start a new decryption."
            }
            Self::QrTimeout => {
                "QR response scan timed out. Start a new decryption and scan the new code."
            }
            Self::InvalidResponse => {
                "QR response rejected. Start a new decryption and scan the new code."
            }
            Self::Failed => {
                "QR exchange unavailable. Check the desktop camera and terminal, then start a new decryption."
            }
        }
    }
}

fn render_request_prompt(request: &[u8], display: &UnwrapDisplay) -> Result<String, ExchangeError> {
    let frames = fragment_qr_message(request, QR_CHUNK_BYTES, &mut OsRng)
        .map_err(|_| ExchangeError::Failed)?;
    let [frame] = frames.as_slice() else {
        return Err(ExchangeError::Failed);
    };
    let qr = render_terminal_frame(frame).map_err(|_| ExchangeError::Failed)?;
    Ok(format!(
        "Scan this one-time request with the paired phone.\n\n{qr}\nRequest fingerprint: {}\n\nThe desktop camera is waiting for the phone response QR. Press Ctrl-C to cancel.",
        display.request_fingerprint,
    ))
}

#[cfg(all(test, not(windows)))]
fn unwrap_with_exchange<F>(
    identities: &[(usize, PublicIdentityStub)],
    files: Vec<Vec<Stanza>>,
    root: &std::path::Path,
    mut exchange: F,
) -> io::Result<HashMap<usize, Result<FileKey, Vec<identity::Error>>>>
where
    F: FnMut(&[u8], &UnwrapDisplay) -> io::Result<Result<Zeroizing<Vec<u8>>, ExchangeError>>,
{
    unwrap_with_prepared_exchange(
        identities,
        files,
        || Ok(root.to_path_buf()),
        |_, _| Ok(()),
        |(), request, display| exchange(request, display),
    )
}

#[allow(clippy::too_many_lines)]
fn unwrap_with_prepared_exchange<R, P, F>(
    identities: &[(usize, PublicIdentityStub)],
    files: Vec<Vec<Stanza>>,
    mut resolve_root: impl FnMut() -> Result<PathBuf, identity::Error>,
    mut prepare: P,
    mut exchange: F,
) -> io::Result<HashMap<usize, Result<FileKey, Vec<identity::Error>>>>
where
    P: FnMut(&PublicIdentityStub, &PairingLocator) -> Result<R, identity::Error>,
    F: FnMut(R, &[u8], &UnwrapDisplay) -> io::Result<Result<Zeroizing<Vec<u8>>, ExchangeError>>,
{
    let mut results = HashMap::new();
    for (file_index, stanzas) in files.into_iter().enumerate() {
        let mut errors = Vec::new();
        let mut candidates = Vec::new();
        for (stanza_index, stanza) in stanzas.into_iter().enumerate() {
            if stanza.tag != STANZA_TAG
                && stanza.tag != STANZA_TAG_V2
                && tag::Version::from_tag(&stanza.tag).is_none()
            {
                continue;
            }
            let tagged = TaggedStanza {
                tag: stanza.tag,
                args: stanza.args,
                body: stanza.body,
            };
            if validate_stanza(&tagged).is_err() {
                errors.push(stanza_error(
                    file_index,
                    stanza_index,
                    "malformed phone stanza",
                ));
            } else {
                candidates.push((stanza_index, tagged));
            }
        }
        if candidates.is_empty() || !errors.is_empty() {
            if !errors.is_empty() {
                results.insert(file_index, Err(errors));
            }
            continue;
        }

        let mut public_match = None;
        for (position, (_, stanza)) in candidates.iter().enumerate() {
            if tag::Version::from_tag(&stanza.tag).is_none() {
                continue;
            }
            let mut matched_key = None;
            for (identity_position, (_, stub)) in identities.iter().enumerate() {
                let recipient = Recipient::parse(stub.recipient()).expect("validated stub");
                if tag::matches(&recipient, stanza).expect("validated stanza") {
                    let key = recipient.public_key_bytes();
                    if matched_key.is_some_and(|previous| previous != key) {
                        errors.push(internal("ambiguous p256tag recipient"));
                    }
                    if matched_key.is_none() {
                        matched_key = Some(key);
                        if public_match.is_none() {
                            public_match = Some((identity_position, position));
                        }
                    }
                }
            }
        }
        if !errors.is_empty() {
            results.insert(file_index, Err(errors));
            continue;
        }
        if public_match.is_none() {
            candidates.retain(|(_, stanza)| tag::Version::from_tag(&stanza.tag).is_none());
            if candidates.is_empty() {
                continue;
            }
        }
        let root = match resolve_root() {
            Ok(root) => root,
            Err(error) => {
                results.insert(file_index, Err(vec![error]));
                continue;
            }
        };
        let selected = if let Some((identity_position, position)) = public_match {
            select_candidate(
                &identities[identity_position..=identity_position],
                vec![candidates.remove(position)],
                &root,
                file_index,
            )
        } else {
            select_candidate(identities, candidates, &root, file_index)
        };

        let selected = match selected {
            Ok(Some(selected)) => selected,
            Ok(None) => continue,
            Err(selection_errors) => {
                errors.extend(selection_errors);
                results.insert(file_index, Err(errors));
                continue;
            }
        };
        let SelectedCandidate {
            identity_index,
            stub,
            stanza_index,
            stanza,
            locator,
            desktop,
        } = selected;
        let pairing = PairingRecord {
            desktop_id: stub.desktop_id,
            identity_id: stub.identity_id,
            desktop_signing_public_key: stub.desktop_signing_public_key,
            desktop_selection_public_key: stub.desktop_selection_public_key,
            phone_signing_public_key: stub.phone_signing_public_key,
        };
        let prepared = match prepare(stub, &locator) {
            Ok(prepared) => prepared,
            Err(error) => {
                errors.push(error);
                results.insert(file_index, Err(errors));
                continue;
            }
        };
        let Ok(mut replay) = FileReplayGuard::open(
            &locator.replay_state,
            ReplayScope::for_pairing(ReplayRole::DesktopResponses, &pairing),
            DEFAULT_REPLAY_CAPACITY,
        ) else {
            errors.push(identity_error(
                identity_index,
                "response replay state is unavailable",
            ));
            results.insert(file_index, Err(errors));
            continue;
        };
        let Ok(now) = now_unix() else {
            return Err(io::Error::other("system clock is unavailable"));
        };
        let Ok(mut session) = DesktopUnwrapSession::begin(
            stub,
            &desktop,
            stanza,
            Some("reference age identity-v1".into()),
            now,
            &mut OsRng,
        ) else {
            errors.push(stanza_error(
                file_index,
                stanza_index,
                "failed to create unwrap request",
            ));
            results.insert(file_index, Err(errors));
            continue;
        };
        let response = match exchange(prepared, &session.signed_request(), &session.display())? {
            Ok(response) => response,
            Err(error) => {
                session.cancel();
                if matches!(
                    error,
                    ExchangeError::Cancelled | ExchangeError::MessageUnavailable
                ) {
                    errors.push(identity_error(identity_index, error.message()));
                    results.insert(file_index, Err(errors));
                    return Ok(results);
                }
                errors.push(stanza_error(file_index, stanza_index, error.message()));
                results.insert(file_index, Err(errors));
                continue;
            }
        };
        if let Ok(file_key) =
            session.receive_response(&response, &mut replay, now_unix().unwrap_or(u64::MAX))
        {
            results.insert(
                file_index,
                Ok(FileKey::init_with_mut(|value| {
                    value.copy_from_slice(&file_key[..]);
                })),
            );
        } else {
            errors.push(stanza_error(
                file_index,
                stanza_index,
                "phone response rejected. Check both clocks and the selected pairing, then start a new decryption.",
            ));
            results.insert(file_index, Err(errors));
        }
    }
    Ok(results)
}

struct SelectedCandidate<'a> {
    identity_index: usize,
    stub: &'a PublicIdentityStub,
    stanza_index: usize,
    stanza: TaggedStanza,
    locator: PairingLocator,
    desktop: DesktopKeyState,
}

struct OpenedIdentity {
    position: usize,
    locator: PairingLocator,
    desktop: DesktopKeyState,
    recipient: PairedRecipient,
}

fn select_candidate<'a>(
    identities: &'a [(usize, PublicIdentityStub)],
    mut candidates: Vec<(usize, TaggedStanza)>,
    root: &std::path::Path,
    file_index: usize,
) -> Result<Option<SelectedCandidate<'a>>, Vec<identity::Error>> {
    if identities.is_empty() {
        return Err(vec![internal("no phone identity was provided")]);
    }

    if candidates.iter().any(|(_, stanza)| {
        stanza.tag == STANZA_TAG || tag::Version::from_tag(&stanza.tag).is_some()
    }) {
        if identities.len() != 1 || candidates.len() != 1 {
            return Err(candidates
                .iter()
                .map(|(stanza_index, _)| {
                    stanza_error(
                        file_index,
                        *stanza_index,
                        "anonymous v1 phone stanza cannot be selected safely",
                    )
                })
                .collect());
        }
        let (identity_index, stub) = &identities[0];
        let locator = open_pairing_locator(root, stub).map_err(|_| {
            vec![identity_error(
                *identity_index,
                "paired desktop state is unavailable",
            )]
        })?;
        let desktop = DesktopKeyState::open(&locator.desktop_state).map_err(|_| {
            vec![identity_error(
                *identity_index,
                "desktop authentication state is unavailable",
            )]
        })?;
        let (stanza_index, stanza) = candidates.remove(0);
        return Ok(Some(SelectedCandidate {
            identity_index: *identity_index,
            stub,
            stanza_index,
            stanza,
            locator,
            desktop,
        }));
    }

    let (mut opened, errors) = open_identities(identities, root);
    let mut selected = None;
    'identities: for (opened_position, identity) in opened.iter().enumerate() {
        for (candidate_position, (_, stanza)) in candidates.iter().enumerate() {
            match matches_stanza_v2(&identity.recipient, identity.desktop.agreement(), stanza) {
                Ok(true) => {
                    selected = Some((opened_position, candidate_position));
                    break 'identities;
                }
                Ok(false) => {}
                Err(_) => {
                    return Err(vec![internal("private phone stanza selection failed")]);
                }
            }
        }
    }
    if let Some((opened_position, candidate_position)) = selected {
        let identity = opened.swap_remove(opened_position);
        let (identity_index, stub) = &identities[identity.position];
        let (stanza_index, stanza) = candidates.swap_remove(candidate_position);
        return Ok(Some(SelectedCandidate {
            identity_index: *identity_index,
            stub,
            stanza_index,
            stanza,
            locator: identity.locator,
            desktop: identity.desktop,
        }));
    }
    if errors.is_empty() {
        // A valid stanza for another pairing is an ordinary identity miss. Returning no
        // result lets the age client classify this invocation as ErrIncorrectIdentity and
        // continue with the next configured plugin identity.
        Ok(None)
    } else {
        Err(errors)
    }
}

fn open_identities(
    identities: &[(usize, PublicIdentityStub)],
    root: &std::path::Path,
) -> (Vec<OpenedIdentity>, Vec<identity::Error>) {
    let mut opened = Vec::with_capacity(identities.len());
    let mut errors = Vec::new();
    for (position, (identity_index, stub)) in identities.iter().enumerate() {
        let Ok(locator) = open_pairing_locator(root, stub) else {
            errors.push(identity_error(
                *identity_index,
                "paired desktop state is unavailable",
            ));
            continue;
        };
        let Ok(desktop) = DesktopKeyState::open(&locator.desktop_state) else {
            errors.push(identity_error(
                *identity_index,
                "desktop authentication state is unavailable",
            ));
            continue;
        };
        let Ok(recipient) = stub.paired_recipient() else {
            errors.push(identity_error(
                *identity_index,
                "phone identity is malformed",
            ));
            continue;
        };
        opened.push(OpenedIdentity {
            position,
            locator,
            desktop,
            recipient,
        });
    }
    (opened, errors)
}

fn identity_error(index: usize, message: &str) -> identity::Error {
    identity::Error::Identity {
        index,
        message: message.into(),
    }
}

fn stanza_error(file_index: usize, stanza_index: usize, message: &str) -> identity::Error {
    identity::Error::Stanza {
        file_index,
        stanza_index,
        message: message.into(),
    }
}

fn internal(message: &str) -> identity::Error {
    identity::Error::Internal {
        message: message.into(),
    }
}

#[cfg(test)]
mod diagnostic_tests {
    use super::*;

    #[derive(Default)]
    struct Progress {
        messages: Vec<String>,
        unsupported: bool,
    }

    impl Callbacks<identity::Error> for Progress {
        fn message(&mut self, message: &str) -> age_core::plugin::Result<()> {
            self.messages.push(message.to_owned());
            if self.unsupported {
                return Ok(Err(age_core::plugin::Error::Unsupported));
            }
            Ok(Ok(()))
        }

        fn confirm(&mut self, _: &str, _: &str, _: Option<&str>) -> age_core::plugin::Result<bool> {
            panic!("unexpected confirmation")
        }

        fn request_public(&mut self, _: &str) -> age_core::plugin::Result<String> {
            panic!("unexpected public input")
        }

        fn request_secret(
            &mut self,
            _: &str,
        ) -> age_core::plugin::Result<age_core::secrecy::SecretString> {
            panic!("unexpected secret input")
        }

        fn error(&mut self, _: identity::Error) -> age_core::plugin::Result<()> {
            panic!("unexpected callback error")
        }
    }

    #[test]
    fn stream_progress_is_optional_and_never_carries_the_request_or_changes_the_failure() {
        let display = UnwrapDisplay {
            request_fingerprint: "a".repeat(64),
            expires_at_unix: 300,
        };
        for usb in [false, true] {
            for (enabled, unsupported) in [(false, false), (true, false), (true, true)] {
                let mut called = 0;
                let mut callbacks = Progress {
                    unsupported,
                    ..Progress::default()
                };
                let payload = b"synthetic-payload";
                let result = if usb {
                    exchange_identity_adb(
                        || {
                            called += 1;
                            Err(AdbError::ConnectionTimeout)
                        },
                        payload,
                        &display,
                        enabled,
                        &mut callbacks,
                    )
                } else {
                    exchange_identity_wifi(
                        || {
                            called += 1;
                            Err(WifiError::ConnectionTimeout)
                        },
                        payload,
                        &display,
                        enabled,
                        &mut callbacks,
                    )
                };
                let error = result.unwrap().unwrap_err();
                assert_eq!(called, usize::from(!unsupported));
                assert_eq!(callbacks.messages.len(), usize::from(enabled));
                if enabled {
                    let progress = &callbacks.messages[0];
                    assert!(progress.contains(&format!(
                        "Request fingerprint: {}",
                        display.request_fingerprint
                    )));
                    assert!(!progress.contains("synthetic-payload"));
                }
                if unsupported {
                    assert_eq!(error, ExchangeError::MessageUnavailable);
                } else {
                    assert!(
                        error
                            .message()
                            .contains(if usb { "Developer USB" } else { "Wi-Fi" })
                    );
                    assert!(error.message().contains("connection timed out"));
                }
                assert!(!error.message().contains("cancel"));
                assert!(!error.message().contains(&display.request_fingerprint));
            }
        }
    }

    #[test]
    fn usb_diagnostics_distinguish_connection_stream_and_postconditions() {
        use AdbExchangeError::{Cleanup, DeviceCheck, Stream};
        for (error, hint) in [
            (ExchangeError::usb_connect(&AdbError::Cleanup), "cleanup"),
            (ExchangeError::usb_connect(&AdbError::Unavailable), "ADB"),
            (
                ExchangeError::usb_connect(&AdbError::NoDevice),
                "authorization",
            ),
            (
                ExchangeError::usb_connect(&AdbError::DeviceUnavailable),
                "authorization",
            ),
            (
                ExchangeError::usb_connect(&AdbError::DeviceSelectionRequired),
                "AGE_PLUGIN_PHONE_ADB_SERIAL",
            ),
            (
                ExchangeError::usb_connect(&AdbError::ReverseRuleExists),
                "already in use",
            ),
            (
                ExchangeError::usb_connect(&AdbError::AppLaunch),
                "phone app",
            ),
            (
                ExchangeError::usb_exchange(&Stream(TransportError::Io)),
                "no complete phone response",
            ),
            (
                ExchangeError::usb_exchange(&Stream(TransportError::SessionClosed)),
                "no complete phone response",
            ),
            (
                ExchangeError::usb_exchange(&Stream(TransportError::InvalidFrame)),
                "response frame",
            ),
            (
                ExchangeError::usb_exchange(&Stream(TransportError::MessageTooLarge)),
                "response frame",
            ),
            (ExchangeError::usb_exchange(&DeviceCheck), "device check"),
            (ExchangeError::usb_exchange(&Cleanup), "cleanup"),
        ] {
            let message = error.message();
            assert!(message.contains("Developer USB") && message.contains(hint));
            assert!(message.contains("new decryption"));
            assert!(!message.contains("cancel") && !message.contains("verification timed out"));
        }
        assert!(
            ExchangeError::Cancelled
                .message()
                .contains("on this computer")
        );
        assert!(
            ExchangeError::QrTimeout
                .message()
                .contains("scan timed out")
        );
    }
}

#[cfg(all(test, not(windows)))]
mod tests {
    use super::*;
    use crate::{
        locator::create_pairing_locator,
        pairing::{DesktopKeyState, PublicIdentityStub},
    };
    use age_plugin_phone_core::protocol::{ReplayGuard, SignedUnwrapRequest, seal_response};
    use age_plugin_phone_core::recipient::{
        PairedRecipient, Recipient, unwrap_file_key, wrap_file_key, wrap_file_key_v2,
    };
    use p256::{SecretKey, ecdsa::SigningKey, elliptic_curve::sec1::ToEncodedPoint as _};

    struct Fixture {
        root: PathBuf,
        config: PathBuf,
        stub: PublicIdentityStub,
        identity: SecretKey,
        phone: SigningKey,
        pairing: PairingRecord,
    }

    impl Fixture {
        fn new() -> Self {
            Self::with_identity_id([0x31; 16])
        }

        fn with_identity_id(identity_id: [u8; 16]) -> Self {
            let root = std::env::temp_dir().canonicalize().unwrap().join(format!(
                "age-phone-identity-v1-{}-{}-{}",
                std::process::id(),
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_nanos(),
                rand_core::RngCore::next_u64(&mut OsRng),
            ));
            std::fs::create_dir(&root).unwrap();
            #[cfg(unix)]
            std::fs::set_permissions(
                &root,
                <std::fs::Permissions as std::os::unix::fs::PermissionsExt>::from_mode(0o700),
            )
            .unwrap();
            let desktop_path = root.join("desktop.key");
            let desktop = DesktopKeyState::open_or_create(&desktop_path, &mut OsRng).unwrap();
            let identity = SecretKey::random(&mut OsRng);
            let recipient = Recipient::from_public_key_bytes(
                identity.public_key().to_encoded_point(true).as_bytes(),
            )
            .unwrap();
            let phone = SigningKey::random(&mut OsRng);
            let stub = PublicIdentityStub {
                desktop_id: desktop.desktop_id,
                identity_id,
                recipient: recipient.to_string().unwrap(),
                desktop_signing_public_key: desktop
                    .signing_key()
                    .verifying_key()
                    .to_encoded_point(true)
                    .as_bytes()
                    .try_into()
                    .unwrap(),
                desktop_selection_public_key: desktop
                    .selection_key()
                    .verifying_key()
                    .to_encoded_point(true)
                    .as_bytes()
                    .try_into()
                    .unwrap(),
                phone_signing_public_key: phone
                    .verifying_key()
                    .to_encoded_point(true)
                    .as_bytes()
                    .try_into()
                    .unwrap(),
                offer_digest: [0x32; 32],
                transcript_fingerprint: [0x33; 32],
            };
            let pairing = PairingRecord {
                desktop_id: stub.desktop_id,
                identity_id: stub.identity_id,
                desktop_signing_public_key: stub.desktop_signing_public_key,
                desktop_selection_public_key: stub.desktop_selection_public_key,
                phone_signing_public_key: stub.phone_signing_public_key,
            };
            let replay_path = root.join("responses.cbor");
            drop(
                FileReplayGuard::create(
                    &replay_path,
                    ReplayScope::for_pairing(ReplayRole::DesktopResponses, &pairing),
                    DEFAULT_REPLAY_CAPACITY,
                    1,
                )
                .unwrap(),
            );
            let config = root.clone();
            create_pairing_locator(&config, &stub, &desktop_path, &replay_path).unwrap();
            Self {
                root,
                config,
                stub,
                identity,
                phone,
                pairing,
            }
        }

        fn stanza(&self, file_key: [u8; 16]) -> Stanza {
            let recipient = Recipient::parse(self.stub.recipient()).unwrap();
            let stanza = wrap_file_key(&recipient, &file_key, &mut OsRng).unwrap();
            Stanza {
                tag: stanza.tag,
                args: stanza.args,
                body: stanza.body,
            }
        }

        fn selectable_stanza(&self, file_key: [u8; 16]) -> Stanza {
            let stanza = wrap_file_key_v2(
                &self.stub.paired_recipient().unwrap(),
                &file_key,
                &mut OsRng,
            )
            .unwrap();
            Stanza {
                tag: stanza.tag,
                args: stanza.args,
                body: stanza.body,
            }
        }

        fn tag_stanza(&self, version: tag::Version, file_key: [u8; 16]) -> Stanza {
            let recipient = Recipient::parse(self.stub.recipient()).unwrap();
            let stanza = tag::wrap_version_with_ephemeral(
                version,
                &recipient,
                &file_key,
                &SecretKey::random(&mut OsRng),
            )
            .unwrap();
            Stanza {
                tag: stanza.tag,
                args: stanza.args,
                body: stanza.body,
            }
        }

        fn respond(&self, encoded: &[u8], now: u64) -> Vec<u8> {
            let request = SignedUnwrapRequest::decode(encoded).unwrap();
            let verified = ReplayGuard::default()
                .verify_request(request, &self.pairing, now)
                .unwrap();
            let file_key =
                unwrap_file_key(&self.identity, &verified.payload().recipient_stanza).unwrap();
            seal_response(&verified, &file_key, &self.phone, &mut OsRng)
                .unwrap()
                .encode()
        }
    }

    impl Drop for Fixture {
        fn drop(&mut self) {
            std::fs::remove_dir_all(&self.root).unwrap();
        }
    }

    #[test]
    fn tag_unmatched_and_malformed_never_prepare_or_exchange() {
        let fixture = Fixture::new();
        let other = Fixture::new();
        let missing = fixture.root.join("unavailable-private-state");
        let identities = [(0, fixture.stub.clone())];
        for version in [tag::Version::V1, tag::Version::V2] {
            let mut malformed = fixture.tag_stanza(version, [1; 16]);
            malformed.args.push("extra".into());
            let results = unwrap_with_prepared_exchange(
                &identities,
                vec![
                    vec![other.tag_stanza(version, [2; 16])],
                    vec![fixture.tag_stanza(tag::Version::V1, [3; 16]), malformed],
                    vec![Stanza {
                        tag: "mlkem768p256tagv2".into(),
                        args: vec![],
                        body: vec![],
                    }],
                ],
                || panic!("must not resolve private configuration"),
                |_, _| -> Result<(), identity::Error> { panic!("must not prepare transport") },
                |(), _, _| panic!("must not contact phone"),
            )
            .unwrap();
            assert!(!results.contains_key(&0));
            assert!(results[&1].is_err());
            assert!(!results.contains_key(&2));
            assert!(!missing.exists());
        }
    }

    #[test]
    fn unmatched_v2_stanza_is_an_ordinary_identity_miss() {
        let configured = Fixture::new();
        let target = Fixture::new();
        let results = unwrap_with_exchange(
            &[(0, configured.stub.clone())],
            vec![vec![target.selectable_stanza([2; 16])]],
            &configured.config,
            |_, _| panic!("an unmatched identity must not contact the phone"),
        )
        .unwrap();

        // The identity-v1 framework turns an absent result into a normal no-match so the
        // reference age client can continue with the next configured plugin identity.
        assert!(results.is_empty());
    }

    #[test]
    fn grouped_v2_selection_reports_unavailable_state_only_without_a_match() {
        use age_core::secrecy::ExposeSecret as _;

        let available = Fixture::new();
        // A valid public stub whose locator exists only in a different config root.
        let absent = Fixture::with_identity_id([0x42; 16]);
        let identities = [(3, absent.stub.clone()), (5, available.stub.clone())];
        let mut calls = 0;
        let results = unwrap_with_exchange(
            &identities,
            vec![
                vec![available.selectable_stanza([7; 16])],
                vec![absent.selectable_stanza([8; 16])],
            ],
            &available.config,
            |request, _| {
                calls += 1;
                Ok(Ok(Zeroizing::new(
                    available.respond(request, now_unix().unwrap()),
                )))
            },
        )
        .unwrap();
        assert_eq!(calls, 1);
        let Ok(key) = &results[&0] else {
            panic!("the available pairing must match the first file");
        };
        assert_eq!(key.expose_secret(), &[7; 16]);
        assert!(matches!(
            results[&1].as_ref().err().map(Vec::as_slice),
            Some([identity::Error::Identity { index: 3, .. }])
        ));
    }

    #[test]
    fn tag_first_pairing_is_final_even_when_private_state_or_exchange_fails() {
        let fixture = Fixture::new();
        let mut missing = fixture.stub.clone();
        missing.desktop_id[0] ^= 1;
        for version in [tag::Version::V1, tag::Version::V2] {
            let results = unwrap_with_exchange(
                &[(1, missing.clone()), (0, fixture.stub.clone())],
                vec![vec![fixture.tag_stanza(version, [7; 16])]],
                &fixture.config,
                |_, _| panic!("missing first pairing must not fall through"),
            )
            .unwrap();
            assert!(results[&0].is_err());
            for error in [
                ExchangeError::Cancelled,
                ExchangeError::MessageUnavailable,
                ExchangeError::UsbUnavailable,
                ExchangeError::UsbNoResponse,
                ExchangeError::UsbInvalidFrame,
                ExchangeError::UsbDeviceCheck,
                ExchangeError::UsbCleanup,
                ExchangeError::Failed,
                ExchangeError::ConnectionFailed,
                ExchangeError::WifiNoResponse,
                ExchangeError::WifiInvalidFrame,
                ExchangeError::InvalidResponse,
            ] {
                let mut calls = 0;
                let results = unwrap_with_exchange(
                    &[(0, fixture.stub.clone()), (1, missing.clone())],
                    vec![vec![
                        fixture.tag_stanza(version, [7; 16]),
                        fixture.selectable_stanza([7; 16]),
                    ]],
                    &fixture.config,
                    |_, _| {
                        calls += 1;
                        Ok(Err(error))
                    },
                )
                .unwrap();
                assert!(results[&0].is_err());
                assert_eq!(calls, 1);
            }
        }
    }

    #[test]
    fn tag_and_old_phone_use_same_signed_response_boundary() {
        let fixture = Fixture::new();
        let files = vec![
            vec![fixture.tag_stanza(tag::Version::V2, [1; 16])],
            vec![fixture.selectable_stanza([2; 16])],
            vec![fixture.stanza([3; 16])],
            vec![fixture.tag_stanza(tag::Version::V1, [4; 16])],
        ];
        let mut calls = 0;
        let results = unwrap_with_exchange(
            &[(0, fixture.stub.clone())],
            files,
            &fixture.config,
            |request, _| {
                calls += 1;
                Ok(Ok(Zeroizing::new(
                    fixture.respond(request, now_unix().unwrap()),
                )))
            },
        )
        .unwrap();
        assert_eq!(calls, 4);
        for (index, key) in [[1; 16], [2; 16], [3; 16], [4; 16]].iter().enumerate() {
            use age_core::secrecy::ExposeSecret as _;
            let Ok(opened) = &results[&index] else {
                panic!("expected authenticated file key")
            };
            assert_eq!(opened.expose_secret(), key);
        }
    }

    #[test]
    fn real_tag_collision_fails_before_private_state() {
        use base64::{Engine as _, engine::general_purpose::STANDARD_NO_PAD as B64};
        // Public-only bytes from core/test-vectors/p256tag-collision.json. Keep the desktop
        // package test independent of another package's filesystem layout and private scalars.
        let fixture = Fixture::new();
        let mut identities = Vec::new();
        for (index, encoded) in [
            "0393c9db8de26d0c2e47f25721f68f53c58d4afc153d222769e591f9a0b1c61b05",
            "0216a58b99bc15d7d705c667fb22eb07c29ae7875c768ae7260c086fd7d662a7db",
        ]
        .iter()
        .enumerate()
        {
            let bytes: Vec<u8> = (0..encoded.len())
                .step_by(2)
                .map(|i| u8::from_str_radix(&encoded[i..i + 2], 16).unwrap())
                .collect();
            let mut stub = fixture.stub.clone();
            stub.recipient = Recipient::from_public_key_bytes(&bytes)
                .unwrap()
                .to_string()
                .unwrap();
            identities.push((index, stub));
        }
        let stanza = TaggedStanza {
            tag: "p256tag".into(),
            args: vec!["3/obTQ".into(), "BHzyexiNA09+ilI4AwS1GsPAiWnid/IbNaYLSPxHZpl4B3dVENuO0EApPZrGn3Qw27p9reY86YIpngS3nSJ4c9E".into()],
            body: B64.decode("NfMzIBYZv9oCrYcadr2EsJj2eap9I3Lv8lq8tR1xtZA").unwrap(),
        };
        for (_, stub) in &identities {
            assert!(tag::matches(&Recipient::parse(stub.recipient()).unwrap(), &stanza).unwrap());
        }
        let stanza = Stanza {
            tag: stanza.tag,
            args: stanza.args,
            body: stanza.body,
        };
        let results = unwrap_with_prepared_exchange(
            &identities,
            vec![vec![stanza]],
            || panic!("ambiguity must not resolve private configuration"),
            |_, _| -> Result<(), identity::Error> { panic!("ambiguous tag must not prepare") },
            |(), _, _| panic!("ambiguous tag must not exchange"),
        )
        .unwrap();
        let errors = results[&0].as_ref().err().unwrap();
        assert!(
            matches!(&errors[0], identity::Error::Internal { message } if message == "ambiguous p256tag recipient")
        );
    }

    #[test]
    fn identity_overrides_preserve_saved_routes_and_reject_unknown_values() {
        use std::os::unix::ffi::OsStringExt as _;
        let f = Fixture::new();
        let prepare = |selection, address| {
            prepare_route(&f.stub, TransportChoice::Qr, selection, None, address)
        };
        assert!(
            matches!(prepare(None, None), Ok(PreparedRoute::Standard(r)) if r.kind() == TransportKind::Qr)
        );
        for name in ["wifi", "auto"] {
            let endpoint = "192.168.1.7:47140";
            assert!(matches!(
                prepare(Some(name.into()), Some(endpoint.into())),
                Ok(PreparedRoute::Standard(r)) if r.wifi_address() == Some(endpoint.parse().unwrap())
            ));
        }
        for value in [
            OsString::from("wifi-bonjour "),
            OsString::from_vec(vec![0xff]),
        ] {
            assert!(prepare(Some(value), None).is_err());
        }
        assert!("wifi-bonjour".parse::<TransportChoice>().is_err());
        #[cfg(not(all(target_os = "macos", feature = "macos-bonjour-session")))]
        assert!(matches!(
            prepare(Some("wifi-bonjour".into()), None),
            Err(identity::Error::Internal { message }) if message.contains("unsupported")
        ));
    }

    #[cfg(all(target_os = "macos", feature = "macos-bonjour-session"))]
    #[test]
    fn bonjour_rejects_even_empty_or_non_unicode_hints_before_discovery() {
        use std::os::unix::ffi::OsStringExt as _;
        let f = Fixture::new();
        for hint in [
            OsString::new(),
            OsString::from_vec(vec![0xff]),
            "192.168.1.7:47140".into(),
        ] {
            for (adb, wifi) in [(Some(hint.clone()), None), (None, Some(hint))] {
                assert!(matches!(
                    prepare_route(&f.stub, TransportChoice::Auto, Some("wifi-bonjour".into()), adb, wifi),
                    Err(identity::Error::Internal { message }) if message.contains("conflicts with")
                ));
            }
        }
    }

    #[test]
    fn each_matching_file_consumes_its_own_prepared_route() {
        struct Once(usize);
        let fixture = Fixture::new();
        let mut prepared = 0;
        let mut used = Vec::new();
        let results = unwrap_with_prepared_exchange(
            &[(0, fixture.stub.clone())],
            vec![vec![fixture.stanza([1; 16])], vec![fixture.stanza([2; 16])]],
            || Ok(fixture.config.clone()),
            |_, _| {
                prepared += 1;
                Ok(Once(prepared))
            },
            |Once(n), request, _| {
                used.push(n);
                Ok(Ok(Zeroizing::new(
                    fixture.respond(request, now_unix().unwrap()),
                )))
            },
        )
        .unwrap();
        assert_eq!(used, [1, 2]);
        assert!(results[&0].is_ok() && results[&1].is_ok());
    }

    #[test]
    fn desktop_message_setting_is_explicit() {
        for enabled in ["1", "true", "TRUE", "yes", "on", " on "] {
            assert!(parse_message_setting(enabled));
        }
        for disabled in ["", "0", "false", "no", "off", "unexpected"] {
            assert!(!parse_message_setting(disabled));
        }
    }

    #[test]
    fn unwraps_multiple_files_and_ignores_unknown_stanzas() {
        use age_core::secrecy::ExposeSecret as _;

        let fixture = Fixture::new();
        let identities = vec![(0, fixture.stub.clone())];
        let files = vec![
            vec![
                Stanza {
                    tag: "X25519".into(),
                    args: vec!["ignored".into()],
                    body: vec![0; 32],
                },
                fixture.stanza([1; 16]),
            ],
            vec![fixture.stanza([2; 16])],
        ];
        let results =
            unwrap_with_exchange(&identities, files, &fixture.config, |request, display| {
                let prompt = render_request_prompt(request, display).unwrap();
                assert!(!prompt.contains("age-phone:qr1:"));
                assert!(prompt.contains(&display.request_fingerprint));
                Ok(Ok(Zeroizing::new(
                    fixture.respond(request, now_unix().unwrap()),
                )))
            })
            .unwrap();
        assert_eq!(results.len(), 2);
        let Ok(first) = results.get(&0).unwrap() else {
            panic!("first file must unwrap");
        };
        assert_eq!(first.expose_secret(), &[1; 16]);
        let Ok(second) = results.get(&1).unwrap() else {
            panic!("second file must unwrap");
        };
        assert_eq!(second.expose_secret(), &[2; 16]);
    }

    #[test]
    fn malformed_cancelled_and_unknown_inputs_fail_without_fallback() {
        let fixture = Fixture::new();
        let identities = vec![(0, fixture.stub.clone())];
        let mut malformed = fixture.stanza([3; 16]);
        malformed.args.push("unknown".into());
        let files = vec![
            vec![Stanza {
                tag: "future".into(),
                args: vec![],
                body: vec![],
            }],
            vec![malformed],
            vec![fixture.stanza([4; 16])],
            vec![fixture.stanza([5; 16])],
        ];
        let mut exchanges = 0;
        let results = unwrap_with_exchange(&identities, files, &fixture.config, |_, _| {
            exchanges += 1;
            Ok(Err(ExchangeError::Cancelled))
        })
        .unwrap();
        assert!(!results.contains_key(&0));
        assert!(matches!(results.get(&1), Some(Err(_))));
        assert!(matches!(results.get(&2), Some(Err(_))));
        assert!(!results.contains_key(&3));
        assert_eq!(exchanges, 1);
    }

    #[test]
    fn wifi_failures_describe_the_observed_stage_without_inferring_cancellation() {
        let fixture = Fixture::new();
        let identities = [(0, fixture.stub.clone())];
        let identity::Error::Internal { message } =
            wifi_discovery_error(&WifiError::DiscoveryUnavailable)
        else {
            panic!("expected a discovery diagnostic")
        };
        assert!(message.contains("no matching foreground Wi-Fi listener"));
        assert!(message.contains("auto-listen"));
        for (error, stage) in [
            (ExchangeError::ConnectionFailed, "connection unavailable"),
            (
                ExchangeError::from_wifi(&TransportError::Io),
                "no complete phone response",
            ),
            (
                ExchangeError::from_wifi(&TransportError::InvalidFrame),
                "invalid phone Wi-Fi response frame",
            ),
        ] {
            let results = unwrap_with_exchange(
                &identities,
                vec![vec![fixture.stanza([6; 16])]],
                &fixture.config,
                |_, _| Ok(Err(error)),
            )
            .unwrap();
            let Err(errors) = &results[&0] else {
                panic!("unexpected success")
            };
            assert!(
                matches!(&errors[..], [identity::Error::Stanza { message, .. }]
                if message.contains(stage) && !message.contains("cancel"))
            );
        }
    }

    #[test]
    fn wrong_response_is_rejected_and_consumes_the_session() {
        let fixture = Fixture::new();
        let identities = vec![(0, fixture.stub.clone())];
        let results = unwrap_with_exchange(
            &identities,
            vec![vec![fixture.stanza([6; 16])]],
            &fixture.config,
            |request, _| {
                let mut response = fixture.respond(request, now_unix().unwrap());
                let last = response.last_mut().unwrap();
                *last ^= 1;
                Ok(Ok(Zeroizing::new(response)))
            },
        )
        .unwrap();
        let Err(errors) = &results[&0] else {
            panic!("unexpected success")
        };
        assert!(
            matches!(&errors[..], [identity::Error::Stanza { message, .. }]
            if message.contains("phone response rejected"))
        );
    }

    #[test]
    fn ambiguous_identities_and_stanzas_fail_before_authorization() {
        let fixture = Fixture::new();
        let mut other_stub = fixture.stub.clone();
        other_stub.identity_id = [0x91; 16];
        let identities = vec![(0, fixture.stub.clone()), (1, other_stub)];
        let files = vec![
            vec![fixture.stanza([7; 16])],
            vec![fixture.stanza([8; 16]), fixture.stanza([9; 16])],
        ];
        let mut exchanges = 0;
        let results = unwrap_with_exchange(&identities, files, &fixture.config, |_, _| {
            exchanges += 1;
            Ok(Err(ExchangeError::Failed))
        })
        .unwrap();
        assert_eq!(exchanges, 0);
        for file_index in [0, 1] {
            assert!(matches!(results.get(&file_index), Some(Err(_))));
        }

        let single_identity = vec![(0, fixture.stub.clone())];
        let mut exchanges = 0;
        let results = unwrap_with_exchange(
            &single_identity,
            vec![vec![fixture.stanza([10; 16]), fixture.stanza([11; 16])]],
            &fixture.config,
            |_, _| {
                exchanges += 1;
                Ok(Err(ExchangeError::Failed))
            },
        )
        .unwrap();
        assert_eq!(exchanges, 0);
        let Some(Err(errors)) = results.get(&0) else {
            panic!("ambiguous stanzas must fail");
        };
        assert_eq!(errors.len(), 2);
    }

    #[test]
    fn privately_selects_one_v2_stanza_without_phone_trial() {
        use age_core::secrecy::ExposeSecret as _;

        let fixture = Fixture::new();
        let wrong_desktop = SigningKey::random(&mut OsRng);
        let wrong_recipient = PairedRecipient::from_public_fields(
            fixture
                .identity
                .public_key()
                .to_encoded_point(true)
                .as_bytes(),
            wrong_desktop
                .verifying_key()
                .to_encoded_point(true)
                .as_bytes(),
            [0x92; 16],
        )
        .unwrap();
        let wrong = wrap_file_key_v2(&wrong_recipient, &[13; 16], &mut OsRng).unwrap();
        let files = vec![vec![
            Stanza {
                tag: wrong.tag,
                args: wrong.args,
                body: wrong.body,
            },
            fixture.selectable_stanza([12; 16]),
        ]];
        let mut exchanges = 0;
        let results = unwrap_with_exchange(
            &[(0, fixture.stub.clone())],
            files,
            &fixture.config,
            |request, _| {
                exchanges += 1;
                Ok(Ok(Zeroizing::new(
                    fixture.respond(request, now_unix().unwrap()),
                )))
            },
        )
        .unwrap();
        assert_eq!(exchanges, 1);
        let Ok(file_key) = results.get(&0).unwrap() else {
            panic!("matching v2 stanza must unwrap");
        };
        assert_eq!(file_key.expose_secret(), &[12; 16]);
    }

    #[test]
    fn v2_selection_respects_identity_order_without_mismatched_prompt() {
        use age_core::secrecy::ExposeSecret as _;

        let first = Fixture::new();
        let second = Fixture::with_identity_id([0x41; 16]);
        let second_desktop = first.config.join("second-desktop.key");
        let second_replay = first.config.join("second-responses.cbor");
        std::fs::copy(second.root.join("desktop.key"), &second_desktop).unwrap();
        std::fs::copy(second.root.join("responses.cbor"), &second_replay).unwrap();
        create_pairing_locator(&first.config, &second.stub, &second_desktop, &second_replay)
            .unwrap();
        let identities = vec![(0, second.stub.clone()), (1, first.stub.clone())];
        let files = vec![vec![
            first.selectable_stanza([14; 16]),
            second.selectable_stanza([15; 16]),
        ]];
        let mut selected_identity = None;
        let results = unwrap_with_exchange(&identities, files, &first.config, |request, _| {
            let decoded = SignedUnwrapRequest::decode(request).unwrap();
            selected_identity = Some(decoded.payload.identity_id);
            Ok(Ok(Zeroizing::new(
                second.respond(request, now_unix().unwrap()),
            )))
        })
        .unwrap();
        assert_eq!(selected_identity, Some(second.stub.identity_id));
        let Ok(file_key) = results.get(&0).unwrap() else {
            panic!("preferred matching identity must unwrap");
        };
        assert_eq!(file_key.expose_secret(), &[15; 16]);
    }

    #[test]
    fn test_constructor_uses_explicit_config_root() {
        let plugin = PhoneIdentityPlugin::with_config_root(PathBuf::from("/tmp/test-only"));
        assert_eq!(plugin.config_root.unwrap(), PathBuf::from("/tmp/test-only"));
    }
}
