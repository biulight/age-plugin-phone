//! Developer-oriented ADB reverse transport for the Windows Alpha.
//!
//! ADB device properties are used only to select the requested transport endpoint. The protocol
//! layer still authenticates every message and binds it to a paired desktop.

#![allow(clippy::missing_errors_doc)]

use std::{
    io::{self, Read as _, Write as _},
    net::{IpAddr, Ipv4Addr, SocketAddr, TcpListener, TcpStream},
    process::{Child, ChildStdin, Command, Stdio},
    thread,
    time::{Duration, Instant},
};

use crate::transport::{
    DesktopStreamSession, DesktopTransport, SessionPurpose, TransportError, TransportLimits,
};
use rand_core::{CryptoRng, RngCore};
use thiserror::Error;
use zeroize::Zeroizing;

pub const ANDROID_LOOPBACK_PORT: u16 = 47_139;
pub const DEFAULT_CONNECT_TIMEOUT: Duration = Duration::from_secs(30);
pub const DEFAULT_MESSAGE_TIMEOUT: Duration = Duration::from_secs(90);
const ANDROID_UNWRAP_ACTION: &str = "io.github.biulight.age_plugin_phone.action.UNWRAP_USB";
const ANDROID_MAIN_COMPONENT: &str = "io.github.biulight.age_plugin_phone/.MainActivity";
const ACCEPT_POLL_INTERVAL: Duration = Duration::from_millis(20);
const DEFAULT_ADB_COMMAND_TIMEOUT: Duration = Duration::from_secs(10);
const CLEANUP_GUARD_EXIT_TIMEOUT: Duration = Duration::from_secs(1);
const CLEANUP_GUARD_ADB_COMMAND_TIMEOUT: Duration = Duration::from_secs(1);
const CLEANUP_GUARD_RETRY_TIMEOUT: Duration = Duration::from_secs(2);
const CLEANUP_GUARD_RETRY_INTERVAL: Duration = Duration::from_millis(100);

#[derive(Clone, Debug, PartialEq, Eq)]
struct Device {
    serial: String,
    state: String,
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum AdbError {
    #[error("ADB is unavailable or returned an invalid result")]
    Unavailable,
    #[error("no online Android device is connected")]
    NoDevice,
    #[error("multiple Android devices require explicit selection")]
    DeviceSelectionRequired,
    #[error("the selected Android device is unauthorized, offline, missing, or replaced")]
    DeviceUnavailable,
    #[error("the selected ADB reverse port is already in use")]
    ReverseRuleExists,
    #[error("failed to create or remove the exact ADB reverse rule")]
    ReverseRule,
    #[error("could not confirm cleanup of the selected ADB reverse rule")]
    Cleanup,
    #[error("failed to launch the fixed Android unwrap action")]
    AppLaunch,
    #[error("the phone did not connect before the hard deadline")]
    ConnectionTimeout,
    #[error("an unexpected non-loopback peer connected")]
    InvalidPeer,
    #[error("the bounded transport session failed")]
    Transport,
}

pub trait AdbRunner {
    fn run(&mut self, args: &[&str]) -> io::Result<String>;

    fn arm_cleanup_guard(&self, _serial: &str) -> io::Result<Option<CleanupGuardian>> {
        Ok(None)
    }
}

/// Child-process guard used only to remove the fixed Developer USB reverse rule after parent exit.
pub struct CleanupGuardian {
    child: Child,
    input: Option<ChildStdin>,
    armed: bool,
}

impl CleanupGuardian {
    fn spawn(serial: &str) -> io::Result<Self> {
        if !valid_serial(serial) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "invalid ADB serial",
            ));
        }
        let mut command = Command::new(std::env::current_exe()?);
        command
            .args(["__adb-cleanup-guard", "--serial", serial])
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        isolate_cleanup_guard(&mut command);
        let mut child = command.spawn()?;
        let input = child
            .stdin
            .take()
            .ok_or_else(|| io::Error::other("cleanup guard pipe unavailable"))?;
        Ok(Self {
            child,
            input: Some(input),
            armed: true,
        })
    }

    // Set the target before creation. EOF with a missing or partial target
    // must never authorize deletion of the fixed port alone.
    fn set_target(&mut self, port: u16) -> io::Result<()> {
        self.input
            .as_mut()
            .ok_or_else(|| io::Error::other("cleanup pipe unavailable"))?
            .write_all(&port.to_be_bytes())
    }

    fn disarm(&mut self) -> io::Result<()> {
        if !self.armed {
            return Ok(());
        }
        let mut input = self
            .input
            .take()
            .ok_or_else(|| io::Error::other("cleanup guard pipe unavailable"))?;
        input.write_all(b"D")?;
        input.flush()?;
        drop(input);
        self.armed = false;
        let started = Instant::now();
        loop {
            if let Some(status) = self.child.try_wait()? {
                return if status.success() {
                    Ok(())
                } else {
                    Err(io::Error::other("cleanup guard failed"))
                };
            }
            if started.elapsed() >= CLEANUP_GUARD_EXIT_TIMEOUT {
                let _ = self.child.kill();
                let _ = self.child.wait();
                return Err(io::Error::new(
                    io::ErrorKind::TimedOut,
                    "cleanup guard did not exit",
                ));
            }
            thread::sleep(ACCEPT_POLL_INTERVAL);
        }
    }
}

#[cfg(unix)]
fn isolate_cleanup_guard(command: &mut Command) {
    use std::os::unix::process::CommandExt as _;

    command.process_group(0);
}

