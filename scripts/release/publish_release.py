"""Promote the accepted Actions ZIP. Only the protected publish job uses write methods."""
import io
import json
import os
import tempfile
from pathlib import Path
import urllib.error
import urllib.request
import zipfile

import build_release as build
from candidate import ANDROID_SIGNER, EVIDENCE, REPOSITORY, Stop, android_code, android_files, require
import evidence
import gates


class NoRedirect(urllib.request.HTTPRedirectHandler):
    def redirect_request(self, *args):
        return None


class ReleaseAPI(gates.GitHub):
    def tag(self, tag):
        data = gates.request(f'https://api.github.com/repos/{REPOSITORY}/git/ref/tags/{tag}',
                             os.environ['GH_TOKEN'], missing=True)
        return json.loads(data)['object'] if data is not None else None

    def release(self, tag):
        # The list includes drafts visible to the publisher. Reject ambiguity.
        matches = [r for r in self.pages('/releases', None) if r['tag_name'] == tag]
        require(len(matches) <= 1, 'ambiguous-release')
        return matches[0] if matches else None

    def write(self, path, fields, *, method='POST'):
        upload = isinstance(fields, bytes)
        host = 'uploads.github.com' if upload else 'api.github.com'
        url = f'https://{host}/repos/{REPOSITORY}{path}'
        headers = {'Authorization': 'Bearer ' + os.environ['GH_TOKEN'],
                   'Content-Type': 'application/octet-stream' if upload else 'application/json',
                   'User-Agent': 'age-plugin-phone-release'}
        req = urllib.request.Request(url, data=fields if upload else json.dumps(fields).encode(),
                                     headers=headers, method=method)
        with urllib.request.build_opener(NoRedirect()).open(req, timeout=180) as response:
            return json.load(response)


def check_tag(api, tag, sha, message):
    ref = api.tag(tag)
    require(ref and ref['type'] == 'tag', 'annotated-tag-required')
    annotated = api.get('/git/tags/' + ref['sha'])
    require(annotated['tag'] == tag and annotated['message'].rstrip('\n') == message
            and annotated['object']['type'] == 'commit' and annotated['object']['sha'] == sha,
            'different-release-tag')


def check_release(release, fields, draft, release_id=None):
    require(release and evidence.positive(release['id']) and release['draft'] is draft
            and (release_id is None or release['id'] == release_id)
            and all(release[k] == v for k, v in fields.items() if k != 'body')
            and release['body'].replace('\r\n', '\n').rstrip('\n') == fields['body'],
            'different-or-public-release')


def promote(api, expected, marker, records, archive, retry, recheck_artifacts):
    sha, version = expected['commit'], expected['version']
    tag = 'v' + version
    prerelease = expected['channel'] != 'stable'
    body = build.notes(version) + '\n\n' + marker
    fields = dict(tag_name=tag, target_commitish=sha, name=tag, body=body, prerelease=prerelease)
    existing = api.release(tag)
    if existing:
        require(retry, 'release-already-exists')
        check_release(existing, fields, True)
    if api.tag(tag) is None:
        require(not existing, 'draft-without-tag')
        annotated = api.write('/git/tags', dict(tag=tag, message=marker, object=sha, type='commit'))
        api.write('/git/refs', dict(ref='refs/tags/' + tag, sha=annotated['sha']))
    else:
        require(retry, 'tag-already-exists')
    check_tag(api, tag, sha, marker)
    draft = existing or api.write('/releases', dict(fields, draft=True))
    check_release(draft, fields, True)
    release_id = draft['id']
    path = f'/releases/{release_id}'

    def draft_assets():
        current = api.get(path)
        check_release(current, fields, True, release_id)
        return evidence.check_assets(records, current['assets'], partial=True)

    for name in sorted(records):
        if name not in draft_assets():
            try:
                api.write(f'{path}/assets?name={name}', archive.read(name))
            except urllib.error.HTTPError as error:
                if error.code != 502:
                    raise
                # Diagnose a leftover starter, but never retry an ambiguous write.
                check_tag(api, tag, sha, marker)
                draft_assets()
                raise Stop('draft-upload-uncertain') from None
    build.recheck(api, expected)
    check_tag(api, tag, sha, marker)
    ready = api.get(path)
    check_release(ready, fields, True, release_id)
    evidence.check_assets(records, ready['assets'])
    recheck_artifacts()
    api.write(path, dict(draft=False, prerelease=prerelease, make_latest='false' if prerelease else 'true'),
              method='PATCH')
    public = api.get(path)
    check_release(public, fields, False, release_id)
    require(public['published_at'], 'release-not-published')
    check_tag(api, tag, sha, marker)
    evidence.check_assets(records, public['assets'])


def publish(api, expected):
    run = build.recheck(api, expected)
    version, attempt = expected['version'], expected['build']['attempt']
    gates.release_attempts(api, run, attempt, version, publishing=True)
    path = f"/actions/runs/{run['id']}/artifacts"
    artifacts = api.pages(path, 'artifacts')
    frozen_id, frozen_hash = build.number('FROZEN_ID'), build.upload_digest('FROZEN_DIGEST')
    frozen = gates.frozen_artifact(artifacts, expected, frozen_id, frozen_hash)
    blob = gates.download_artifact(frozen)
    with zipfile.ZipFile(io.BytesIO(blob)) as archive:
        data = archive.read(EVIDENCE)
        require(evidence.digest(data) == os.environ['EVIDENCE_DIGEST'], 'different-frozen-candidate')
        document = evidence.read(data)
        records = evidence.inventory(document, expected)
        snapshot = gates.artifact_snapshot(artifacts, expected, document, data, frozen)

        def recheck_artifacts():
            current = api.pages(path, 'artifacts')
            candidate = gates.frozen_artifact(current, expected, frozen_id, frozen_hash)
            require(gates.artifact_snapshot(current, expected, document, data, candidate) == snapshot,
                    'release-artifacts-changed')

        evidence.check_frozen(blob, records, document)
        for name, script in build.installers(version).items():
            require(archive.read(name) == script, 'installer-mismatch')
        code = android_code()
        android = document['sources']['android']
        require(android['version_code'] == code and android['signer_certificate_sha256'] == ANDROID_SIGNER,
                'android-signer-or-version')
        with tempfile.TemporaryDirectory() as tmp:
            apk = Path(tmp) / android_files(version)[0]
            apk.write_bytes(archive.read(apk.name))
            build.verify_apk(apk, version, code)
        marker = evidence.marker(expected, data, frozen_id, frozen_hash)
        promote(api, expected, marker, records, archive, run['run_attempt'] > attempt, recheck_artifacts)
