"""Offline regressions for change selection and the required CI Gate."""
import os
import subprocess
import unittest
from unittest.mock import patch

import ci_scope as ci


BASE = 'a' * 40
HEAD = 'b' * 40
PR = {'pull_request': {'base': {'sha': BASE}, 'head': {'sha': HEAD}}}


class Scope(unittest.TestCase):
    def test_documentation(self):
        self.assertEqual(ci.classify(list(ci.ROOT_DOCS)), ('docs', False))
        for path in [b'docs/manual/index.md', b'docs/manual/guides/_category_.json',
                     b'website/i18n/zh-Hans/code.json', b'website/i18n/zh-Hans/current/page.md',
                     b'website/static/img/age-plugin-phone/logo.png']:
            with self.subTest(path=path):
                self.assertEqual(ci.classify([path, b'CHANGELOG.md']), ('docs', True))

    def test_release_inputs_and_config_need_full_ci(self):
        for path in [b'docs/releases/v1.md', b'docs/windows-beta-quickstart.md', b'docs/windows-wifi.md',
                     b'docs/protocol-v2-spec.md', b'crates/core/README.md', b'docs/manual/file.py',
                     b'website/i18n/script.js', b'website/package.json', b'website/pnpm-lock.yaml',
                     b'.github/workflows/docs.yml', b'.github/workflows/ci.yml', b'Cargo.lock',
                     b'install.ps1', b'scripts/test-install-windows.py',
                     b'crates/core/src/lib.rs', b'unknown', b'other/README.md']:
            with self.subTest(path=path):
                self.assertNotEqual(ci.classify([path])[0], 'docs')
                self.assertEqual(ci.classify([b'docs/manual/index.md', path]), ('both', True))
        self.assertEqual(ci.classify([b'Cargo.lock']), ('full', False))
        self.assertEqual(ci.classify([b'README.md', b'Cargo.lock']), ('both', False))
        self.assertEqual(ci.classify([b'website/package.json']), ('both', True))

    @patch('subprocess.check_output')
    def test_complete_diff_including_renames_and_unusual_names(self, diff):
        diff.return_value = b'docs/manual/page.md\0' * 301 + b'crates/a\nfile.rs\0'
        self.assertEqual(ci.select('pull_request', PR, HEAD), ('both', True))
        diff.assert_called_once_with(['git', 'diff', '--no-renames', '--name-only', '-z',
                                      BASE + '...' + HEAD, '--'])
        diff.return_value = b'old.rs\0docs/manual/new.md\0'
        self.assertEqual(ci.select('push', {'before': BASE}, HEAD), ('both', True))
        self.assertIn(BASE + '..' + HEAD, diff.call_args.args[0])
        diff.return_value = b'README.md\0'
        with patch('subprocess.run') as check:
            self.assertEqual(ci.select('push', {'before': BASE}, HEAD), ('docs', False))
            check.assert_called_once_with(['git', 'diff', '--check', BASE + '..' + HEAD,
                                           '--', 'README.md'], check=True)

    @patch('subprocess.check_output')
    def test_uncertain_diff_never_selects_docs(self, diff):
        self.assertEqual(ci.select('pull_request', {}, HEAD), ('both', False))
        self.assertEqual(ci.select('push', {}, HEAD), ('both', False))
        for base in ['0' * 40, '--option', None]:
            self.assertEqual(ci.select('push', {'before': base}, HEAD), ('both', False))
        diff.assert_not_called()
        diff.return_value = b''
        self.assertEqual(ci.select('pull_request', PR, HEAD), ('both', False))
        diff.side_effect = subprocess.CalledProcessError(1, 'git')
        with patch('builtins.print'):
            self.assertEqual(ci.select('pull_request', PR, HEAD), ('both', False))

    def test_manual_full_ci_must_match_main_and_never_deploy(self):
        params = {'inputs': {'expected_commit': HEAD}}
        with patch.dict(os.environ, GITHUB_REF='refs/heads/main'):
            self.assertEqual(ci.select('workflow_dispatch', params, HEAD), ('both', False))
            with self.assertRaises(SystemExit):
                ci.select('workflow_dispatch', params, BASE)
        with patch.dict(os.environ, GITHUB_REF='refs/heads/dev'), self.assertRaises(SystemExit):
            ci.select('workflow_dispatch', params, HEAD)


class Gate(unittest.TestCase):
    @staticmethod
    def needs(scope):
        needs = {'changes': {'outputs': {'scope': scope}, 'result': 'success'},
                 'documentation': {'result': 'skipped' if scope == 'full' else 'success'}}
        for job in ci.FULL_JOBS:
            needs[job] = {'result': 'skipped' if scope == 'docs' else 'success'}
        return needs

    def test_only_expected_skips_are_allowed(self):
        for scope in ('docs', 'both', 'full'):
            needs = self.needs(scope)
            ci.verify(needs)
            for job, details in needs.items():
                for state in ('failure', 'cancelled', 'skipped', 'success'):
                    if state != details['result']:
                        with self.subTest(scope=scope, job=job, result=state), \
                                patch.dict(details, result=state), self.assertRaises(SystemExit):
                            ci.verify(needs)
            del needs['ios']
            with self.assertRaises(SystemExit):
                ci.verify(needs)

    def test_missing_or_invalid_classification(self):
        with self.assertRaises(SystemExit):
            ci.verify({})
        for scope in (None, '', 'documentation', 'unknown'):
            with self.assertRaises(SystemExit):
                ci.verify(self.needs(scope))


if __name__ == '__main__':
    unittest.main()