#[cfg(windows)]
fn isolate_cleanup_guard(command: &mut Command) {
    use std::os::windows::process::CommandExt as _;

    command.creation_flags(cleanup_guard_creation_flags());
}

#[cfg(windows)]
fn cleanup_guard_creation_flags() -> u32 {
    use windows_sys::Win32::System::Threading::{
        CREATE_BREAKAWAY_FROM_JOB, CREATE_NEW_PROCESS_GROUP, CREATE_NO_WINDOW,
    };

    // Reference clients can contain plugin processes in kill-on-close Job objects. The guardian
    // must outlive that client tree long enough to remove the one fixed reverse rule.
    CREATE_BREAKAWAY_FROM_JOB | CREATE_NEW_PROCESS_GROUP | CREATE_NO_WINDOW
}

impl Drop for CleanupGuardian {
    fn drop(&mut self) {
        self.input.take();
        let _ = self.child.try_wait();
    }
}

pub struct SystemAdb {
    executable: String,
    command_timeout: Duration,
}

impl SystemAdb {
    #[must_use]
    pub fn new(executable: impl Into<String>) -> Self {
        Self {
            executable: executable.into(),
            command_timeout: DEFAULT_ADB_COMMAND_TIMEOUT,
        }
    }
}

impl Default for SystemAdb {
    fn default() -> Self {
        Self::new("adb")
    }
}

impl AdbRunner for SystemAdb {
    fn run(&mut self, args: &[&str]) -> io::Result<String> {
        let mut child = Command::new(&self.executable)
            .args(args)
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()?;
        let started = Instant::now();
        let status = loop {
            if let Some(status) = child.try_wait()? {
                break status;
            }
            if started.elapsed() >= self.command_timeout {
                let _ = child.kill();
                let _ = child.wait();
                return Err(io::Error::new(
                    io::ErrorKind::TimedOut,
                    "ADB command timed out",
                ));
            }
            thread::sleep(ACCEPT_POLL_INTERVAL);
        };
        if !status.success() {
            return Err(io::Error::other("ADB command failed"));
        }
        let mut stdout = Vec::new();
        child
            .stdout
            .take()
            .ok_or_else(|| io::Error::other("ADB output was unavailable"))?
            .read_to_end(&mut stdout)?;
        String::from_utf8(stdout).map_err(|_| io::Error::other("ADB output was not UTF-8"))
    }

    fn arm_cleanup_guard(&self, serial: &str) -> io::Result<Option<CleanupGuardian>> {
        CleanupGuardian::spawn(serial).map(Some)
    }
}

pub struct AdbReverseSession<R: AdbRunner> {
    runner: R,
    serial: String,
    rule: ReverseRule,
    stream: DesktopStreamSession<TcpStream>,

    closed: bool,
}

// Preserve local postconditions for identity-v1 diagnostics without changing the
// public DesktopTransport interface or exposing ADB output.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum AdbExchangeError {
    Stream(TransportError),
    DeviceCheck,
    Cleanup,
}

impl<R: AdbRunner> AdbReverseSession<R> {
    pub fn connect(
        mut runner: R,
        requested_serial: Option<&str>,
        purpose: SessionPurpose,
        connect_timeout: Duration,
        message_timeout: Duration,
        limits: TransportLimits,
        random: &mut (impl CryptoRng + RngCore),
    ) -> Result<Self, AdbError> {
        let serial = select_device(&mut runner, requested_serial)?;
        let reverse_spec = format!("tcp:{ANDROID_LOOPBACK_PORT}");
        reject_existing_rule(&mut runner, &serial, &reverse_spec)?;

        let listener = TcpListener::bind(SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 0))
            .map_err(|_| AdbError::Unavailable)?;
        listener
            .set_nonblocking(true)
            .map_err(|_| AdbError::Unavailable)?;
        let port = listener
            .local_addr()
            .map_err(|_| AdbError::Unavailable)?
            .port();
        let mut guard = runner
            .arm_cleanup_guard(&serial)
            .map_err(|_| AdbError::ReverseRule)?;
        if let Some(child) = guard.as_mut() {
            child.set_target(port).map_err(|_| AdbError::ReverseRule)?;
        }
        let mut rule = ReverseRule {
            desktop_spec: format!("tcp:{port}"),
            guard,
            active: true,
        };
        let configured = (|| {
            runner
                .run(&[
                    "-s",
                    &serial,
                    "reverse",
                    "--no-rebind",
                    &reverse_spec,
                    &rule.desktop_spec,
                ])
                .map_err(|_| AdbError::ReverseRule)?;
            if purpose == SessionPurpose::Unwrap {
                launch_android_unwrap(&mut runner, &serial)?;
            }
            let (stream, peer) = accept_before(&listener, connect_timeout)?;
            if !peer.ip().is_loopback() {
                return Err(AdbError::InvalidPeer);
            }
            stream
                .set_nonblocking(false)
                .map_err(|_| AdbError::Unavailable)?;
            stream
                .set_read_timeout(Some(message_timeout))
                .map_err(|_| AdbError::Unavailable)?;
            stream
                .set_write_timeout(Some(message_timeout))
                .map_err(|_| AdbError::Unavailable)?;
            ensure_same_online_device(&mut runner, &serial)?;
            DesktopStreamSession::new(stream, limits, random).map_err(|_| AdbError::Transport)
        })();
        let stream = match configured {
            Ok(stream) => stream,
            Err(error) => {
                rule.cleanup(&mut runner, &serial)?;
                return Err(error);
            }
        };
        Ok(Self {
            runner,
            serial,
            rule,
            stream,
            closed: false,
        })
    }

    #[must_use]
    pub fn selected_serial(&self) -> &str {
        &self.serial
    }

    fn remove_rule(&mut self) -> Result<(), AdbError> {
        self.rule.cleanup(&mut self.runner, &self.serial)
    }
}

