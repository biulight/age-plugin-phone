"""Offline tests on an Apple Silicon host using the actual locked release binary."""
from contextlib import contextmanager
import gzip
import io
import json
import os
from pathlib import Path
import subprocess
import time
import sys
import tarfile
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent / 'release'))
import build_release as build
import candidate
import evidence
import macos

# Source the unmodified rendered script with a shell-local HTTPS double.
# No alternate server, mock flag or bypass in the shipped script.
HOST = r'''
curl() {
    for arg do
        case "$arg" in
            https://*) url=$arg ;;
        esac
    done
    printf '%s\n' "$url" >> "$HOME/requests"
    case "$url" in
        https://api.github.com/repos/biulight/age-plugin-phone/releases/latest) file=latest.json ;;
        "https://github.com/biulight/age-plugin-phone/releases/download/v$EXPECTED/"*) file=${url##*/} ;;
        *) return 1 ;;
    esac
    # Destination immediately follows the -o switch.
    while [ "$1" != -o ]; do shift; done
    cp "$HOME/assets/$file" "$2"
}
. "$HOME/assets/install.sh"
'''


class VersionResolution(unittest.TestCase):
    """Exercise the actual installer through URL selection, with no package or network."""

    def test_invalid_versions_and_latest(self):
        latest = f'https://api.github.com/repos/{candidate.REPOSITORY}/releases/latest'
        base = f'https://github.com/{candidate.REPOSITORY}/releases/download/v0.1.0'
        for version in ('0.1.0-beta.8', '0.1.0-rc.1', '0.1.0'):
            with self.subTest(version=version), tempfile.TemporaryDirectory(dir='/private/tmp') as home:
                assets = Path(home) / 'assets'
                assets.mkdir()
                (assets / 'install.sh').write_bytes(build.installer(version, 'install.sh'))
                requests = Path(home) / 'requests'

                def rejected(value):
                    result = subprocess.run(['/bin/sh', '-c', HOST], cwd=home, text=True, capture_output=True,
                                            timeout=30, env=dict(HOME=home, EXPECTED='0.1.0',
                                                                 AGE_PLUGIN_PHONE_VERSION=value))
                    self.assertNotEqual(result.returncode, 0)
                    return result.stderr

                for invalid in ('0.1.0-beta.7', '0.1.0-rc.0', '0.1.0-beta.08', '../bad', '0.1.0\n'):
                    rejected(invalid)
                self.assertFalse(requests.exists())
                receipt = assets / 'latest.json'
                for draft, pre, tag in ((True, False, 'v0.1.0'), (False, True, 'v0.1.0'),
                                        (False, False, 'v0.1.0-rc.1')):
                    receipt.write_text(json.dumps(dict(draft=draft, prerelease=pre, tag_name=tag)))
                    rejected('latest')
                self.assertEqual(requests.read_text().splitlines(), [latest] * 3)
                # A valid latest must pin both downloads to stable. Stop at the missing archive.
                receipt.write_text(json.dumps(dict(draft=False, prerelease=False, tag_name='v0.1.0')))
                (assets / candidate.SUMS).write_bytes(b'')
                self.assertIn('Could not download archive.gz', rejected('latest'))
                self.assertEqual(requests.read_text().splitlines(), [latest] * 4 + [
                    f'{base}/{candidate.SUMS}', f'{base}/age-plugin-phone-0.1.0-darwin-arm64.tar.gz'])


