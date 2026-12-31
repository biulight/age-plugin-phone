"""Offline two-writer, two-reader test for one pinned age/rage client pair."""
import argparse
from io import BytesIO
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

from check_upgrade_file import inspect_sample
from offline_clients import SUFFIX, call, check_record, isolated, read_record

GROUPS = {
    "13": ("1.3.1", "0.12.1", "T1", "p256tag"),
    "14": ("1.4.0", "0.13.0", "T2", "p256tagv2"),
}


def verify_read(result, expected, wrong=False):
    if wrong:
        if result.returncode != 1 or result.stdout:
            sys.exit("Wrong identity did not fail with empty output.")
    elif result.returncode != 0 or result.stdout != expected:
        sys.exit("Client read failed or bytes differ.")


def measure(root, group, age, keygen, rage, plugin):
    age_version, rage_version, tag_row, tag = GROUPS[group]
    fixture, stub, env = isolated(root)
    # Isolate public encryption from the test identity and from offline recovery.
    public = root / "public"
    public.mkdir()
    shutil.copy2(plugin, public / ("age-plugin-phone" + SUFFIX))
    empty = root / "empty"
    empty.mkdir()
    offline = dict(env, PATH=str(empty))

    def checked(command, data=b"", directory=empty):
        result = call(root, dict(env, PATH=str(directory)), command, data)
        result.check_returncode()
        return result.stdout

    if (checked([age, "--version"]).strip() != f"v{age_version}".encode()
            or checked([rage, "--version"]).strip() != f"rage {rage_version}".encode()):
        sys.exit("Unexpected client version.")
    # Only a fresh classic recovery identity, passed by pipe.
    identity = checked([keygen, "-pq=false"])
    recovery = checked([keygen, "-y"], identity).decode("ascii").strip()
    clients = {"age": age, "rage": rage}
    for row, stanza, kind in [(f"P{group}", "phone-p256-v2", "paired"), (tag_row, tag, "tagged")]:
        recipient = checked([fixture, kind]).decode("ascii")
        for writer, encrypt in clients.items():
            sample = f"{row}-{writer}".encode() + bytes(range(256))
            data = checked([encrypt, "-e", "-r", recipient, "-r", recovery], sample,
                           public if kind == "paired" else empty)
            digest = inspect_sample(BytesIO(data), stanza)
            path = root / f"{row}-{writer}.age"
            path.write_bytes(data)
            for reader, decrypt in clients.items():
                for mode in ("success", "wrong"):
                    record = root / f"{row}-{writer}-{reader}-{mode}.calls"
                    record.touch(exist_ok=False)
                    current = dict(env, FIXTURE_RECORD=str(record), P1_MODE=mode,
                                   AGE_PLUGIN_PHONE_TRANSPORT="wifi", AGE_PLUGIN_PHONE_MESSAGES="0")
                    with path.open("rb") as stream:
                        inspect_sample(stream, stanza, digest)
                    result = call(root, current, [decrypt, "-d", "-i", stub, path])
                    check_record(read_record(record), "wifi", "0", mode)
                    verify_read(result, sample, wrong=mode == "wrong")
                with path.open("rb") as stream:
                    inspect_sample(stream, stanza, digest)
                verify_read(call(root, offline, [decrypt, "-d", "-i", "-", path], identity), sample)
        print(f"{row} passed 2 writes, 4 synthetic identity reads, 4 wrong identities and 4 recoveries.")


class SafeParser(argparse.ArgumentParser):
    def error(self, message):
        self.exit(2, "Supply --group 13 or 14 and --age, --keygen, --rage and --plugin paths.\n")


if __name__ == "__main__":
    parser = SafeParser(description=__doc__, allow_abbrev=False)
    parser.add_argument("--group", choices=GROUPS, required=True)
    for name in ("age", "keygen", "rage", "plugin"):
        parser.add_argument("--" + name, type=Path, required=True)
    args = parser.parse_args()
    try:
        with tempfile.TemporaryDirectory() as directory:
            measure(Path(directory).resolve(), args.group,
                    *(path.resolve(strict=True) for path in (args.age, args.keygen, args.rage, args.plugin)))
    except (OSError, subprocess.SubprocessError, RuntimeError, KeyError, ValueError):
        sys.exit("Upgrade matrix failed. Check the tools, sample structure and digest.")
