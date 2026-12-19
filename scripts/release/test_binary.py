"""Exercise the actual candidate pipeline with a local filesystem and an in-memory GitHub."""
import contextlib
import copy
import io
import json
import os
from pathlib import Path
import re
import subprocess
import tempfile
import tomllib
import unittest
from unittest.mock import patch
import urllib.error
import zipfile

import binary
import build_release as build
import candidate
from candidate import ANDROID_SIGNER, EXE, Stop
import check_signing
import crates_release
import evidence
import gates
import publish_release as publish
from test_candidate import SHA, CI, windows_archive, windows_fixture
import macos
from test_macos import image

VERSION = '0.1.0-beta.8'

ROOT = Path(__file__).resolve().parents[2]
MANUALS = (ROOT / 'docs/manual', ROOT / 'website/i18n/zh-Hans/docusaurus-plugin-content-docs/current')
SIGNATURE = f'Number of signers: 1\nSigner #1 certificate SHA-256 digest: {ANDROID_SIGNER}\n'
BADGING = (f"package: name='io.github.biulight.age_plugin_phone' versionCode='1004' versionName='{VERSION}' "
           "compileSdkVersion='36'\nnative-code: 'arm64-v8a'\n")


def tool(*args):
    if args[0] == 'xcrun':
        return 'Apple Swift version 6.2' if args[1] == 'swiftc' else '26.0'
    if args[0] == str(macos.BINARY):
        return f'age-plugin-phone {VERSION}'
    return {'uname': 'arm64', 'codesign': '', 'xcodebuild': 'Xcode 26.0', 'rustc': 'rustc 1.88.0 (fixture)', 'bun': '1.4.0', 'java': 'openjdk 17.0.16',
            'apksigner': SIGNATURE, 'aapt': BADGING}[Path(args[0]).name]


class API:
    def __init__(self):
        self.run = dict(id=20, run_attempt=1, path=gates.SIGNING_PATH, head_sha=SHA, workflow_id=2,
                        event='workflow_dispatch', head_branch='main', status='in_progress',
                        repository=dict(full_name=gates.REPOSITORY), head_repository=dict(full_name=gates.REPOSITORY))
        self.registry = dict(self.run, id=19, workflow_id=3, path=gates.RELEASE_PATH, status='completed',
                             conclusion='success', display_title=f'crates.io {VERSION} (preflight)')
        self.jobs = [dict(name=name, status='completed', conclusion='success', run_id=20, run_attempt=1, head_sha=SHA)
                     for name in ['metadata', 'windows', 'macos', 'android', 'assemble', 'publish']]
        self.jobs[-1].update(status='in_progress', conclusion=None)
        self.retry = []
        self.artifacts, self.downloads, self.writes = [], {}, []
        self.ref = self.annotation = self.current = None
        self.break_at = None

    def upload(self, directory, name, number, prefix):
        data = io.BytesIO()
        with zipfile.ZipFile(data, 'w', zipfile.ZIP_DEFLATED) as archive:
            for file in directory.iterdir():
                archive.write(file, file.name)
        blob = data.getvalue()
        checksum = evidence.digest(blob)
        self.downloads[f'https://api.github.com/repos/{gates.REPOSITORY}/actions/artifacts/{number}/zip'] = blob
        self.artifacts.append(dict(name=name, id=number, digest='sha256:' + checksum, expired=False,
                                   size_in_bytes=len(blob), workflow_run={'id': 20}))
        os.environ[prefix + '_ID'] = str(number)
        os.environ[prefix + '_DIGEST'] = checksum

    def pages(self, path, key):
        return {f'/actions/workflows/crates-release.yml/runs?event=workflow_dispatch&branch=main&head_sha={SHA}':
                [self.registry], '/actions/runs/19/attempts/1/jobs': [dict(self.jobs[0], name='preflight', run_id=19)],
                '/actions/runs/20/artifacts': self.artifacts, '/actions/runs/20/attempts/1/jobs': self.jobs,
                '/actions/runs/20/attempts/2/jobs': self.retry}[path]

    def get(self, path):
        return copy.deepcopy({
            '/actions/runs/19': self.registry, '/actions/runs/20': self.run,
            '/actions/workflows/alpha-release.yml': dict(path=gates.SIGNING_PATH, id=2, state='active'),
            '/actions/workflows/crates-release.yml': dict(path=gates.RELEASE_PATH, id=3, state='active'),
            '/git/tags/abc': self.annotation, '/releases/45': self.current,
            '/git/ref/tags/v' + VERSION: dict(object=self.ref), '/releases/tags/v' + VERSION: self.current,
        }[path])

    def tag(self, tag):
        return self.ref

    def release(self, tag):
        return copy.deepcopy(self.current)

    def write(self, path, fields, *, method='POST'):
        self.writes.append((method, path))
        if self.break_at == path:
            raise Stop('simulated-outage')
        if path == '/git/tags':
            self.annotation = dict(tag=fields['tag'], message=fields['message'],
                                   object=dict(type=fields['type'], sha=fields['object']))
            return dict(sha='abc')
        if path == '/git/refs':
            self.ref = dict(type='tag', sha=fields['sha'])
        elif path == '/releases':
            self.current = dict(fields, id=45, assets=[])
            return copy.deepcopy(self.current)
        elif path.startswith('/releases/45/assets?name='):
            assert self.current['draft']
            name = path.split('=')[1]
            assert all(a['name'] != name for a in self.current['assets'])
            self.current['assets'].append(dict(name=name, digest='sha256:' + evidence.digest(fields),
                                               size=len(fields), state='uploaded'))
            self.downloads[f'https://github.com/{gates.REPOSITORY}/releases/download/v{VERSION}/{name}'] = fields
        elif path == '/releases/45' and method == 'PATCH':
            assert self.current['draft'] and not fields['draft']
            self.current.update(fields, published_at='2026-12-17')
        else:
            raise AssertionError(path)


