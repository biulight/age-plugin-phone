"""Shared isolated test launcher. Never loads pairing state or a real identity."""
import json
import os
from pathlib import Path
import shutil
import subprocess
import time

ROOT = Path(__file__).resolve().parents[2]
SUFFIX = ".exe" if os.name == "nt" else ""


def build_fixture(directory, suffix=SUFFIX):
    build = subprocess.run(
        ["cargo", "test", "--locked", "-p", "age-plugin-phone-core", "--test",
         "offline_clients", "--no-run", "--message-format=json"],
        cwd=ROOT, check=True, capture_output=True, timeout=600)
    artifacts = [json.loads(line) for line in build.stdout.splitlines()]
    [path] = [item["executable"] for item in artifacts
              if item.get("reason") == "compiler-artifact"
              and item["target"]["name"] == "offline_clients" and item.get("executable")]
    shutil.copy2(path, directory / ("age-plugin-phone" + suffix))
    return Path(path)


def isolated(root):
    tools = root / "bin"
    tools.mkdir()
    fixture = build_fixture(tools)
    stub = root / "stub.txt"
    shutil.copyfile(ROOT / "scripts/fixtures/acceptance-public-stub.txt", stub)
    env = {k: os.environ[k] for k in ("SYSTEMROOT", "WINDIR", "PATHEXT") if k in os.environ}
    env.update(HOME=str(root), USERPROFILE=str(root), PATH=str(tools), SHINE_CONFIG_DIR=str(root / "state"),
               TMPDIR=str(root), TEMP=str(root), TMP=str(root), NO_COLOR="1", RUST_LOG="off")
    return fixture, stub, env


def call(root, env, command, data=b""):
    return subprocess.run(command, cwd=root, input=data, env=env, capture_output=True, timeout=30)


def read_record(path):
    # A caller can exit before the ACK reader is scheduled.
    deadline = time.monotonic() + 2
    while True:
        value = path.read_bytes()
        if value.endswith(b"\n") or time.monotonic() >= deadline:
            return value
        time.sleep(0.01)


def check_record(record, route, flag, mode):
    if record != f"start {route} {flag} {mode} acked\n".encode("ascii"):
        raise SystemExit(f"Invalid plugin invocation or ACK ({route}, messages={flag}, {mode}).")