/// Resolves and validates one Developer USB device without creating a reverse rule.
///
/// The returned serial is an untrusted routing hint. `AdbReverseSession::connect` revalidates it
/// immediately before opening the transport.
pub fn preflight_device(
    runner: &mut impl AdbRunner,
    requested_serial: Option<&str>,
) -> Result<String, AdbError> {
    let serial = select_device(runner, requested_serial)?;
    reject_existing_rule(runner, &serial, &format!("tcp:{ANDROID_LOOPBACK_PORT}"))?;
    Ok(serial)
}

fn launch_android_unwrap(runner: &mut impl AdbRunner, serial: &str) -> Result<(), AdbError> {
    runner
        .run(&[
            "-s",
            serial,
            "shell",
            "am",
            "start",
            "-W",
            "-a",
            ANDROID_UNWRAP_ACTION,
            "-n",
            ANDROID_MAIN_COMPONENT,
        ])
        .map(|_| ())
        .map_err(|_| AdbError::AppLaunch)
}

impl<R: AdbRunner> AdbReverseSession<R> {
    pub(crate) fn exchange_checked(
        &mut self,
        purpose: SessionPurpose,
        request: &[u8],
    ) -> Result<Zeroizing<Vec<u8>>, AdbExchangeError> {
        if self.closed {
            return Err(AdbExchangeError::Stream(TransportError::SessionClosed));
        }
        self.closed = true;
        let response = self.stream.exchange(purpose, request);
        let device_unchanged = ensure_same_online_device(&mut self.runner, &self.serial).is_ok();
        self.remove_rule().map_err(|_| AdbExchangeError::Cleanup)?;
        if !device_unchanged {
            return Err(AdbExchangeError::DeviceCheck);
        }
        response.map_err(AdbExchangeError::Stream)
    }
}

impl<R: AdbRunner> DesktopTransport for AdbReverseSession<R> {
    fn exchange(
        &mut self,
        purpose: SessionPurpose,
        request: &[u8],
    ) -> Result<Zeroizing<Vec<u8>>, TransportError> {
        self.exchange_checked(purpose, request)
            .map_err(|error| match error {
                AdbExchangeError::Stream(error) => error,
                AdbExchangeError::DeviceCheck | AdbExchangeError::Cleanup => TransportError::Io,
            })
    }

    fn cancel(&mut self) {
        self.closed = true;
        self.stream.cancel();
        let _ = self.remove_rule();
    }
}

impl<R: AdbRunner> Drop for AdbReverseSession<R> {
    fn drop(&mut self) {
        self.stream.cancel();
        let _ = self.remove_rule();
    }
}

fn accept_before(
    listener: &TcpListener,
    timeout: Duration,
) -> Result<(TcpStream, SocketAddr), AdbError> {
    let started = Instant::now();
    loop {
        match listener.accept() {
            Ok(value) => return Ok(value),
            Err(error) if error.kind() == io::ErrorKind::WouldBlock => {
                if started.elapsed() >= timeout {
                    return Err(AdbError::ConnectionTimeout);
                }
                thread::sleep(ACCEPT_POLL_INTERVAL);
            }
            Err(_) => return Err(AdbError::Unavailable),
        }
    }
}

fn select_device(
    runner: &mut impl AdbRunner,
    requested_serial: Option<&str>,
) -> Result<String, AdbError> {
    let devices = list_devices(runner)?;
    if let Some(serial) = requested_serial {
        if !valid_serial(serial) {
            return Err(AdbError::DeviceUnavailable);
        }
        return devices
            .into_iter()
            .find(|device| device.serial == serial && device.state == "device")
            .map(|device| device.serial)
            .ok_or(AdbError::DeviceUnavailable);
    }
    match devices.as_slice() {
        [] => Err(AdbError::NoDevice),
        [device] if device.state == "device" => Ok(device.serial.clone()),
        [_] => Err(AdbError::DeviceUnavailable),
        _ => Err(AdbError::DeviceSelectionRequired),
    }
}

fn ensure_same_online_device(runner: &mut impl AdbRunner, serial: &str) -> Result<(), AdbError> {
    let selected = select_device(runner, Some(serial))?;
    if selected == serial {
        Ok(())
    } else {
        Err(AdbError::DeviceUnavailable)
    }
}

fn list_devices(runner: &mut impl AdbRunner) -> Result<Vec<Device>, AdbError> {
    let output = runner
        .run(&["devices"])
        .map_err(|_| AdbError::Unavailable)?;
    parse_devices(&output)
}

fn parse_devices(output: &str) -> Result<Vec<Device>, AdbError> {
    let mut lines = output.lines();
    if lines.next().map(str::trim) != Some("List of devices attached") {
        return Err(AdbError::Unavailable);
    }
    let mut devices = Vec::new();
    for line in lines.filter(|line| !line.trim().is_empty()) {
        let mut fields = line.split_whitespace();
        let serial = fields.next().ok_or(AdbError::Unavailable)?;
        let state = fields.next().ok_or(AdbError::Unavailable)?;
        if fields.next().is_some() || !valid_serial(serial) {
            return Err(AdbError::Unavailable);
        }
        devices.push(Device {
            serial: serial.to_owned(),
            state: state.to_owned(),
        });
    }
    Ok(devices)
}