class CheckoutInputs(unittest.TestCase):
    def test_git_status_allows_ignored_outputs_but_cannot_hide_new_source(self):
        with tempfile.TemporaryDirectory() as tmp, contextlib.chdir(tmp):
            # Limit Git to the disposable fixture, including on CI and in hooks.
            with patch.dict(os.environ, GIT_DIR=str(Path.cwd() / '.git'), GIT_WORK_TREE=str(Path.cwd())):
                subprocess.run(['git', 'init', '--quiet'], check=True)
                subprocess.run(['git', 'config', '--local', 'status.showUntrackedFiles', 'no'], check=True)
                Path('.git/info/exclude').write_text('/target/\n/apps/mobile/node_modules/\n')
                for output in ('target/release/plugin.exe', 'apps/mobile/node_modules/fixture/index.js'):
                    Path(output).parent.mkdir(parents=True)
                    Path(output).write_text('ignored')
                check_signing.require_clean_checkout()
                Path('unexpected-input.kt').write_text('untracked')
                with self.assertRaisesRegex(Stop, '^dirty-checkout$'):
                    check_signing.require_clean_checkout()

    def test_published_cli_readme_matches_windows_distribution(self):
        desktop = ROOT / 'crates/desktop'
        manifest = tomllib.loads((desktop / 'Cargo.toml').read_text(encoding='utf-8'))['package']
        self.assertIn(manifest['readme'], manifest['include'])
        text = ' '.join((desktop / manifest['readme']).read_text(encoding='utf-8').split())
        self.assertNotIn('test-signed', text)
        for term in ('unsigned Windows x64 ZIP', '`install.ps1`', f'`{candidate.SUMS}`',
                     'SHA-256', 'signed Android ARM64 APK'):
            self.assertIn(term, text)

    def test_real_candidate_inputs_agree_before_staging(self):
        # The pipeline fixtures below synthesize manifests and notes. Exercise
        # the actual release inputs as well, without contacting the registry.
        with contextlib.chdir(ROOT):
            version = candidate.manifest_version()
            lock = tomllib.loads(Path('Cargo.lock').read_text(encoding='utf-8'))
            local = [(pkg['name'], pkg['version']) for pkg in lock['package'] if 'source' not in pkg]
            members = ('age-plugin-phone', 'age-plugin-phone-core', 'age-plugin-phone-platform-keys',
                       'age-plugin-phone-platform-storage', 'age-plugin-phone-mobile', 'tauri-plugin-phone-identity')
            self.assertCountEqual(local, [(name, version) for name in members])
            code = candidate.android_code()
            self.assertGreater(code, 1003)
            notes = build.notes(version)
            self.assertTrue(notes.startswith(f'# v{version} '))
            for name in (*(n for names in candidate.payloads(version).values() for n in names),
                         candidate.EVIDENCE, candidate.SUMS):
                self.assertIn(f'`{name}`', notes)
            self.assertIn(f"$releaseVersion = '{version}'".encode(), build.installer(version))

    def test_beta8_upgrade_instructions_match_build_inputs(self):
        with contextlib.chdir(ROOT):
            version = candidate.manifest_version()
            if version != VERSION:
                self.skipTest('Beta 8 candidate only')
            code = str(candidate.android_code())
            notes = build.notes(version)
        # Check the roles of both numbers, not a mention elsewhere in the notes.
        self.assertEqual(re.findall(r'Install build \*\*(\d+)\*\* over\s+\*\*(\d+)\*\*', notes),
                         [(code, '1003')])
        self.assertEqual(re.findall(r'`age-plugin-phone ([^`\s]+)`', notes), [version])
        self.assertIn('seven other downloads and both inner executables', ' '.join(notes.split()))
        signing = (ROOT / 'docs/release-signing.md').read_text(encoding='utf-8')
        self.assertEqual(re.findall(r'Before signing, check build\s+`(\d+)`', signing), [code])

        apk, _ = candidate.android_files(version)
        archive, installer = candidate.payloads(version)['windows']
        url = f'https://github.com/{gates.REPOSITORY}/releases/download/v{version}/{installer}'
        for root in MANUALS:
            with self.subTest(manual=root):
                windows = (root / 'installation/windows.md').read_text(encoding='utf-8')
                self.assertEqual(re.findall(r"Invoke-WebRequest .*?-Uri '([^']+)'", windows), [url])
                self.assertIn('AGE_PLUGIN_PHONE_VERSION', windows)
                for name in (archive, apk):
                    self.assertIn(f'Get-FileHash .\\{name} -Algorithm SHA256', windows)
                self.assertIn(f'`adb install -r .\\{apk}`', windows)
                mac = (root / 'installation/macos.md').read_text(encoding='utf-8')
                for page in (windows, mac):
                    for field, value in [('release_version', version), ('version_code', code),
                                         ('signature_verification', 'passed')]:
                        self.assertEqual(re.findall(rf'`{field}: ([^`]+)`', page), [value])
                self.assertIn(f'`{apk}`', mac)
                self.assertIn(f'v{version}', mac)
                self.assertNotIn('Optional: verify the APK', windows + mac)
                self.assertNotIn('可选：核对 APK', windows + mac)
                self.assertIn(f"release_version='{version}'".encode(), build.installer(version, 'install.sh'))
                # Build numbers belong to the release notes and verification fields above.
                # Check the upgrade path and version in the user-facing guides.
                recovery = (root / 'guides/recovery.md').read_text(encoding='utf-8')
                upgrade = recovery.partition('{#upgrade-in-place}')[2].partition('<details>')[0]
                self.assertIn(f'`{version}`', upgrade)
                for platform in ('windows', 'macos'):
                    self.assertIn(f'(../installation/{platform}.md)', upgrade)
                releases = (root / 'reference/releases.md').read_text(encoding='utf-8')
                summary = releases.partition('{#beta-8}')[2].partition('## Beta 7')[0]
                self.assertIn(f'(https://github.com/{gates.REPOSITORY}/releases/tag/v{version})', summary)
                self.assertIn('(../guides/recovery.md#upgrade-in-place)', summary)

    def test_macos_verification_precedes_use_in_both_manuals(self):
        archive, installer = candidate.payloads(VERSION)['macos']
        url = f'https://github.com/{gates.REPOSITORY}/releases/download/v{VERSION}/{installer}'
        for root in MANUALS:
            with self.subTest(manual=root):
                text = (root / 'installation/macos.md').read_text(encoding='utf-8')
                blocks = re.findall(r'^```sh\n(.*?)^```', text, re.M | re.S)
                commands = [line for block in blocks for line in block.splitlines()]
                # Each download must be checked before use. The archive is extracted
                # into plugin/, so hash that copy before invoking the installed CLI.
                steps = [f"curl -fsSL '{url}' -o {installer}", f'shasum -a 256 {installer}',
                         f'sh ./{installer}', f'shasum -a 256 {archive}',
                         f'tar -xzf {archive} -C plugin', f'shasum -a 256 plugin/{macos.CLI}',
                         f'"$HOME/.local/bin/{macos.CLI}" --version']
                self.assertEqual([line for line in commands if line in steps], steps)

    def test_beta7_publication_date(self):
        date = 'December 18, 2026'
        self.assertIn(f'`0.1.0-beta.7`, {date}', (ROOT / 'README.md').read_text(encoding='utf-8'))
        self.assertIn(f'v0.1.0-beta.7.md) shipped on {date}', (ROOT / 'docs/roadmap.md').read_text(encoding='utf-8'))
        self.assertIn('## [0.1.0-beta.7] - 2026-12-18', (ROOT / 'CHANGELOG.md').read_text(encoding='utf-8'))

    def test_windows_verification_precedes_use_in_both_manuals(self):
        archive = candidate.payloads(VERSION)['windows'][0]
        for root in MANUALS:
            with self.subTest(manual=root):
                text = (root / 'installation/windows.md').read_text(encoding='utf-8')
                blocks = re.findall(r'^```powershell\n(.*?)^```', text, re.M | re.S)
                steps = [r'-OutFile .\install.ps1', r'Get-FileHash .\install.ps1 ', r'.\install.ps1',
                         f'Get-FileHash .\\{archive} ', f'Expand-Archive -LiteralPath .\\{archive} ',
                         r'Get-FileHash .\plugin\age-plugin-phone.exe ', 'where.exe age-plugin-phone',
                         '& $pluginExe --version']
                positions = []
                for step in steps:
                    hits = [i for i, block in enumerate(blocks)
                            if (step in block.splitlines() if step == r'.\install.ps1' else step in block)]
                    self.assertEqual(len(hits), 1, step)
                    positions.append(hits[0])
                self.assertEqual(positions, sorted(set(positions)))
                self.assertNotIn('<details>', text[:text.index(r'Get-FileHash .\install.ps1')])

    def test_windows_lookup_precedes_separate_verified_invocation(self):
        quickstart = ROOT / 'docs/windows-beta-quickstart.md'
        for page in [quickstart, *(root / 'installation/windows.md' for root in MANUALS)]:
            with self.subTest(page=page):
                text = page.read_text(encoding='utf-8')
                blocks = re.findall(r'^```powershell\n(.*?)^```', text, re.M | re.S)
                lookup = ('where.exe age-plugin-phone\nGet-Command age-plugin-phone.exe -All\n'
                          'Get-Command age-plugin-phone -All\n')
                self.assertIn(lookup, blocks)
                invocation = blocks[blocks.index(lookup) + 1:]
                self.assertTrue(invocation)
                self.assertRegex(invocation[0], r'^\$pluginExe = .+\n& \$pluginExe --version\n& \$pluginExe status\n$')
                self.assertNotRegex(''.join(blocks), r'(?im)^\s*age-plugin-phone(?:\.exe)?\s+(--version|status)\b')
        preamble = quickstart.read_text(encoding='utf-8').partition('## Prerequisites')[0]
        self.assertRegex(' '.join(preamble.split()), r'only the original stub.*only the independent recovery identity'
                         r'.*before updating either device.*desktop first.*Skip pairing')


