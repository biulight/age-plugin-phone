"""Read-only candidate/CI gates and authenticated evidence retrieval."""
import json
import os
import re
import urllib.error
import urllib.request

import evidence
import registry_evidence
from candidate import (CI_PATH, EVIDENCE, REPOSITORY, SIGNING_PATH, Stop, channel,
                       legacy, payloads, require)

RELEASE_PATH = '.github/workflows/crates-release.yml'

# Exact GitHub job names, including each matrix cell. A green docs run also
# has a CI Gate but cannot supply this evidence.
FULL_CI_JOBS = {
    f'{job} ({os_name}-latest)' for job in ('rust', 'acceptance-tooling')
    for os_name in ('ubuntu', 'windows', 'macos')
} | {
    'changes', 'mobile', 'ios', 'reproducible-inputs', 'release-automation',
    'age 1.3.1 and rage 0.12.1 interoperability',
    'age 1.4.0 and rage 0.13.0 interoperability',
    'released-client-interoperability', 'CI Gate',
}


class SafeRedirect(urllib.request.HTTPRedirectHandler):
    def redirect_request(self, req, fp, code, msg, headers, newurl):
        redirected = super().redirect_request(req, fp, code, msg, headers, newurl)
        if redirected is not None:
            redirected.remove_header('Authorization')
        return redirected


def request(url, token=None, missing=False):
    headers = {'User-Agent': 'age-plugin-phone-release', 'Accept': 'application/json'}
    if token:
        headers['Authorization'] = 'Bearer ' + token
    try:
        with urllib.request.build_opener(SafeRedirect()).open(
                urllib.request.Request(url, headers=headers), timeout=30) as response:
            return response.read()
    except urllib.error.HTTPError as error:
        if error.code == 404 and missing:
            return None
        raise Stop('http-status-' + str(error.code)) from None
    except (OSError, TimeoutError):
        raise Stop('network-error') from None


class GitHub:
    def get(self, path):
        return json.loads(request('https://api.github.com/repos/' + REPOSITORY + path,
                                  os.environ.get('GH_TOKEN')))

    def pages(self, path, key):
        result = []
        for page in range(1, 101):
            data = self.get(path + ('&' if '?' in path else '?') + f'per_page=100&page={page}')[key]
            result.extend(data)
            if len(data) < 100:
                return result
        raise Stop('github-pagination-limit')


def validate_run(run, workflow, sha, event, path):
    require(workflow['path'] == path and workflow['state'] == 'active', 'workflow-identity')
    require(run['workflow_id'] == workflow['id'] and run['path'] == path, 'run-workflow-identity')
    require(run['repository']['full_name'] == REPOSITORY
            and run['head_repository']['full_name'] == REPOSITORY, 'run-repository')
    require(run['head_sha'] == sha and run['event'] == event
            and run['head_branch'] == 'main', 'run-source')


def attempt_jobs(api, run, attempt):
    jobs = api.pages(f"/actions/runs/{run['id']}/attempts/{attempt}/jobs", 'jobs')
    # The endpoint is attempt-scoped. Some responses omit the optional job field.
    require(jobs and all(job.get('run_id') == run['id'] and job.get('head_sha') == run['head_sha']
                         and job.get('run_attempt', attempt) == attempt for job in jobs), 'job-source')
    return jobs


def require_jobs(api, run, attempt, names, error):
    jobs = attempt_jobs(api, run, attempt)
    selected = [job for job in jobs if job['name'] in names]
    require({job['name'] for job in selected} == names and len(selected) == len(names)
            and all(job['status'] == 'completed' and job['conclusion'] == 'success'
                    for job in selected), error)
    return jobs


def ci_gate(api, sha):
    workflow = api.get('/actions/workflows/ci.yml')
    path = '/actions/workflows/ci.yml/runs?head_sha=' + sha + '&branch=main&event='

    def latest(event):
        runs = api.pages(path + event, 'workflow_runs')
        return max((r['id'] for r in runs), default=0)

    def successful(run_id, event):
        run = api.get(f'/actions/runs/{run_id}')
        validate_run(run, workflow, sha, event, CI_PATH)
        require(run['id'] == run_id and run['status'] == 'completed'
                and run['conclusion'] == 'success', 'ci-not-successful')
        return run

    # A manual full run can supplement a green docs push, never mask a failed push.
    push = latest('push')
    require(push, 'ci-missing')
    run = successful(push, 'push')
    manual = latest('workflow_dispatch')
    if manual > push:
        run = successful(manual, 'workflow_dispatch')

    require_jobs(api, run, run['run_attempt'], FULL_CI_JOBS, 'ci-incomplete')
    return {'run_id': run['id'], 'attempt': run['run_attempt'], 'workflow_id': workflow['id'],
            'head_sha': sha, 'event': run['event'], 'conclusion': 'success'}


