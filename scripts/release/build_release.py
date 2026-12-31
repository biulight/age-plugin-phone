"""Produce and verify the private platform artifacts and frozen candidate."""
import io
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import tempfile
import zipfile

import candidate
from candidate import ANDROID_SIGNER, EXE, require, unique_object
import check_signing
import evidence
import gates
import macos

RECORD = 'record.json'
VERSION_TOKEN = b'__AGE_PLUGIN_PHONE_VERSION__'


def output(**fields):
    with open(os.environ['GITHUB_OUTPUT'], 'a', encoding='utf-8') as file:
        for key, value in fields.items():
            require('\n' not in str(value) and '\r' not in str(value), 'invalid-output')
            print(f'{key}={value}', file=file)


def number(key):
    value = os.environ[key]
    require(re.fullmatch('[1-9][0-9]*', value), 'invalid-workflow-number')
    return int(value)


def upload_digest(key):
    value = os.environ[key].removeprefix('sha256:')
    require(evidence.sha256(value), 'invalid-upload-digest')
    return value


def installers(version):
    return {names[1]: installer(version, names[1]) for platform, names in candidate.payloads(version).items()
            if platform != 'android'}


def installer(version, name='install.ps1'):
    template = Path(name)
    require(template.is_file() and not template.is_symlink(), 'installer-missing')
    # Windows and Linux checkouts may differ under core.autocrlf.
    data = template.read_bytes().replace(b'\r\n', b'\n')
    require(data.count(VERSION_TOKEN) == 1, 'installer-version-token')
    return data.replace(VERSION_TOKEN, version.encode('ascii'))


def notes(version):
    body = Path(f'docs/releases/v{version}.md').read_text(encoding='utf-8').strip()
    require(body and '<!-- age-plugin-phone-' not in body, 'invalid-release-notes')
    return body


def metadata(api, acceptance):
    version, sha, ci = check_signing.verify(api)
    expected = evidence.context(version, sha, number('GITHUB_RUN_ID'), number('GITHUB_RUN_ATTEMPT'), ci)
    if not candidate.legacy(version):
        # Published build floor. Check later signing runs, including acceptance-only
        # builds, separately before reserving a new versionCode.
        minimum = {
            '0.1.0-beta.7': 1002,
            '0.1.0-beta.8': 1003,
            '0.1.0-rc.1': 1004,
        }.get(version, 1005)
        require(candidate.android_code() > minimum, 'android-build-not-newer')
    if not acceptance:
        notes(version)
        installers(version)
        tag = 'v' + version
        require(api.tag(tag) is None and api.release(tag) is None, 'release-already-exists')
        registry_preflight(api, version, sha)
    output(candidate=json.dumps(expected, separators=(',', ':')), version=version)


def registry_preflight(api, version, sha):
    path = '/actions/workflows/crates-release.yml'
    runs = api.pages(path + '/runs?event=workflow_dispatch&branch=main&head_sha=' + sha, 'workflow_runs')
    selected = [r['id'] for r in runs if r['display_title'] == f'crates.io {version} (preflight)']
    require(selected, 'registry-preflight-missing')
    latest = max(selected)
    run = api.get(f'/actions/runs/{latest}')
    gates.validate_run(run, api.get(path), sha, 'workflow_dispatch', gates.RELEASE_PATH)
    require(run['id'] == latest and run['run_attempt'] == 1 and run['status'] == 'completed'
            and run['conclusion'] == 'success', 'registry-preflight-failed')
    gates.require_jobs(api, run, 1, {'preflight'}, 'registry-preflight-incomplete')


def context(*, publishing=False):
    expected = json.loads(os.environ['CANDIDATE'], object_pairs_hook=unique_object)
    version = candidate.manifest_version(expected['version'])
    build = expected['build']
    actual = subprocess.check_output(['git', 'rev-parse', 'HEAD'], text=True).strip()
    require(actual == expected['commit'] == os.environ['GITHUB_SHA'] == os.environ['EXPECTED_COMMIT']
            and build['run_id'] == number('GITHUB_RUN_ID') and evidence.positive(build['attempt'])
            and build['attempt'] <= number('GITHUB_RUN_ATTEMPT')
            and (publishing or build['attempt'] == number('GITHUB_RUN_ATTEMPT')), 'build-context')
    ci = expected['ci'].copy()
    ci.pop('workflow')
    ci.pop('full_ci')
    require(evidence.encode(expected) == evidence.encode(
        evidence.context(version, actual, build['run_id'], build['attempt'], ci)), 'candidate-context')
    return expected


def recheck(api, expected, *, acceptance=False):
    version, sha, current = check_signing.verify(api)
    if not acceptance:
        registry_preflight(api, version, sha)
    original = gates.build_ci(api, sha, current, expected['ci'])
    build = expected['build']
    require(evidence.context(version, sha, build['run_id'], build['attempt'], original) == expected,
            'candidate-changed')
    run = api.get(f"/actions/runs/{build['run_id']}")
    gates.validate_run(run, api.get('/actions/workflows/alpha-release.yml'), sha, 'workflow_dispatch',
                       candidate.SIGNING_PATH)
    require(run['id'] == build['run_id'] and run['run_attempt'] == number('GITHUB_RUN_ATTEMPT')
            and run['status'] == 'in_progress', 'inactive-build')
    return run


def command(*args):
    env = {k: v for k, v in os.environ.items() if k not in ('GH_TOKEN', 'GITHUB_TOKEN')}
    result = subprocess.run(args, capture_output=True, text=True, timeout=120, env=env)
    require(result.returncode == 0, 'tool-verification-failed')
    return result.stdout