class Pipeline(unittest.TestCase):
    def setUp(self):
        root = self.enterContext(tempfile.TemporaryDirectory())
        self.enterContext(contextlib.chdir(root))
        self.enterContext(patch.dict(os.environ, dict(GITHUB_RUN_ID='20', GITHUB_RUN_ATTEMPT='1',
            EXPECTED_COMMIT=SHA, GITHUB_SHA=SHA, ACCEPTANCE_ONLY='false', RUNNER_TEMP=root,
            ANDROID_HOME='sdk', GITHUB_OUTPUT='outputs'), clear=True))
        self.api = API()
        self.enterContext(patch('gates.request', side_effect=lambda url, token=None: self.api.downloads[url]))
        self.enterContext(patch('subprocess.run', side_effect=AssertionError('unexpected process')))
        self.enterContext(patch('build_release.command', side_effect=tool))
        self.enterContext(patch('check_signing.dispatch_gate', return_value=CI))
        self.status = b''

        def checkout(cmd, **kwargs):
            if cmd[:3] == ['git', 'status', '--porcelain']:
                self.assertIn('--untracked-files=normal', cmd)
                return self.status
            if cmd == ['git', 'rev-parse', 'HEAD']:
                return SHA
            if cmd == ['scripts/check-release-version.sh']:
                return VERSION
            self.fail('unexpected command')
        self.enterContext(patch('subprocess.check_output', side_effect=checkout))
        self.enterContext(patch('binary.ReleaseAPI', return_value=self.api))
        Path('docs/releases').mkdir(parents=True)
        notes = Path(f'docs/releases/v{VERSION}.md')
        notes.write_bytes((ROOT / notes).read_bytes())
        self.template = (ROOT / 'install.ps1').read_bytes().replace(b'\r\n', b'\n')
        Path('install.ps1').write_bytes(self.template.replace(b'\n', b'\r\n'))
        for path in ('install.sh', 'LICENSE', 'docs/macos-quickstart.md'):
            Path(path).write_bytes((ROOT / path).read_bytes())
        self.apk = Path('apps/mobile/src-tauri/gen/android/app/build/outputs/apk/arm64/release/app.apk')
        self.apk.parent.mkdir(parents=True)
        Path('apps/mobile/src-tauri/tauri.conf.json').write_text(json.dumps(
            dict(version=VERSION, bundle=dict(android=dict(versionCode=1004)))))
        Path('apps/mobile/package.json').write_text(json.dumps(dict(version=VERSION)))
        cargo = (ROOT / 'Cargo.toml').read_text()
        Path('Cargo.toml').write_text(cargo.replace(tomllib.loads(cargo)['workspace']['package']['version'], VERSION))
        self.apk.write_bytes(b'synthetic apk')

    def step(self, operation):
        Path('outputs').write_bytes(b'')
        with patch('sys.argv', ['binary.py', operation]):
            binary.main()
        return dict(line.split('=', 1) for line in Path('outputs').read_text().splitlines())

    def sources(self):
        os.environ['CANDIDATE'] = self.step('metadata')['candidate']
        self.step('before-windows')
        Path('target/release').mkdir(parents=True)
        Path('target/release', EXE).write_bytes(windows_fixture())
        Path('platform').mkdir()
        windows_archive(Path('platform', candidate.payloads(VERSION)['windows'][0]), windows_fixture(), VERSION)
        self.step('before-macos')
        macos.BINARY.parent.mkdir(parents=True)
        macos.BINARY.write_bytes(image())
        for index, platform in enumerate(['windows', 'android', 'macos']):
            out = self.step(platform)
            Path('platform').rename(platform)
            self.api.upload(Path(platform), out['name'], 41 + index, platform.upper())

    def freeze(self):
        self.sources()
        outputs = self.step('assemble')
        self.api.upload(Path('candidate'), outputs['name'], 44, 'FROZEN')
        os.environ['EVIDENCE_DIGEST'] = outputs['evidence_sha256']

    def retry(self):
        self.api.jobs[-1].update(status='completed', conclusion='failure')
        self.api.retry = [dict(self.api.jobs[-1], run_attempt=2, status='in_progress', conclusion=None)]
        self.api.run.update(run_attempt=2)
        os.environ['GITHUB_RUN_ATTEMPT'] = '2'
        self.api.break_at = None

    def test_end_to_end_and_registry_binding(self):
        self.freeze()
        self.step('publish')
        public = self.api.current
        self.assertEqual((public['draft'], public['prerelease'], public['make_latest']), (False, True, 'false'))
        self.assertTrue(public['body'].startswith(build.notes(VERSION) + '\n\n'))
        self.assertEqual(len(public['assets']), 8)
        installer = Path('candidate/install.ps1').read_bytes()
        self.assertEqual(installer, self.template.replace(build.VERSION_TOKEN, VERSION.encode('ascii')))
        self.assertIn(b"$releaseVersion = '0.1.0-beta.8'", installer)
        self.assertIn(b"release_version='0.1.0-beta.8'", Path('candidate/install.sh').read_bytes())
        doc = evidence.read(Path('candidate/release-evidence.json').read_bytes())
        self.assertEqual(doc['schema_version'], 2)
        self.assertEqual(doc['sources']['macos']['signing'], 'ad-hoc')
        self.assertEqual(len(Path('candidate/SHA256SUMS.txt').read_text().splitlines()), 9)
        self.assertIn(f"{evidence.digest(image())}  age-plugin-phone\n", Path('candidate/SHA256SUMS.txt').read_text())
        self.assertNotIn(build.VERSION_TOKEN, installer)
        self.assertIn(f"{evidence.digest(installer)}  install.ps1\n", Path('candidate/SHA256SUMS.txt').read_text())
        self.assertEqual(self.api.annotation['object'], dict(type='commit', sha=SHA))
        self.api.run.update(status='completed', conclusion='success')
        self.api.jobs[-1].update(status='completed', conclusion='success')
        proof = gates.published_release_gate(self.api, SHA, VERSION, CI)
        self.assertEqual(proof['frozen_artifact_id'], 44)
        crates_release.bind_binary_proof(proof)
        fingerprint = Path('outputs').read_text().strip().split('=')[1]
        with patch.dict(os.environ, EXPECTED_BINARY_PROOF=fingerprint):
            crates_release.bind_binary_proof(proof)
            with self.assertRaisesRegex(Stop, 'binary-release-changed'):
                crates_release.bind_binary_proof(dict(proof, frozen_artifact_id=45))

    def test_acceptance_only_never_creates_a_candidate(self):
        os.environ['ACCEPTANCE_ONLY'] = 'true'
        Path('install.ps1').unlink()
        os.environ['CANDIDATE'] = self.step('metadata')['candidate']
        self.assertIn('android-acceptance', self.step('android')['name'])
        for op in ['windows', 'macos', 'before-macos', 'assemble', 'publish']:
            with self.assertRaises(Stop):
                self.step(op)
        self.assertFalse(self.api.writes)

    def test_preflight_and_template_are_required_before_signing(self):
        for changes in [dict(conclusion='cancelled'), dict(head_sha='b' * 40), dict(run_attempt=2),
                        dict(display_title='other')]:
            with patch.dict(self.api.registry, changes), self.assertRaises(Stop):
                self.step('metadata')
        for data in (b'', build.VERSION_TOKEN * 2):
            Path('install.ps1').write_bytes(data)
            with self.assertRaisesRegex(Stop, 'installer-version-token'):
                self.step('metadata')
        Path('install.ps1').unlink()
        with self.assertRaisesRegex(Stop, 'installer-missing'):
            self.step('metadata')

    def test_beta6_build_number_or_invalid_notes_stop_candidate_preparation(self):
        config = Path('apps/mobile/src-tauri/tauri.conf.json')
        original = config.read_bytes()
        for code in (1001, 1002, 1003, True, '1004'):
            config.write_text(json.dumps(dict(version=VERSION, bundle=dict(android=dict(versionCode=code)))))
            with self.subTest(code=code), self.assertRaisesRegex(Stop, 'android-(build-not-newer|version-code)'):
                self.step('metadata')
        config.write_bytes(original)
        for body in ('  ', '<!-- age-plugin-phone-forged -->'):
            Path(f'docs/releases/v{VERSION}.md').write_text(body)
            with self.assertRaisesRegex(Stop, 'invalid-release-notes'):
                self.step('metadata')
        self.assertFalse(self.api.writes)

    def test_mixed_build_attempt_and_substituted_source(self):
        self.sources()
        for change in (dict(GITHUB_RUN_ATTEMPT='2'), dict(WINDOWS_ID='55'), dict(MACOS_ID='41'), dict(MACOS_DIGEST='e' * 64), dict(ANDROID_DIGEST='b' * 64)):
            with patch.dict(os.environ, change), self.assertRaises(Stop):
                self.step('assemble')
        self.api.artifacts[1]['expired'] = True
        with self.assertRaisesRegex(Stop, 'invalid-artifact'):
            self.step('assemble')

    def test_installer_must_match_checkout_at_assembly_and_publication(self):
        self.sources()
        Path('install.ps1').write_bytes(self.template + b'# changed\n')
        with self.assertRaisesRegex(Stop, 'installer-mismatch'):
            self.step('assemble')
        self.assertFalse(Path('candidate').exists())
        Path('install.ps1').write_bytes(self.template)
        outputs = self.step('assemble')
        self.api.upload(Path('candidate'), outputs['name'], 44, 'FROZEN')
        os.environ['EVIDENCE_DIGEST'] = outputs['evidence_sha256']
        Path('install.ps1').write_bytes(self.template + b'# changed\n')
        with self.assertRaisesRegex(Stop, 'installer-mismatch'):
            self.step('publish')
        self.assertFalse(self.api.writes)

    def test_mac_script_matches_both_before_and_after_freeze(self):
        template = Path('install.sh')
        data = template.read_bytes()
        template.unlink()
        with self.assertRaisesRegex(Stop, 'installer-missing'):
            self.step('metadata')
        template.write_bytes(data)
        self.sources()
        template.write_bytes(data + b'# altered')
        with self.assertRaisesRegex(Stop, 'installer-mismatch'):
            self.step('assemble')
        template.write_bytes(data)
        outputs = self.step('assemble')
        self.api.upload(Path('candidate'), outputs['name'], 44, 'FROZEN')
        os.environ['EVIDENCE_DIGEST'] = outputs['evidence_sha256']
        template.write_bytes(data + b'# altered')
        with self.assertRaisesRegex(Stop, 'installer-mismatch'):
            self.step('publish')
        self.assertFalse(self.api.writes)

    def test_mac_policy_and_frozen_archive_are_mandatory(self):
        self.freeze()
        doc = evidence.read(Path('candidate/release-evidence.json').read_bytes())
        expected = json.loads(os.environ['CANDIDATE'])
        for change in (dict(signing='developer-id'), dict(notarized=True), dict(deployment_target='15.0')):
            with patch.dict(doc['sources']['macos'], change), self.assertRaisesRegex(Stop, 'macos-policy'):
                evidence.inventory(doc, expected)
        doc['sources']['macos']['executable_sha256'] = '0' * 64
        for name, data in evidence.metadata(doc).items():
            Path('candidate', name).write_bytes(data)
        with io.BytesIO() as blob:
            with zipfile.ZipFile(blob, 'w') as archive:
                for path in Path('candidate').iterdir():
                    archive.write(path, path.name)
            with self.assertRaisesRegex(Stop, 'macos-exe-mismatch'):
                evidence.check_frozen(blob.getvalue(), evidence.inventory(doc, expected), doc)

    def test_unchanged_head_does_not_authorize_dirty_build_or_publication(self):
        self.freeze()
        for status in (b' M plugins/example/UnwrapOperationState.kt', b'M  apps/mobile/build.gradle.kts',
                       b' M crates/desktop/src/main.rs', b' M Cargo.lock', b'?? private-marker',
                       b' D install.ps1'):
            self.status = status
            for operation in ('metadata', 'before-windows', 'windows', 'before-macos', 'macos', 'before-sign', 'check-key', 'android',
                              'assemble', 'publish'):
                with self.subTest(operation=operation, status=status), self.assertRaisesRegex(Stop, '^dirty-checkout$'):
                    self.step(operation)
            with patch.dict(os.environ, ACCEPTANCE_ONLY='true'), self.assertRaisesRegex(Stop, '^dirty-checkout$'):
                self.step('before-sign')
        self.assertFalse(self.api.writes)

    def test_unavailable_git_status_stops_before_network_or_signing(self):
        error = subprocess.CalledProcessError(128, candidate.CHECKOUT_STATUS, stderr=b'private-marker')
        with patch('subprocess.check_output', side_effect=error), \
                self.assertRaisesRegex(Stop, '^checkout-status-unavailable$'):
            self.step('metadata')
        self.assertFalse(self.api.writes)

    def test_signing_gate_after_approval_for_both_modes(self):
        for mode in ('false', 'true'):
            os.environ['ACCEPTANCE_ONLY'] = mode
            os.environ['CANDIDATE'] = self.step('metadata')['candidate']
            self.step('before-sign')
            for change in (dict(GITHUB_RUN_ATTEMPT='2'), dict(GITHUB_RUN_ID='21'), dict(GITHUB_SHA='b' * 40)):
                with patch.dict(os.environ, change), patch('binary.check_key') as key:
                    for operation in ('before-sign', 'check-key'):
                        with self.assertRaisesRegex(Stop, 'build-context'):
                            self.step(operation)
                    key.assert_not_called()
            for error in ('main-moved', 'ci-not-successful'):
                with patch('check_signing.verify', side_effect=Stop(error)), self.assertRaisesRegex(Stop, error):
                    self.step('before-sign')
            with patch.dict(self.api.registry, conclusion='failure'):
                if mode == 'true':
                    self.step('before-sign')
                else:
                    with self.assertRaisesRegex(Stop, 'registry-preflight-failed'):
                        self.step('before-sign')

    def test_recheck_apk_before_remote_mutation(self):
        self.freeze()
        with patch('build_release.verify_apk', side_effect=Stop('wrong-apk')), self.assertRaisesRegex(Stop, 'wrong-apk'):
            self.step('publish')
        for change in (dict(FROZEN_ID='21'), dict(FROZEN_DIGEST='f' * 64), dict(EVIDENCE_DIGEST='f' * 64)):
            with patch.dict(os.environ, change), self.assertRaises(Stop):
                self.step('publish')
        self.assertFalse(self.api.writes)

    def test_publish_only_retry_resumes_exact_draft(self):
        self.freeze()
        self.api.break_at = '/releases/45/assets?name=install.ps1'
        with self.assertRaisesRegex(Stop, 'simulated-outage'):
            self.step('publish')
        self.assertTrue(self.api.current['draft'])
        self.retry()
        for change in (dict(body='unrelated'), dict(prerelease=False), dict(draft=False)):
            with patch.dict(self.api.current, change), self.assertRaises(Stop):
                self.step('publish')
        with patch.dict(self.api.annotation['object'], sha='0' * 40), self.assertRaises(Stop):
            self.step('publish')
        with patch.dict(self.api.current['assets'][0], digest='sha256:' + '0' * 64), self.assertRaises(Stop):
            self.step('publish')
        self.step('publish')
        self.assertEqual(len(self.api.current['assets']), 8)
        self.assertFalse(self.api.current['draft'])
        self.assertEqual(self.api.writes.count(('POST', '/git/refs')), 1)
        self.assertEqual(self.api.writes.count(('PATCH', '/releases/45')), 1)

    def test_publication_stops_on_drift_before_or_after_promotion(self):
        self.freeze()
        real = self.api.write
        def corrupt(path, fields, **kw):
            result = real(path, fields, **kw)
            if path.endswith('install.ps1') or kw.get('method') == 'PATCH':
                self.api.current['assets'][0]['digest'] = 'sha256:' + 'f' * 64
            return result
        with patch.object(self.api, 'write', side_effect=corrupt):
            with self.assertRaisesRegex(Stop, 'release-asset-mismatch'):
                self.step('publish')
            self.assertTrue(self.api.current['draft'])
            self.api.current['assets'][0]['digest'] = 'sha256:' + evidence.digest(Path('candidate/SHA256SUMS.txt').read_bytes())
            self.retry()
            with self.assertRaisesRegex(Stop, 'release-asset-mismatch'):
                self.step('publish')
            self.assertFalse(self.api.current['draft'])
            before = list(self.api.writes)
            with self.assertRaises(Stop):
                self.step('publish')
            self.assertEqual(self.api.writes, before)

    def test_no_write_retry_after_a_successful_publication(self):
        self.freeze()
        self.step('publish')
        before = list(self.api.writes)
        self.retry()
        self.api.jobs[-1]['conclusion'] = 'success'
        with self.assertRaisesRegex(Stop, 'already-published'):
            self.step('publish')
        self.assertEqual(self.api.writes, before)

    def test_starter_requires_manual_cleanup_only_on_matching_private_draft(self):
        self.freeze()
        real = self.api.write
        starter = dict(name='install.ps1', state='starter', size=0, digest=None)

        def upstream_failure(path, fields, **kw):
            if path.endswith('install.ps1'):
                self.api.current['assets'].append(starter)
                raise urllib.error.HTTPError(path, 502, 'Bad Gateway', {}, None)
            return real(path, fields, **kw)

        with patch.object(self.api, 'write', side_effect=upstream_failure), self.assertRaisesRegex(
                Stop, 'draft-empty-starter'):
            self.step('publish')
        self.retry()
        assets = self.api.current['assets']
        before = list(self.api.writes)
        with self.assertRaisesRegex(Stop, 'draft-empty-starter'):
            self.step('publish')
        for change in (dict(size=1), dict(size=False), dict(state='uploaded'),
                       dict(digest='sha256:' + 'a' * 64), dict(name='unknown')):
            with patch.dict(starter, change), self.assertRaisesRegex(Stop, 'release-asset-mismatch'):
                self.step('publish')
        with patch.dict(self.api.current, draft=False), self.assertRaisesRegex(Stop, 'different-or-public'):
            self.step('publish')
        with patch.dict(self.api.current, assets=assets + [starter]), self.assertRaisesRegex(Stop, 'release-asset-mismatch'):
            self.step('publish')
        self.assertEqual(self.api.writes, before)
        assets.remove(starter)  # Simulate the operator's manual cleanup.
        self.step('publish')
        self.assertFalse(self.api.current['draft'])
        self.assertNotIn('DELETE', [method for method, _ in self.api.writes])

    def test_ambiguous_502_does_not_reupload_or_publish(self):
        self.freeze()
        real = self.api.write

        def lost_response(path, fields, **kw):
            result = real(path, fields, **kw)
            if path.endswith('install.ps1'):
                raise urllib.error.HTTPError(path, 502, 'Bad Gateway', {}, None)
            return result

        with patch.object(self.api, 'write', side_effect=lost_response), self.assertRaisesRegex(
                Stop, 'draft-upload-uncertain'):
            self.step('publish')
        self.assertTrue(self.api.current['draft'])
        self.retry()
        self.step('publish')
        self.assertEqual(self.api.writes.count(('POST', '/releases/45/assets?name=install.ps1')), 1)

    def test_publication_rechecks_artifacts_after_upload(self):
        self.freeze()
        real = self.api.write
        saved = copy.deepcopy(self.api.artifacts)

        def expire(path, fields, **kw):
            result = real(path, fields, **kw)
            if path.endswith('install.ps1'):
                self.api.artifacts[0]['expired'] = True
            return result
        with patch.object(self.api, 'write', side_effect=expire), self.assertRaisesRegex(Stop, 'invalid-artifact'):
            self.step('publish')
        self.assertTrue(self.api.current['draft'])
        self.retry()
        self.api.artifacts = saved
        original = self.api.pages
        for index, change in [(1, dict(id=99)), (1, dict(digest='sha256:' + 'e' * 64)),
                              (3, dict(name='other')), (2, dict(name='other')), (2, dict(digest='sha256:' + 'd' * 64))]:
            def drift(path, key):
                result = original(path, key)
                if key == 'artifacts':
                    snapshot = copy.deepcopy(result)
                    if drift.once:
                        snapshot[index].update(change)
                    drift.once = True
                    return snapshot
                return result
            drift.once = False
            with patch.object(self.api, 'pages', side_effect=drift), self.assertRaises(Stop):
                self.step('publish')
            self.assertTrue(self.api.current['draft'])
        self.step('publish')
        self.assertFalse(self.api.current['draft'])

    def test_channel_flags(self):
        for version, channel in [('0.1.0-rc.1', 'rc'), ('0.1.0', 'stable')]:
            api = API()
            expected = evidence.context(version, SHA, 20, 1, CI)
            self.assertEqual(expected['channel'], channel)
            with patch('build_release.notes', return_value='fixture'), patch('build_release.recheck'):
                publish.promote(api, expected, 'marker', {}, None, False, lambda: None)
            self.assertEqual(api.current['prerelease'], channel != 'stable')
            self.assertEqual(api.current['make_latest'], 'true' if channel == 'stable' else 'false')