class Installer(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.version = candidate.manifest_version()
        cls.name = candidate.payloads(cls.version)['macos'][0]
        cls.binary = macos.BINARY.read_bytes()
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp) / 'platform'
            result = macos.package(root, cls.name, cls.version, '1.88.0', build.command)
            cls.blob = (root / cls.name).read_bytes()
            assert result['executable_sha256'] == evidence.digest(cls.binary)
        cls.script = build.installer(cls.version, 'install.sh')

    def setUp(self):
        self.home = Path(self.enterContext(tempfile.TemporaryDirectory(dir='/private/tmp'))).resolve()
        self.assets = self.home / 'assets'
        self.assets.mkdir()
        self.target = self.home / '.local/bin' / macos.CLI
        self.cargo = self.home / '.cargo/bin' / macos.CLI
        self.cargo.parent.mkdir(parents=True)
        self.cargo.write_bytes(b'not executed')
        self.cargo.chmod(0o755)
        self.state = self.home / 'Library/Application Support/age-plugin-phone'
        self.state.mkdir(parents=True)
        (self.state / 'fixture').write_bytes(b'unchanged')
        (self.assets / 'install.sh').write_bytes(self.script)
        self.archive = self.assets / self.name
        self.sums = self.assets / candidate.SUMS
        self.write_archive(self.blob)

    def write_archive(self, blob, image=None):
        self.archive.write_bytes(blob)
        self.sums.write_text(f'{evidence.digest(blob)}  {self.name}\n'
                             f'{evidence.digest(image or self.binary)}  {macos.CLI}\n'
                             f'{evidence.digest(self.script)}  install.sh\n'
                             f'{evidence.digest(b"windows")}  age-plugin-phone.exe\n')

    def install(self, success=True, host=HOST, **env):
        result = subprocess.run(['/bin/sh', '-c', host], cwd=self.home, text=True, capture_output=True,
                                timeout=30, env=dict(HOME=str(self.home), EXPECTED=env.pop("EXPECTED", self.version),
                                    PATH=f'{self.cargo.parent}:{self.target.parent}:/usr/bin:/bin', **env))
        self.assertEqual(result.returncode == 0, success, result.stderr + result.stdout)
        self.assertEqual(self.cargo.read_bytes(), b'not executed')
        self.assertEqual(list(self.state.iterdir()), [self.state / 'fixture'])
        self.assertEqual((self.state / 'fixture').read_bytes(), b'unchanged')
        return result.stdout + result.stderr

    def test_fresh_upgrade_repeat_and_lookup(self):
        report = self.install()
        self.assertIn(f'First on PATH: {self.cargo}', report)
        self.assertIn('export PATH=', report)
        self.assertEqual(self.target.read_bytes(), self.binary)
        self.target.write_bytes(b'old')
        self.install(AGE_PLUGIN_PHONE_VERSION='v' + self.version)
        self.assertEqual(self.target.read_bytes(), self.binary)
        inode = self.target.stat().st_ino
        self.install()
        self.assertEqual(self.target.stat().st_ino, inode)
        self.assertFalse((self.target.parent / '.age-plugin-phone.install').exists())

    def test_relative_cargo_roots_use_launch_directory(self):
        for env in (dict(CARGO_HOME='./build-cache'), dict(CARGO_INSTALL_ROOT='tooling'),
                    # Reinterpreting ".." from the install directory would protect .local/bin.
                    dict(CARGO_HOME='..', CARGO_INSTALL_ROOT='..')):
            with self.subTest(env=env):
                self.install(**env)
                self.assertEqual(self.target.read_bytes(), self.binary)
        self.assertFalse((self.home / 'build-cache').exists())
        self.assertFalse((self.home / 'tooling').exists())

    def test_relative_cargo_overlap_stops_before_mkdir(self):
        for env in (dict(CARGO_HOME='./.local', CARGO_INSTALL_ROOT='tooling'),
                    dict(CARGO_INSTALL_ROOT='.local'), dict(CARGO_HOME='assets/../.local')):
            with self.subTest(env=env):
                report = self.install(False, **env)
                self.assertIn('separate from configuration and Cargo', report)
                self.assertNotIn('Expected an absolute path', report)
                self.assertFalse(self.target.parent.exists())
        self.assertFalse((self.home / 'requests').exists())

    def test_relative_cargo_root_follows_physical_launch_path(self):
        nested = self.home / '.local/nested'
        nested.mkdir(parents=True)
        (self.assets / 'link').symlink_to(nested)
        report = self.install(False, host='cd "$HOME/assets" || exit 1\n' + HOST,
                              CARGO_INSTALL_ROOT='link/..')
        self.assertIn('separate from configuration and Cargo', report)
        self.assertFalse(self.target.parent.exists())
        self.assertFalse((self.home / 'requests').exists())

    def test_relative_cargo_root_requires_resolvable_launch_directory(self):
        (self.home / 'launch').mkdir()
        host = 'cd "$HOME/launch" && rmdir "$HOME/launch" || exit 1\n' + HOST
        report = self.install(False, host=host, CARGO_HOME='tooling')
        self.assertIn('Cannot resolve the Cargo launch directory', report)
        self.assertFalse(self.target.parent.exists())
        self.assertFalse((self.home / 'requests').exists())

    def test_historical_cargo_roots_are_not_overwritten(self):
        for root, marker in ((self.home / '.local', '.crates.toml'), (self.home / 'tools', '.crates2.json')):
            with self.subTest(marker=marker):
                target = root / 'bin' / macos.CLI
                target.parent.mkdir(parents=True)
                target.write_bytes(b'original Cargo binary')
                target.chmod(0o755)
                record = root / marker
                record.write_bytes(b'Cargo metadata')
                env = {} if target == self.target else dict(AGE_PLUGIN_PHONE_INSTALL_DIR=str(target.parent))
                self.assertIn('Cargo', self.install(False, **env))
                self.assertEqual(target.read_bytes(), b'original Cargo binary')
                self.assertEqual(record.read_bytes(), b'Cargo metadata')
        self.assertFalse((self.home / 'requests').exists())

    def test_reject_unsafe_identical_executable(self):
        self.target.parent.mkdir(parents=True)
        self.target.write_bytes(self.binary)
        for mode in (0o775, 0o777, 0o1755):
            with self.subTest(mode=oct(mode)):
                self.target.chmod(mode)
                self.assertEqual(self.target.stat().st_mode & 0o7777, mode)
                self.assertIn('permissions', self.install(False))
        # macOS can clear set-id bits on chmod, especially under a sandbox.
        # Simulate those two stat results without setting privileges on a binary.
        self.target.chmod(0o755)
        self.assertEqual(self.target.stat().st_mode & 0o7777, 0o755)
        for mode in ('104755', '102755'):
            with self.subTest(mode=mode):
                host = ('stat() { if [ "$*" = "-f %Op age-plugin-phone" ]; then echo ' + mode +
                        '; else /usr/bin/stat "$@"; fi; }\n' + HOST)
                self.assertIn('permissions', self.install(False, host=host))
        subprocess.run(['chmod', '+a', 'everyone allow write', self.target], check=True)
        self.assertIn('access grants', self.install(False))
        self.assertEqual(self.target.read_bytes(), self.binary)
        self.assertFalse((self.home / 'requests').exists())

    def test_nonexistent_configuration_aliases(self):
        for install, config in [('Tools/bin', 'Tools/BIN/age-plugin-phone'),
                                ('Tools/bin', 'tools/bin/.AGE-plugin-phone.install/state'),
                                ('Caf\u00e9/bin', 'Cafe\u0301/bin/age-plugin-phone'),
                                ('Tools/New/bin', 'tools/NEW')]:
            with self.subTest(config=config):
                self.install(False, AGE_PLUGIN_PHONE_INSTALL_DIR=str(self.home / install),
                             AGE_PLUGIN_PHONE_CONFIG_DIR=str(self.home / config))
                self.assertFalse((self.home / install).exists())
        self.assertFalse((self.home / 'requests').exists())

    @contextmanager
    def paused_install(self):
        self.target.parent.mkdir(parents=True)
        self.target.write_bytes(b'working copy')
        self.target.chmod(0o755)
        host = HOST.replace('for arg do', '''
            if [ ! -f "$HOME/ready" ]; then
                touch "$HOME/ready"
                read -r resume || return 1
            fi
            for arg do''')
        with subprocess.Popen(['/bin/sh', '-c', host], cwd=self.home, text=True,
                              env=dict(HOME=str(self.home), EXPECTED=self.version),
                              stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.PIPE) as first:
            try:
                deadline = time.monotonic() + 10
                while not (self.home / 'ready').exists():
                    self.assertIsNone(first.poll())
                    self.assertLess(time.monotonic(), deadline)
                    time.sleep(0.02)
                yield first
            finally:
                if first.poll() is None:
                    first.kill()

    def assert_recheck_stops_upgrade(self, process, reason):
        inode = self.target.stat().st_ino
        stdout, stderr = process.communicate('resume\n', timeout=30)
        self.assertNotEqual(process.returncode, 0, stdout)
        self.assertIn(reason, stderr)
        self.assertEqual(len((self.home / 'requests').read_text().splitlines()), 2)
        self.assertFalse((self.target.parent / '.age-plugin-phone.install').exists())
        self.assertEqual(self.target.stat().st_ino, inode)
        self.assertEqual(self.target.read_bytes(), b'working copy')

    def test_cargo_record_added_during_download(self):
        with self.paused_install() as process:
            record = self.target.parent.parent / '.crates2.json'
            record.write_bytes(b'Cargo metadata')
            self.assert_recheck_stops_upgrade(process, 'Cargo manages this bin directory')
            self.assertEqual(record.read_bytes(), b'Cargo metadata')

    def test_permissions_changed_during_download(self):
        with self.paused_install() as process:
            self.target.chmod(0o775)
            self.assert_recheck_stops_upgrade(process, 'Unsafe executable permissions')
            self.assertEqual(self.target.stat().st_mode & 0o7777, 0o775)

    def test_two_installers_interrupted_lock_owner_and_retry(self):
        lock = self.target.parent / '.age-plugin-phone.install'
        with self.paused_install() as first:
            self.assertIn('Another install', self.install(False))
            self.assertTrue(lock.is_dir())
            self.assertFalse((self.home / 'requests').exists())
            first.terminate()
            first.wait(timeout=5)
            self.assertNotEqual(first.returncode, 0)
        self.assertFalse(lock.exists())
        self.assertEqual(self.target.read_bytes(), b'working copy')
        self.install()
        self.assertEqual(self.target.read_bytes(), self.binary)

    def test_verification_order_and_early_exit(self):
        # Trace only the isolated installer, with local synthetic downloads.
        host = 'set -x\n' + HOST
        report = self.install(host=host)
        steps = ('verify archive.gz', 'gzip -dc', 'tar -tf', 'tar -tvf', 'tar -xOf',
                 'verify age-plugin-phone age-plugin-phone', 'codesign --verify',
                 './age-plugin-phone --version', 'mv -f')
        positions = [report.index(step) for step in steps]
        self.assertEqual(positions, sorted(positions))
        self.archive.write_bytes(b'changed')
        report = self.install(False, host=host)
        self.assertIn('SHA-256 mismatch', report)
        self.assertNotIn('gzip -dc', report)
        self.write_archive(self.blob, b'wrong executable')
        report = self.install(False, host=host)
        self.assertIn('SHA-256 mismatch', report)
        self.assertNotIn('codesign --verify', report)
        self.assertNotIn('./age-plugin-phone --version', report)

    def test_custom_directory_and_quote(self):
        custom = self.home / "Bob's tools $dir"
        report = self.install(AGE_PLUGIN_PHONE_INSTALL_DIR=str(custom))
        self.assertEqual((custom / macos.CLI).read_bytes(), self.binary)
        hint = next(line for line in report.splitlines() if 'export PATH=' in line)
        self.assertEqual(subprocess.check_output(['/bin/sh', '-c', hint + '; printf %s "$PATH"'],
                                               env={'PATH': '/bin'}, text=True), f'{custom}:/bin')

    def test_wrong_version_does_not_replace(self):
        self.target.parent.mkdir(parents=True)
        self.target.write_bytes(b'old')
        self.target.chmod(0o755)
        version = '0.1.0-beta.99'
        self.name = candidate.payloads(version)['macos'][0]
        self.archive = self.assets / self.name
        with tempfile.TemporaryDirectory() as tmp:
            # The checkout owns the current release notes. Build an otherwise
            # valid archive for a different version without altering the binary.
            with tarfile.open(Path(tmp) / 'archive', 'w:gz') as tar:
                for name in macos.members(version):
                    data = self.binary if name == macos.CLI else b'doc'
                    entry = tarfile.TarInfo(name)
                    entry.size = len(data)
                    tar.addfile(entry, io.BytesIO(data))
            self.write_archive((Path(tmp) / 'archive').read_bytes())
        failure = self.install(False, EXPECTED=version, AGE_PLUGIN_PHONE_VERSION=version)
        self.assertIn('Executable version mismatch', failure)
        self.assertEqual(self.target.read_bytes(), b'old')

    def test_latest_installs_the_stable_binary(self):
        if self.version != '0.1.0':
            self.skipTest('requires the actual stable binary')
        (self.assets / 'latest.json').write_text(json.dumps(dict(draft=False, prerelease=False, tag_name='v0.1.0')))
        self.install(AGE_PLUGIN_PHONE_VERSION='latest')
        self.assertEqual(self.target.read_bytes(), self.binary)

    def test_directories_links_and_concurrency(self):
        self.install(False, CARGO_INSTALL_ROOT=str(self.home / 'managed'),
                     AGE_PLUGIN_PHONE_INSTALL_DIR=str(self.home / 'managed/bin'))
        self.install(False, AGE_PLUGIN_PHONE_CONFIG_DIR=str(self.target.parent / '.age-plugin-phone.install'))
        link = self.home / "link"
        link.symlink_to(self.home)
        for path in ('relative', self.state, self.state / 'nested', self.cargo.parent,
                     self.home / 'config/new', link / 'bin', self.home / 'bad:path', self.home / '../outside'):
            self.install(False, AGE_PLUGIN_PHONE_INSTALL_DIR=str(path),
                         AGE_PLUGIN_PHONE_CONFIG_DIR=str(self.home / 'config'))
        self.target.parent.mkdir(parents=True)
        self.target.symlink_to(self.cargo)
        self.install(False)
        self.target.unlink()
        lock = self.target.parent / '.age-plugin-phone.install'
        lock.mkdir()
        self.install(False)
        self.assertTrue(lock.exists())
        self.assertFalse((self.home / 'requests').exists())

    def test_bad_download_hash_layout_version_and_replace_preserve_old(self):
        self.target.parent.mkdir(parents=True)
        self.target.write_bytes(b'old')
        self.assertIn('regular executable', self.install(False))
        self.target.chmod(0o755)
        original = self.sums.read_bytes()
        for sums in (b'', original * 2, original.upper(), original.splitlines()[0] + b'\n',
                     b'0' * 64 + original[64:], original + b'bad\n'):
            self.sums.write_bytes(sums)
            self.install(False)
        self.sums.write_bytes(original)
        self.archive.unlink()
        self.install(False)
        self.write_archive(self.blob, b'different')
        self.install(False)
        raw = gzip.decompress(self.blob)
        self.write_archive(gzip.compress(raw.replace(b'LICENSE', b'INVALID', 1)))
        self.install(False)
        self.write_archive(self.blob)
        for override in ('mv() { return 1; }\n', 'codesign() { return 1; }\n'):
            self.install(False, host=override + HOST)
        self.assertEqual(self.target.read_bytes(), b'old')
        self.assertFalse((self.target.parent / '.age-plugin-phone.install').exists())


if __name__ == '__main__':
    unittest.main()
