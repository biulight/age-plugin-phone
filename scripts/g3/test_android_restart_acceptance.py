"""Offline fixtures. Only the Windows cleanup smoke test launches local Python helpers."""
import base64
from contextlib import ExitStack
import io
import json
from pathlib import Path
import socket
import subprocess
import sys
import tempfile
import time
from types import SimpleNamespace
import unittest
from unittest.mock import MagicMock, patch

import android_restart_acceptance as probe
from android_restart_acceptance import ProbeFailure, candidate, evidence, g3, windows
import test_binary
import test_candidate
from test_ios_restart_replay import fixture

PHONE = "192.168.4.10"
LOCAL = "192.168.4.11"
ROUTE = f"192.168.4.0/24 dev wlan0 proto kernel scope link src {PHONE}"
APK = "/data/app/~~random==/io.github.biulight.age_plugin_phone-r==/base.apk"


class CandidateTests(unittest.TestCase):
    def setUp(self):
        sample = self.sample = test_candidate.Candidate()
        self.addCleanup(sample.doCleanups)
        sample.setUp()
        sample.publication()
        self.args = SimpleNamespace(candidate=sample.root / "frozen.zip", artifact_id=43,
                                    evidence_sha256=evidence.digest(sample.data),
                                    commit=test_candidate.SHA, run_id=20, attempt=2)

    def prepare(self, blob, pin=None):
        self.args.candidate.write_bytes(blob)
        self.args.archive_sha256 = pin or evidence.digest(blob)
        return probe.prepare_candidate(self.args, self.sample.root)

    def test_frozen_candidate_and_verified_exe(self):
        record = self.prepare(self.sample.frozen)
        self.assertEqual(record["build"], self.sample.expected["build"])
        self.assertEqual(record["evidence_sha256"], evidence.digest(self.sample.data))
        self.assertEqual(record["apk_sha256"], evidence.digest(b"fixture apk"))
        self.assertEqual(record["android"]["signer_certificate_sha256"], candidate.ANDROID_SIGNER)
        self.assertEqual(self.args.plugin.read_bytes(), self.sample.exe)

    def test_untrusted_archive_mixed_attempt_and_tampered_apk(self):
        s = self.sample
        doc = evidence.read(s.data)
        doc["build"]["attempt"] += 1
        for blob, pin in [(s.frozen, "0" * 64),
                          (s.pack(s.frozen_files | {candidate.EVIDENCE: evidence.encode(doc)}), None),
                          (s.pack(s.frozen_files | {s.apk: b"fixture bad"}), None)]:
            with self.subTest(pin=pin), self.assertRaises((candidate.Stop, ProbeFailure)):
                self.prepare(blob, pin)
            self.assertFalse((s.root / candidate.EXE).exists())

    def test_internally_consistent_signer_change_fails(self):
        s = self.sample
        other = "b" * 64
        receipt = evidence.android_report(s.expected, evidence.digest(b"fixture apk"), other, 1003)
        doc = evidence.read(s.data)
        doc["sources"]["android"]["signer_certificate_sha256"] = other
        doc["assets"][s.receipt] = dict(size=len(receipt), sha256=evidence.digest(receipt))
        archive = s.pack(s.frozen_files | {s.receipt: receipt} | evidence.metadata(doc))
        self.args.evidence_sha256 = evidence.digest(evidence.encode(doc))
        with self.assertRaisesRegex(ProbeFailure, "android-signer"):
            self.prepare(archive)

    def test_independent_evidence_and_distinct_frozen_id(self):
        for platform_id in self.sample.ids.values():
            with patch.object(self.args, "artifact_id", platform_id), \
                    self.assertRaisesRegex(ProbeFailure, "frozen-source-id-collision"):
                self.prepare(self.sample.frozen)
        with patch.object(self.args, "evidence_sha256", "0" * 64), \
                self.assertRaisesRegex(ProbeFailure, "evidence-pin"):
            self.prepare(self.sample.frozen)

    def test_independent_build_inputs(self):
        for key, value in [("commit", "1" * 40), ("run_id", 21), ("attempt", 3)]:
            with patch.object(self.args, key, value), self.assertRaises(candidate.Stop):
                self.prepare(self.sample.frozen)


