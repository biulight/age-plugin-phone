"""Offline fixtures for version selection, immutable build records and publication."""
import copy
import io
import json
from pathlib import Path
import tempfile
import unittest
from unittest.mock import Mock, patch
import zipfile

import candidate
from candidate import EVIDENCE, EXE, SUMS, Stop
import crates_release
import evidence
import gates

SHA = 'a' * 40
SIGNER = candidate.ANDROID_SIGNER
VERSION = '0.1.0-beta.7'
CI = dict(run_id=10, attempt=1, workflow_id=42, head_sha=SHA, event='push', conclusion='success')


def windows_fixture():
    image = bytearray(512)
    image[:2] = b'MZ'
    image[60:64] = (128).to_bytes(4, 'little')
    image[128:134] = b'PE\x00\x00\x64\x86'
    image[148:150] = (240).to_bytes(2, 'little')
    image[152:154] = b'\x0b\x02'
    image[260:264] = (16).to_bytes(4, 'little')
    return bytes(image)


def windows_archive(path, image, version=VERSION):
    with zipfile.ZipFile(path, 'w') as archive:
        archive.writestr(EXE, image)
        for name in ('LICENSE', f'v{version}.md', 'windows-beta-quickstart.md', 'windows-wifi.md',
                     'windows-wifi-firewall.ps1', 'windows-minimal-acceptance.ps1'):
            archive.writestr(name, b'fixture')


class Policy(unittest.TestCase):
    def test_zip_requires_unsigned_amd64_even_with_matching_digest(self):
        image = windows_fixture()
        for invalid in (image[:320], image[:132] + b'\x64\xaa' + image[134:],
                        image[:296] + b'\x00\x02\x00\x00\x40\x00\x00\x00' + image[304:]):
            blob = io.BytesIO()
            windows_archive(blob, invalid)
            with self.subTest(prefix=invalid[132:134], size=len(invalid)), self.assertRaisesRegex(
                    Stop, 'windows-(pe|certificate-table)'):
                evidence.check_zip(blob, VERSION, evidence.digest(invalid))

    def test_channel_and_asset_contract(self):
        windows, android = candidate.payloads(VERSION).values()
        self.assertEqual(windows, ('age-plugin-phone-0.1.0-beta.7-windows-x64.zip', 'install.ps1'))
        self.assertEqual(android, ('age-plugin-phone-0.1.0-beta.7-android-arm64.apk',
                                   'android-signature-verification.txt'))
        for version, channel in [('0.1.0-beta.8', 'beta'), ('0.1.0-beta.10', 'beta'),
                                 ('0.1.0-rc.1', 'rc'), ('0.1.0', 'stable')]:
            self.assertEqual(candidate.channel(version), channel)
            self.assertEqual(candidate.payloads(version)['macos'],
                             (f'age-plugin-phone-{version}-darwin-arm64.tar.gz', 'install.sh'))
        for version in ['0.1.0-beta.6', '0.1.0-alpha.4', '0.1.0-beta.01', '0.1.0-rc.0',
                        '0.1.0-rc.１', '0.1.0-rc.1\n', '0.1.0+build', '1.0.0', 'v0.1.0']:
            with self.subTest(version=version), self.assertRaises(Stop):
                candidate.payloads(version)

    def test_manifest_scope_and_exact_constraints(self):
        cargo = (crates_release.ROOT / 'Cargo.toml').read_text()
        version = candidate.manifest_version()
        mobile = json.dumps(dict(version=version)).encode()
        for toml, data in [
                (cargo.replace('version = "=' + version, 'version = "^' + version), mobile),
                (cargo.replace('path = "crates/core"', 'path = "elsewhere"'), mobile),
                (cargo, b'{"version":"0.1.0-alpha.5"}'),
                (cargo, b'{"version":"other",' + mobile[1:])]:
            with patch.object(Path, 'read_text', return_value=toml), \
                    patch.object(Path, 'read_bytes', return_value=data), self.assertRaises(Stop):
                candidate.manifest_version(version)

    def test_candidate_rejects_invalid_build_and_ci(self):
        for run, attempt, ci in [(True, 1, CI), (1, 0, CI), (1, 1, dict(CI, head_sha='c' * 40)),
                                 (1, 1, dict(CI, conclusion='failure')), (1, 1, dict(CI, attempt=False))]:
            with self.assertRaises(Stop):
                evidence.context(VERSION, SHA, run, attempt, ci)

    def test_later_channels_cannot_ship_the_windows_only_layout(self):
        for version in ('0.1.0-beta.8', '0.1.0-rc.1', '0.1.0'):
            expected = evidence.context(version, SHA, 20, 2, CI)
            with self.subTest(version=version), self.assertRaisesRegex(Stop, 'source-set'):
                evidence.validate(dict(expected, sources={'windows': {}, 'android': {}}, assets={}), expected)


