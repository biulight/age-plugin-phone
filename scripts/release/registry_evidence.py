"""Validate crates.io state and correlate immutable reports with executed upload steps."""
import io
import json
import zipfile

from candidate import legacy, require, Stop, unique_object
from evidence import check_entries, positive, sha256

PACKAGES = {
    'storage': 'age-plugin-phone-platform-storage',
    'core': 'age-plugin-phone-core',
    'keys': 'age-plugin-phone-platform-keys',
    'cli': 'age-plugin-phone',
}
ORDER = list(PACKAGES.values())
GATE_STEP = 'Check candidate and complete exact-SHA CI'


def new_report(sha, version, mode):
    return dict(schema=2, initialized=False, sha=sha, version=version, mode=mode, ci=None, order=ORDER,
                packages={n: dict(dry_run='pending', upload='not-attempted', visible='pending') for n in ORDER},
                binary_release=None, previous=[], failure=None, smoke='pending')


def check_proof(version, proof):
    if legacy(version):
        require(proof is None, 'unexpected-legacy-proof')
        return
    ids = {'build_run_id', 'build_attempt', 'publish_attempt', 'frozen_artifact_id'}
    hashes = {'evidence_sha256', 'frozen_sha256'}
    require(isinstance(proof, dict) and set(proof) == ids | hashes
            and all(positive(proof[k]) for k in ids) and all(sha256(proof[k]) for k in hashes)
            and proof['build_attempt'] <= proof['publish_attempt'], 'invalid-binary-release')


def check_snapshot(state):
    require(isinstance(state, dict) and state.get('schema') == 2 and state.get('mode') == 'publish'
            and isinstance(state.get('sha'), str) and isinstance(state.get('version'), str)
            and state.get('initialized') is True and state.get('order') == ORDER
            and isinstance(state.get('packages'), dict) and set(state['packages']) == set(ORDER),
            'recovery-candidate-mismatch')
    check_proof(state['version'], state.get('binary_release'))
    complete = True
    for name in ORDER:
        package = state['packages'][name]
        require(isinstance(package, dict), 'invalid-package-proof')
        upload = package.get('upload')
        visible = package.get('visible')
        require(visible in ('pending', 'verified'), 'invalid-visibility')
        if upload == 'not-attempted':
            require(visible == 'pending' and package.get('dry_run') in ('pending', 'running', 'passed'),
                    'invalid-unattempted-package')
        else:
            require(complete and upload in ('armed', 'attempted', 'uncertain', 'accepted',
                                            'verified-after-error', 'reused-verified')
                    and package.get('dry_run') == 'passed' and sha256(package.get('sha256'))
                    and isinstance(package.get('files'), dict) and package['files']
                    and all(sha256(value) for value in package['files'].values()), 'invalid-package-proof')
            if upload != 'accepted':
                verified = upload in ('verified-after-error', 'reused-verified')
                require((visible == 'verified') == verified, 'invalid-visibility')
        complete = visible == 'verified'


def history(previous, sha, version, proof):
    result = []
    for state in previous:
        check_snapshot(state)
        require(state['sha'] == sha and state['version'] == version, 'recovery-candidate-mismatch')
        require(state.get('binary_release') == proof, 'recovery-release-mismatch')
        if any(p['upload'] != 'not-attempted' for p in state['packages'].values()):
            result.append({k: state[k] for k in ['sha', 'version', 'order', 'packages']})
    return result


def report_kind(name):
    kinds = ['preflight', 'publish', *('intent-' + label for label in PACKAGES)]
    for kind in kinds:
        if name == f'crates-evidence-{kind}-1':
            return kind
    raise Stop('unknown-recovery-artifact')


