"""Offline installer regression tests. Use Python 3.11+ from the repository root."""
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import unittest
import warnings
import zipfile

sys.path.insert(0, str(Path(__file__).resolve().parent / 'release'))
import build_release  # noqa: E402
from candidate import EXE, SUMS, payloads  # noqa: E402
from evidence import digest, metadata  # noqa: E402

WINDOWS = os.name == 'nt'
SHELL = os.environ.get('TEST_POWERSHELL', 'pwsh')
BETA = '0.1.0-beta.8'
RC = '0.1.0-rc.1'
STABLE = '0.1.0'
BASE = 'https://github.com/biulight/age-plugin-phone/releases/download'
LATEST = 'https://api.github.com/repos/biulight/age-plugin-phone/releases/latest'

# Mock only the requests on Windows. Run the rendered script in the caller's session.
WRAPPER = r"""
$ErrorActionPreference = 'Stop'
$WarningPreference = $env:TEST_WARNING
if ($env:TEST_PSREADLINE) {
    # Load the inbox assembly before parsing the script, without requiring an interactive console.
    $module = Get-Module -ListAvailable PSReadLine | Sort-Object Version | Select-Object -First 1
    if (-not $module) { throw 'Missing PSReadLine fixture' }
    $dll = Join-Path $module.ModuleBase 'Microsoft.PowerShell.PSReadLine.dll'
    [void][Reflection.Assembly]::LoadFrom($dll)
    Write-Host "Loaded PSReadLine $($module.Version)"
}
function Invoke-RestMethod {
    param([string]$Uri, [switch]$UseBasicParsing, [int]$TimeoutSec)
    Add-Content -LiteralPath requests -Value $Uri -Encoding Ascii
    return Get-Content -LiteralPath latest.json -Raw | ConvertFrom-Json
}
function Invoke-WebRequest {
    param([string]$Uri, [string]$OutFile, [switch]$UseBasicParsing, [int]$TimeoutSec)
    Add-Content -LiteralPath requests -Value $Uri -Encoding Ascii
    if ($env:TEST_INTERRUPT -and $Uri.EndsWith($env:TEST_INTERRUPT)) { throw 'download interrupted' }
    [IO.File]::Copy([IO.Path]::Combine($env:TEST_ROOT, $Uri.Split('/')[-1]), $OutFile)
}
$savedPath = $env:PATH
if ($env:TEST_LOCK) {
    $lock = [IO.File]::Open($env:TEST_LOCK, 'Open', 'Read', 'Read')
}
try {
    Get-Content -LiteralPath install.ps1 -Raw | Invoke-Expression
} finally {
    if ($lock) { $lock.Dispose() }
    if ($savedPath -cne $env:PATH) { throw 'installer changed PATH' }
    if ($WarningPreference -ne $env:TEST_WARNING) { throw 'installer changed warning preference' }
}
"""

RUST = r"""
fn main() {
    assert_eq!(std::env::args().nth(1).as_deref(), Some("--version"));
    std::fs::write("executed", b"yes").unwrap();
    println!("age-plugin-phone {}", std::env::var("TEST_ACTUAL").unwrap());
}
"""


