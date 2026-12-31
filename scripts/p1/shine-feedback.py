"""Exercise real age and Shine with a test-only identity and isolated configuration."""
import argparse
from base64 import b64encode
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

from offline_clients import SUFFIX, call, check_record, isolated, read_record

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


def check_observation(route, flag, name, result, record, file_created):
    check_record(record, route, flag, "fail")
    stderr = result.stderr
    hint = HINTS[route]
    # Only a completely suppressed diagnostic is a caller gap. A fragment,
    # wrong route or incomplete fixture exchange invalidates this observation.
    present = hint in stderr
    remainder = stderr.replace(hint, b"", 1)
    if (result.returncode != 1 or result.stdout or file_created
            or stderr.count(PROGRESS) != int(flag) or (name == "age" and not present)
            or any(part in remainder for part in FRAGMENTS)
            or any(line.rstrip().endswith(SHORT_PREFIXES) for line in remainder.splitlines())):
        sys.exit(f"Invalid observation ({route}, messages={flag}, {name}).")
    return present


def check_result(route, flag, name, mode, result, record, dependent, fallback, target_exists):
    if fallback or dependent != (b"called" if name == "file" and mode == "success" else b""):
        sys.exit(f"Unexpected command count ({route}, messages={flag}, {name}, {mode}).")
    if mode == "fail":
        return check_observation(route, flag, name, result, record, target_exists)
    check_record(record, route, flag, mode)
    if (result.returncode != 0 or result.stdout != SAMPLES[name] or target_exists
            or result.stderr.count(PROGRESS) != int(flag)
            or any(part in result.stderr for part in FRAGMENTS)):
        sys.exit(f"Invalid success ({route}, messages={flag}, {name}).")
    return True


SAMPLES = {"age": b"synthetic", "text": b"synthetic", "file": bytes(range(256)),
           "hybrid": b"synthetic hybrid"}


def check_gap(version, flag, name):
    if version.split()[:2] != [b"shine", b"2.14.2"] or flag != "0" or name not in ("file", "hybrid"):
        sys.exit("Unexpected missing retry hint.")


def measure(root, shine_binary, age_binary):
    fixture, identity, env = isolated(root)
    tools = root / "bin"
    age = tools / ("age" + SUFFIX)
    shutil.copy2(age_binary, age)
    # Windows subprocess lookup can prefer the parent executable directory to PATH.
    shine = tools / ("shine" + SUFFIX)
    shutil.copy2(shine_binary, shine)
    for name in ("gpg", "gpg2", "p1-dependent"):
        shutil.copy2(fixture, tools / (name + SUFFIX))
    env.update(P1_AGE=str(age))
    state = root / "state"
    state.mkdir()

    def checked(command, data=b""):
        result = call(root, env, command, data)
        result.check_returncode()
        return result.stdout

    version = checked([shine, "--version"])
    recipient = checked([fixture, "tagged"]).decode("ascii")
    data = checked([age, "-e", "-r", recipient], SAMPLES["age"])
    cipher = "age:" + b64encode(data).decode("ascii")
    hybrid = checked([fixture, "hybrid"]).decode("ascii")
    (state / "config.toml").write_text(
        f'schema_version=2\nage_identity={json.dumps(identity.as_posix(), ensure_ascii=False)}\n'
        f"hybrid_decrypt_backend='age'\n[env]\nDEMO='{cipher}'\nHYBRID='{hybrid}'\n", encoding="utf-8")
    (root / "shine.workspace.toml").write_text(
        "version=3\n[env]\ndefault_mode='test'\nmodes=['test']\n[[file_groups.demo.files]]\n"
        "source='.secrets/{mode}/fixture.enc'\ntarget='fixture.out'\n", encoding="utf-8")
    file = root / ".secrets/test/fixture.enc"
    file.parent.mkdir(parents=True)
    file_data = checked([age, "-e", "-r", recipient], SAMPLES["file"])
    file.write_text("age:" + b64encode(file_data).decode("ascii"), encoding="ascii")
    cases = {
        "age": [age, "-d", "-i", identity],
        "text": [shine, "env", "secret", "decrypt", "DEMO"],
        "file": [shine, "env", "run", "--file-group", "demo", "--", tools / ("p1-dependent" + SUFFIX)],
        "hybrid": [shine, "env", "secret", "decrypt", "HYBRID"],
    }
    missing = []
    for route in ("wifi", "adb"):
        for flag in ("0", "1"):
            env.update(AGE_PLUGIN_PHONE_TRANSPORT=route, AGE_PLUGIN_PHONE_MESSAGES=flag)
            for name, command in cases.items():
                for phase, mode in (("initial", "success"), ("failure", "fail"), ("retry", "success")):
                    prefix = f"{route}-{flag}-{name}-{phase}"
                    record, dependent, fallback = (root / f"{prefix}.{kind}"
                                                   for kind in ("plugin", "dependent", "fallback"))
                    for marker in (record, dependent, fallback):
                        marker.touch(exist_ok=False)
                    env.update(FIXTURE_RECORD=str(record), P1_DEPENDENT=str(dependent),
                               P1_FALLBACK=str(fallback), P1_MODE=mode, P1_HINT=HINTS[route].decode())
                    target = root / "fixture.out"
                    if os.path.lexists(target):
                        sys.exit("Stale file-group output.")
                    result = call(root, env, command, data if name == "age" else b"")
                    if not check_result(route, flag, name, mode, result, read_record(record),
                                        dependent.read_bytes(), fallback.read_bytes(), os.path.lexists(target)):
                        check_gap(version, flag, name)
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
        sys.exit("Caller fixture failed. Check age, Shine and Cargo.")
    print("16 cases passed output, progress and invocation checks for success, failure and explicit retry.")
    for gap in gaps:
        print("Missing retry hint for", gap)
    sys.exit(3 if gaps else 0)