pub(crate) fn valid_serial(serial: &str) -> bool {
    !serial.is_empty()
        && serial.len() <= 128
        && serial
            .bytes()
            .all(|byte| byte.is_ascii_graphic() && !byte.is_ascii_whitespace())
}

fn reject_existing_rule(
    runner: &mut impl AdbRunner,
    serial: &str,
    reverse_spec: &str,
) -> Result<(), AdbError> {
    if reverse_target(runner, serial, reverse_spec)?.is_some() {
        return Err(AdbError::ReverseRuleExists);
    }
    Ok(())
}

fn reverse_target(
    runner: &mut impl AdbRunner,
    serial: &str,
    reverse_spec: &str,
) -> Result<Option<String>, AdbError> {
    let mut target = None;
    let output = runner
        .run(&["-s", serial, "reverse", "--list"])
        .map_err(|_| AdbError::Unavailable)?;
    for line in output.lines().filter(|line| !line.trim().is_empty()) {
        let mut fields = line.split_whitespace();
        let transport = fields.next().ok_or(AdbError::Unavailable)?;
        let phone_spec = fields.next().ok_or(AdbError::Unavailable)?;
        let desktop_spec = fields.next().ok_or(AdbError::Unavailable)?;
        if fields.next().is_some()
            || !valid_adb_field(transport)
            || !valid_adb_field(phone_spec)
            || !valid_adb_field(desktop_spec)
        {
            return Err(AdbError::Unavailable);
        }
        // `adb -s SERIAL reverse --list` is already scoped to the selected device. Recent
        // Windows platform-tools identify USB transports as `UsbFfs` in the first column rather
        // than repeating SERIAL, so that untrusted display field cannot be used to select rules.
        if phone_spec == reverse_spec && target.replace(desktop_spec.to_owned()).is_some() {
            return Err(AdbError::Unavailable);
        }
    }
    Ok(target)
}

fn valid_adb_field(field: &str) -> bool {
    !field.is_empty()
        && field.len() <= 128
        && field
            .bytes()
            .all(|byte| byte.is_ascii_graphic() && !byte.is_ascii_whitespace())
}

struct ReverseRule {
    desktop_spec: String,
    guard: Option<CleanupGuardian>,
    active: bool,
}

impl ReverseRule {
    fn cleanup(&mut self, runner: &mut impl AdbRunner, serial: &str) -> Result<(), AdbError> {
        if !self.active {
            return Ok(());
        }
        let result = remove_reverse_rule(runner, serial, &self.desktop_spec);
        // Never retry a mapping known to have changed owners.
        if result.is_ok() || result == Err(AdbError::ReverseRuleExists) {
            self.active = false;
            if let Some(guard) = self.guard.as_mut() {
                guard.disarm().map_err(|_| AdbError::Cleanup)?;
            }
        }
        result.map_err(|_| AdbError::Cleanup)
    }
}

// ADB has no atomic compare-and-remove. Re-read the full mapping immediately
// before every attempt, including Drop and the independent guardian.
fn remove_reverse_rule(
    runner: &mut impl AdbRunner,
    serial: &str,
    desktop_spec: &str,
) -> Result<(), AdbError> {
    let reverse_spec = format!("tcp:{ANDROID_LOOPBACK_PORT}");
    match reverse_target(runner, serial, &reverse_spec)? {
        None => return Ok(()),
        Some(target) if target != desktop_spec => return Err(AdbError::ReverseRuleExists),
        Some(_) => {}
    }
    runner
        .run(&["-s", serial, "reverse", "--remove", &reverse_spec])
        .map(|_| ())
        .map_err(|_| AdbError::ReverseRule)
}

/// Wait for disarm or EOF after receiving the desktop port over the private pipe.
pub fn run_cleanup_guard(serial: &str) -> io::Result<()> {
    let stdin = io::stdin();
    let runner = SystemAdb {
        command_timeout: CLEANUP_GUARD_ADB_COMMAND_TIMEOUT,
        ..SystemAdb::default()
    };
    cleanup_guard_from_reader(stdin.lock(), runner, serial)
}

fn cleanup_guard_from_reader(
    mut input: impl io::Read,
    mut runner: impl AdbRunner,
    serial: &str,
) -> io::Result<()> {
    if !valid_serial(serial) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "invalid ADB serial",
        ));
    }
    let mut target = [0; 2];
    input.read_exact(&mut target)?;
    let port = u16::from_be_bytes(target);
    if port == 0 {
        return Err(io::Error::other("invalid cleanup port"));
    }
    let mut signal = [0_u8; 1];
    match input.read(&mut signal)? {
        0 => {}
        1 if signal == *b"D" => return Ok(()),
        _ => return Err(io::Error::other("invalid cleanup signal")),
    }
    remove_reverse_rule_after_parent_exit(
        &mut runner,
        serial,
        &format!("tcp:{port}"),
        CLEANUP_GUARD_RETRY_TIMEOUT,
        CLEANUP_GUARD_RETRY_INTERVAL,
    )
}

