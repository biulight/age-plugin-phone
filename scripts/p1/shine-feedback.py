"""Offline caller check with real age and Shine and a disposable failing identity-v1 fixture."""
import argparse
from base64 import b64encode
import json
import os
from pathlib import Path
import shutil
import struct
import subprocess
import sys
import tempfile
import textwrap
import time

ROOT = Path(__file__).resolve().parents[2]
PROGRESS = b"Synthetic phone progress"
HINTS = {
    "wifi": (b"no complete phone response received over Wi-Fi. Check the last request on the phone "
             b"and start a new decryption when listening resumes."),
    "adb": (b"no complete phone response received over Developer USB. Check the last request on the "
            b"phone and the USB connection, then start a new decryption."),
}
# Keep middle fragments longer than the generic " decryption " in Shine's
# own file error. Recognize shorter prefixes at a line cutoff as well.
FRAGMENTS = {b"Wi-Fi", b"Developer USB", b"no compl"}
SHORT_PREFIXES = tuple({hint[:n] for hint in HINTS.values() for n in range(4, 8)})
for hint in HINTS.values():
    FRAGMENTS.update(hint[i:i + 16] for i in range(len(hint) - 15))

# A native test executable also works with age's Windows plugin lookup. Discard
# all input and emit only fixed diagnostics, never a file key or a response.
FIXTURE = r'''
use std::io::{self, BufRead, Write};
fn main() {
    let mut record = std::fs::OpenOptions::new().append(true)
        .open(std::env::var_os("FIXTURE_RECORD").unwrap()).unwrap();
    // Some clients terminate the plugin process immediately after ACKing
    // an error. Let the reader drain the inherited pipe and record that ACK.
    if std::env::args().nth(1).as_deref() != Some("worker") {
        record.write_all(b"start ").unwrap();
        drop(record);
        let status = std::process::Command::new(std::env::current_exe().unwrap())
            .arg("worker").status().unwrap();
        std::process::exit(status.code().unwrap_or(2));
    }
    let route = std::env::var("AGE_PLUGIN_PHONE_TRANSPORT").unwrap();
    let flag = std::env::var("AGE_PLUGIN_PHONE_MESSAGES").unwrap();
    let error = match route.as_str() {
        "wifi" => WIFI,
        "adb" => USB,
        _ => std::process::exit(2),
    };
    let mut lines = io::stdin().lock().lines();
    if !lines.any(|s| matches!(s.as_deref(), Ok("-> done"))) { std::process::exit(2); }
    if !matches!(lines.next(), Some(Ok(line)) if line.is_empty()) { std::process::exit(2); }
    let mut send = |frame: &str| {
        print!("{frame}");
        io::stdout().flush().unwrap();
        for expected in ["-> ok", ""] {
            if !matches!(lines.next(), Some(Ok(line)) if line == expected) {
                std::process::exit(2);
            }
        }
    };
    match flag.as_str() {
        "1" => send(PROGRESS),
        "0" => (),
        _ => std::process::exit(2),
    }
    send(error);
    // The client can already have closed the pipe after the final ACK.
    if let Err(error) = io::stdout().write_all(b"-> done\n\n") {
        if error.kind() != io::ErrorKind::BrokenPipe { std::process::exit(2); }
    }
    record.write_all(format!("{route} {flag} acked\n").as_bytes()).unwrap();
}
'''


def encode(data):
    return b64encode(data).decode("ascii")


def build_fixture(directory, suffix):
    source = directory / "fixture.rs"
    constants = []
    for name, command, message in [
        ("PROGRESS", "msg", PROGRESS),
        ("WIFI", "error stanza 0 0", HINTS["wifi"]),
        ("USB", "error stanza 0 0", HINTS["adb"]),
    ]:
        body = encode(message).rstrip("=")
        frame = f"-> {command}\n" + "\n".join(textwrap.wrap(body, 64)) + "\n"
        if len(body) % 64 == 0:
            frame += "\n"
        constants.append(f"const {name}: &str = {json.dumps(frame)};\n")
    source.write_text("".join(constants) + FIXTURE, encoding="utf-8")
    subprocess.run(["rustc", "--edition=2021", source, "-o", directory / ("age-plugin-phone" + suffix)],
                   check=True, capture_output=True, timeout=60)


def read_record(path):
    # A caller can exit before the ACK reader is scheduled.
    deadline = time.monotonic() + 2
    while True:
        value = path.read_bytes()
        if value.endswith(b"\n") or time.monotonic() >= deadline:
            return value
        time.sleep(0.01)