class PlatformChecks(unittest.TestCase):
    def test_apk_identity(self):
        with patch.dict(os.environ, ANDROID_HOME='sdk'):
            for signature, badging in [
                    (SIGNATURE.replace('signers: 1', 'signers: 2'), BADGING), (SIGNATURE * 2, BADGING),
                    (SIGNATURE.replace(ANDROID_SIGNER, 'f' * 64), BADGING), ('', BADGING),
                    (SIGNATURE, BADGING.replace('_phone', '_phone.wifipoc')), (SIGNATURE, BADGING + 'application-debuggable'),
                    (SIGNATURE, BADGING.replace('1004', '1003')), (SIGNATURE, BADGING.replace(VERSION, '0.1.0')),
                    (SIGNATURE, BADGING.replace('arm64-v8a', 'x86_64')), (SIGNATURE, BADGING + "native-code: 'x86'\n")]:
                with patch('build_release.command', side_effect=[signature, badging]), self.assertRaises(Stop):
                    build.verify_apk(Path('test.apk'), VERSION, 1004)

    def test_keystore_requires_both_registered_and_public_pin(self):
        pin = evidence.digest(b'fixture certificate')
        env = dict(ANDROID_CERTIFICATE_SHA256=pin.upper(), KEYSTORE='fixture', ANDROID_KEY_ALIAS='test')
        with patch.dict(os.environ, env), patch('build_release.ANDROID_SIGNER', pin), \
                patch('subprocess.check_output', return_value=b'fixture certificate') as export:
            build.check_key()
            export.return_value = b'wrong certificate'
            with self.assertRaisesRegex(Stop, 'android-keystore-signer'):
                build.check_key()
            with patch.dict(os.environ, ANDROID_CERTIFICATE_SHA256='a' * 64), self.assertRaisesRegex(Stop, 'registered'):
                build.check_key()

    def test_permissions_and_job_contract(self):
        workflow = (ROOT / '.github/workflows/alpha-release.yml').read_text()
        self.assertNotIn('WINDOWS_TEST', workflow)
        self.assertNotIn('signtool', workflow.lower())
        self.assertEqual(workflow.count('contents: write'), 1)
        self.assertNotIn('id-token: write', workflow)
        self.assertEqual(workflow.count('persist-credentials: false'), 6)
        for use in re.findall(r'uses: [^@]+@(\S+)', workflow):
            self.assertRegex(use, '^[0-9a-f]{40}$')
        before, android = workflow.split('\n  android:\n')
        mac = before.split('\n  macos:\n')[1]
        self.assertLess(mac.index('actions/setup-python@'), mac.index('binary.py before-macos'))
        self.assertIn("python-version: '3.13'", mac)
        self.assertLess(before.index('binary.py before-windows'), before.index('cargo build --release'))
        self.assertLess(android.index('bun install --frozen-lockfile'), android.index('binary.py before-sign'))
        android, after = android.split('\n  assemble:\n')
        self.assertNotIn('secrets.', before + after)
        self.assertIn('environment: alpha-release\n', android)
        self.assertIn('actions: read', android)
        self.assertLess(android.index('binary.py before-sign'), android.index('secrets.'))
        self.assertIn('environment: alpha-release-publish', after.split('\n  publish:\n')[1])
        self.assertIn('needs: [metadata, windows, macos, android]', after)
        self.assertIn('needs: [metadata, assemble]', after)
        self.assertEqual(workflow.count('!inputs.acceptance_only'), 4)
        self.assertEqual(workflow.count('retention-days: 90'), 4)