class Installer(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.shell = shutil.which(SHELL)
        if not cls.shell:
            raise RuntimeError(f'{SHELL} is required')
        if WINDOWS:
            with tempfile.TemporaryDirectory() as tmp:
                subprocess.run(['rustc', '-', '-o', 'fixture.exe'], cwd=tmp, input=RUST, text=True, check=True)
                cls.fixture = (Path(tmp) / 'fixture.exe').read_bytes()
        else:
            cls.fixture = b'#!/bin/sh\n[ "$1" = --version ] || exit 1\necho yes > executed\necho "age-plugin-phone $TEST_ACTUAL"\n'

    def setUp(self):
        self.root = Path(self.enterContext(tempfile.TemporaryDirectory())).resolve()
        self.local = self.root / "User's data"
        self.directory = self.local / 'Programs' / 'age-plugin-phone'
        self.state = self.local / 'age-plugin-phone'
        self.state.mkdir(parents=True)
        for name in ['identity-stub', 'locator', 'replay']:
            (self.state / name).write_bytes(b'untouched')
        self.config = self.root / 'custom state'
        self.env = dict(os.environ, LOCALAPPDATA=str(self.local), TEST_ROOT=str(self.root),
                        AGE_PLUGIN_PHONE_CONFIG_DIR=str(self.config), AGE_PLUGIN_PHONE_VERSION='',
                        AGE_PLUGIN_PHONE_INSTALL_DIR='', TEST_LOCK='', TEST_INTERRUPT='',
                        TEST_WARNING='Continue', TEST_PSREADLINE='')
        # Keep installed plugins and package-manager shims out of the lookup fixtures.
        self.env['PATH'] = str(Path(os.environ['SystemRoot']) / 'System32') if WINDOWS else os.defpath
        (self.root / 'run.ps1').write_text(WRAPPER, encoding='ascii')
        self.latest()
        self.package()

    def latest(self, tag='v' + STABLE, **changes):
        data = dict(tag_name=tag, draft=False, prerelease=False)
        (self.root / 'latest.json').write_text(json.dumps(data | changes))

    def package(self, version=BETA, *, extra=None, omit=None, corrupt=False):
        self.version = version
        self.env['TEST_ACTUAL'] = version
        self.archive = self.root / payloads(version)['windows'][0]
        self.binary = self.fixture + b'\n# ' + version.encode()
        with zipfile.ZipFile(self.archive, 'w', zipfile.ZIP_DEFLATED) as z:
            for name in [EXE, 'LICENSE', f'v{version}.md', 'windows-beta-quickstart.md', 'windows-wifi.md',
                         'windows-wifi-firewall.ps1', 'windows-minimal-acceptance.ps1']:
                if name != omit:
                    z.writestr(name, self.binary if name == EXE else b'fixture')
            if extra:
                with warnings.catch_warnings():
                    warnings.simplefilter('ignore', UserWarning)
                    z.writestr(extra, b'unexpected')
        if corrupt:
            self.archive.write_bytes(b'invalid zip')
        doc = dict(assets={self.archive.name: dict(sha256=digest(self.archive.read_bytes()))},
                   sources={'windows': dict(executable_sha256=digest(self.binary))})
        if 'macos' in payloads(version):
            doc['sources']['macos'] = dict(executable_sha256=digest(b'Mac executable'))
            doc['assets'][payloads(version)['macos'][0]] = dict(sha256=digest(b'Mac archive'))
        self.sums = self.root / SUMS
        self.sums.write_bytes(metadata(doc)[SUMS])

    def existing(self):
        self.directory.mkdir(parents=True, exist_ok=True)
        (self.directory / EXE).write_bytes(b'working copy')
        (self.directory / 'keep.txt').write_bytes(b'keep')

    def install(self, *, embedded=BETA, error=None, arch='X64', native=False, fail_replace=False,
                fail_cleanup=False):
        script = build_release.installer(embedded).decode('ascii')
        if fail_replace:
            # Simulate an interrupted replacement after Windows renamed the old file.
            script = script.replace('[IO.File]::Replace($source, $target, $backup)',
                                    "[IO.File]::Move($target, $backup)\n            throw 'replacement interrupted'")
        if fail_cleanup:
            script = script.replace('[IO.File]::Delete($backup)', "throw 'backup in use'")
        if not WINDOWS and not native:
            # POSIX-only host shim. Never add platform or download overrides to install.ps1.
            script = script.replace('[Environment]::OSVersion.Platform', '[PlatformID]::Win32NT')
            script = script.replace(r'\A[A-Za-z]:[\\/]\z', r'\A/\z')
            script = script.replace('$actual = & $staged', '/bin/chmod +x $staged\n        $actual = & $staged')
        if arch != 'X64' or (not WINDOWS and not native):
            script = script.replace('$runtime::OSArchitecture.ToString()', f"'{arch}'")
        (self.root / 'install.ps1').write_bytes(script.encode('ascii'))
        requests = self.root / 'requests'
        requests.write_bytes(b'')
        ran = self.root / 'executed'
        ran.unlink(missing_ok=True)
        old = {p.name: p.read_bytes() for p in self.directory.glob('*') if p.is_file()}
        result = subprocess.run([self.shell, '-NoProfile', '-NonInteractive', '-File', 'run.ps1'],
                                cwd=self.root, env=self.env, capture_output=True, timeout=45)
        output = (result.stdout + result.stderr).decode(errors='replace')
        self.urls = requests.read_text().splitlines()
        self.assertNotIn('installer changed PATH', output)
        self.assertNotIn('installer changed warning preference', output)
        if error:
            self.assertNotEqual(result.returncode, 0, output)
            self.assertIn(error, output)
            self.assertEqual({p.name: p.read_bytes() for p in self.directory.glob('*')}, old)
        else:
            self.assertEqual(result.returncode, 0, output)
            self.assertIn(f'Installed age-plugin-phone {self.version}', output)
            self.assertIn(str(self.directory / EXE), output)
            self.assertEqual((self.directory / EXE).read_bytes(), self.binary)
            self.assertTrue(ran.exists())
            base = f'{BASE}/v{self.version}'
            latest = [LATEST] if self.env['AGE_PLUGIN_PHONE_VERSION'] == 'latest' else []
            self.assertEqual(self.urls, latest + [f'{base}/{SUMS}', f'{base}/{self.archive.name}'])
            expected = set(old) | {EXE}
            if fail_cleanup:
                backup, = self.directory.glob('*.bak')
                self.assertEqual(backup.read_bytes(), old[EXE])
                expected.add(backup.name)
            self.assertEqual({p.name for p in self.directory.iterdir()}, expected)
        self.assertEqual({p.name: p.read_bytes() for p in self.state.iterdir()},
                         {n: b'untouched' for n in ['identity-stub', 'locator', 'replay']})
        self.assertFalse(self.config.exists())
        return output

    def test_previous_release_and_current_layout(self):
        self.package('0.1.0-beta.7')
        self.install(embedded='0.1.0-beta.7')
        self.package()
        self.install()
        self.assertEqual((self.directory / EXE).read_bytes(), self.binary)

    def test_fresh_repeat_and_upgrade(self):
        self.assertIn('Add the installation directory', self.install())
        target = self.directory / EXE
        first = target.stat().st_mtime_ns
        self.install()
        self.assertEqual(target.stat().st_mtime_ns, first)
        (self.directory / 'keep.txt').write_bytes(b'keep')
        self.package(RC)
        self.install(embedded=RC)
        self.assertEqual((self.directory / 'keep.txt').read_bytes(), b'keep')
        self.package(STABLE)
        self.install(embedded=STABLE)

    def test_upgrade_and_integrity_without_get_filehash(self):
        # Windows PowerShell 5.1 may not resolve Get-FileHash in the caller's session.
        (self.root / 'run.ps1').write_text("function Get-FileHash { throw 'Get-FileHash unavailable' }\n" + WRAPPER)
        self.existing()
        self.install()
        self.install(fail_replace=True)  # An identical executable must not be replaced.
        self.archive.write_bytes(b'corrupt archive')
        self.install(error='SHA-256 mismatch')
        self.assertFalse((self.root / 'executed').exists())

    def test_override_conflict_and_path_precedence(self):
        self.directory = self.root / "Custom 'bin' [1]"
        other = self.root / 'other'
        other.mkdir()
        shadow = other / EXE
        shadow.write_bytes(b'invalid, never execute this')
        shadow.chmod(0o755)
        self.env.update(AGE_PLUGIN_PHONE_INSTALL_DIR=str(self.directory), AGE_PLUGIN_PHONE_VERSION='v' + RC)
        self.package(RC)
        original = self.env['PATH']
        self.env['PATH'] = os.pathsep.join([str(other), str(self.directory), original])
        out = self.install()
        self.assertIn(f'First executable on the current PATH: {shadow}', out)
        self.assertIn('Another copy on PATH', out)
        self.assertIn('Check PATH order', out)
        self.env['PATH'] = os.pathsep.join([str(self.directory), str(other), original])
        self.env['AGE_PLUGIN_PHONE_VERSION'] = RC
        out = self.install()
        self.assertNotIn('Check PATH order', out)
        self.assertIn('Another copy on PATH', out)
        self.assertEqual(shadow.read_bytes(), b'invalid, never execute this')

    def test_path_lookup_without_exe_suffix(self):
        other = self.root / 'other'
        other.mkdir()
        # On Unix the bare command has no suffix. Exercise Windows PATHEXT on both Windows hosts.
        shadow = other / ('age-plugin-phone.cmd' if WINDOWS else 'age-plugin-phone')
        shadow.write_bytes(b'@echo unexpected > invoked-shadow\r\n')
        shadow.chmod(0o755)
        self.env['PATH'] = os.pathsep.join([str(other), str(self.directory), self.env['PATH']])
        self.env['PATHEXT'] = '.COM;.EXE;.BAT;.CMD'
        out = self.install()
        self.assertIn(f'First executable on the current PATH: {self.directory / EXE}', out)
        self.assertIn(f'Application lookup for age-plugin-phone: {shadow}', out)
        self.assertIn('Check PATH order', out)
        self.assertFalse((self.root / 'invoked-shadow').exists())
        shadow.unlink()
        out = self.install()
        if WINDOWS:
            self.assertIn(f'Application lookup for age-plugin-phone: {self.directory / EXE}', out)
        else:
            self.assertIn('Check PATHEXT', out)
        self.assertNotIn('Check PATH order', out)

    def test_upgrade_and_path_hint_ignore_caller_warning_preference(self):
        for preference in ('Stop', 'SilentlyContinue', 'Continue'):
            with self.subTest(preference=preference):
                self.existing()
                self.env['TEST_WARNING'] = preference
                self.assertIn('Add the installation directory', self.install())

    def test_post_install_cleanup_and_lookup_errors_do_not_fail_upgrade(self):
        self.existing()
        self.env['TEST_WARNING'] = 'Stop'
        (self.root / 'run.ps1').write_text("function Get-Command { throw 'lookup failed' }\n" + WRAPPER)
        out = self.install(fail_cleanup=True)
        self.assertIn('could not remove backup', out)
        self.assertIn('Could not inspect PATH', out)

    @unittest.skipUnless(WINDOWS and Path(SHELL).stem.lower() == 'powershell', 'requires Windows PowerShell')
    def test_windows_powershell_with_psreadline_loaded(self):
        self.env['TEST_PSREADLINE'] = '1'
        self.assertIn('Loaded PSReadLine', self.install())

    @unittest.skipUnless(WINDOWS and Path(SHELL).stem.lower() == 'powershell', 'requires Windows PowerShell')
    def test_32_bit_powershell_on_x64(self):
        shell = Path(os.environ['SystemRoot']) / 'SysWOW64/WindowsPowerShell/v1.0/powershell.exe'
        self.assertTrue(shell.is_file())
        self.shell = str(shell)
        self.install()

    def test_latest_is_resolved_once_and_must_be_stable(self):
        self.env['AGE_PLUGIN_PHONE_VERSION'] = 'latest'
        self.package(STABLE)
        self.install()
        for changes in [dict(tag='v' + BETA), dict(draft=True), dict(prerelease=True), dict(tag='v0.1.0/../bad')]:
            with self.subTest(changes=changes):
                self.latest(**changes)
                self.install(error='published stable release')
                self.assertEqual(self.urls, [LATEST])
        self.latest(tag='v0.1.1')
        self.install(error='0.1.0-beta.N (N >= 7)')
        self.assertEqual(self.urls, [LATEST])

    def test_reject_invalid_inputs_before_download(self):
        self.existing()
        for version in ['0.1.0-beta.6', '0.1.0-rc.0', '0.1.0-beta.07', 'v0.1.0/../x', '0.1.0\n', 'preview', '0.1.1']:
            self.env['AGE_PLUGIN_PHONE_VERSION'] = version
            self.install(error='0.1.0-beta.N (N >= 7)')
            self.assertFalse(self.urls)
        self.env['AGE_PLUGIN_PHONE_VERSION'] = ''
        for path in ['relative', str(self.config), str(self.state / 'bin'), str(self.root / 'a;b')]:
            self.env['AGE_PLUGIN_PHONE_INSTALL_DIR'] = path
            self.install(error='directory')
            self.assertFalse(self.urls)
        self.env['AGE_PLUGIN_PHONE_INSTALL_DIR'] = ''
        for arch in ('Arm64', 'X86', 'Unknown'):
            self.install(arch=arch, error='requires Windows x64')
            self.assertFalse(self.urls)
        if not WINDOWS:
            self.install(native=True, error='requires Windows x64')

    def test_checksums_fail_before_execution(self):
        self.existing()
        good = self.sums.read_bytes()
        line = next(row for row in good.splitlines(keepends=True) if row.endswith(EXE.encode() + b'\n'))
        for invalid, message in [(good + line, 'duplicate'), (good.replace(line, b''), 'Missing checksum'),
                                 (good.replace(BETA.encode(), RC.encode()), 'Missing checksum'),
                                 (good.replace(line, b'bad\n'), 'Invalid'),
                                 (good.replace(line[:64], b'0' * 64), 'SHA-256 mismatch')]:
            self.sums.write_bytes(invalid)
            self.install(error=message)
            self.assertFalse((self.root / 'executed').exists())
        self.sums.write_bytes(good)
        self.archive.write_bytes(b'not even a zip')
        self.install(error='SHA-256 mismatch')
        self.assertFalse((self.root / 'executed').exists())

    def test_invalid_zip_and_download_rollback(self):
        self.existing()
        for suffix in (SUMS, '.zip'):
            self.env['TEST_INTERRUPT'] = suffix
            self.install(error='download interrupted')
        self.env['TEST_INTERRUPT'] = ''
        for extra in (EXE, '../outside', 'dir/' + EXE, EXE.upper()):
            self.package(extra=extra)
            self.install(error='Unexpected or duplicate')
            self.assertFalse((self.root / 'outside').exists())
        self.package(omit=EXE)
        self.install(error='Incomplete Windows ZIP')
        self.package(corrupt=True)
        self.install(error='OpenRead')
        self.package()
        self.env['TEST_ACTUAL'] = RC
        self.install(error='version mismatch')

    def test_restore_previous_copy_on_partial_replacement(self):
        self.existing()
        self.install(error='replacement interrupted', fail_replace=True)
        self.install()

    def linked_parent(self, destination):
        link = self.root / 'link'
        if WINDOWS:
            subprocess.run(['cmd.exe', '/d', '/c', 'mklink', '/J', link, destination], check=True,
                           capture_output=True)
        else:
            link.symlink_to(destination, target_is_directory=True)
        return link

    def test_linked_install_parent_cannot_redirect_into_configuration(self):
        link = self.linked_parent(self.state)
        self.env['AGE_PLUGIN_PHONE_INSTALL_DIR'] = str(link / 'bin')
        self.install(error='symbolic links or junctions')
        self.assertFalse(self.urls)

    def test_configuration_parent_alias_is_rejected_even_before_state_exists(self):
        real = self.root / 'real'
        real.mkdir()
        link = self.linked_parent(real)
        for exists in (False, True):
            if exists:
                (real / 'profile').mkdir()
                (real / 'profile/replay').write_bytes(b'preserve')
            self.env.update(AGE_PLUGIN_PHONE_CONFIG_DIR=str(link / 'profile'),
                            AGE_PLUGIN_PHONE_INSTALL_DIR=str(real / 'profile/bin'))
            self.install(error='symbolic links or junctions')
            self.assertFalse(self.urls)
            self.assertEqual((real / 'profile').exists(), exists)
            self.assertFalse((real / 'profile/bin').exists())
        self.assertEqual((real / 'profile/replay').read_bytes(), b'preserve')

    def test_default_configuration_parent_alias_is_checked_with_custom_root(self):
        link = self.linked_parent(self.local)
        self.env.update(LOCALAPPDATA=str(link), AGE_PLUGIN_PHONE_INSTALL_DIR=str(self.state))
        self.install(error='symbolic links or junctions')
        self.assertFalse(self.urls)

    def test_no_local_appdata_requires_an_explicit_install_directory(self):
        self.env.pop('LOCALAPPDATA')
        self.install(error='LOCALAPPDATA')
        self.assertFalse(self.urls)
        self.env['AGE_PLUGIN_PHONE_INSTALL_DIR'] = str(self.directory)
        self.install()

    @unittest.skipUnless(WINDOWS, 'requires Windows sharing rules')
    def test_locked_executable_is_not_removed(self):
        self.existing()
        self.env['TEST_LOCK'] = str(self.directory / EXE)
        self.install(error='Replace')


if __name__ == '__main__':
    unittest.main()