class MacInclusiveCandidate(unittest.TestCase):
    def test_restart_driver_checks_three_platform_freeze(self):
        pipeline = test_binary.Pipeline()
        self.addCleanup(pipeline.doCleanups)
        pipeline.setUp()
        pipeline.freeze()
        archive = Path("candidate.zip")
        archive.write_bytes(pipeline.api.downloads[
            f"https://api.github.com/repos/{candidate.REPOSITORY}/actions/artifacts/44/zip"])
        doc = evidence.read(Path("candidate", candidate.EVIDENCE).read_bytes())
        args = SimpleNamespace(candidate=archive, artifact_id=44, archive_sha256=evidence.digest(archive.read_bytes()),
                               evidence_sha256=evidence.digest(evidence.encode(doc)),
                               commit=test_candidate.SHA, run_id=20, attempt=1)
        with patch.object(args, "artifact_id", doc["sources"]["macos"]["artifact_id"]), \
                self.assertRaisesRegex(ProbeFailure, "frozen-source-id-collision"):
            probe.prepare_candidate(args, Path.cwd())
        record = probe.prepare_candidate(args, Path.cwd())
        self.assertEqual(record["version"], test_binary.VERSION)
        self.assertEqual(evidence.digest(args.plugin.read_bytes()), record["windows"]["executable_sha256"])


class DeviceTests(unittest.TestCase):
    def setUp(self):
        self.args = SimpleNamespace(adb="adb.exe", device="selected", local=LOCAL)

    def test_only_unambiguous_absence_counts_as_stopped(self):
        for code, stdout, stderr, expected in [
                (1, b"", b"", None), (0, b"12\r\n", b"", 12), (0, b"", b"", False),
                (0, b"12 13", b"", False), (0, b"0", b"", False), (2, b"", b"", False),
                (1, b"", b"offline", False), (1, b"13", b"", False)]:
            result = subprocess.CompletedProcess([], code, stdout, stderr)
            with self.subTest(result=result), patch.object(subprocess, "run", return_value=result) as run:
                if expected is False:
                    with self.assertRaises(ProbeFailure):
                        probe.process(self.args)
                else:
                    self.assertEqual(probe.process(self.args), expected)
                self.assertEqual(run.call_args.args[0],
                                 ["adb.exe", "-s", "selected", "shell", "pidof", probe.PACKAGE])

    def test_exact_device_single_apk_and_hash(self):
        digest = "a" * 64
        good = ["selected", "", "package:" + APK, digest + "  " + APK, "9"]
        for index, replacement in [(None, None), (0, "other"), (1, "reverse-rule"),
                                   (2, "package:" + APK + "\npackage:split.apk"),
                                   (2, "package:/data/app/$bad/base.apk"),
                                   (3, "b" * 64 + "  " + APK), (4, "null")]:
            outputs = good.copy()
            if index is not None:
                outputs[index] = replacement
            with self.subTest(index=index), patch.object(probe, "adb", side_effect=outputs):
                if index is None:
                    self.assertEqual(probe.check_install(self.args, dict(apk_sha256=digest)), 9)
                else:
                    with self.assertRaises(ProbeFailure):
                        probe.check_install(self.args, dict(apk_sha256=digest))

    def test_route_must_be_one_distinct_wlan_address(self):
        for route in ["", ROUTE.replace("wlan0", "other"), ROUTE.replace(PHONE, LOCAL),
                      ROUTE.replace("wlan0", "wlan0.2"), ROUTE.replace("wlan0", "wlan0-test"),
                      ROUTE + "\n" + ROUTE.replace(PHONE, "10.0.0.5")]:
            with patch.object(probe, "adb", return_value=route), self.assertRaises(ProbeFailure):
                probe.phone_route(self.args)
        with patch.object(probe, "adb", return_value=ROUTE + "\n10.0.0.0/24 dev wlan0.2 src 10.0.0.1"):
            self.assertEqual(probe.phone_route(self.args), PHONE)

    def test_delayed_connection_cannot_send_after_phone_deadline(self):
        _, frame = fixture()
        peer = MagicMock()
        peer.__enter__.return_value = peer
        with patch.object(probe.time, "time", return_value=100), \
                patch.object(probe.time, "monotonic", return_value=10) as clock, \
                patch.object(probe, "adb", return_value="104") as adb:
            with self.assertRaises(ProbeFailure):
                probe.check_window(self.args, 105, 15)
            _, deadline = probe.check_window(self.args, 107, 17)
            def connect(*args, **kwargs):
                self.assertLessEqual(kwargs["timeout"], 2)
                clock.return_value = 13
                return peer
            with patch.object(socket, "create_connection", side_effect=connect), self.assertRaises(ProbeFailure):
                g3.replay(PHONE, frame, False, 107, deadline)
            peer.sendall.assert_not_called()
            adb.side_effect = lambda *_: (setattr(clock, "return_value", 16), "104")[1]
            with self.assertRaises(ProbeFailure):
                probe.check_window(self.args, 107, 17)

    def test_phone_expiry_skew_and_host_deadline(self):
        with patch.object(probe.time, "time", return_value=100), \
                patch.object(probe.time, "monotonic", return_value=50):
            for now, expiry, deadline in [("101", 101, 60), ("90", 110, 60), ("100", 110, 50),
                                          ("101", 100, 60), ("100", 401, 60), ("bad", 110, 60)]:
                with patch.object(probe, "adb", return_value=now), self.assertRaises(ProbeFailure):
                    probe.check_window(self.args, expiry, deadline)


