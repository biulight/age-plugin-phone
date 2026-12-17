"""Synthetic Actions attempts and persisted CLI reports. No registry or network access."""
import copy
import io
import json
from pathlib import Path
import tempfile
import unittest
from unittest.mock import Mock, patch
import warnings
import zipfile

import crates_release as release
import evidence
import gates
from candidate import Stop
from registry_evidence import ORDER, PACKAGES, read_report
from test_release import Fake, PROOF, SHA, VERSION


def pack(state):
    result = io.BytesIO()
    with zipfile.ZipFile(result, 'w') as archive:
        archive.writestr('result.json', json.dumps(state))
        archive.writestr('summary.md', 'fixture')
    return result.getvalue()


class Recovery(unittest.TestCase):
    def setUp(self):
        self.enterContext(patch.dict('os.environ', {'GITHUB_RUN_ID': '82'}, clear=True))
        self.api = Mock()
        repo = {'full_name': gates.REPOSITORY}
        self.run = dict(id=81, run_attempt=1, workflow_id=7, path=gates.RELEASE_PATH, event='workflow_dispatch',
                        head_sha=SHA, head_branch='main', repository=repo, head_repository=repo,
                        status='completed', conclusion='failure', display_title=f'crates.io {VERSION} (publish)')
        self.api.get.side_effect = {
            '/actions/runs/81': self.run,
            '/actions/workflows/crates-release.yml': dict(id=7, path=gates.RELEASE_PATH, state='active')
        }.__getitem__
        self.steps = []
        for label in PACKAGES:
            for prefix in ('Production dry-run and resume verification', 'Upload once and verify crates.io visibility'):
                self.steps.append(dict(name=f'{prefix} ({label})', status='completed', conclusion='skipped'))
        self.job = dict(name='publish', status='completed', conclusion='failure', run_id=81, run_attempt=1,
                        head_sha=SHA, steps=self.steps)
        self.artifacts, self.blobs = [], {}
        self.jobs = [self.job]
        pages = {'/actions/runs/81/attempts/1/jobs': self.jobs, '/actions/runs/81/artifacts': self.artifacts,
                 '/actions/workflows/crates-release.yml/runs?event=workflow_dispatch&branch=main': [self.run]}
        self.api.pages.side_effect = lambda path, key: pages[path]
        self.state = release.initial(SHA, VERSION, 'publish', {'run_id': 5}, [], PROOF)
        self.add_report('preflight', self.state)
        self.backend = Fake()
        self.flow = release.Release(self.state, self.backend, lambda: None)

    def add_report(self, kind, state):
        blob = pack(state)
        number = 90 + len(self.artifacts)
        self.blobs[f'https://api.github.com/repos/{gates.REPOSITORY}/actions/artifacts/{number}/zip'] = blob
        self.artifacts.append(dict(id=number, name=f'crates-evidence-{kind}-1', expired=False,
                                   digest='sha256:' + evidence.digest(blob), size_in_bytes=len(blob)))

    def recover(self, explicit_run=''):
        with patch('gates.request', side_effect=lambda url, token: self.blobs[url]):
            prior = gates.prior_publications(self.api, SHA, VERSION, explicit_run)
        return release.initial(SHA, VERSION, 'publish', {'run_id': 6}, prior, PROOF)

    def test_preflight_alone_requires_explicitly_skipped_publication(self):
        for steps in ([], self.steps):
            with patch.dict(self.job, steps=steps), self.assertRaisesRegex(Stop, 'recovery-evidence-missing'):
                self.recover()
        with patch.dict(self.job, conclusion='skipped', steps=[]):
            self.assertEqual(self.recover()['previous'], [])

    def failed_init(self, kind):
        gate = dict(name='Check candidate and complete exact-SHA CI', status='completed', conclusion='failure')
        self.jobs.insert(0, dict(self.job, name='preflight', steps=[gate]))
        if kind == 'preflight':
            self.job.update(conclusion='skipped', steps=[])
            self.artifacts.clear()
        else:
            self.jobs[0].update(conclusion='success', steps=[dict(gate, conclusion='success')])
            self.steps.insert(0, gate)
        with tempfile.TemporaryDirectory() as tmp:
            out = Path(tmp) / 'report'
            argv = ['crates_release.py', 'init', '--mode', 'publish', '--output', str(out)]
            with patch('sys.argv', argv), patch('sys.stderr', new_callable=io.StringIO), \
                    patch('crates_release.command', side_effect=[SHA, '', '', '']), \
                    patch('crates_release.tomllib.loads', return_value={'workspace': {'package': {'version': VERSION}}}), \
                    patch('crates_release.dispatch_gate', return_value={'run_id': 5}), \
                    patch('crates_release.published_release_gate', return_value=PROOF,
                          side_effect=Stop('network-error') if kind == 'preflight' else None), \
                    patch.dict('os.environ', EXPECTED_BINARY_PROOF=''), patch('crates_release.prior_publications') as prior:
                self.assertEqual(release.main(), 1)
                prior.assert_not_called()
            report = json.loads((out / 'result.json').read_bytes())
        self.assertFalse(report['initialized'])
        self.add_report(kind, report)
        return report

    def test_preflight_network_failure_with_skipped_publish_can_restart(self):
        state = self.failed_init('preflight')
        self.assertEqual(state['failure'], 'init:network-error')
        self.assertEqual(self.recover()['previous'], [])
        self.assertEqual(self.recover('81')['previous'], [])
        with patch.dict(self.run, conclusion='success'), self.assertRaises(Stop):
            self.recover()
        for change in (dict(conclusion='failure'), dict(steps=self.steps)):
            with patch.dict(self.job, change), self.assertRaises(Stop):
                self.recover()
        with patch.dict(self.jobs[0], steps=[]), self.assertRaises(Stop):
            self.recover()
        for change in (dict(sha='f' * 40), dict(version='0.1.0-beta.9'), dict(mode='preflight'),
                       dict(failure='upload:failed'), dict(binary_release=PROOF), dict(packages={})):
            self.artifacts.clear()
            self.add_report('preflight', dict(state, **change))
            with self.subTest(change=change), self.assertRaises(Stop):
                self.recover()

    def test_failed_proof_binding_requires_all_upload_steps_skipped(self):
        report = self.failed_init('publish')
        self.assertEqual(report['failure'], 'init:binary-release-changed')
        self.assertEqual(self.recover()['previous'], [])
        with patch.dict(self.run, conclusion='cancelled'), self.assertRaises(Stop):
            self.recover()
        for step in self.steps[1:]:
            with patch.dict(step, conclusion='failure'), self.assertRaises(Stop):
                self.recover()
        with patch.dict(self.job, steps=self.steps[:-1]), self.assertRaises(Stop):
            self.recover()
        with patch.dict(self.steps[0], conclusion='success'), self.assertRaises(Stop):
            self.recover()
        self.add_report('intent-storage', self.state)
        with self.assertRaises(Stop):
            self.recover()
        del self.artifacts[1:]
        report['packages'][ORDER[0]]['upload'] = 'armed'
        self.add_report('publish', report)
        with self.assertRaises(Stop):
            self.recover()

    def test_earlier_intent_does_not_cover_missing_second_intent(self):
        self.flow.prepare(ORDER[0])
        self.add_report('intent-storage', self.state)
        self.flow.upload(ORDER[0])
        self.flow.prepare(ORDER[1])
        for step in self.steps[:3]:
            step['conclusion'] = 'success'
        for result in ('skipped', 'failure', 'success'):
            with patch.dict(self.steps[3], conclusion=result), self.assertRaisesRegex(Stop, 'missing-package-evidence'):
                self.recover()
        self.steps[3]['conclusion'] = 'failure'
        self.add_report('intent-core', self.state)
        resumed = release.Release(self.recover(), self.backend, lambda: None)
        self.assertFalse(resumed.prepare(ORDER[0]))
        with self.assertRaisesRegex(Stop, 'uncertain-prior-upload'):
            resumed.prepare(ORDER[1])

    def test_successful_receipt_can_reconcile_missing_intent(self):
        self.flow.prepare(ORDER[0])
        self.flow.upload(ORDER[0])
        self.steps[0]['conclusion'] = self.steps[1]['conclusion'] = 'success'
        self.add_report('publish', self.state)
        resumed = release.Release(self.recover(), self.backend, lambda: None)
        self.assertFalse(resumed.prepare(ORDER[0]))
        self.assertTrue(resumed.prepare(ORDER[1]))

    def test_post_install_failure_can_resume_without_another_upload(self):
        for label, name in PACKAGES.items():
            self.assertTrue(self.flow.prepare(name))
            self.add_report('intent-' + label, self.state)
            self.flow.upload(name)
        for step in self.steps:
            step['conclusion'] = 'success'
        self.state['failure'] = 'smoke:command-failed'
        self.add_report('publish', self.state)
        resumed = release.Release(self.recover(), self.backend, lambda: None)
        for name in ORDER:
            self.assertFalse(resumed.prepare(name))
            self.assertEqual(resumed.s['packages'][name]['upload'], 'reused-verified')
        self.assertEqual([n for op, n in self.backend.calls if op == 'publish'], ORDER)

    def test_unknown_or_contradictory_upload_progress_blocks_recovery(self):
        self.add_report('publish', self.state)
        with patch.dict(self.steps[1], conclusion='failure'), self.assertRaisesRegex(Stop, 'missing-package'):
            self.recover()
        self.steps.pop()
        with self.assertRaisesRegex(Stop, 'unknown-upload-step'):
            self.recover()

    def test_report_identity_is_checked_before_filtering_unattempted_packages(self):
        for field, value in [('sha', 'd' * 40), ('version', '0.1.0-beta.8'), ('mode', 'preflight'),
                             ('binary_release', None), ('binary_release', dict(PROOF, frozen_artifact_id=55)),
                             ('binary_release', dict(PROOF, publish_attempt=4)), ('packages', {}),
                             ('initialized', False), ('schema', 1)]:
            with self.subTest(field=field), self.assertRaises(Stop):
                release.initial(SHA, VERSION, 'publish', {}, [dict(self.state, **{field: value})], PROOF)

    def test_report_names_and_run_binding(self):
        self.job.update(conclusion='skipped', steps=[])
        self.recover()
        for obj, field, value in [(self.run, 'head_sha', 'b' * 40), (self.run, 'run_attempt', 2),
                                  (self.job, 'run_attempt', 2), (self.artifacts[0], 'expired', True),
                                  (self.artifacts[0], 'name', 'crates-evidence-preflight-2'),
                                  (self.artifacts[0], 'digest', 'sha256:' + '0' * 64)]:
            with self.subTest(field=field), patch.dict(obj, {field: value}), self.assertRaises(Stop):
                self.recover()
        self.add_report('preflight', self.state)
        with self.assertRaisesRegex(Stop, 'duplicate-recovery-report'):
            self.recover()

    def test_duplicate_or_nested_report_and_duplicate_json_field(self):
        for names in [('nested/result.json',), ('result.json', 'result.json'), ('result.json', 'other')]:
            blob = io.BytesIO()
            with warnings.catch_warnings(), zipfile.ZipFile(blob, 'w') as archive:
                warnings.simplefilter('ignore', UserWarning)
                for name in names:
                    archive.writestr(name, json.dumps(self.state))
            with self.assertRaisesRegex(Stop, 'recovery-archive-layout'):
                read_report(blob.getvalue())
        blob = io.BytesIO()
        with zipfile.ZipFile(blob, 'w') as archive:
            archive.writestr('result.json', '{"schema":2,' + json.dumps(self.state)[1:])
        with self.assertRaisesRegex(Stop, 'duplicate-json-field'):
            read_report(blob.getvalue())

    def test_step_names_match_workflow(self):
        workflow = (release.ROOT / '.github/workflows/crates-release.yml').read_text()
        for step in self.steps:
            self.assertEqual(workflow.count('- name: ' + step['name']), 1)


