"""Select CI from tracked changes and check the exact set of required job outcomes."""
import json
import os
from pathlib import Path
import re
import subprocess
import sys

ROOT_DOCS = {b'README.md', b'SECURITY.md', b'CHANGELOG.md', b'docs/roadmap.md'}
FULL_JOBS = {'acceptance-tooling', 'rust', 'mobile', 'ios', 'reproducible-inputs',
             'release-automation', 'client-matrix', 'released-client-interoperability'}


def is_doc_content(path):
    # Files consumed by packaging, protocol checks or tooling must stay on full CI.
    return (path in ROOT_DOCS
            or (path.startswith(b'docs/manual/') and path.endswith((b'.md', b'.mdx', b'/_category_.json')))
            or (path.startswith(b'website/i18n/') and path.endswith((b'.md', b'.mdx', b'.json')))
            or (path.startswith(b'website/static/img/age-plugin-phone/')
                and path.endswith((b'.png', b'.jpg', b'.jpeg', b'.webp', b'.gif', b'.svg'))))


def classify(paths):
    if not paths:
        return 'both', False
    site = any(p.startswith((b'docs/manual/', b'website/')) or p == b'.github/workflows/docs.yml'
               for p in paths)
    if all(is_doc_content(p) for p in paths):
        return 'docs', site
    docs = site or any(p in ROOT_DOCS or p.endswith((b'.md', b'.mdx')) for p in paths)
    return ('both' if docs else 'full'), site


def select(event, payload, sha):
    if event == 'workflow_dispatch':
        if os.environ['GITHUB_REF'] != 'refs/heads/main' or payload['inputs']['expected_commit'] != sha:
            raise SystemExit('Full CI requires the exact main commit')
        return 'both', False
    if event == 'pull_request':
        pr = payload.get('pull_request', {})
        base = pr.get('base', {}).get('sha', '')
        head = pr.get('head', {}).get('sha', '')
        separator = '...'
    elif event == 'push':
        base, head, separator = payload.get('before', ''), sha, '..'
    else:
        return 'both', False
    if not all(isinstance(oid, str) and re.fullmatch('[0-9a-f]{40}', oid) and oid != '0' * 40
               for oid in (base, head)):
        return 'both', False
    # Include deletions and both sides of renames, without API pagination or path-filter limits.
    try:
        diff = subprocess.check_output(['git', 'diff', '--no-renames', '--name-only', '-z',
                                        base + separator + head, '--'])
    except subprocess.CalledProcessError:
        print('::warning::Cannot determine changed files, running all checks')
        return 'both', False
    paths = diff.rstrip(b'\0').split(b'\0') if diff else []
    # The site build does not read repository-level Markdown. Check its diff too.
    root_docs = [os.fsdecode(path) for path in paths if path in ROOT_DOCS]
    if root_docs:
        subprocess.run(['git', 'diff', '--check', base + separator + head, '--', *root_docs],
                       check=True)
    return classify(paths)


def verify(needs):
    changes = needs.get('changes', {})
    scope = changes.get('outputs', {}).get('scope')
    if changes.get('result') != 'success' or scope not in ('docs', 'full', 'both'):
        raise SystemExit('Missing or unsuccessful change classification')
    expected = {job: 'skipped' if scope == 'docs' else 'success' for job in FULL_JOBS}
    expected['documentation'] = 'skipped' if scope == 'full' else 'success'
    for job, result in expected.items():
        if needs.get(job, {}).get('result') != result:
            raise SystemExit(f'{job} did not report {result} for {scope} CI')
    print(f'CI passed ({scope})')


if __name__ == '__main__':
    if sys.argv[1:] == ['verify']:
        verify(json.loads(os.environ['NEEDS']))
    elif len(sys.argv) == 1:
        scope, site = select(os.environ['GITHUB_EVENT_NAME'],
                             json.loads(Path(os.environ['GITHUB_EVENT_PATH']).read_text()),
                             os.environ['GITHUB_SHA'])
        print(f'CI scope: {scope}, website changes: {site}')
        with open(os.environ['GITHUB_OUTPUT'], 'a') as output:
            print(f'scope={scope}', f'site={str(site).lower()}', sep='\n', file=output)
    else:
        raise SystemExit('Expected no arguments or verify')
