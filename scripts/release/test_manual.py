"""Offline checks for the published examples. Never execute commands from Markdown."""
import contextlib
from itertools import groupby
import json
from pathlib import Path, PurePosixPath
import re
import shlex
import unittest

import candidate

ROOT = Path(__file__).resolve().parents[2]
MANUALS = (ROOT / 'docs/manual', ROOT / 'website/i18n/zh-Hans/docusaurus-plugin-content-docs/current')


def release_order(version):
    channel = candidate.channel(version)
    return ('beta', 'rc', 'stable').index(channel), int(version.rsplit('.', 1)[1])


def manual_release(data, workspace_version, workspace_code):
    # The protected build can be ahead of the public downloads during acceptance.
    record = json.loads(data, object_pairs_hook=candidate.unique_object)
    candidate.require(isinstance(record, dict) and set(record) == {'version', 'version_code'},
                      'manual-release-fields')
    version, code = record['version'], record['version_code']
    candidate.require(type(code) is int and code > 0, 'manual-release-code')
    candidate.require(release_order(version) <= release_order(workspace_version)
                      and candidate.requires_macos(version), 'manual-release-version')
    candidate.require(code == workspace_code if version == workspace_version else code < workspace_code,
                      'manual-release-code-mismatch')
    return version, code


class ManualRelease(unittest.TestCase):
    def test_candidate_can_advance_before_publication(self):
        for public, workspace in [('0.1.0-beta.8', '0.1.0-beta.10'), ('0.1.0-beta.8', '0.1.0-rc.1'),
                                  ('0.1.0-rc.1', '0.1.0-rc.2'), ('0.1.0-rc.2', '0.1.0')]:
            with self.subTest(public=public, workspace=workspace):
                data = json.dumps(dict(version=public, version_code=1004))
                self.assertEqual(manual_release(data, workspace, 1005), (public, 1004))
                updated = json.dumps(dict(version=workspace, version_code=1005))
                self.assertEqual(manual_release(updated, workspace, 1005), (workspace, 1005))

    def test_final_can_follow_rc1_directly_but_must_advance_android_build(self):
        rc1 = json.dumps(dict(version='0.1.0-rc.1', version_code=1005))
        self.assertEqual(manual_release(rc1, '0.1.0', 1006), ('0.1.0-rc.1', 1005))
        with self.assertRaisesRegex(candidate.Stop, 'manual-release-code-mismatch'):
            manual_release(rc1, '0.1.0', 1005)

    def test_invalid_public_record(self):
        for data in ['{}', '{"version":"0.1.0-rc.1","version_code":1005,"version_code":1005}',
                     '{"version":"0.1.0-rc.1","version_code":1005,"extra":1}']:
            with self.subTest(data=data), self.assertRaises(candidate.Stop):
                manual_release(data, '0.1.0-rc.1', 1005)
        for version, code in [('0.1.0', 1004), ('0.1.0-rc.2', 1004), ('0.1.0-rc.01', 1004),
                              ('0.1.0-beta.7', 1003), ('0.1.0-beta.8', True), ('0.1.0-beta.8', 0),
                              ('0.1.0-beta.8', 1005), ('0.1.0-rc.1', 1004)]:
            with self.subTest(version=version, code=code), self.assertRaises(candidate.Stop):
                manual_release(json.dumps(dict(version=version, version_code=code)), '0.1.0-rc.1', 1005)


def commands(text):
    # Only the simple, one-line examples used in the guides. Normalize quoting
    # and path separators without interpreting variables or invoking a shell.
    for block in re.findall(r'^```(?:sh|bash|zsh|powershell|pwsh)\s*\n(.*?)^```', text, re.M | re.S):
        for line in block.splitlines():
            words = shlex.shlex(line.replace('\\', '/'), posix=True, punctuation_chars=';|&')
            words.whitespace_split = True
            for separator, args in groupby(words, lambda word: word in (';', '&&', '|', '||')):
                if not separator:
                    yield [word.removeprefix('./') for word in args]


def is_invocation(args):
    if args[0] == '&' and len(args) > 1:
        return args[1].startswith('$') or PurePosixPath(args[1].lower()).name == candidate.EXE
    return PurePosixPath(args[0].lower()).name in ('age-plugin-phone', candidate.EXE)