class CampaignTests(unittest.TestCase):
    def campaign(self, case="cancel", pids=(), missing=None, replies=(b"", b"", b""),
                 outputs=None, clocks=None, boots=(2, 2, 2), wifi="0", early=False, malformed=False,
                 addresses="1: lo    inet 127.0.0.1/8 scope host lo", progress=None, late=b""):
        # Use the real state machine, bounded G3 metadata reader, peer/child checks and expiry gates.
        doc, frame = fixture()
        digest = base64.b64decode(doc["request_digest_base64"] + "==").hex()
        line = b"age: Request fingerprint: " + digest.encode() + b"\r\n"
        if malformed:
            frame[28] = 255
        original = bytes(frame)
        report = {"candidate": {}, "observations": {}}
        args = SimpleNamespace(case=case, local=LOCAL, mode="phone")
        plain = b"disposable value"
        children = iter(outputs or [(0, plain), (1, b""), (0, plain)])
        peers = []
        sent = []
        for reply in replies:
            peer = MagicMock()
            peer.__enter__.return_value = peer
            peer.recv.side_effect = [reply]
            peer.sendall.side_effect = lambda part: sent.append(bytes(part))
            peers.append(peer)
        listener = MagicMock()
        listener.__enter__.return_value = listener
        listener.accept.return_value = (MagicMock(), (LOCAL, 12345))
        child_routes = []

        def child(_args, route):
            child_routes.append(route)
            process = MagicMock()
            process.returncode, output = next(children)
            process.poll.return_value = None
            process.communicate.return_value = (output, line + late)
            process.__enter__.return_value = process
            return process

        def observe(record, label, instruction, *, code=None):
            if label == missing:
                raise ProbeFailure("observation-missing")
            if label.startswith("rejection_"):
                self.assertEqual(code, probe.rejection_code(original, sent[-2][8:24]))
                self.assertNotIn(code, instruction)
            record["observations"][label] = g3.utc()

        times = iter(clocks or ["1000000"] * 5)

        def adb(_args, *command):
            if command == ("shell", "date", "+%s"):
                return next(times)
            if command == ("shell", "settings", "get", "global", "wifi_on"):
                return wifi
            if command == ("shell", "ip", "-o", "-4", "addr", "show"):
                return addresses
            self.fail("unexpected command")

        with ExitStack() as stack:
            stack.enter_context(patch.object(sys, "stderr", io.StringIO()))

            def mock(module, name, **kwargs):
                return stack.enter_context(patch.object(module, name, **kwargs))

            mock(probe.time, "time", return_value=1_000_000)
            mock(probe, "adb", side_effect=adb)
            mock(probe, "phone_route", return_value=PHONE)
            mock(probe, "check_install", side_effect=boots)
            mock(probe, "process", side_effect=[*pids, *([9] * 10)] if pids else [8, 8, 8, None] + [9] * 10)
            mock(probe, "synthetic_input", return_value=evidence.digest(plain))
            mock(probe, "decrypt", side_effect=child)
            mock(windows, "peek_progress", return_value=line if progress is None else progress)
            mock(probe, "observe", side_effect=observe)
            mock(probe.select, "select", return_value=([1] if early else [], [], []))
            mock(socket, "socket", return_value=listener)
            mock(socket, "create_connection", side_effect=peers)
            captured = mock(g3, "capture", return_value=frame)
            try:
                probe.campaign(args, report)
            finally:
                if captured.called:
                    self.assertFalse(any(frame))
                if progress is not None:
                    self.assertEqual(sent, [])
                if late:
                    self.assertEqual(len(sent), 1)
        self.assertEqual(child_routes, [PHONE, LOCAL, PHONE])
        self.assertEqual(sent[0], original)
        self.assertEqual(sent[1] + sent[2], original)
        self.assertNotEqual(sent[3][8:24], original[8:24])
        self.assertEqual(sent[4], original[28:])
        self.assertEqual(report["expires_unix"], doc["expires_at_unix"])
        self.assertEqual([r["mode"] for r in report["replays"]], ["identical", "fresh"])
        self.assertEqual((report["old_pid"], report["new_pid"]), (8, 9))
        self.assertIs(report["plugin_fingerprint_matched"], True)
        self.assertEqual(report["original_exit_code"], 1)
        self.assertNotIn("Request fingerprint:", json.dumps(report))
        for header in [sent[1], sent[3]]:
            self.assertNotIn(probe.rejection_code(original, header[8:24]), json.dumps(report))
        self.assertNotIn("result", report)
        for token in (plain.decode(), PHONE, LOCAL, doc["signed_request_base64"]):
            self.assertNotIn(token, json.dumps(report))
        return report

    def test_fingerprint_missing_wrong_or_duplicate(self):
        wrong = b"Request fingerprint: " + b"0" * 64 + b"\n"
        for progress in (b"", wrong, wrong * 2, b"Request fingerprint: partial\n"):
            with self.assertRaisesRegex(ProbeFailure, "plugin-fingerprint-mismatch"):
                self.campaign(progress=progress)
        with self.assertRaisesRegex(ProbeFailure, "plugin-fingerprint-mismatch"):
            self.campaign(late=wrong)

    def test_three_distinct_outcomes_and_both_replay_modes(self):
        for case in probe.OUTCOMES:
            with self.subTest(case=case):
                original = TimeoutError() if case == "disconnect" else b""
                result = self.campaign(case, replies=(original, b"", ConnectionResetError()))
                self.assertIn("outcome", result["observations"])
                self.assertEqual(result["replays"][1]["peer_result"], "reset")

    def test_restart_must_be_observed_and_stable(self):
        for pids in [[None], [8, 7], [8, 8, 7], [8, 8, 8, 8], [8, 8, 8, None, None],
                     [8, 8, 8, None, 8], [8, 8, 8, None, 9, 9, 9, 7]]:
            with self.subTest(pids=pids), self.assertRaises(ProbeFailure):
                self.campaign(pids=pids)
        with self.assertRaisesRegex(ProbeFailure, "device-rebooted"):
            self.campaign(boots=(2, 3))

    def test_no_response_no_timeout_and_no_unobserved_action(self):
        for index in range(3):
            for outcome in (b"x", TimeoutError()):
                replies = [b"", b"", b""]
                replies[index] = outcome
                with self.subTest(index=index, outcome=outcome), self.assertRaises((ProbeFailure, TimeoutError)):
                    self.campaign(replies=replies)
        for label in ("baseline", "prompt", "outcome", "stop", "reopen", "watch_identical",
                      "rejection_identical", "rejection_fresh",
                      "no_prompt_identical", "watch_fresh", "no_prompt_fresh", "recovery"):
            with self.subTest(missing=label), self.assertRaisesRegex(ProbeFailure, "observation-missing"):
                self.campaign(missing=label)
        with self.assertRaisesRegex(ProbeFailure, "wifi-still-enabled"):
            self.campaign("disconnect", wifi="1")
        for addresses in ["", "1: lo inet 127.0.0.1/8\n2: wlan0 inet 192.168.4.10/24"]:
            with self.assertRaisesRegex(ProbeFailure, "wifi-still-enabled"):
                self.campaign("disconnect", addresses=addresses)
        self.campaign("disconnect", addresses="1: lo inet 127.0.0.1/8\n2: wlan0.2 inet 192.168.4.10/24")
        with self.assertRaisesRegex(ProbeFailure, "peer-ended"):
            self.campaign(early=True)
        with self.assertRaises(ProbeFailure):
            self.campaign(malformed=True)

    def test_device_expiry_after_send_and_clock_reversal(self):
        for value in ["1000300", "999999"]:
            with self.assertRaises(ProbeFailure):
                self.campaign(clocks=["1000000", "1000000", value])

    def test_interruption_requires_normal_age_failure_even_with_valid_observations(self):
        good = (0, b"disposable value")
        for case in probe.OUTCOMES:
            for code in (2, 125, -9, 3221225477):
                with self.subTest(case=case, code=code), self.assertRaisesRegex(ProbeFailure, "unexpected-age-exit"):
                    self.campaign(case=case, outputs=[good, (code, b""), good])

    def test_failed_decrypt_is_empty_and_fresh_controls_match(self):
        good = (0, b"disposable value")
        for outputs in [[(1, b"")], [good, (1, b"unexpected")], [good, (0, b"")],
                        [good, (1, b""), (0, b"other")]]:
            with self.subTest(outputs=outputs), self.assertRaises(ProbeFailure):
                self.campaign(outputs=outputs)


