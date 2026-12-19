"""Deterministic release metadata. No network, credential access or publication."""
import hashlib
import io
import json
import re
import stat
import zipfile

import macos

from candidate import (CI_PATH, EVIDENCE, EXE, REPOSITORY, SIGNING_PATH, SUMS,
                       Stop, channel, payloads, require, requires_macos, unique_object)


def positive(value):
    return type(value) is int and value > 0


def sha256(value):
    return isinstance(value, str) and re.fullmatch('[0-9a-f]{64}', value)


def encode(value):
    return (json.dumps(value, sort_keys=True, indent=2, allow_nan=False) + '\n').encode()


def digest(data):
    return hashlib.sha256(data).hexdigest()


def context(version, commit, run_id, attempt, ci):
    """Use only the trusted checkout, build job outputs and gates.ci_gate result."""
    require(re.fullmatch('[0-9a-f]{40}', commit) and positive(run_id) and positive(attempt),
            'invalid-build')
    require(set(ci) == {'run_id', 'attempt', 'workflow_id', 'event', 'head_sha', 'conclusion'}
            and ci['head_sha'] == commit and ci['conclusion'] == 'success'
            and ci['event'] in ('push', 'workflow_dispatch')
            and all(positive(ci[k]) for k in ('run_id', 'attempt', 'workflow_id')), 'invalid-ci')
    schema = 2 if requires_macos(version) else 1
    return dict(schema_version=schema, repository=REPOSITORY, version=version, channel=channel(version),
                commit=commit, build=dict(workflow=SIGNING_PATH, run_id=run_id, attempt=attempt),
                ci=dict(ci, workflow=CI_PATH, full_ci=True))


def artifact_name(expected, platform):
    return f"age-plugin-phone-{expected['version']}-{platform}-{expected['build']['attempt']}"


def frozen_name(expected, data):
    return artifact_name(expected, 'candidate') + '-' + digest(data)


def marker(expected, data, frozen_id, frozen_sha256):
    build = expected['build']
    return (f"<!-- age-plugin-phone-provenance: commit={expected['commit']} run={build['run_id']} "
            f"attempt={build['attempt']} evidence={digest(data)} "
            f"artifact={frozen_id} archive={frozen_sha256} -->")


def android_report(expected, apk_sha256, signer, version_code):
    """Public, fixed-field receipt for the signing job's successful apksigner check."""
    fields = dict(commit=expected['commit'], release_version=expected['version'],
                  workflow_run=expected['build']['run_id'], workflow_run_attempt=expected['build']['attempt'],
                  version_code=version_code, apk_sha256=apk_sha256, certificate_sha256=signer,
                  signer_count=1, signature_verification='passed')
    return ''.join(f'{key}: {value}\n' for key, value in fields.items()).encode()


def validate(document, expected):
    """Validate both locally assembled and published evidence against independent inputs."""
    layout = payloads(expected['version'])
    require(isinstance(document, dict) and set(document) == set(expected) | {'sources', 'assets'}
            and all(encode(document[k]) == encode(v) for k, v in expected.items()), 'evidence-context')
    sources, assets = document['sources'], document['assets']
    require(isinstance(sources, dict) and sources.keys() == layout.keys(), 'source-set')
    require(isinstance(assets, dict) and set(assets) == {n for names in layout.values() for n in names},
            'asset-set')
    for item in assets.values():
        require(isinstance(item, dict) and set(item) == {'sha256', 'size'}
                and sha256(item['sha256']) and positive(item['size']), 'asset-record')

    ids = set()
    for platform, source in sources.items():
        require(isinstance(source, dict) and positive(source.get('artifact_id'))
                and source['artifact_id'] not in ids, 'artifact-id')
        ids.add(source['artifact_id'])
        tools = source.get('tools')
        required = {'rust', 'java', 'bun'} if platform == 'android' else {'rust'}
        if platform == 'macos':
            required.update(('swift', 'sdk', 'xcode'))
        require(isinstance(tools, dict) and set(tools) == required
                and all(isinstance(v, str) and re.fullmatch(r'[0-9]+(?:\.[0-9]+){0,3}', v)
                        for v in tools.values()), 'tool-versions')
        fields = {'artifact_id', 'tools'}
        if platform == 'android':
            fields.update(('version_code', 'signer_certificate_sha256'))
            require(positive(source.get('version_code')) and sha256(source.get('signer_certificate_sha256')),
                    'android-signing-record')
        else:
            fields.add('executable_sha256')
            require(sha256(source.get('executable_sha256')), 'executable-digest')
            if platform == 'windows':
                fields.add('authenticode')
                require(source.get('authenticode') == 'unsigned', 'windows-signing-status')
            if platform == 'macos':
                fields.update(macos.POLICY)
                require(all(encode(source.get(k)) == encode(v) for k, v in macos.POLICY.items()),
                        'macos-policy')
        require(set(source) == fields, 'source-fields')
    apk, report = layout['android']
    android = sources['android']
    receipt = android_report(expected, assets[apk]['sha256'], android['signer_certificate_sha256'],
                             android['version_code'])
    require(assets[report] == dict(size=len(receipt), sha256=digest(receipt)), 'android-report')


