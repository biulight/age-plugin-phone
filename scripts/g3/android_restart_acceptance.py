"""Owner-operated Windows/Android restart acceptance on one frozen release candidate."""
import argparse
from contextlib import contextmanager
import hashlib
import io
import json
import os
from pathlib import Path
import re
import secrets
import select
import subprocess
import sys
import tempfile
import time
import zipfile

import ios_restart_replay as g3
from ios_restart_replay import ProbeFailure, file_hash, require, utc
import windows_probe_process as windows

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "release"))
import candidate
import evidence

PACKAGE = "io.github.biulight.age_plugin_phone"
REVIEW = "completed-awaiting-evidence-review"
OUTCOMES = {"cancel": "cancelled", "timeout": "timed_out", "disconnect": "connection_lost"}


def prepare_candidate(args, directory):
    # Trust the independent assemble summary, never a digest from inside the download.
    blob = args.candidate.read_bytes()
    require(evidence.digest(blob) == args.archive_sha256 and args.artifact_id > 0, "candidate-pin")
    with zipfile.ZipFile(io.BytesIO(blob)) as archive:
        data = archive.read(candidate.EVIDENCE)
        require(evidence.digest(data) == args.evidence_sha256, "evidence-pin")
        doc = evidence.read(data)
        ci = {k: v for k, v in doc["ci"].items() if k not in ("workflow", "full_ci")}
        expected = evidence.context(doc["version"], args.commit, args.run_id, args.attempt, ci)
        records = evidence.inventory(doc, expected)
        require(all(source["artifact_id"] != args.artifact_id for source in doc["sources"].values()),
                "frozen-source-id-collision")
        android = doc["sources"]["android"]
        require(android["signer_certificate_sha256"] == candidate.ANDROID_SIGNER, "android-signer")
        evidence.check_frozen(blob, records, doc)
        layout = candidate.payloads(doc["version"])
        args.plugin = directory / candidate.EXE
        with zipfile.ZipFile(io.BytesIO(archive.read(layout["windows"][0]))) as windows:
            with args.plugin.open("xb") as output:
                output.write(windows.read(candidate.EXE))
    return dict(expected, owner_artifact_id=args.artifact_id, archive_sha256=args.archive_sha256,
                evidence_sha256=evidence.digest(data), android=android, windows=doc["sources"]["windows"],
                apk_sha256=records[layout["android"][0]]["sha256"])


def adb(args, *command):
    result = subprocess.run([args.adb, "-s", args.device, *command], timeout=15,
                            stdin=subprocess.DEVNULL, capture_output=True)
    if command == ("shell", "pidof", PACKAGE) and result.returncode == 1 and not (
            result.stdout.strip() or result.stderr.strip()):
        return None
    require(result.returncode == 0 and not result.stderr.strip(), "adb-query-failed")
    return result.stdout.decode("ascii").strip()


def process(args):
    value = adb(args, "shell", "pidof", PACKAGE)
    if value is None:
        return None
    require(re.fullmatch("[1-9][0-9]*", value), "ambiguous-process")
    return int(value)


def check_install(args, record):
    require(adb(args, "get-serialno") == args.device and not adb(args, "reverse", "--list"),
            "device-or-reverse")
    match = re.fullmatch(r"package:(/data/app/[a-zA-Z0-9_./=+~-]+/base\.apk)",
                         adb(args, "shell", "pm", "path", PACKAGE))
    require(match, "single-installed-apk-required")
    path = match[1]
    require(adb(args, "shell", "sha256sum", path).split() == [record["apk_sha256"], path],
            "installed-apk-mismatch")
    count = adb(args, "shell", "settings", "get", "global", "boot_count")
    require(re.fullmatch("[0-9]+", count), "missing-boot-count")
    return int(count)


def phone_route(args):
    routes = adb(args, "shell", "ip", "-4", "route", "show")
    addresses = set()
    for line in routes.splitlines():
        if re.search(r"(?:^|\s)dev\s+wlan0(?=\s|$)", line):
            match = re.search(r"(?:^|\s)src\s+(\S+)", line)
            if match:
                addresses.add(g3.ipv4(match[1]))
    require(len(addresses) == 1 and args.local not in addresses, "ambiguous-wifi-route")
    return addresses.pop()