class Candidate(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        self.expected = evidence.context(VERSION, SHA, 20, 2, CI)
        self.ids = {'windows': 41, 'android': 42}
        self.layout = candidate.payloads(VERSION)
        self.zip, self.installer = self.layout['windows']
        self.apk, self.receipt = self.layout['android']
        self.exe = windows_fixture()
        windows_archive(self.root / self.zip, self.exe)
        (self.root / self.installer).write_bytes(b'fixture installer')
        (self.root / self.apk).write_bytes(b'fixture apk')
        report = evidence.android_report(self.expected, evidence.digest(b'fixture apk'), SIGNER, 1003)
        (self.root / self.receipt).write_bytes(report)
        windows = dict(tools={'rust': '1.88.0'}, authenticode='unsigned',
                       executable_sha256=evidence.digest(self.exe))
        android = dict(tools={'rust': '1.88.0', 'bun': '1.3.0', 'java': '17'}, version_code=1003,
                       signer_certificate_sha256=SIGNER)
        self.records = {key: dict(candidate=copy.deepcopy(self.expected), verification=verification,
                                  assets={n: self.info(n) for n in self.layout[key]})
                        for key, verification in [('windows', windows), ('android', android)]}

    def info(self, name):
        data = (self.root / name).read_bytes()
        return dict(size=len(data), sha256=evidence.digest(data))

    def assemble(self):
        return evidence.assemble(self.root, self.expected, self.records, self.ids, SIGNER, 1003)

    def test_deterministic_non_circular_checksums(self):
        files = self.assemble()
        data = files[EVIDENCE]
        self.assertEqual(set(files), {EVIDENCE, SUMS})
        self.assertEqual(self.assemble(), files)
        document = json.loads(data)
        self.assertEqual(document['sources']['windows']['authenticode'], 'unsigned')
        self.assertEqual(document['sources']['android']['artifact_id'], 42)
        self.assertEqual(document['ci']['run_id'], 10)
        self.assertEqual(document['channel'], 'beta')
        expected = {p.name: evidence.digest(p.read_bytes()) for p in self.root.iterdir()}
        self.assertEqual(set(document['assets']), set(expected))
        expected.update({EVIDENCE: evidence.digest(data), EXE: evidence.digest(self.exe)})
        self.assertEqual(files[SUMS].decode().splitlines(), [f'{expected[n]}  {n}' for n in sorted(expected)])

    def test_platforms_cannot_agree_on_another_attempt(self):
        for record in self.records.values():
            record['candidate']['build']['attempt'] = 1
        with self.assertRaisesRegex(Stop, 'mixed-build'):
            self.assemble()

    def test_mixed_source_or_invalid_proof(self):
        win = self.records['windows']
        android = self.records['android']
        for obj, key, value in [
                (win['candidate']['build'], 'run_id', 30), (android['candidate']['build'], 'attempt', 1),
                (win['candidate'], 'commit', 'f' * 40), (win['candidate'], 'version', '0.1.0-rc.1'),
                (android['candidate']['ci'], 'full_ci', False), (self.ids, 'android', 41),
                (win['verification'], 'authenticode', 'test-signed'),
                (win['verification'], 'executable_sha256', 'a' * 64),
                (win['verification'], 'extra', 'private'), (android['verification'], 'artifact_id', 88),
                (android['verification'], 'signer_certificate_sha256', 'd' * 64),
                (android['verification'], 'version_code', 1002),
                (android['assets'], self.receipt, self.info(self.apk)),
                (win['assets'], self.installer, {'sha256': 'invalid', 'size': 10})]:
            with self.subTest(key=key), patch.dict(obj, {key: value}), self.assertRaises(Stop):
                self.assemble()
        for pin, code in [('d' * 64, 1003), (SIGNER, 1002)]:
            with self.assertRaisesRegex(Stop, 'android-signer-or-version'):
                evidence.assemble(self.root, self.expected, self.records, self.ids, pin, code)

    def test_payloads_cannot_be_substituted_or_omitted(self):
        for path in list(self.root.iterdir()):
            original = path.read_bytes()
            path.write_bytes(b'!' * len(original))
            with self.subTest(name=path.name), self.assertRaisesRegex(Stop, 'payload-digest'):
                self.assemble()
            path.unlink()
            with self.assertRaisesRegex(Stop, 'staging-file-set'):
                self.assemble()
            path.write_bytes(original)
        (self.root / 'extra').touch()
        with self.assertRaisesRegex(Stop, 'staging-file-set'):
            self.assemble()

    def test_rehashed_zip_still_needs_exact_layout(self):
        with zipfile.ZipFile(self.root / self.zip, 'a') as archive:
            archive.writestr('../' + EXE, b'extra')
        self.records['windows']['assets'][self.zip] = self.info(self.zip)
        with self.assertRaisesRegex(Stop, 'windows-zip-layout'):
            self.assemble()

    def test_rehashed_report_cannot_claim_a_different_signer(self):
        report = self.root / self.receipt
        report.write_bytes(report.read_bytes().replace(SIGNER.encode(), b'c' * 64))
        self.records['android']['assets'][self.receipt] = self.info(self.receipt)
        with self.assertRaisesRegex(Stop, 'android-report'):
            self.assemble()

    def test_strict_json(self):
        data = self.assemble()[EVIDENCE]
        for invalid in [b'{', b'null', b'{"channel":"beta",' + data[1:], data + b' ',
                        b'{"extra":42,' + data[1:], data.replace(b'"schema_version": 1', b'"schema_version": true')]:
            with self.assertRaisesRegex(Stop, 'evidence|duplicate'):
                evidence.published(evidence.read(invalid), self.expected, [])

    def publication(self, retry=False):
        files = self.assemble()
        self.data = files[EVIDENCE]
        tag = 'v' + VERSION
        payloads = {p.name: p.read_bytes() for p in self.root.iterdir()}
        self.frozen_files = payloads | files
        self.frozen = self.pack(self.frozen_files)
        self.assets = [dict(name=name, size=len(data), state='uploaded', digest='sha256:' + evidence.digest(data))
                       for name, data in (payloads | files).items()]
        self.release = dict(tag_name=tag, draft=False, published_at='2026-12-17', prerelease=True,
                            body=evidence.marker(self.expected, self.data, 43, evidence.digest(self.frozen)),
                            assets=self.assets)
        repo = {'full_name': candidate.REPOSITORY}
        run = dict(id=20, run_attempt=3 if retry else 2, status='completed', conclusion='success',
                   path=gates.SIGNING_PATH, workflow_id=5, event='workflow_dispatch', head_sha=SHA,
                   head_branch='main', repository=repo, head_repository=repo)
        self.run = run
        self.api = Mock()
        self.annotation = dict(tag=tag, message=self.release['body'], object=dict(type='commit', sha=SHA))
        self.api.get.side_effect = {
            '/git/ref/tags/' + tag: dict(object=dict(type='tag', sha='c' * 40)),
            '/git/tags/' + 'c' * 40: self.annotation,
            '/releases/tags/' + tag: self.release, '/actions/runs/20': run,
            '/actions/runs/20/attempts/2': dict(run, run_attempt=2),
            '/actions/runs/20/attempts/3': dict(run, run_attempt=3),
            '/actions/workflows/alpha-release.yml': dict(path=gates.SIGNING_PATH, id=5, state='active'),
        }.__getitem__
        self.jobs = [dict(name=name, run_id=20, head_sha=SHA, status='completed', conclusion='success',
                          run_attempt=2) for name in ['windows', 'android', 'assemble', 'publish']]
        self.retry = []
        if retry:
            self.retry.append(dict(self.jobs[-1], run_attempt=3))
            self.jobs[-1]['conclusion'] = 'failure'
        self.artifacts = [dict(expired=False, size_in_bytes=10, digest='sha256:' + 'b' * 64,
                               name=evidence.artifact_name(self.expected, k), id=v) for k, v in self.ids.items()]
        self.artifacts.append(dict(name='age-plugin-phone-0.1.0-beta.7-candidate-2-' + evidence.digest(self.data),
                                   id=43, expired=False, size_in_bytes=len(self.frozen),
                                   digest='sha256:' + evidence.digest(self.frozen)))
        self.pages = {'/actions/runs/20/attempts/1/jobs': [dict(self.jobs[0], run_attempt=1, conclusion='failure')],
                      '/actions/runs/20/attempts/2/jobs': self.jobs, '/actions/runs/20/attempts/3/jobs': self.retry,
                      '/actions/runs/20/artifacts': self.artifacts}
        self.api.pages.side_effect = lambda path, key: self.pages[path]

    @staticmethod
    def pack(files):
        result = io.BytesIO()
        with zipfile.ZipFile(result, 'w', compression=zipfile.ZIP_DEFLATED) as archive:
            for name, data in files.items():
                archive.writestr(name, data)
        return result.getvalue()

    def gate(self):
        downloads = {
            f'https://github.com/{candidate.REPOSITORY}/releases/download/v{VERSION}/{EVIDENCE}': self.data,
            f'https://api.github.com/repos/{candidate.REPOSITORY}/actions/artifacts/43/zip': self.frozen,
        }
        with patch('gates.request', side_effect=lambda url, token=None: downloads[url]), \
                patch('gates.android_code', return_value=1003):
            return gates.published_release_gate(self.api, SHA, VERSION, CI)

    def test_crates_bind_to_published_candidate_and_recovery(self):
        self.publication()
        proof = self.gate()
        self.assertEqual(proof, dict(build_run_id=20, build_attempt=2, publish_attempt=2,
                                     evidence_sha256=evidence.digest(self.data), frozen_artifact_id=43,
                                     frozen_sha256=evidence.digest(self.frozen)))
        state = crates_release.initial(SHA, VERSION, 'publish', CI, [], proof)
        state['packages'][crates_release.ORDER[0]].update(upload='armed', dry_run='passed', sha256='f' * 64,
                                                          files={'src/lib.rs': 'e' * 64})
        crates_release.initial(SHA, VERSION, 'publish', CI, [state], proof)
        with self.assertRaisesRegex(Stop, 'recovery-release-mismatch'):
            crates_release.initial(SHA, VERSION, 'publish', CI, [state], dict(proof, publish_attempt=3))

    def test_publish_only_retry_never_substitutes_a_rebuild(self):
        self.publication(retry=True)
        proof = self.gate()
        self.assertEqual((proof['build_attempt'], proof['publish_attempt']), (2, 3))
        self.retry.append(dict(self.jobs[0], run_attempt=3))
        with self.assertRaisesRegex(Stop, 'not-publish-only'):
            self.gate()

    def test_rejected_rerun_preserves_original_publication_only(self):
        for retry in (False, True):
            self.publication(retry=retry)
            original = self.gate()
            attempt = original['publish_attempt'] + 1
            self.run.update(run_attempt=attempt, conclusion='failure')
            later = dict(self.jobs[-1], run_attempt=attempt, conclusion='failure')
            path = f'/actions/runs/20/attempts/{attempt}/jobs'
            self.pages[path] = [later]
            self.assertEqual(self.gate(), original)
            with patch.dict(self.run, status='in_progress'), self.assertRaises(Stop):
                self.gate()
            for change in [dict(conclusion='success'), dict(status='queued'), dict(name='windows')]:
                with patch.dict(later, change), self.assertRaises(Stop):
                    self.gate()
            self.pages[path] = [dict(later, name='metadata')] + [
                dict(later, name=name, conclusion='skipped') for name in ('windows', 'android', 'assemble', 'publish')]
            self.assertEqual(self.gate(), original)
            self.pages[path][1]['conclusion'] = 'success'
            with self.assertRaises(Stop):
                self.gate()
            self.pages[path] = [later]
            get = self.api.get.side_effect
            with patch.object(self.api.get, 'side_effect', lambda p: dict(get(p), conclusion='failure')
                              if '/attempts/' in p else get(p)), self.assertRaises(Stop):
                self.gate()

    def test_retry_needs_a_failed_publish_and_no_other_jobs(self):
        self.publication(retry=True)
        for result in ('success', 'skipped', None):
            with patch.dict(self.jobs[-1], conclusion=result), self.assertRaisesRegex(Stop, 'invalid-publish-retry'):
                self.gate()
        with patch.dict(self.retry[0], run_attempt=2), self.assertRaisesRegex(Stop, 'job-source'):
            self.gate()
        self.retry.append(dict(self.retry[0], name='metadata'))
        with self.assertRaisesRegex(Stop, 'not-publish-only'):
            self.gate()
        self.retry.pop()
        self.jobs.pop()
        with self.assertRaisesRegex(Stop, 'publish-job-missing'):
            self.gate()

    def test_no_earlier_successful_publish_before_rebuild(self):
        self.publication()
        self.pages['/actions/runs/20/attempts/1/jobs'].append(dict(self.jobs[-1], run_attempt=1))
        with self.assertRaisesRegex(Stop, 'already-published'):
            self.gate()

    def test_frozen_identity_and_artifact_availability(self):
        self.publication()
        for artifact in self.artifacts:
            for change in (dict(expired=True), dict(size_in_bytes=0), dict(digest=None),
                           dict(workflow_run={'id': 21})):
                with self.subTest(change=change), patch.dict(artifact, change), self.assertRaises(Stop):
                    self.gate()
        frozen = self.artifacts[-1]
        for change in (dict(id=44), dict(digest='sha256:' + '0' * 64)):
            with patch.dict(frozen, change), self.assertRaisesRegex(Stop, 'frozen-identity'):
                self.gate()
        self.artifacts.append(dict(frozen, name=evidence.frozen_name(self.expected, b'other'), id=44))
        with self.assertRaisesRegex(Stop, 'release-frozen-artifact'):
            self.gate()

    def test_frozen_download_requires_outer_digest_and_exact_contents(self):
        self.publication()
        self.frozen += b'changed'
        with self.assertRaisesRegex(Stop, 'artifact-digest'):
            self.gate()
        # Even a matching outer digest must not excuse different inner bytes.
        for name in self.frozen_files:
            with self.subTest(name=name):
                files = dict(self.frozen_files)
                files[name] = b'!' * len(files[name])
                self.replace_frozen(files)
                with self.assertRaisesRegex(Stop, 'frozen-digest'):
                    self.gate()
        self.replace_frozen(dict(self.frozen_files, extra=b'extra'))
        with self.assertRaisesRegex(Stop, 'frozen-layout'):
            self.gate()
        self.replace_frozen({n: b for n, b in self.frozen_files.items() if n != SUMS})
        with self.assertRaisesRegex(Stop, 'frozen-layout'):
            self.gate()

    def replace_frozen(self, files):
        self.frozen = self.pack(files)
        digest = evidence.digest(self.frozen)
        self.artifacts[-1].update(digest='sha256:' + digest, size_in_bytes=len(self.frozen))
        self.release['body'] = evidence.marker(self.expected, self.data, 43, digest)
        self.annotation['message'] = self.release['body']

    def test_later_ci_still_requires_all_original_jobs(self):
        current = dict(CI, run_id=11)
        repo = {'full_name': candidate.REPOSITORY}
        run = dict(id=10, run_attempt=1, workflow_id=42, status='completed', conclusion='success',
                   path=gates.CI_PATH, event='push', head_sha=SHA, head_branch='main',
                   repository=repo, head_repository=repo)
        api = Mock()
        api.get.side_effect = {'/actions/runs/10/attempts/1': run,
                               '/actions/workflows/ci.yml': dict(id=42, path=gates.CI_PATH, state='active')}.__getitem__
        api.pages.return_value = [dict(name=name, run_id=10, head_sha=SHA, status='completed',
                                       conclusion='success') for name in gates.FULL_CI_JOBS]
        self.assertEqual(gates.build_ci(api, SHA, current, self.expected['ci']), CI)
        api.pages.return_value.pop()
        with self.assertRaisesRegex(Stop, 'ci-incomplete'):
            gates.build_ci(api, SHA, current, self.expected['ci'])

    def test_wrong_channel_legacy_marker_or_incomplete_job(self):
        self.publication()
        for obj, key, value in [
                (self.release, 'prerelease', False),
                (self.annotation, 'message', 'unrelated'),
                (self.release, 'body', f'<!-- age-plugin-phone-alpha-provenance: commit={SHA} run=20 attempt=2 -->'),
                (self.jobs[0], 'conclusion', 'skipped'), (self.jobs[2], 'run_attempt', 1),
                (self.jobs[3], 'conclusion', 'failure'), (self.artifacts[0], 'id', 99),
                (self.artifacts[-1], 'name', 'different-frozen-candidate')]:
            with self.subTest(key=key), patch.dict(obj, {key: value}), self.assertRaises(Stop):
                self.gate()
        self.data += b' '
        with self.assertRaisesRegex(Stop, 'release-evidence-digest'):
            self.gate()

    def test_remote_assets_are_an_exact_set(self):
        self.publication()
        for asset in self.assets:
            with self.subTest(name=asset['name']), patch.dict(asset, digest='sha256:' + 'f' * 64), \
                    self.assertRaisesRegex(Stop, 'release-asset-mismatch'):
                self.gate()
        for assets in (self.assets[:-1], self.assets + self.assets[:1], self.assets[:-1] + self.assets[:1]):
            with patch.dict(self.release, assets=assets), self.assertRaises(Stop):
                self.gate()
