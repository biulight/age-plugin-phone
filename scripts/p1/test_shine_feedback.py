"""Synthetic host regressions. Requires rustc, no installed plugin or device."""
import os
from pathlib import Path
import re
import runpy
import subprocess
import sys
import tempfile
import unittest

SCRIPT = Path(__file__).with_name("shine-feedback.py")
tool = runpy.run_path(str(SCRIPT))
HINTS = tool["HINTS"]
PROGRESS = tool["PROGRESS"]


class CallerChecks(unittest.TestCase):
    def test_fixture_uses_the_desktop_no_response_messages(self):
        source = (SCRIPT.parents[2] / "crates/desktop/src/age_identity.rs").read_text(encoding="utf-8")
        for route, variant in (("wifi", "WifiNoResponse"), ("adb", "UsbNoResponse")):
            messages = re.findall(r'Self::' + variant + r'\s*=>\s*\{?\s*"([^"]+)"', source)
            self.assertEqual(messages, [HINTS[route].decode()])

    def test_recognizable_partial_messages_are_invalid_on_both_routes(self):
        for route, hint in HINTS.items():
            for length in range(4, len(hint)):
                with self.subTest(route=route, length=length), self.assertRaises(SystemExit):
                    self.check(b"caller: " + hint[:length] + b"\n", f"start {route} 0 acked\n".encode(), route=route)
            with self.assertRaises(SystemExit):
                self.check(hint[-20:])

    def check(self, stderr, record=b"start wifi 0 acked\n", code=1, stdout=b"", file=False,
              route="wifi", flag="0", name="file"):
        result = subprocess.CompletedProcess([], code, stdout, stderr)
        return tool["check_observation"](route, flag, name, result, record, file)

    def test_only_complete_suppression_is_a_gap(self):
        self.assertFalse(self.check(b"caller failure"))
        self.assertFalse(self.check(b"file decryption failed"))
        self.assertTrue(self.check(b"file decryption failed: " + HINTS["wifi"]))
        self.assertTrue(self.check(HINTS["wifi"]))
        self.assertTrue(self.check(PROGRESS + HINTS["adb"], b"start adb 1 acked\n", route="adb", flag="1"))
        for message in (HINTS["adb"], HINTS["wifi"] + HINTS["adb"], b"start a new decryption",
                        HINTS["wifi"][:-9], PROGRESS + HINTS["wifi"], HINTS["wifi"] * 2):
            with self.assertRaises(SystemExit):
                self.check(message)
        with self.assertRaises(SystemExit):
            self.check(b"", name="age")

    def test_invalid_runs_cannot_pass_or_count_as_suppression(self):
        for stderr in (b"", HINTS["wifi"]):
            for record in (b"", b"start ", b"start adb 0 acked\n", b"start wifi 1 acked\n",
                           b"start wifi 0 acked\n" * 2, b"start start wifi 0 acked\n"):
                with self.assertRaises(SystemExit):
                    self.check(stderr, record)
            for failure in (dict(code=0), dict(code=-9), dict(code=101), dict(file=True),
                            dict(stdout=b"private-marker"), dict(flag="1", record=b"start wifi 1 acked\n")):
                with self.assertRaises(SystemExit) as error:
                    self.check(stderr, **failure)
                self.assertNotIn("private-marker", str(error.exception))

    def test_reader_requires_exact_ack_for_each_message(self):
        with tempfile.TemporaryDirectory() as d:
            root = Path(d)
            suffix = ".exe" if os.name == "nt" else ""
            tool["build_fixture"](root, suffix)
            record = root / "case"
            ack = b"-> ok\n\n"
            for route, flag, replies, ok in [
                ("wifi", "0", ack, True), ("adb", "1", ack * 2, True),
                ("wifi", "0", b"", False), ("wifi", "0", b"-> fail\n\n", False),
                ("wifi", "1", ack, False), ("wifi", "1", ack + b"-> ok\nbad\n", False),
                ("unknown", "0", ack, False), ("wifi", "2", ack, False),
            ]:
                record.write_bytes(b"")
                env = dict(os.environ, FIXTURE_RECORD=str(record), AGE_PLUGIN_PHONE_MESSAGES=flag,
                           AGE_PLUGIN_PHONE_TRANSPORT=route)
                result = subprocess.run([root / ("age-plugin-phone" + suffix), "--age-plugin=identity-v1"],
                                        env=env, input=b"-> done\n\n" + replies, capture_output=True, timeout=5)
                self.assertEqual(result.returncode == 0, ok)
                expected = f"start {route} {flag} acked\n".encode() if ok else b"start "
                self.assertEqual(record.read_bytes(), expected)

    def test_arguments_and_execution_errors_are_redacted(self):
        for extra in ([], ["--unknown", "private-marker"]):
            result = subprocess.run([sys.executable, "-B", SCRIPT, "--age", "private-marker",
                                     "--shine", "private-marker", *extra], capture_output=True, timeout=5)
            self.assertNotEqual(result.returncode, 0)
            self.assertEqual(result.stdout, b"")
            self.assertNotIn(b"private-marker", result.stderr)


if __name__ == "__main__":
    unittest.main()