def metadata(document):
    """Public evidence covers payloads. Checksums additionally cover evidence and inner binaries."""
    data = encode(document)
    hashes = {name: item['sha256'] for name, item in document['assets'].items()}
    hashes[EVIDENCE] = digest(data)
    hashes[EXE] = document['sources']['windows']['executable_sha256']
    if 'macos' in document['sources']:
        hashes['age-plugin-phone'] = document['sources']['macos']['executable_sha256']
    sums = ''.join(f'{hashes[name]}  {name}\n' for name in sorted(hashes)).encode()
    return {EVIDENCE: data, SUMS: sums}


def read(data):
    try:
        document = json.loads(data, object_pairs_hook=unique_object)
        require(isinstance(document, dict) and isinstance(document.get('ci'), dict),
                'invalid-release-evidence')
        require(encode(document) == data, 'noncanonical-release-evidence')
        return document
    except (ValueError, RecursionError):
        raise Stop('invalid-release-evidence') from None


def inventory(document, expected):
    validate(document, expected)
    records = dict(document['assets'])
    for name, blob in metadata(document).items():
        records[name] = dict(size=len(blob), sha256=digest(blob))
    return records


def check_assets(records, assets, *, partial=False):
    require(partial or len(assets) == len(records), 'release-asset-set')
    seen = set()
    empty_starter = False
    for asset in assets:
        item = records.get(asset['name'])
        require(item and asset['name'] not in seen, 'release-asset-mismatch')
        seen.add(asset['name'])
        if (partial and asset.get('state') == 'starter' and type(asset.get('size')) is int
                and asset['size'] == 0 and asset.get('digest') is None):
            empty_starter = True
            continue
        require(asset.get('state') == 'uploaded' and positive(asset.get('size'))
                and asset['size'] == item['size']
                and asset.get('digest') == 'sha256:' + item['sha256'], 'release-asset-mismatch')
    require(not empty_starter, 'draft-empty-starter-manual-cleanup-required')
    return seen


def published(document, expected, assets):
    """Compare every GitHub Release asset with the canonical metadata, including both generated files."""
    records = inventory(document, expected)
    check_assets(records, assets)
    return records


def check_entries(archive, names, error):
    entries = archive.infolist()
    require(len(entries) == len(names) and {entry.orig_filename for entry in entries} == set(names)
            and all(stat.S_IFMT(entry.external_attr >> 16) in (0, stat.S_IFREG)
                    and entry.file_size > 0 and not entry.is_dir() for entry in entries), error)