class Manual(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        with contextlib.chdir(ROOT):
            cls.version, cls.code = manual_release((ROOT / 'docs/manual-release.json').read_bytes(),
                                                   candidate.manifest_version(), candidate.android_code())
            if not (ROOT / f'docs/releases/v{cls.version}.md').is_file():
                raise AssertionError('Missing published release notes')
        cls.files = candidate.payloads(cls.version)
        cls.base = f'https://github.com/{candidate.REPOSITORY}/releases'

    def test_release_references(self):
        for root in MANUALS:
            for platform in ('macos', 'windows'):
                page = root / f'installation/{platform}.md'
                with self.subTest(page=page):
                    text = page.read_text(encoding='utf-8')
                    assets = (*self.files[platform], *self.files['android'], candidate.SUMS)
                    urls = set(re.findall(r"""https?://[^\s'"`()]+/releases/download/[^\s'"`()]+""", text))
                    self.assertEqual(urls, {f'{self.base}/download/v{self.version}/{name}' for name in assets})
                    tags = set(re.findall(r'https://[^\s)]+/releases/tag/[^\s)]+', text))
                    self.assertEqual(tags, {f'{self.base}/tag/v{self.version}'})
                    cargo = re.findall(r"""cargo install age-plugin-phone --version ['"]?=([^\s'"]+)""", text)
                    self.assertEqual(set(cargo), {self.version})
                    self.assertNotIn('version_code', text)
                    self.assertNotRegex(text, rf'\b{self.code}\b')
                    for key, expected in [('release_version', self.version), ('signature_verification', 'passed')]:
                        self.assertEqual(set(re.findall(rf'\b{key}:\s*([\w.-]+)', text)), {expected}, key)
                    apks = re.findall(r"""adb\s+install\s+-r\s+["']?(?:\.[\\/])?([^\s`"']+)""", text)
                    self.assertEqual(set(apks), {self.files['android'][0]})
            with self.subTest(manual=root):
                recovery = (root / 'guides/recovery.md').read_text(encoding='utf-8')
                releases = (root / 'reference/releases.md').read_text(encoding='utf-8')
                self.assertRegex(recovery, rf'(?<![\w.-]){re.escape(self.version)}(?![\w.-])')
                self.assertIn(f'{self.base}/tag/v{self.version}', re.findall(r'https://[^\s)]+', releases))

    def check_examples(self, text, platform):
        archive, installer = self.files[platform]
        exe = candidate.EXE if platform == 'windows' else candidate.EXE.removesuffix('.exe')
        checked = set()
        extracted = None
        downloaded = installed = invoked = False
        for args in commands(text):
            tool = PurePosixPath(args[0].lower()).name
            if tool in ('curl', 'invoke-webrequest') and any(installer in arg for arg in args):
                self.assertIn(f'{self.base}/download/v{self.version}/{installer}', args)
                self.assertIn(installer, args)
                downloaded = True
                checked.discard(installer)
            elif tool in ('shasum', 'sha256sum', 'get-filehash'):
                if tool == 'shasum':
                    self.assertRegex(' '.join(args), r' (?:-a\s*|--algorithm[= ])256\b')
                if tool == 'get-filehash' and '-algorithm' in map(str.lower, args):
                    self.assertRegex(' '.join(args), r'(?i) -algorithm sha256\b')
                checked.update(args[1:])
            elif tool in ('tar', 'expand-archive'):
                self.assertIn(archive, args)
                self.assertIn(archive, checked, args)
                flags = ('-C', '--directory') if tool == 'tar' else ('-destinationpath',)
                options = args if tool == 'tar' else [arg.lower() for arg in args]
                dest = [args[i + 1] for i, arg in enumerate(options[:-1]) if arg in flags]
                self.assertEqual(len(dest), 1, args)
                extracted = str(PurePosixPath(dest[0]) / exe)
                checked.discard(extracted)
            elif tool == installer or (tool in ('sh', 'bash', 'zsh', '&', 'powershell', 'pwsh')
                                       and any(PurePosixPath(a).name == installer for a in args[1:])):
                self.assertTrue(downloaded, args)
                self.assertIn(installer, args)
                self.assertIn(installer, checked, args)
                installed = True
            elif is_invocation(args):
                self.assertIn(extracted, checked, args)
                invoked = True
        self.assertTrue(installed, 'Missing verified installer invocation')
        self.assertIn(extracted, checked, 'Verify the extracted executable')
        self.assertTrue(invoked, 'Missing plugin verification')
        for name in self.files['android']:
            self.assertIn(name, checked)

    def test_windows_lookup_before_invocation(self):
        for page in [ROOT / 'docs/windows-beta-quickstart.md',
                     *(root / 'installation/windows.md' for root in MANUALS)]:
            with self.subTest(page=page):
                lookup = invoked = False
                for args in commands(page.read_text(encoding='utf-8')):
                    if args[0].lower() in ('where.exe', 'get-command') and any(
                            x in ('age-plugin-phone', candidate.EXE) for x in args):
                        lookup = True
                    if is_invocation(args):
                        self.assertTrue(lookup, args)
                        self.assertNotIn(args[0].lower(), ('age-plugin-phone', candidate.EXE))
                        invoked = True
                self.assertTrue(invoked)

    def test_downloads(self):
        for root in MANUALS:
            for platform in ('macos', 'windows'):
                page = root / f'installation/{platform}.md'
                with self.subTest(page=page):
                    self.check_examples(page.read_text(encoding='utf-8'), platform)


if __name__ == '__main__':
    unittest.main()