fn remove_reverse_rule_after_parent_exit(
    runner: &mut impl AdbRunner,
    serial: &str,
    desktop_spec: &str,
    retry_timeout: Duration,
    retry_interval: Duration,
) -> io::Result<()> {
    let started = Instant::now();
    loop {
        match remove_reverse_rule(runner, serial, desktop_spec) {
            Ok(()) | Err(AdbError::ReverseRuleExists) => return Ok(()),
            Err(_) => {}
        }
        if started.elapsed() >= retry_timeout {
            return Err(io::Error::other(
                "failed to remove ADB reverse rule after parent exit",
            ));
        }
        thread::sleep(retry_interval);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;
    use std::sync::{Arc, Mutex};

    #[derive(Default)]
    struct FakeRunner {
        outputs: VecDeque<io::Result<String>>,
        calls: Arc<Mutex<Vec<Vec<String>>>>,
    }

    impl FakeRunner {
        fn with(output: &str) -> Self {
            Self {
                outputs: VecDeque::from([Ok(output.to_owned())]),
                calls: Arc::default(),
            }
        }
    }

    impl AdbRunner for FakeRunner {
        fn run(&mut self, args: &[&str]) -> io::Result<String> {
            self.calls
                .lock()
                .unwrap()
                .push(args.iter().map(|value| (*value).to_owned()).collect());
            self.outputs
                .pop_front()
                .unwrap_or_else(|| Err(io::Error::other("unexpected command")))
        }
    }

    #[derive(Clone, Copy)]
    enum PhoneBehavior {
        Valid,
        WrongSession,
        Silent,
        NoConnect,
    }

    struct LoopbackRunner {
        behavior: PhoneBehavior,
        purpose: SessionPurpose,
        calls: Arc<Mutex<Vec<Vec<String>>>>,
        device_checks: usize,
        switch_device: bool,
        fail_cleanup: bool,
        fail_launch: bool,
        pending_port: Option<u16>,
        target: Option<String>,
    }

    impl LoopbackRunner {
        fn new(behavior: PhoneBehavior, purpose: SessionPurpose) -> Self {
            Self {
                behavior,
                purpose,
                calls: Arc::default(),
                device_checks: 0,
                switch_device: false,
                fail_cleanup: false,
                fail_launch: false,
                pending_port: None,
                target: None,
            }
        }
    }

    impl AdbRunner for LoopbackRunner {
        fn run(&mut self, args: &[&str]) -> io::Result<String> {
            self.calls
                .lock()
                .unwrap()
                .push(args.iter().map(|value| (*value).to_owned()).collect());
            if args == ["devices"] {
                self.device_checks += 1;
                let serial = if self.switch_device && self.device_checks > 1 {
                    "phone-b"
                } else {
                    "phone-a"
                };
                return Ok(format!("List of devices attached\n{serial}\tdevice\n"));
            }
            if args.len() == 4 && args[0] == "-s" && args[2] == "reverse" && args[3] == "--list" {
                return Ok(self
                    .target
                    .as_ref()
                    .map(|target| format!("UsbFfs tcp:47139 {target}\n"))
                    .unwrap_or_default());
            }
            if args.len() == 6 && args[2..5] == ["reverse", "--no-rebind", "tcp:47139"] {
                self.target = Some(args[5].to_owned());
                let port = args[5]
                    .strip_prefix("tcp:")
                    .unwrap()
                    .parse::<u16>()
                    .unwrap();
                if self.purpose == SessionPurpose::Unwrap {
                    self.pending_port = Some(port);
                } else if !matches!(self.behavior, PhoneBehavior::NoConnect) {
                    let behavior = self.behavior;
                    thread::spawn(move || emulate_phone(port, behavior));
                }
                return Ok(String::new());
            }
            if args
                == [
                    "-s",
                    "phone-a",
                    "shell",
                    "am",
                    "start",
                    "-W",
                    "-a",
                    ANDROID_UNWRAP_ACTION,
                    "-n",
                    ANDROID_MAIN_COMPONENT,
                ]
            {
                if self.fail_launch {
                    return Err(io::Error::other("fixed app launch failed"));
                }
                if !matches!(self.behavior, PhoneBehavior::NoConnect) {
                    let port = self.pending_port.take().unwrap();
                    let behavior = self.behavior;
                    thread::spawn(move || emulate_phone(port, behavior));
                }
                return Ok(String::new());
            }
            if args == ["-s", "phone-a", "reverse", "--remove", "tcp:47139"] {
                if self.fail_cleanup {
                    return Err(io::Error::other("synthetic cleanup failure"));
                }
                self.target = None;
                return Ok(String::new());
            }
            Err(io::Error::other("unexpected ADB command"))
        }
    }

    fn emulate_phone(port: u16, behavior: PhoneBehavior) {
        let mut stream = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).unwrap();
        if matches!(behavior, PhoneBehavior::Silent) {
            thread::sleep(Duration::from_millis(100));
            return;
        }
        let mut header = [0_u8; 28];
        stream.read_exact(&mut header).unwrap();
        let length = u32::from_be_bytes(header[24..].try_into().unwrap()) as usize;
        let mut request = vec![0_u8; length];
        stream.read_exact(&mut request).unwrap();
        header[7] = 2;
        if matches!(behavior, PhoneBehavior::WrongSession) {
            header[8] ^= 1;
        }
        let response = b"phone response";
        header[24..].copy_from_slice(&u32::try_from(response.len()).unwrap().to_be_bytes());
        stream.write_all(&header).unwrap();
        stream.write_all(response).unwrap();
        stream.flush().unwrap();
        thread::sleep(Duration::from_millis(50));
        request.fill(0);
    }

    fn removal_count(calls: &Arc<Mutex<Vec<Vec<String>>>>) -> usize {
        calls
            .lock()
            .unwrap()
            .iter()
            .filter(|args| args.as_slice() == ["-s", "phone-a", "reverse", "--remove", "tcp:47139"])
            .count()
    }

    #[test]
    fn valid_usb_response_is_withheld_on_post_exchange_failures() {
        for (switched, cleanup, expected) in [
            (true, false, AdbExchangeError::DeviceCheck),
            (false, true, AdbExchangeError::Cleanup),
            (true, true, AdbExchangeError::Cleanup),
        ] {
            let runner = LoopbackRunner::new(PhoneBehavior::Valid, SessionPurpose::Unwrap);
            let mut session = AdbReverseSession::connect(
                runner,
                Some("phone-a"),
                SessionPurpose::Unwrap,
                Duration::from_secs(1),
                Duration::from_secs(1),
                TransportLimits::default(),
                &mut rand_core::OsRng,
            )
            .unwrap();
            session.runner.switch_device = switched;
            session.runner.fail_cleanup = cleanup;
            assert_eq!(
                session
                    .exchange_checked(SessionPurpose::Unwrap, b"desktop request")
                    .unwrap_err(),
                expected
            );
            assert_eq!(removal_count(&session.runner.calls), 1);
            assert_eq!(
                session
                    .exchange(SessionPurpose::Unwrap, b"again")
                    .unwrap_err(),
                TransportError::SessionClosed
            );
        }
    }

    #[test]
    fn early_cleanup_failure_takes_priority_over_launch_timeout_and_device_errors() {
        for (behavior, launch, switch) in [
            (PhoneBehavior::Valid, true, false),
            (PhoneBehavior::NoConnect, false, false),
            (PhoneBehavior::Silent, false, true),
        ] {
            let mut runner = LoopbackRunner::new(behavior, SessionPurpose::Unwrap);
            runner.fail_cleanup = true;
            runner.fail_launch = launch;
            runner.switch_device = switch;
            let calls = Arc::clone(&runner.calls);
            let result = AdbReverseSession::connect(
                runner,
                Some("phone-a"),
                SessionPurpose::Unwrap,
                if matches!(behavior, PhoneBehavior::NoConnect) {
                    Duration::from_millis(20)
                } else {
                    Duration::from_secs(1)
                },
                Duration::from_secs(1),
                TransportLimits::default(),
                &mut rand_core::OsRng,
            );
            assert_eq!(result.err(), Some(AdbError::Cleanup));
            assert_eq!(removal_count(&calls), 1);
        }
    }

    #[test]
    fn drop_rechecks_after_uncertain_deletion_and_preserves_a_replacement() {
        for replacement in [None, Some("tcp:1".to_owned())] {
            let runner = LoopbackRunner::new(PhoneBehavior::Valid, SessionPurpose::Unwrap);
            let calls = Arc::clone(&runner.calls);
            let mut session = AdbReverseSession::connect(
                runner,
                Some("phone-a"),
                SessionPurpose::Unwrap,
                Duration::from_secs(1),
                Duration::from_secs(1),
                TransportLimits::default(),
                &mut rand_core::OsRng,
            )
            .unwrap();
            session.runner.fail_cleanup = true;
            assert_eq!(
                session
                    .exchange_checked(SessionPurpose::Unwrap, b"request")
                    .unwrap_err(),
                AdbExchangeError::Cleanup
            );
            session.runner.fail_cleanup = false;
            session.runner.target = replacement;
            drop(session);
            assert_eq!(removal_count(&calls), 1);
            assert_eq!(calls.lock().unwrap().last().unwrap()[3], "--list");
        }
    }

    #[test]
    fn loopback_exchange_succeeds_and_removes_exact_rule() {
        let runner = LoopbackRunner::new(PhoneBehavior::Valid, SessionPurpose::Pairing);
        let calls = Arc::clone(&runner.calls);
        let mut session = AdbReverseSession::connect(
            runner,
            Some("phone-a"),
            SessionPurpose::Pairing,
            Duration::from_secs(1),
            Duration::from_secs(1),
            TransportLimits::default(),
            &mut rand_core::OsRng,
        )
        .unwrap_or_else(|error| panic!("{error:?}: {:?}", calls.lock().unwrap()));
        let response = session
            .exchange(SessionPurpose::Pairing, b"desktop request")
            .unwrap_or_else(|error| panic!("{error:?}: {:?}", calls.lock().unwrap()));
        assert_eq!(response.as_slice(), b"phone response");
        assert_eq!(removal_count(&calls), 1);
        assert!(
            calls
                .lock()
                .unwrap()
                .iter()
                .all(|args| { args.get(2).is_none_or(|value| value != "shell") })
        );
    }

    #[test]
    fn unwrap_launches_only_the_fixed_payload_free_action_after_reverse_creation() {
        let runner = LoopbackRunner::new(PhoneBehavior::Valid, SessionPurpose::Unwrap);
        let calls = Arc::clone(&runner.calls);
        let mut session = AdbReverseSession::connect(
            runner,
            Some("phone-a"),
            SessionPurpose::Unwrap,
            Duration::from_secs(1),
            Duration::from_secs(1),
            TransportLimits::default(),
            &mut rand_core::OsRng,
        )
        .unwrap_or_else(|error| panic!("{error:?}: {:?}", calls.lock().unwrap()));
        let response = session
            .exchange(SessionPurpose::Unwrap, b"sensitive request bytes")
            .unwrap();
        assert_eq!(response.as_slice(), b"phone response");

        let calls = calls.lock().unwrap();
        let reverse_index = calls
            .iter()
            .position(|args| {
                args.len() == 6 && args[2..5] == ["reverse", "--no-rebind", "tcp:47139"]
            })
            .unwrap();
        let launch_index = calls
            .iter()
            .position(|args| {
                args.first().is_some_and(|value| value == "-s")
                    && args.get(2).is_some_and(|value| value == "shell")
            })
            .unwrap();
        assert!(reverse_index < launch_index);
        assert_eq!(
            calls[launch_index],
            [
                "-s",
                "phone-a",
                "shell",
                "am",
                "start",
                "-W",
                "-a",
                ANDROID_UNWRAP_ACTION,
                "-n",
                ANDROID_MAIN_COMPONENT,
            ],
        );
        assert!(calls.iter().flatten().all(|arg| !arg.contains("sensitive")));
        drop(calls);
        assert_eq!(removal_count(&session.runner.calls), 1);
    }

    #[test]
    fn fixed_app_launch_failure_removes_the_exact_rule_without_connecting() {
        let mut runner = LoopbackRunner::new(PhoneBehavior::Valid, SessionPurpose::Unwrap);
        runner.fail_launch = true;
        let calls = Arc::clone(&runner.calls);
        assert_eq!(
            AdbReverseSession::connect(
                runner,
                Some("phone-a"),
                SessionPurpose::Unwrap,
                Duration::from_secs(1),
                Duration::from_secs(1),
                TransportLimits::default(),
                &mut rand_core::OsRng,
            )
            .err()
            .unwrap(),
            AdbError::AppLaunch,
        );
        assert_eq!(removal_count(&calls), 1);
    }

    #[test]
    fn loopback_wrong_session_and_silent_phone_fail_and_cleanup() {
        for (behavior, timeout) in [
            (PhoneBehavior::WrongSession, Duration::from_secs(1)),
            (PhoneBehavior::Silent, Duration::from_millis(20)),
        ] {
            let runner = LoopbackRunner::new(behavior, SessionPurpose::Pairing);
            let calls = Arc::clone(&runner.calls);
            let mut session = AdbReverseSession::connect(
                runner,
                Some("phone-a"),
                SessionPurpose::Pairing,
                Duration::from_secs(1),
                timeout,
                TransportLimits::default(),
                &mut rand_core::OsRng,
            )
            .unwrap();
            assert!(
                session
                    .exchange(SessionPurpose::Pairing, b"desktop request")
                    .is_err()
            );
            assert_eq!(removal_count(&calls), 1);
        }
    }

    #[test]
    fn loopback_cancellation_removes_exact_rule() {
        let runner = LoopbackRunner::new(PhoneBehavior::Silent, SessionPurpose::Pairing);
        let calls = Arc::clone(&runner.calls);
        let mut session = AdbReverseSession::connect(
            runner,
            Some("phone-a"),
            SessionPurpose::Pairing,
            Duration::from_secs(1),
            Duration::from_secs(1),
            TransportLimits::default(),
            &mut rand_core::OsRng,
        )
        .unwrap();
        session.cancel();
        assert_eq!(removal_count(&calls), 1);
    }

    #[test]
    fn connection_timeout_and_mid_session_device_switch_cleanup() {
        let runner = LoopbackRunner::new(PhoneBehavior::NoConnect, SessionPurpose::Pairing);
        let calls = Arc::clone(&runner.calls);
        assert_eq!(
            AdbReverseSession::connect(
                runner,
                Some("phone-a"),
                SessionPurpose::Pairing,
                Duration::from_millis(20),
                Duration::from_secs(1),
                TransportLimits::default(),
                &mut rand_core::OsRng,
            )
            .err()
            .unwrap(),
            AdbError::ConnectionTimeout
        );
        assert_eq!(removal_count(&calls), 1);

        let mut runner = LoopbackRunner::new(PhoneBehavior::Silent, SessionPurpose::Pairing);
        runner.switch_device = true;
        let calls = Arc::clone(&runner.calls);
        assert_eq!(
            AdbReverseSession::connect(
                runner,
                Some("phone-a"),
                SessionPurpose::Pairing,
                Duration::from_secs(1),
                Duration::from_secs(1),
                TransportLimits::default(),
                &mut rand_core::OsRng,
            )
            .err()
            .unwrap(),
            AdbError::DeviceUnavailable
        );
        assert_eq!(removal_count(&calls), 1);
    }

    #[test]
    fn selects_only_online_device_and_requires_choice_for_multiple() {
        let mut one = FakeRunner::with("List of devices attached\nphone-a\tdevice\n");
        assert_eq!(select_device(&mut one, None).unwrap(), "phone-a");

        let mut many = FakeRunner::with(
            "List of devices attached\nphone-a\tdevice\nphone-b\toffline\nphone-c\tunauthorized\n",
        );
        assert_eq!(
            select_device(&mut many, None),
            Err(AdbError::DeviceSelectionRequired)
        );
    }

    #[test]
    fn preflight_pins_one_device_and_checks_the_fixed_rule_without_creating_it() {
        let mut runner = FakeRunner {
            outputs: VecDeque::from([
                Ok("List of devices attached\nphone-a\tdevice\n".to_owned()),
                Ok(String::new()),
            ]),
            ..FakeRunner::default()
        };
        let calls = Arc::clone(&runner.calls);
        assert_eq!(preflight_device(&mut runner, None).unwrap(), "phone-a");
        assert_eq!(
            calls.lock().unwrap().as_slice(),
            &[vec!["devices"], vec!["-s", "phone-a", "reverse", "--list"],]
        );
    }

    #[test]
    fn explicit_selection_fails_closed_for_offline_missing_and_malformed_serials() {
        for serial in ["phone-b", "missing", "bad serial", ""] {
            let mut runner =
                FakeRunner::with("List of devices attached\nphone-a\tdevice\nphone-b\toffline\n");
            assert_eq!(
                select_device(&mut runner, Some(serial)),
                Err(AdbError::DeviceUnavailable)
            );
        }
    }

    #[test]
    fn rejects_malformed_device_output_and_existing_exact_rule() {
        let mut malformed = FakeRunner::with("daemon chatter\nphone-a device\n");
        assert_eq!(list_devices(&mut malformed), Err(AdbError::Unavailable));

        for output in [
            "phone-a tcp:47139 tcp:50321\n",
            "UsbFfs tcp:47139 tcp:50321\n",
        ] {
            let mut rules = FakeRunner::with(output);
            assert_eq!(
                reject_existing_rule(&mut rules, "phone-a", "tcp:47139"),
                Err(AdbError::ReverseRuleExists)
            );
        }

        let mut malformed_rules = FakeRunner::with("UsbFfs tcp:47139\n");
        assert_eq!(
            reject_existing_rule(&mut malformed_rules, "phone-a", "tcp:47139"),
            Err(AdbError::Unavailable)
        );
    }

    #[test]
    fn does_not_confuse_another_reverse_port() {
        let mut rules = FakeRunner::with("UsbFfs tcp:47140 tcp:50322\n");
        reject_existing_rule(&mut rules, "phone-a", "tcp:47139").unwrap();
    }

    const OWN: &str = "UsbFfs tcp:47139 tcp:50321\n";
    const OTHER: &str = "UsbFfs tcp:47139 tcp:50322\n";

    #[test]
    fn cleanup_refuses_ambiguous_malformed_or_replaced_rules() {
        for output in [
            format!("{OWN}{OTHER}"),
            format!("{OWN}invalid"),
            OTHER.to_owned(),
        ] {
            let mut runner = FakeRunner::with(&output);
            assert!(remove_reverse_rule(&mut runner, "phone-a", "tcp:50321").is_err());
            assert_eq!(removal_count(&runner.calls), 0);
        }
    }

    #[test]
    fn cleanup_guard_removes_on_parent_eof() {
        let mut runner = FakeRunner::with(OWN);
        runner.outputs.push_back(Ok(String::new()));
        let calls = Arc::clone(&runner.calls);
        cleanup_guard_from_reader(&50321u16.to_be_bytes()[..], runner, "phone-a").unwrap();
        assert_eq!(removal_count(&calls), 1);
    }

    #[test]
    fn cleanup_guard_rechecks_target_after_each_transient_adb_failure() {
        for (next, count) in [(OWN, 2), (OTHER, 1), ("", 1)] {
            let mut runner = FakeRunner::with(OWN);
            runner.outputs.extend([
                Err(io::Error::other("uncertain removal")),
                Ok(next.to_owned()),
                Ok(String::new()),
            ]);
            remove_reverse_rule_after_parent_exit(
                &mut runner,
                "phone-a",
                "tcp:50321",
                Duration::from_secs(1),
                Duration::ZERO,
            )
            .unwrap();
            assert_eq!(removal_count(&runner.calls), count);
            assert_eq!(runner.calls.lock().unwrap()[2][3], "--list");
        }
    }

    #[test]
    fn cleanup_guard_bounds_permanent_adb_failure() {
        let mut runner = FakeRunner::default();
        assert!(
            remove_reverse_rule_after_parent_exit(
                &mut runner,
                "phone-a",
                "tcp:50321",
                Duration::ZERO,
                Duration::ZERO,
            )
            .is_err()
        );
        assert_eq!(runner.calls.lock().unwrap().len(), 1);
        assert_eq!(removal_count(&runner.calls), 0);
    }

    #[test]
    fn cleanup_guard_disarm_does_not_touch_adb() {
        let runner = FakeRunner::default();
        let calls = Arc::clone(&runner.calls);
        let mut input = 50321u16.to_be_bytes().to_vec();
        input.push(b'D');
        cleanup_guard_from_reader(&input[..], runner, "phone-a").unwrap();
        assert!(calls.lock().unwrap().is_empty());
    }

    #[test]
    fn cleanup_guard_rejects_missing_or_invalid_target_and_malformed_serial() {
        for (input, serial) in [
            (&[][..], "phone-a"),
            (&[1][..], "phone-a"),
            (&[0, 0][..], "phone-a"),
            (&[1, 2, b'X'][..], "phone-a"),
            (&[1, 2][..], "bad serial"),
        ] {
            let runner = FakeRunner::default();
            let calls = Arc::clone(&runner.calls);
            assert!(cleanup_guard_from_reader(input, runner, serial).is_err());
            assert!(calls.lock().unwrap().is_empty());
        }
    }

    #[cfg(windows)]
    #[test]
    fn cleanup_guard_breaks_away_from_client_job() {
        use windows_sys::Win32::System::Threading::CREATE_BREAKAWAY_FROM_JOB;

        assert_ne!(
            cleanup_guard_creation_flags() & CREATE_BREAKAWAY_FROM_JOB,
            0
        );
    }

    #[cfg(unix)]
    #[test]
    fn cleanup_guard_process_uses_an_independent_process_group() {
        let mut command = Command::new("sh");
        command
            .args(["-c", "cat >/dev/null"])
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        isolate_cleanup_guard(&mut command);
        let mut child = command.spawn().unwrap();
        let child_id = child.id().to_string();

        let output = Command::new("ps")
            .args(["-o", "pgid=", "-p", &child_id])
            .output()
            .unwrap();
        assert!(output.status.success());
        assert_eq!(String::from_utf8(output.stdout).unwrap().trim(), child_id);

        drop(child.stdin.take());
        assert!(child.wait().unwrap().success());
    }
}
