"""Offline inventory checks, without keys, a real pairing or a device."""
import hashlib
import io
from pathlib import Path
import runpy
import unittest

tool = runpy.run_path(str(Path(__file__).resolve().parents[1] / "p1/check_upgrade_file.py"))
inspect_sample = tool["inspect_sample"]


def sample(*tags):
    header = b"age-encryption.org/v1\n"
    for tag in tags:
        args = b" synthetic" if tag == "X25519" else b" synthetic arg"
        header += b"-> " + tag.encode() + args + b"\nYWJj\n"
    return header + b"--- " + b"A" * 43 + b"\n" + bytes(64)


class UpgradeSample(unittest.TestCase):
    def test_single_format_and_classic_recovery_in_either_order(self):
        for mode in ("phone-p256-v2", "p256tag", "p256tagv2"):
            for tags in [(mode, "X25519"), ("X25519", mode, "test-grease")]:
                data = sample(*tags)
                expected = hashlib.sha256(data).hexdigest()
                self.assertEqual(inspect_sample(io.BytesIO(data), mode), expected)
                self.assertEqual(inspect_sample(io.BytesIO(data), mode, expected.upper()), expected)

    def test_mixed_duplicate_wrong_or_missing_recipients(self):
        for tags in [("phone-p256-v2", "p256tagv2", "X25519"), ("p256tag", "p256tagv2", "X25519"),
                     ("p256tag", "X25519"), ("p256tagv2",), ("X25519",),
                     ("p256tagv2", "X25519", "X25519"), ("p256tagv2", "p256tagv2", "X25519"),
                     ("p256tagv2", "X25519", "unknown")]:
            with self.subTest(tags=tags), self.assertRaises(ValueError):
                inspect_sample(io.BytesIO(sample(*tags)), "p256tagv2")

    def test_reject_missing_arguments_and_unknown_expected_format(self):
        data = sample("phone-p256-v2", "X25519")
        for bad in (data.replace(b" arg", b""), data.replace(b"X25519 synthetic", b"X25519 ")):
            with self.assertRaises(ValueError):
                inspect_sample(io.BytesIO(bad), "phone-p256-v2")
        with self.assertRaises(ValueError):
            inspect_sample(io.BytesIO(sample("unknown", "X25519")), "unknown")

    def test_original_digest_covers_payload_and_short_inputs_fail(self):
        data = sample("phone-p256-v2", "X25519") + bytes(70000)
        original = inspect_sample(io.BytesIO(data), "phone-p256-v2")
        for bad in (data[:-1] + b"x", data[:-1]):
            with self.assertRaisesRegex(ValueError, "ciphertext changed"):
                inspect_sample(io.BytesIO(bad), "phone-p256-v2", original)
        for bad in (b"", data[:50], data.split(b"--- ")[0], b"junk" + data):
            with self.assertRaises(ValueError):
                inspect_sample(io.BytesIO(bad), "phone-p256-v2")

    def test_failure_message_does_not_echo_arguments(self):
        with self.assertRaises(SystemExit) as caught:
            tool["main"](["phone-p256-v2", "private-path-marker"])
        self.assertNotIn("private-path-marker", str(caught.exception))