def read_report(blob, *, candidate=None):
    try:
        with zipfile.ZipFile(io.BytesIO(blob)) as archive:
            names = {'result.json'}
            if 'summary.md' in archive.namelist():
                names.add('summary.md')
            check_entries(archive, names, 'recovery-archive-layout')
            state = json.loads(archive.read('result.json'), object_pairs_hook=unique_object)
        if candidate and state.get('initialized') is False:
            # An init failure can only have filled in CI and the diagnostic code.
            blank = new_report(*candidate, 'publish')
            failure = state.get('failure')
            require(isinstance(failure, str) and failure.startswith('init:') and failure[5:]
                    and (state['ci'] is None or isinstance(state['ci'], dict))
                    and state == dict(blank, ci=state['ci'], failure=failure), 'invalid-init-diagnostic')
        else:
            check_snapshot(state)
        return state
    except (ValueError, TypeError, AttributeError, KeyError, RecursionError, zipfile.BadZipFile, RuntimeError, OSError):
        raise Stop('invalid-recovery-report') from None


def step_result(job, name):
    steps = [s for s in job.get('steps', []) if s['name'] == name]
    require(len(steps) == 1 and steps[0]['status'] == 'completed'
            and steps[0]['conclusion'] in ('success', 'failure', 'skipped', 'cancelled', 'timed_out'),
            'unknown-upload-step')
    return steps[0]['conclusion']


def checked_history(run, jobs, reports):
    """Only exclude a failed init when the attempt independently rules out any upload."""
    diagnostics = {kind for kind, state in reports.items() if not state['initialized']}
    if not diagnostics:
        require_coverage(jobs, reports)
        return list(reports.values())

    by_name = {job['name']: job for job in jobs}
    require(run.get('conclusion') == 'failure' and len(jobs) == 2 and set(by_name) == {'preflight', 'publish'}
            and all(job['status'] == 'completed' for job in jobs), 'unknown-init-jobs')
    preflight, publish = by_name['preflight'], by_name['publish']
    if diagnostics == {'preflight'}:
        require(set(reports) == {'preflight'} and preflight['conclusion'] == 'failure'
                and step_result(preflight, GATE_STEP) == 'failure'
                and publish['conclusion'] == 'skipped' and not publish.get('steps'), 'unproven-init-failure')
        return []

    require(diagnostics == {'publish'} and set(reports) == {'preflight', 'publish'}
            and preflight['conclusion'] == 'success' and step_result(preflight, GATE_STEP) == 'success'
            and publish['conclusion'] == 'failure' and step_result(publish, GATE_STEP) == 'failure',
            'unproven-init-failure')
    require_coverage(jobs, reports)
    return [reports['preflight']]


def require_coverage(jobs, reports):
    """A preflight snapshot says nothing about a later publish job."""
    publish = [j for j in jobs if j['name'] == 'publish']
    require(len(publish) == 1 and publish[0]['status'] == 'completed' and 'preflight' in reports,
            'recovery-evidence-missing')
    require(all(p['upload'] == 'not-attempted' for p in reports['preflight']['packages'].values()),
            'invalid-preflight-report')
    job = publish[0]
    if job['conclusion'] == 'skipped':
        require(set(reports) == {'preflight'} and not job.get('steps'), 'unexpected-publish-evidence')
        return
    require(len(reports) > 1, 'recovery-evidence-missing')
    final = reports.get('publish')
    for label, name in PACKAGES.items():
        prepare = step_result(job, f'Production dry-run and resume verification ({label})')
        upload = step_result(job, f'Upload once and verify crates.io visibility ({label})')
        if final and not final['initialized']:
            require(prepare == upload == 'skipped', 'unproven-init-failure')
        intent = reports.get('intent-' + label)
        result = final['packages'][name]['upload'] if final else 'not-attempted'
        if intent:
            require(intent['packages'][name]['upload'] in ('armed', 'reused-verified')
                    and all(intent['packages'][n]['upload'] == 'not-attempted'
                            for n in ORDER[ORDER.index(name) + 1:]),
                    'invalid-upload-intent')
        if prepare == 'success':
            require(intent or result != 'not-attempted', 'missing-package-evidence')
        if upload != 'skipped':
            require((intent and intent['packages'][name]['upload'] == 'armed')
                    or result not in ('not-attempted', 'reused-verified'),
                    'missing-package-evidence')