def check_observation(route, flag, name, result, record, file_created):
    expected = f"start {route} {flag} acked\n".encode("ascii")
    stderr = result.stderr
    hint = HINTS[route]
    # Only a completely suppressed diagnostic is a caller gap. A fragment,
    # wrong route or incomplete fixture exchange invalidates this observation.
    present = hint in stderr
    remainder = stderr.replace(hint, b"", 1)
    if (result.returncode != 1 or result.stdout or file_created or record != expected
            or stderr.count(PROGRESS) != int(flag) or (name == "age" and not present)
            or any(part in remainder for part in FRAGMENTS)
            or any(line.rstrip().endswith(SHORT_PREFIXES) for line in remainder.splitlines())):
        sys.exit(f"Invalid observation ({route}, messages={flag}, {name}).")
    return present


def measure(root, shine, age_binary):
    suffix = ".exe" if os.name == "nt" else ""
    tools = root / "bin"
    tools.mkdir()
    age = tools / ("age" + suffix)
    shutil.copy2(age_binary, age)
    build_fixture(tools, suffix)
    state = root / "state"
    state.mkdir()
    identity = root / "stub.txt"
    shutil.copyfile(ROOT / "scripts/fixtures/acceptance-public-stub.txt", identity)
    env = {k: os.environ[k] for k in ("SYSTEMROOT", "WINDIR", "PATHEXT") if k in os.environ}
    env.update(HOME=str(root), USERPROFILE=str(root), PATH=str(tools), SHINE_CONFIG_DIR=str(state),
               TMPDIR=str(root), TEMP=str(root), TMP=str(root), NO_COLOR="1")

    def run(cmd, data=b""):
        return subprocess.run(cmd, cwd=root, input=data, env=env, capture_output=True, timeout=15)

    recipient = json.loads((ROOT / "crates/core/test-vectors/p256tag.json").read_bytes())["recipient"]
    encrypted = run([age, "-e", "-r", recipient], b"synthetic")
    encrypted.check_returncode()
    data = encrypted.stdout
    cipher = "age:" + encode(data)
    # Reach only the age wrapper. A decryption failure must stop before opening any data.
    header = bytes([1, 1]) + bytes(24) + struct.pack(">III", 1, len(data), 16)
    hybrid = "hybrid:" + encode(header + b"x" + data + bytes(16))
    (state / "config.toml").write_text(
        f'schema_version=2\nage_identity={json.dumps(identity.as_posix(), ensure_ascii=False)}\n'
        f"hybrid_decrypt_backend='age'\n[env]\nDEMO='{cipher}'\nHYBRID='{hybrid}'\n", encoding="utf-8")
    (root / "shine.workspace.toml").write_text(
        "version=3\n[env]\ndefault_mode='test'\nmodes=['test']\n[[file_groups.demo.files]]\n"
        "source='.secrets/{mode}/fixture.enc'\ntarget='fixture.out'\n", encoding="utf-8")
    file = root / ".secrets/test/fixture.enc"
    file.parent.mkdir(parents=True)
    file.write_text(cipher, encoding="ascii")
    cases = {
        "age": [age, "-d", "-i", identity],
        "text": [shine, "env", "secret", "decrypt", "DEMO"],
        "file": [shine, "env", "run", "--file-group", "demo", "--", age, "--version"],
        "hybrid": [shine, "env", "secret", "decrypt", "HYBRID"],
    }
    missing = []
    for route in ("wifi", "adb"):
        for flag in ("0", "1"):
            env.update(AGE_PLUGIN_PHONE_TRANSPORT=route, AGE_PLUGIN_PHONE_MESSAGES=flag)
            for name, command in cases.items():
                record = root / f"{route}-{flag}-{name}.calls"
                record.touch(exist_ok=False)
                env["FIXTURE_RECORD"] = str(record)
                result = run(command, data if name == "age" else b"")
                if not check_observation(route, flag, name, result, read_record(record),
                                         (root / "fixture.out").exists()):
                    missing.append(f"{route} messages={flag} {name}")
    return missing


class SafeParser(argparse.ArgumentParser):
    def error(self, message):
        self.exit(2, "Invalid arguments. Supply --shine and --age executable paths.\n")


if __name__ == "__main__":
    parser = SafeParser(description=__doc__, allow_abbrev=False)
    parser.add_argument("--shine", type=Path, required=True)
    parser.add_argument("--age", type=Path, required=True)
    args = parser.parse_args()
    try:
        with tempfile.TemporaryDirectory() as directory:
            gaps = measure(Path(directory).resolve(), args.shine.resolve(strict=True), args.age.resolve(strict=True))
    except (OSError, subprocess.SubprocessError, RuntimeError, KeyError, ValueError):
        sys.exit("Caller fixture failed. Check age, Shine and rustc.")
    print("16 single-attempt failures with empty stdout and expected progress visibility.")
    for gap in gaps:
        print("Missing retry hint for", gap)
    sys.exit(3 if gaps else 0)