class EntryTests(unittest.TestCase):
    def test_local_notice_matches_android_vector_and_requires_exact_new_code(self):
        _, frame = fixture("offline-envelope-v2")
        expected = probe.rejection_code(frame, frame[8:24])
        self.assertEqual(expected, "0691309e29")
        other = probe.rejection_code(frame, bytes(16))
        self.assertNotEqual(other, expected)
        for value in (expected.upper(), "YES", "", other, expected + "a"):
            console = MagicMock()
            console.kbhit.side_effect = [False] + [True] * 11
            console.getwch.side_effect = value + "\r"
            record = {"observations": {}}
            with patch.dict(sys.modules, msvcrt=console), patch.object(sys, "stderr", io.StringIO()) as err:
                if value.lower() == expected:
                    probe.observe(record, "delivery", "read phone", code=expected)
                else:
                    with self.assertRaises(ProbeFailure):
                        probe.observe(record, "delivery", "read phone", code=expected)
                self.assertNotIn(expected, err.getvalue().lower() + json.dumps(record))
                self.assertEqual("delivery" in record["observations"], value.lower() == expected)

    def test_parameter_errors_never_echo_values(self):
        for flag in ("--local", "--case", "--run-id", "--artifact-id", "--attempt", "--unknown"):
            with patch.object(sys, "argv", ["driver", flag, "private-input"]), \
                    patch.object(sys, "stderr", io.StringIO()) as err, self.assertRaises(SystemExit) as exit_code:
                probe.main()
            self.assertEqual(exit_code.exception.code, 2)
            self.assertNotIn("private-input", err.getvalue())
        with patch.object(sys, "argv", ["driver", "--identity", "private-input"]), \
                patch.object(Path, "resolve", side_effect=OSError("private-input")), \
                patch.object(sys, "stderr", io.StringIO()) as err, self.assertRaises(SystemExit):
            probe.main()
        self.assertNotIn("private-input", err.getvalue())

    def test_progress_only_on_interrupted_child(self):
        args = SimpleNamespace(age="age.exe", identity="stub", ciphertext="test.age", local=LOCAL,
                               plugin=Path("tmp") / candidate.EXE, config_dir=Path("state"))
        for route in (PHONE, LOCAL):
            with patch.object(windows, "managed_process") as managed, probe.decrypt(args, route):
                opts = managed.call_args.kwargs
                self.assertEqual(opts["env"].get("AGE_PLUGIN_PHONE_MESSAGES"), "1" if route == LOCAL else None)
                self.assertEqual(opts["stderr"], subprocess.PIPE if route == LOCAL else subprocess.DEVNULL)

    def test_synthetic_input_only_with_verified_plugin_and_public_phone_stub(self):
        with tempfile.TemporaryDirectory() as tmp, patch.object(subprocess, "run") as run, \
                patch.object(windows, "managed_process") as managed, \
                patch.dict(probe.os.environ, {"AGE_PLUGIN_PHONE_TRANSPORT": "adb", "PATH": "other"}):
            root = Path(tmp)
            args = SimpleNamespace(plugin=root / candidate.EXE, age=root / "age.exe",
                                   identity=root / "stub", config_dir=root / "state")
            run.return_value = SimpleNamespace(stdout=b"age1phone1example\n")
            child = managed.return_value.__enter__.return_value
            child.communicate.return_value = (b"ciphertext", None)
            child.returncode = 0
            digest = probe.synthetic_input(args)
            lookup, encrypt = run.call_args, managed.call_args
            self.assertEqual(lookup.args[0][0], args.plugin)
            self.assertEqual(encrypt.args[0], [args.age, "-e", "-r", "age1phone1example"])
            self.assertEqual(encrypt.kwargs["env"]["PATH"], str(root))
            self.assertNotIn("AGE_PLUGIN_PHONE_TRANSPORT", encrypt.kwargs["env"])
            self.assertEqual(len(encrypt.kwargs["data"]), 32)
            self.assertEqual(evidence.digest(encrypt.kwargs["data"]), digest)
            self.assertEqual(args.ciphertext.read_bytes(), b"ciphertext")
            run.side_effect = [SimpleNamespace(stdout=b"age1phone1a\nage1phone1b")]
            with self.assertRaisesRegex(ProbeFailure, "phone-stub-required"):
                probe.synthetic_input(args)

    def test_console_requires_fresh_explicit_observation(self):
        for queued, answer, accepted in [(False, "YES\r", True), (True, "YES\r", False), (False, "N\r", False)]:
            console = MagicMock()
            console.kbhit.side_effect = [queued] + [True] * 4
            console.getwch.side_effect = answer
            record = {"observations": {}}
            with patch.dict(sys.modules, msvcrt=console), patch.object(sys, "stderr", io.StringIO()):
                if accepted:
                    probe.observe(record, "prompt", "synthetic")
                else:
                    with self.assertRaises(ProbeFailure):
                        probe.observe(record, "prompt", "synthetic")
                self.assertEqual("prompt" in record["observations"], accepted)

    def test_only_unchanged_inputs_can_reach_review(self):
        with tempfile.TemporaryDirectory() as tmp, patch.object(sys, "platform", "win32"), \
                patch.object(sys.stdin, "isatty", return_value=True), patch.object(probe, "observe"), \
                patch.object(probe, "prepare_candidate") as prepare, patch.object(probe, "campaign") as campaign:
            root = Path(tmp)
            args = SimpleNamespace(device="selected", config_dir=root, artifact_id=1, age=root / "age.exe",
                                   adb=root / "adb.exe", plugin=root / candidate.EXE, identity=root / "stub")
            for path in (args.age, args.adb, args.plugin, args.identity):
                path.write_bytes(b"fixture")
            prepare.return_value = dict(version="fixture", commit=test_candidate.SHA, build={},
                                        evidence_sha256="a" * 64, windows=dict(executable_sha256=g3.file_hash(args.plugin)))
            record = {}
            probe.run(args, record)
            self.assertEqual(record["result"], probe.REVIEW)
            campaign.side_effect = lambda *_: args.identity.write_bytes(b"changed")
            changed = {}
            with self.assertRaisesRegex(ProbeFailure, "inputs-changed"):
                probe.run(args, changed)
            self.assertNotIn("result", changed)

    def test_report_is_exclusive_and_does_not_copy_exceptions_or_arguments(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "report.json"
            argv = ["probe", "--case", "cancel", "--report", str(path), "--local", LOCAL,
                    "--artifact-id", "1", "--commit", "1" * 40, "--run-id", "20", "--attempt", "2"]
            for name in ("candidate", "archive-sha256", "evidence-sha256", "device", "age", "adb", "identity", "config-dir"):
                argv += ["--" + name, "private-input"]
            with patch.object(sys, "argv", argv), patch.object(sys, "stderr", new_callable=io.StringIO) as err, \
                    patch.object(probe, "run", side_effect=RuntimeError("private-message")) as run:
                self.assertEqual(probe.main(), 1)
                saved = path.read_bytes()
                self.assertEqual(json.loads(saved)["reason"], "RuntimeError")
                self.assertEqual(probe.main(), 1)
                run.assert_called_once()
                self.assertEqual(path.read_bytes(), saved)
                self.assertNotIn("private", saved.decode() + err.getvalue())


class ProcessTests(unittest.TestCase):
    def test_job_waits_for_all_descendants_and_fails_on_stuck_or_unknown_count(self):
        with patch.object(windows.c, "windll", create=True) as dll:
            kernel = dll.kernel32
            counts = iter([2, 1, 0, 1])
            def query(job, category, ptr, size, _):
                self.assertEqual((job, category), (17, 1))
                ptr._obj.active = next(counts)
                return True
            kernel.QueryInformationJobObject.side_effect = query
            windows._drain(17)
            kernel.TerminateJobObject.assert_called_once_with(17, 1)
            self.assertEqual(kernel.QueryInformationJobObject.call_count, 3)
            with self.assertRaises(windows.ProbeProcessError):
                windows._drain(17, timeout=0)
            kernel.QueryInformationJobObject.side_effect = None
            kernel.QueryInformationJobObject.return_value = False
            with self.assertRaises(windows.ProbeProcessError):
                windows._drain(17)

    def test_launcher_reserves_one_for_a_normal_age_rejection(self):
        for code in (0, 1, 2, 125, 3221225477):
            with self.subTest(code=code), patch.object(subprocess, "run") as run, \
                    patch.object(sys, "stdin", io.TextIOWrapper(io.BytesIO(b"1"))), \
                    self.assertRaises(SystemExit) as exit_code:
                run.return_value.returncode = code
                exec(windows._LAUNCH, {})
            self.assertEqual(exit_code.exception.code, code if code in (0, 1) else 125)
        with patch.object(subprocess, "run", side_effect=OSError()), \
                patch.object(sys, "stdin", io.TextIOWrapper(io.BytesIO(b"1"))), \
                self.assertRaises(SystemExit) as exit_code:
            exec(windows._LAUNCH, {})
        self.assertEqual(exit_code.exception.code, 125)

    def test_job_owns_launcher_before_input_and_drains_on_every_exit(self):
        for error in (KeyboardInterrupt(), subprocess.TimeoutExpired("fixture", 1), None):
            events = []
            with patch.object(windows, "_job") as job, patch.object(windows, "_assign") as assign, \
                    patch.object(windows, "_drain") as drain, patch.object(subprocess, "Popen") as popen:
                job.return_value.__enter__.return_value = 17
                child = popen.return_value.__enter__.return_value
                child.pid = 27
                child.poll.return_value = None if error else 0
                assign.side_effect = lambda *args: events.append(args)
                child.stdin.write.side_effect = lambda data: events.append(data)
                drain.side_effect = lambda handle: events.append(handle)
                try:
                    with windows.managed_process(["fixture"], data=b"test"):
                        if error:
                            raise error
                except (KeyboardInterrupt, subprocess.TimeoutExpired) as exc:
                    self.assertIs(exc, error)
                self.assertEqual(events, [(17, 27), b"1test", 17])
                self.assertEqual(child.kill.called, bool(error))
                child.wait.assert_called_once_with(timeout=10)

    def test_job_failure_stops_launch_or_prevents_completion(self):
        for fail in ("assign", "drain"):
            with patch.object(windows, "_job"), patch.object(windows, "_assign") as assign, \
                    patch.object(windows, "_drain") as drain, patch.object(subprocess, "Popen") as popen:
                stream = popen.return_value.__enter__.return_value.stdin
                (assign if fail == "assign" else drain).side_effect = windows.ProbeProcessError()
                with self.assertRaises(windows.ProbeProcessError):
                    with windows.managed_process(["fixture"]):
                        self.assertEqual(fail, "drain")
                self.assertEqual(stream.write.called, fail == "drain")

    @unittest.skipUnless(sys.platform == "win32", "requires Windows Job Objects")
    def test_windows_private_job_and_progress_pipe(self):
        # No age, ADB or device. This grandchild must not outlive an aborted run.
        code = ("import sys,time; print('Request fingerprint: '+'a'*64, file=sys.stderr, flush=True); "
                "time.sleep(30)")
        with self.assertRaises(KeyboardInterrupt):
            with windows.managed_process([sys.executable, "-I", "-S", "-c", code],
                                         stdout=subprocess.PIPE, stderr=subprocess.PIPE) as child:
                end = time.monotonic() + 10
                while not windows.peek_progress(child.stderr):
                    self.assertLess(time.monotonic(), end)
                    time.sleep(0.05)
                probe.check_source(child, "a" * 64)
                raise KeyboardInterrupt()
        self.assertIsNotNone(child.poll())
        # The next independent job completes normally, including binary stdin/stdout.
        code = "import sys; sys.stdout.buffer.write(sys.stdin.buffer.read())"
        with windows.managed_process([sys.executable, "-I", "-S", "-c", code], data=b'\x00\xff',
                                     stdout=subprocess.PIPE, stderr=subprocess.PIPE) as child:
            self.assertEqual(child.communicate(timeout=10), (b'\x00\xff', b''))
            self.assertEqual(child.returncode, 0)


if __name__ == "__main__":
    unittest.main()
