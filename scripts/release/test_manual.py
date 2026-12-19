"""Offline checks for the published examples. Never execute commands from Markdown."""
import contextlib
from itertools import groupby
from pathlib import Path, PurePosixPath
import re
import shlex
import unittest

import candidate

ROOT = Path(__file__).resolve().parents[2]
MANUALS = (ROOT / 'docs/manual', ROOT / 'website/i18n/zh-Hans/docusaurus-plugin-content-docs/current')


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
            cls.version = candidate.manifest_version()
            cls.code = candidate.android_code()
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
                    for key, expected in [('release_version', self.version), ('version_code', str(self.code)),
                                          ('signature_verification', 'passed')]:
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
