"""Release policy shared by manifest checks, staging and crates.io gates."""
import json
from pathlib import Path
import re
import sys

REPOSITORY = 'biulight/age-plugin-phone'
CI_PATH = '.github/workflows/ci.yml'
SIGNING_PATH = '.github/workflows/alpha-release.yml'
EVIDENCE = 'release-evidence.json'
SUMS = 'SHA256SUMS.txt'
EXE = 'age-plugin-phone.exe'
# Explicit options prevent runner-local Git settings from hiding new inputs.
CHECKOUT_STATUS = ['git', 'status', '--porcelain', '--untracked-files=normal', '--ignore-submodules=none']
# Public signing certificate of the published Beta 6 APK (build 1002).
ANDROID_SIGNER = '9a3e5a00a0a363ca58bbe0abfa1bbc0e36cbdce58e314c0c0dbfa94baff1d58b'


class Stop(Exception):
    """Only fixed, credential-free diagnostic codes cross the logging boundary."""


def require(condition, code):
    if not condition:
        raise Stop(code)


def channel(version):
    require(isinstance(version, str), 'unsupported-release-version')
    match = re.fullmatch(r'0\.1\.0(?:-(beta|rc)\.[1-9][0-9]*)?', version)
    require(match, 'unsupported-release-version')
    return match[1] or 'stable'


def legacy(version):
    return version in {f'0.1.0-beta.{n}' for n in range(1, 7)}


def android_files(version):
    channel(version)
    return f'age-plugin-phone-{version}-android-arm64.apk', 'android-signature-verification.txt'


def android_code():
    conf = json.loads(Path('apps/mobile/src-tauri/tauri.conf.json').read_bytes(), object_pairs_hook=unique_object)
    code = conf['bundle']['android']['versionCode']
    require(type(code) is int and code > 0, 'android-version-code')
    return code


def requires_macos(version):
    return not legacy(version) and version != '0.1.0-beta.7'


def payloads(version):
    """Exact delivered files per source artifact, excluding generated metadata."""
    channel(version)
    require(not legacy(version), 'legacy-release-layout')
    prefix = f'age-plugin-phone-{version}'
    files = {
        'windows': (prefix + '-windows-x64.zip', 'install.ps1'),
        'android': android_files(version),
    }
    if requires_macos(version):
        files['macos'] = (prefix + '-darwin-arm64.tar.gz', 'install.sh')
    return files


def unique_object(pairs):
    result = dict(pairs)
    require(len(result) == len(pairs), 'duplicate-json-field')
    return result


def manifest_version(expected=None):
    import tomllib

    workspace = tomllib.loads(Path('Cargo.toml').read_text(encoding='utf-8'))['workspace']
    version = workspace['package']['version']
    channel(version)
    require(expected is None or version == expected, 'candidate-version-mismatch')
    for path in ('apps/mobile/package.json', 'apps/mobile/src-tauri/tauri.conf.json'):
        mobile = json.loads(Path(path).read_bytes(), object_pairs_hook=unique_object)
        require(mobile['version'] == version, 'mobile-version-mismatch')
    for name in ('core', 'platform-keys', 'platform-storage'):
        dependency = workspace['dependencies']['age-plugin-phone-' + name]
        require(dependency == {'path': 'crates/' + name, 'version': '=' + version},
                'internal-dependency-mismatch')
    return version


if __name__ == '__main__':
    try:
        if len(sys.argv) == 3 and sys.argv[1] == '--legacy':
            require(legacy(sys.argv[2]), 'legacy-staging-only')
            print(channel(sys.argv[2]))
        else:
            require(len(sys.argv) <= 2, 'expected-one-version')
            print(manifest_version(*sys.argv[1:]))
    except Stop as error:
        raise SystemExit(str(error)) from None
    except (OSError, KeyError, TypeError, ValueError):
        raise SystemExit('invalid-release-manifest') from None