def observe(report, label, instruction, *, code=None):
    import msvcrt
    require(not msvcrt.kbhit(), "unexpected-queued-input")
    prompt = "Type the 10 hex digits then Enter." if code else "Type YES then Enter to confirm."
    print(instruction, prompt, file=sys.stderr, flush=True)
    end = time.monotonic() + (20 if code else 75)
    entered = ""
    for _ in range(11 if code else 4):
        while not msvcrt.kbhit():
            require(time.monotonic() < end, "observation-timeout")
            time.sleep(0.05)
        require(time.monotonic() < end, "observation-timeout")
        char = msvcrt.getwch()
        if char == "\r":
            break
        entered += char
    else:
        raise ProbeFailure("observation-missing")
    if code:
        require(entered.lower() == code, "replay-observation-mismatch")
    else:
        require(entered == "YES", "observation-missing")
    report["observations"][label] = utc()


def environment(args):
    # Only the checked EXE is in the temporary search directory. No fallback plugin.
    require(os.pathsep not in str(args.plugin.parent), "ambiguous-plugin-path")
    env = {k: v for k, v in os.environ.items() if not k.upper().startswith("AGE_PLUGIN_PHONE_")}
    env.update(PATH=str(args.plugin.parent), PATHEXT=".EXE", NoDefaultCurrentDirectoryInExePath="1",
               AGE_PLUGIN_PHONE_CONFIG_DIR=str(args.config_dir))
    return env


def synthetic_input(args):
    def run(command, data=b""):
        return subprocess.run(command, input=data, cwd=args.plugin.parent, env=environment(args),
                              capture_output=True, check=True, timeout=15).stdout

    public = run([args.plugin, "recipients", "--identity", args.identity, "--recipient-type", "phone"])
    recipient = public.decode("ascii").strip()
    require(re.fullmatch("age1phone1[0-9a-z]+", recipient), "phone-stub-required")
    data = secrets.token_bytes(32)
    with windows.managed_process([args.age, "-e", "-r", recipient], data=data,
                                 cwd=args.plugin.parent, env=environment(args),
                                 stdout=subprocess.PIPE, stderr=subprocess.DEVNULL) as child:
        ciphertext, _ = child.communicate(timeout=15)
        require(child.returncode == 0, "synthetic-encryption-failed")
    require(0 < len(ciphertext) <= g3.LIMIT, "invalid-synthetic-ciphertext")
    args.ciphertext = args.plugin.parent / "synthetic.age"
    args.ciphertext.write_bytes(ciphertext)
    return evidence.digest(data)


@contextmanager
def decrypt(args, route):
    env = environment(args)
    env.update(AGE_PLUGIN_PHONE_TRANSPORT="wifi", AGE_PLUGIN_PHONE_WIFI_ADDRESS=f"{route}:{g3.PORT}")
    interrupted = route == args.local
    if interrupted:
        env["AGE_PLUGIN_PHONE_MESSAGES"] = "1"
    with windows.managed_process([args.age, "-d", "-i", args.identity, args.ciphertext],
                                 cwd=args.plugin.parent, env=env, stdout=subprocess.PIPE,
                                 stderr=subprocess.PIPE if interrupted else subprocess.DEVNULL) as child:
        yield child


def check_source(child, digest, diagnostics=None):
    # The candidate reports its full request fingerprint before connecting. Match
    # once before forwarding and again against the complete stream at child exit.
    if diagnostics is None:
        diagnostics = windows.peek_progress(child.stderr)
    match = re.search(rb"Request fingerprint: ([0-9a-f]{64})\r?\n", diagnostics)
    require(diagnostics.count(b"Request fingerprint:") == 1 and match and
            match[1] == digest.encode("ascii"), "plugin-fingerprint-mismatch")


def rejection_code(frame, session_id):
    digest = hashlib.sha256(b"age-plugin-phone/local-replay/v1\0")
    digest.update(session_id)
    digest.update(memoryview(frame)[28:])
    return digest.hexdigest()[:10]


def fresh(args, report, label):
    print(f"Check and approve only the fresh {label} request.", file=sys.stderr, flush=True)
    with decrypt(args, args.phone) as child:
        data, _ = child.communicate(timeout=95)
        require(child.returncode == 0 and evidence.digest(data) == args.digest, "fresh-output-mismatch")
    observe(report, label, "Confirm exactly one fresh native approval and no stale prompt or outcome.")