def verify_apk(path, version, code):
    tools = Path(os.environ['ANDROID_HOME']) / 'build-tools/36.0.0'
    signatures = command(tools / 'apksigner', 'verify', '--verbose', '--print-certs', path)
    counts = re.findall(r'^Number of signers: (.+)$', signatures, re.M)
    signers = re.findall(r'^(?:Signer #[0-9]+|V[0-9.]+ Signer:) certificate SHA-256 digest: (.+)$',
                         signatures, re.M)
    require(counts == ['1'] and len(signers) == 1 and signers[0].lower() == ANDROID_SIGNER,
            'android-signer-mismatch')
    badging = command(tools / 'aapt', 'dump', 'badging', path)
    package = re.findall(r"^package: name='([^']+)' versionCode='([^']+)' versionName='([^']+)'", badging, re.M)
    require(package == [('io.github.biulight.age_plugin_phone', str(code), version)]
            and re.findall(r'^native-code: (.+)$', badging, re.M) == ["'arm64-v8a'"]
            and 'application-debuggable' not in badging, 'android-package-identity')


def check_key():
    registered = re.sub(r'[:\s]', '', os.environ['ANDROID_CERTIFICATE_SHA256']).lower()
    require(registered == ANDROID_SIGNER, 'android-registered-signer')
    cert = subprocess.check_output(['keytool', '-exportcert', '-keystore', os.environ['KEYSTORE'],
                                    '-storetype', 'PKCS12', '-storepass:env', 'ANDROID_STORE_PASSWORD',
                                    '-alias', os.environ['ANDROID_KEY_ALIAS']], stderr=subprocess.DEVNULL)
    require(evidence.digest(cert) == ANDROID_SIGNER, 'android-keystore-signer')


def file_record(path):
    return dict(size=path.stat().st_size, sha256=evidence.digest(path.read_bytes()))


def platform_job(platform, expected, directory, acceptance):
    version = expected['version']
    rust = command('rustc', '--version').split()[1]
    require(rust == '1.88.0', 'unexpected-rust-version')
    if platform == 'macos':
        require(not acceptance, 'acceptance-android-only')
        names = candidate.payloads(version)['macos']
        verification = macos.package(directory, names[0], version, rust, command)
        (directory / names[1]).write_bytes(installer(version, names[1]))
    elif platform == 'windows':
        require(not acceptance, 'acceptance-android-only')
        names = candidate.payloads(version)['windows']
        exe = Path('target/release') / EXE
        digest = file_record(exe)['sha256']
        evidence.check_zip(directory / names[0], version, digest)
        (directory / names[1]).write_bytes(installer(version))
        verification = dict(tools={'rust': rust}, executable_sha256=digest, authenticode='unsigned')
    else:
        require(platform == 'android', 'unsupported-platform')
        directory.mkdir()
        names = candidate.android_files(version)
        apks = list(Path('apps/mobile/src-tauri/gen/android/app/build/outputs/apk').glob('**/release/*.apk'))
        require(len(apks) == 1 and not apks[0].is_symlink(), 'android-apk-count')
        apk = directory / names[0]
        shutil.copyfile(apks[0], apk)
        code = candidate.android_code()
        verify_apk(apk, version, code)
        report = evidence.android_report(expected, file_record(apk)['sha256'], ANDROID_SIGNER, code)
        (directory / names[1]).write_bytes(report)
        tools = dict(rust=rust, java=command('java', '--version').split()[1], bun=command('bun', '--version').strip())
        verification = dict(tools=tools, version_code=code, signer_certificate_sha256=ANDROID_SIGNER)
    require({p.name for p in directory.iterdir()} == set(names), 'unexpected-platform-files')
    record = dict(candidate=expected, assets={name: file_record(directory / name) for name in names},
                  verification=verification)
    (directory / RECORD).write_bytes(evidence.encode(record))
    output(name=evidence.artifact_name(expected, 'android-acceptance' if acceptance else platform))


def assemble(api, expected, directory):
    run = recheck(api, expected)
    require(not directory.exists(), 'candidate-directory-exists')
    with tempfile.TemporaryDirectory(dir=directory.parent) as work:
        stage = Path(work) / 'payloads'
        files = assemble_files(api, expected, run, stage)
        stage.rename(directory)
    output(name=evidence.frozen_name(expected, files[candidate.EVIDENCE]),
           evidence_sha256=evidence.digest(files[candidate.EVIDENCE]))


def assemble_files(api, expected, run, directory):
    version = expected['version']
    layout = candidate.payloads(version)
    gates.require_jobs(api, run, run['run_attempt'], set(layout) | {'metadata'}, 'platform-jobs-incomplete')
    artifacts = api.pages(f"/actions/runs/{run['id']}/artifacts", 'artifacts')
    records, ids = {}, {}
    directory.mkdir()
    for platform, names in layout.items():
        ids[platform] = number(platform.upper() + '_ID')
        source = gates.source_artifact(artifacts, expected, platform, ids[platform])
        require(source['digest'] == 'sha256:' + upload_digest(platform.upper() + '_DIGEST'), 'source-output-mismatch')
        with zipfile.ZipFile(io.BytesIO(gates.download_artifact(source))) as archive:
            evidence.check_entries(archive, {*names, RECORD}, 'platform-layout')
            records[platform] = json.loads(archive.read(RECORD), object_pairs_hook=unique_object)
            for name in names:
                (directory / name).write_bytes(archive.read(name))
    code = candidate.android_code()
    for name, data in installers(version).items():
        require((directory / name).read_bytes() == data, 'installer-mismatch')
    verify_apk(directory / layout['android'][0], version, code)
    files = evidence.assemble(directory, expected, records, ids, ANDROID_SIGNER, code)
    for name, data in files.items():
        (directory / name).write_bytes(data)
    return files