def check_frozen(blob, records, document):
    """Compare the exact accepted files with the public inventory without extracting paths."""
    try:
        with zipfile.ZipFile(io.BytesIO(blob)) as archive:
            check_entries(archive, records, 'frozen-layout')
            for name, item in records.items():
                require(archive.getinfo(name).file_size == item['size'], 'frozen-size')
                with archive.open(name) as file:
                    require(hashlib.file_digest(file, 'sha256').hexdigest() == item['sha256'], 'frozen-digest')
            version = document['version']
            layout = payloads(version)
            if 'macos' in layout:
                with archive.open(layout['macos'][0]) as mac:
                    macos.check_archive(mac, version, document['sources']['macos']['executable_sha256'])
            with archive.open(layout['windows'][0]) as windows:
                check_zip(windows, version, document['sources']['windows']['executable_sha256'])
    except (zipfile.BadZipFile, RuntimeError, OSError):
        raise Stop('invalid-frozen-archive') from None


def check_windows_image(exe):
    """Recheck AMD64 and the PE32+ certificate directory without executing the ZIP member."""
    dos = exe.read(64)
    offset = int.from_bytes(dos[60:64], 'little')
    require(len(dos) == 64 and dos[:2] == b'MZ' and offset >= 64, 'windows-pe')
    exe.seek(offset)
    coff = exe.read(24)
    size = int.from_bytes(coff[20:22], 'little')
    require(coff[:6] == b'PE\x00\x00\x64\x86' and size >= 152, 'windows-pe')
    header = exe.read(size)
    # PE32+ data directories begin at byte 112. Entry 4 is the certificate file offset and size.
    require(len(header) == size and header[:2] == b'\x0b\x02'
            and int.from_bytes(header[108:112], 'little') >= 5, 'windows-pe')
    require(header[144:152] == bytes(8), 'windows-certificate-table')


def check_zip(path, version, expected_exe):
    names = {EXE, 'LICENSE', f'v{version}.md', 'windows-beta-quickstart.md', 'windows-wifi.md',
             'windows-wifi-firewall.ps1', 'windows-minimal-acceptance.ps1'}
    try:
        with zipfile.ZipFile(path) as archive:
            check_entries(archive, names, 'windows-zip-layout')
            require(archive.testzip() is None, 'windows-zip-crc')
            with archive.open(EXE) as exe:
                require(hashlib.file_digest(exe, 'sha256').hexdigest() == expected_exe, 'windows-exe-mismatch')
            with archive.open(EXE) as exe:
                check_windows_image(exe)
    except (zipfile.BadZipFile, RuntimeError, OSError):
        raise Stop('invalid-windows-zip') from None


def assemble(directory, expected, records, artifact_ids, signer, version_code):
    """Check flat payloads against per-job records and separately supplied upload IDs.

    Signing tools run in the platform jobs. The caller must supply the registered
    signer and checked-out version code independently of the Android record.
    """
    layout = payloads(expected['version'])
    require(set(records) == set(artifact_ids) == set(layout), 'build-source-set')
    sources, assets = {}, {}
    for platform, names in layout.items():
        record = records[platform]
        require(isinstance(record, dict) and set(record) == {'candidate', 'assets', 'verification'}
                and encode(record['candidate']) == encode(expected), 'mixed-build')
        require(isinstance(record['assets'], dict) and set(record['assets']) == set(names), 'platform-assets')
        require(isinstance(record['verification'], dict) and 'artifact_id' not in record['verification'],
                'unexpected-artifact-id')
        sources[platform] = dict(record['verification'], artifact_id=artifact_ids[platform])
        assets.update(record['assets'])
    document = dict(expected, sources=sources, assets=assets)
    validate(document, expected)
    android = sources['android']
    require(android['signer_certificate_sha256'] == signer and positive(version_code)
            and android['version_code'] == version_code, 'android-signer-or-version')
    require({file.name for file in directory.iterdir()} == set(assets), 'staging-file-set')
    for name, item in assets.items():
        path = directory / name
        require(path.is_file() and not path.is_symlink() and path.stat().st_size == item['size'],
                'staging-file')
        with path.open('rb') as file:
            require(hashlib.file_digest(file, 'sha256').hexdigest() == item['sha256'], 'payload-digest')
    check_zip(directory / layout['windows'][0], expected['version'], sources['windows']['executable_sha256'])
    if 'macos' in layout:
        with (directory / layout['macos'][0]).open('rb') as mac:
            macos.check_archive(mac, expected['version'], sources['macos']['executable_sha256'])
    return metadata(document)