def candidate_gate(sha, actual, version, expected_version, context, protected):
    require(re.fullmatch('[0-9a-f]{40}', sha) is not None, 'invalid-sha')
    require(sha == actual == context['sha'], 'candidate-sha-mismatch')
    require(version == expected_version, 'candidate-version-mismatch')
    channel(version)
    require(context['repository'] == REPOSITORY and context['event'] == 'workflow_dispatch'
            and context['ref'] == 'refs/heads/main', 'untrusted-dispatch')
    require(protected, 'main-not-protected')


def dispatch_gate(api, expected, actual, version, expected_version):
    context = {k: os.environ.get(v, '') for k, v in dict(sha='GITHUB_SHA', repository='GITHUB_REPOSITORY',
               event='GITHUB_EVENT_NAME', ref='GITHUB_REF').items()}
    main = api.get('/branches/main')
    candidate_gate(expected, actual, version, expected_version, context, main['protected'])
    require(main['commit']['sha'] == actual, 'main-moved')
    return ci_gate(api, actual)


def build_ci(api, sha, current, recorded):
    """A later green full CI run must not invalidate the approved build's original CI."""
    run_id, attempt = recorded.get('run_id'), recorded.get('attempt')
    require(evidence.positive(run_id) and evidence.positive(attempt), 'invalid-ci')
    if (run_id, attempt) == (current['run_id'], current['attempt']):
        return current
    run = api.get(f'/actions/runs/{run_id}/attempts/{attempt}')
    require(run['id'] == run_id and run['run_attempt'] == attempt and run['status'] == 'completed'
            and run['conclusion'] == 'success' and run['event'] in ('push', 'workflow_dispatch'),
            'ci-not-successful')
    validate_run(run, api.get('/actions/workflows/ci.yml'), sha, run['event'], CI_PATH)
    require_jobs(api, run, attempt, FULL_CI_JOBS, 'ci-incomplete')
    return dict(run_id=run_id, attempt=attempt, workflow_id=run['workflow_id'],
                head_sha=sha, event=run['event'], conclusion='success')


def release_attempts(api, run, build_attempt, version):
    """Require exactly one successful publication and no new work on a retry."""
    builders = set(payloads(version)) | {'assemble'}
    for number in range(1, run['run_attempt'] + 1):
        if number == build_attempt:
            jobs = require_jobs(api, run, number, builders, 'release-jobs-incomplete')
        else:
            jobs = attempt_jobs(api, run, number)
        published = [j for j in jobs if j['name'] == 'publish']
        if number < build_attempt:
            require(not any(j['conclusion'] == 'success' for j in published), 'already-published')
            continue
        if number > build_attempt:
            require(len(jobs) == 1, 'not-publish-only')
        require(len(published) == 1 and published[0]['status'] == 'completed', 'publish-job-missing')
        result = published[0]['conclusion']
        if number == run['run_attempt']:
            require(result == 'success', 'publish-incomplete')
        else:
            require(result in ('failure', 'cancelled', 'timed_out'), 'invalid-publish-retry')


def check_artifact(artifact, run_id):
    digest = artifact.get('digest')
    require(evidence.positive(artifact.get('id')) and artifact.get('expired') is False
            and evidence.positive(artifact.get('size_in_bytes'))
            and isinstance(digest, str) and re.fullmatch('sha256:[0-9a-f]{64}', digest),
            'invalid-artifact')
    if 'workflow_run' in artifact:
        require(artifact['workflow_run']['id'] == run_id, 'artifact-run-mismatch')


def download_artifact(artifact):
    blob = request(f"https://api.github.com/repos/{REPOSITORY}/actions/artifacts/{artifact['id']}/zip",
                   os.environ.get('GH_TOKEN'))
    require(artifact['digest'] == 'sha256:' + evidence.digest(blob), 'artifact-digest')
    return blob


def verify_artifacts(api, expected, document, data, records, frozen_id, frozen_hash):
    run_id = expected['build']['run_id']
    artifacts = api.pages(f'/actions/runs/{run_id}/artifacts', 'artifacts')
    prefix = evidence.artifact_name(expected, 'candidate')
    matches = [a for a in artifacts if a['name'] == prefix or a['name'].startswith(prefix + '-')]
    require(len(matches) == 1 and matches[0]['name'] == evidence.frozen_name(expected, data),
            'release-frozen-artifact')
    frozen = matches[0]
    check_artifact(frozen, run_id)
    require(frozen['id'] == frozen_id and frozen['digest'] == 'sha256:' + frozen_hash,
            'frozen-identity')
    for platform, source in document['sources'].items():
        name = evidence.artifact_name(expected, platform)
        sources = [a for a in artifacts if a['name'] == name]
        require(len(sources) == 1 and sources[0]['id'] == source['artifact_id'] != frozen_id,
                'release-source-artifact')
        check_artifact(sources[0], run_id)
    evidence.check_frozen(download_artifact(frozen), records, document)