def interrupt(args, report, peer, expiry, deadline):
    start = time.monotonic()
    digest = report["request_digest"]
    observe(report, "prompt", f"Check the pending native prompt fingerprint {digest}. Do NOT approve.")
    report["phone_at_prompt"], deadline = check_window(args, expiry, deadline)
    require(not select.select([peer], [], [], 0)[0], "peer-ended-before-action")
    action = {
        "cancel": "Cancel on the native prompt.",
        "timeout": "Leave the prompt untouched until native verification times out.",
        "disconnect": "Disconnect phone Wi-Fi during verification, keeping the app in front. Leave Wi-Fi off.",
    }[args.case]
    if args.case == "disconnect":
        observe(report, "outcome", action + " Confirm dismissal and Wi-Fi connection loss.")
        addresses = adb(args, "shell", "ip", "-o", "-4", "addr", "show")
        require(adb(args, "shell", "settings", "get", "global", "wifi_on") == "0"
                and re.search(r"(?m)^\d+:\s+lo\s+inet\s+", addresses)
                and not re.search(r"(?m)^\d+:\s+wlan0(?:@\S+)?\s+inet\s+", addresses),
                "wifi-still-enabled")
        report["wifi_off_without_ipv4_utc"] = utc()
    else:
        print(action, file=sys.stderr, flush=True)
    try:
        limit = {"cancel": 25, "timeout": 70, "disconnect": 5}[args.case]
        report["original_peer"] = g3.expect_close(peer, min(limit, g3.remaining(expiry, deadline)))
    except TimeoutError:
        # A lost link can black-hole the ORIGINAL socket. Never allow this for a replay.
        if args.case != "disconnect":
            raise
        report["original_peer"] = "link-lost-no-bytes-observed"
    report["original_elapsed_seconds"] = round(time.monotonic() - start, 3)
    return deadline


def check_window(args, expiry, deadline):
    started = time.monotonic()
    phone_time = adb(args, "shell", "date", "+%s")
    require(re.fullmatch("[0-9]+", phone_time), "phone-clock-unavailable")
    now = int(phone_time)
    require(0 < expiry - now <= 300 and abs(now - time.time()) <= 5, "phone-expiry-or-clock")
    # Charge the entire ADB round trip and the phone clock's one-second resolution.
    deadline = min(deadline, started + (expiry - now) - 1)
    g3.remaining(expiry, deadline)
    return now, deadline


def same_process(args, pid):
    require(process(args) == pid and phone_route(args) == args.phone, "process-or-route-changed")


def restart(args, report, old):
    require(process(args) == old, "process-changed-before-stop")
    observe(report, "stop", "Force stop only the selected app in Settings. Do not clear data or reboot.")
    require(process(args) is None, "old-process-still-running")
    report["process_absent_utc"] = utc()
    observe(report, "reopen", "Restore Wi-Fi. Reopen the same app with foreground Wi-Fi ready.")
    new = process(args)
    require(new and new != old, "restart-not-established")
    report["new_pid"] = new
    require(check_install(args, report["candidate"]) == report["boot_count"], "device-rebooted")
    return new


def campaign(args, report):
    args.phone = phone_route(args)
    report["boot_count"] = check_install(args, report["candidate"])
    old = report["old_pid"] = process(args)
    require(old, "app-not-running")
    args.digest = synthetic_input(args)
    fresh(args, report, "baseline")
    same_process(args, old)

    def finish(peer, expiry, deadline):
        return interrupt(args, report, peer, expiry, deadline)

    with g3.interrupted_request(args, report, decrypt, finish, check_source=check_source) as (frame, expiry, deadline):
        report["original_failed_without_output_utc"] = utc()
        if args.case != "disconnect":
            observe(report, "outcome", f"Confirm dismissal and last Wi-Fi outcome {OUTCOMES[args.case]}.")
        new = restart(args, report, old)
        report["replays"] = []
        previous = report["phone_at_prompt"]
        for fresh_id in (False, True):
            mode = "fresh" if fresh_id else "identical"
            observe(report, "watch_" + mode, "Confirm foreground Wi-Fi ready. Watch for any new prompt.")
            same_process(args, new)
            before, deadline = check_window(args, expiry, deadline)
            require(before >= previous, "phone-clock-rollback")
            codes = []
            result = g3.replay(args.phone, frame, fresh_id, expiry, deadline,
                               delivery=lambda sid: codes.append(rejection_code(frame, sid)))
            after, deadline = check_window(args, expiry, deadline)
            require(after >= before, "phone-clock-rollback")
            previous = after
            report["replays"].append(dict(result, phone_before=before, phone_after=after))
            observe(report, "rejection_" + mode, "Read the new Wi-Fi replay rejection on the selected phone.",
                    code=codes.pop())
            same_process(args, new)
            observe(report, "no_prompt_" + mode,
                    "Confirm no prompt, no new last-request result and listener ready again.")
    same_process(args, new)
    fresh(args, report, "recovery")
    same_process(args, new)
    require(check_install(args, report["candidate"]) == report["boot_count"], "device-rebooted")