class FailedState(unittest.TestCase):
    def setUp(self):
        self.enterContext(patch.dict('os.environ', {'GITHUB_RUN_ATTEMPT': '1'}, clear=True))
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.out = Path(temp.name) / 'results'

    def invoke(self, op, status=''):
        argv = ['crates_release.py', op, '--output', str(self.out)]
        if op in ('prepare', 'upload'):
            argv += ['--package', ORDER[0]]
        if op == 'init':
            argv += ['--mode', 'publish']
        with patch('sys.argv', argv), patch('sys.stderr', new_callable=io.StringIO), \
                patch('crates_release.command', side_effect=[SHA, status, '', '']) as command, \
                patch('crates_release.Production') as backend:
            rc = release.main()
            backend.assert_not_called()
            if status:
                command.assert_called_with(release.CHECKOUT_STATUS)
            return rc

    def test_dirty_checkout_blocks_initialization_and_later_upload_without_logging_paths(self):
        with patch('crates_release.dispatch_gate', return_value={'run_id': 10}), \
                patch('crates_release.published_release_gate') as public:
            self.assertEqual(self.invoke('init', '?? private-marker'), 1)
            public.assert_not_called()
        report = self.out / 'result.json'
        self.assertEqual(json.loads(report.read_bytes())['failure'], 'init:dirty-checkout')
        state = release.initial(SHA, VERSION, 'publish', {'run_id': 10}, [], PROOF)
        release.save(state, self.out)
        self.assertEqual(self.invoke('upload', ' M private-marker'), 1)
        self.assertEqual(json.loads(report.read_bytes())['failure'], 'upload:' + ORDER[0] + ':dirty-checkout')
        for path in self.out.iterdir():
            self.assertNotIn(b'private-marker', path.read_bytes())

    def test_failed_init_stays_failed_and_summary_is_available(self):
        with patch('crates_release.dispatch_gate', return_value={'run_id': 10}), \
                patch('crates_release.published_release_gate', side_effect=Stop('release-evidence-digest')):
            self.assertEqual(self.invoke('init'), 1)
        for operation in ('prepare', 'upload', 'smoke', 'preflight', 'summary'):
            self.assertEqual(self.invoke(operation), None if operation == 'summary' else 1)
            report = json.loads((self.out / 'result.json').read_text())
            self.assertIs(report['initialized'], False)
            self.assertEqual(report['failure'], 'init:release-evidence-digest')
            self.assertEqual(report['packages'][ORDER[0]]['upload'], 'not-attempted')

    def test_crates_dispatch_cannot_use_rerun_attempt(self):
        with patch.dict('os.environ', GITHUB_RUN_ATTEMPT='2'), \
                patch('crates_release.dispatch_gate', return_value={'run_id': 10}), \
                patch('crates_release.published_release_gate') as gate:
            self.assertEqual(self.invoke('init'), 1)
            gate.assert_not_called()
        report = json.loads((self.out / 'result.json').read_text())
        self.assertEqual(report['failure'], 'init:use-new-dispatch-for-recovery')
        self.assertIs(report['initialized'], False)

    def test_ready_state_requires_proof_and_no_previous_failure(self):
        valid = release.initial(SHA, VERSION, 'publish', {'run_id': 1}, [], PROOF)
        for change in (dict(binary_release=None), dict(initialized=False), dict(failure='prepare:failure'),
                       dict(binary_release=dict(PROOF, frozen_sha256='bad'))):
            for op in ('prepare', 'upload', 'smoke'):
                with self.subTest(op=op, change=change):
                    release.save(dict(copy.deepcopy(valid), **change), self.out)
                    self.assertEqual(self.invoke(op), 1)