def published_release_gate(api, sha, version, ci):
    """Bind production crates to the published binaries, including the peeled tag."""
    tag = 'v' + version
    ref = api.get('/git/ref/tags/' + tag)['object']
    require(ref['type'] == 'tag', 'annotated-tag-required')
    annotated = api.get('/git/tags/' + ref['sha'])
    target = annotated['object']
    require(annotated['tag'] == tag and target['type'] == 'commit' and target['sha'] == sha,
            'release-tag-mismatch')
    release = api.get('/releases/tags/' + tag)
    require(release['tag_name'] == tag and not release['draft'] and release['published_at'],
            'release-not-published')
    require(release['prerelease'] is (channel(version) != 'stable'), 'release-channel')
    markers = [line for line in release['body'].splitlines()
               if line.startswith(('<!-- age-plugin-phone-alpha-provenance:', '<!-- age-plugin-phone-provenance:'))]
    require(len(markers) == 1, 'release-provenance-count')
    old = legacy(version)
    prefix = 'age-plugin-phone-alpha-provenance' if old else 'age-plugin-phone-provenance'
    suffix = '' if old else r' evidence=([0-9a-f]{64}) artifact=([1-9][0-9]*) archive=([0-9a-f]{64})'
    match = re.fullmatch(f'<!-- {prefix}: commit={sha} '
                         + r'run=([1-9][0-9]*) attempt=([1-9][0-9]*)' + suffix + ' -->', markers[0])
    require(match, 'release-provenance-mismatch')
    run_id, attempt = int(match[1]), int(match[2])
    run = api.get(f'/actions/runs/{run_id}')
    validate_run(run, api.get('/actions/workflows/alpha-release.yml'), sha, 'workflow_dispatch', SIGNING_PATH)
    require(run['id'] == run_id and run['status'] == 'completed' and run['conclusion'] == 'success'
            and attempt <= run['run_attempt'], 'signing-not-successful')
    if old:
        return None

    release_attempts(api, run, attempt, version)
    data = request(f'https://github.com/{REPOSITORY}/releases/download/{tag}/{EVIDENCE}')
    require(evidence.digest(data) == match[3], 'release-evidence-digest')
    document = evidence.read(data)
    expected = evidence.context(version, sha, run_id, attempt, build_ci(api, sha, ci, document['ci']))
    records = evidence.published(document, expected, release['assets'])
    verify_artifacts(api, expected, document, data, records, int(match[4]), match[5])
    return dict(build_run_id=run_id, build_attempt=attempt, publish_attempt=run['run_attempt'],
                evidence_sha256=match[3], frozen_artifact_id=int(match[4]), frozen_sha256=match[5])


def recovery(api, run_id, sha):
    run = api.get(f'/actions/runs/{run_id}')
    validate_run(run, api.get('/actions/workflows/crates-release.yml'), sha,
                 'workflow_dispatch', RELEASE_PATH)
    require(run['id'] == run_id and run['status'] == 'completed' and run['run_attempt'] == 1,
            'recovery-run-incomplete')
    jobs = attempt_jobs(api, run, 1)
    artifacts = api.pages(f'/actions/runs/{run_id}/artifacts', 'artifacts')
    reports = {}
    for artifact in artifacts:
        name = artifact['name']
        if not name.startswith('crates-evidence-'):
            continue
        check_artifact(artifact, run_id)
        kind = registry_evidence.report_kind(name)
        require(kind not in reports, 'duplicate-recovery-report')
        reports[kind] = registry_evidence.read_report(download_artifact(artifact))
    registry_evidence.require_coverage(jobs, reports)
    return list(reports.values())


def prior_publications(api, sha, version, explicit_run=''):
    """Omitting recovery_run_id must never turn an uncertain upload into a retry.

    The immutable run title identifies the version before downloading evidence.
    Scan all matching publication runs, not just the most recent success.
    """
    runs = api.pages('/actions/workflows/crates-release.yml/runs?event=workflow_dispatch&branch=main',
                     'workflow_runs')
    previous = []
    found = not explicit_run
    for run in runs:
        if str(run['id']) == os.environ.get('GITHUB_RUN_ID'):
            continue
        if run['display_title'] != f'crates.io {version} (publish)':
            continue
        require(run['head_sha'] == sha and evidence.positive(run['id']), 'recovery-candidate-mismatch')
        found = found or str(run['id']) == explicit_run
        previous.extend(recovery(api, run['id'], sha))
    require(found, 'recovery-run-not-found')
    return previous