def inputs(args):
    return {key: file_hash(getattr(args, key)) for key in ("plugin", "identity", "age", "adb")}


def run(args, report):
    require(sys.stdin.isatty() and sys.platform == "win32", "windows-console-required")
    require(re.fullmatch("[a-zA-Z0-9._-]+", args.device) and args.config_dir.is_dir()
            and args.age.name.lower() == "age.exe" and args.adb.name.lower() == "adb.exe",
            "invalid-test-input")
    args.mode = "phone"
    with tempfile.TemporaryDirectory() as tmp:
        record = report["candidate"] = prepare_candidate(args, Path(tmp))
        report["tools"] = {name: file_hash(Path(module.__file__)) for name, module in
                           (("driver", sys.modules[__name__]), ("g3", g3), ("windows_process", windows),
                            ("candidate", candidate),
                            ("evidence", evidence))}
        report["inputs"] = inputs(args)
        require(report["inputs"]["plugin"] == record["windows"]["executable_sha256"], "exe-mismatch")
        observe(report, "binding", f"Check {record['version']} {record['commit']} {record['build']}. "
                f"Artifact {args.artifact_id}, evidence SHA-256 {record['evidence_sha256']}. "
                "Confirm the assemble summary, APK signature, USB device, full pairing fingerprints "
                "and isolated test LAN.")
        campaign(args, report)
        require(inputs(args) == report["inputs"], "inputs-changed")
    report["result"] = REVIEW


class ProbeParser(argparse.ArgumentParser):
    def error(self, message):
        # argparse's default includes the original value, sometimes the entire command.
        field = re.match(r"argument (--[a-z-]+):", message)
        name = field[1] if field and field[1] in self._option_string_actions else "arguments"
        self.exit(2, f"Invalid {name}. See --help.\n")


def main():
    parser = ProbeParser(description=__doc__, prog="android_restart_acceptance.py", allow_abbrev=False)
    for name in ("age", "adb", "candidate", "config-dir", "identity", "report"):
        parser.add_argument("--" + name, type=lambda p: Path(p).resolve(), required=True)
    parser.add_argument("--case", choices=OUTCOMES, required=True)
    parser.add_argument("--device", required=True)
    parser.add_argument("--local", type=g3.ipv4, required=True)
    parser.add_argument("--archive-sha256", required=True)
    parser.add_argument("--evidence-sha256", required=True)
    parser.add_argument("--commit", required=True)
    parser.add_argument("--run-id", type=int, required=True)
    parser.add_argument("--attempt", type=int, required=True)
    parser.add_argument("--artifact-id", type=int, required=True)
    try:
        args = parser.parse_args()
    except (OSError, RuntimeError):
        parser.error("path-resolution")
    report = dict(schema_version=2, case=args.case, expected_outcome=OUTCOMES[args.case],
                  package=PACKAGE, result="incomplete",
                  started_utc=utc(), observations={})
    try:
        output = args.report.open("x", encoding="utf-8")
    except OSError:
        print("Cannot create a new report.", file=sys.stderr)
        return 1
    with output:
        try:
            run(args, report)
        except (Exception, KeyboardInterrupt) as exc:
            report["result"] = "failed"
            report["reason"] = str(exc) if isinstance(exc, (ProbeFailure, candidate.Stop)) else type(exc).__name__
        report["finished_utc"] = utc()
        json.dump(report, output, indent=2)
        output.write("\n")
    print(report["result"], report.get("reason", ""), file=sys.stderr)
    return int(report["result"] != REVIEW)


if __name__ == "__main__":
    raise SystemExit(main())
