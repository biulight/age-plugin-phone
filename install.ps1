# Windows x64, PowerShell 5.1 or newer. Review the script before running it.
# A release embeds its own version. SHA-256 checks rely on the trusted release.
& {
    $ErrorActionPreference = 'Stop'
    # Cleanup and PATH advice must never turn a completed upgrade into a failure.
    $WarningPreference = 'Continue'
    Set-StrictMode -Version 3.0
    $repo = 'biulight/age-plugin-phone'
    $exe = 'age-plugin-phone.exe'
    $releaseVersion = '__AGE_PLUGIN_PHONE_VERSION__'

    function Resolve-PhoneVersion {
        $version = $env:AGE_PLUGIN_PHONE_VERSION
        if (-not $version) { $version = $releaseVersion }
        if ($version -ceq 'latest') {
            $release = Invoke-RestMethod -UseBasicParsing -TimeoutSec 30 -Uri "https://api.github.com/repos/$repo/releases/latest"
            if ($release.draft -isnot [bool] -or $release.draft -or
                $release.prerelease -isnot [bool] -or $release.prerelease -or
                $release.tag_name -isnot [string] -or $release.tag_name -cnotmatch '\Av[0-9]+\.[0-9]+\.[0-9]+\z') {
                throw 'Expected a published stable release.'
            }
            $version = $release.tag_name
        }
        # Beta 6 and older used a different archive and checksum layout.
        if ($version -cnotmatch '\Av?(0\.1\.0(?:-beta\.(?:[7-9]|[1-9][0-9]+)|-rc\.[1-9][0-9]*)?)\z') {
            throw 'Supported versions are 0.1.0-beta.N (N >= 7), 0.1.0-rc.N (N >= 1) and 0.1.0. The same limit applies to latest.'
        }
        return $Matches[1]
    }

    function Resolve-PhoneDirectory([string]$path) {
        if ([IO.Path]::GetPathRoot($path) -notmatch '\A[A-Za-z]:[\\/]\z' -or
            $path.Substring(2) -match '[:;*?"<>|\x00-\x1f]|[. ](?:[\\/]|$)') {
            throw 'Use an absolute local directory without PATH separators for installation and configuration.'
        }
        $full = [IO.Path]::GetFullPath($path)
        # Reject a linked parent before inspecting anything below it.
        $parents = [Collections.Generic.Stack[string]]::new()
        for ($part = [IO.DirectoryInfo]::new($full); $part; $part = $part.Parent) {
            $parents.Push($part.FullName)
        }
        foreach ($parent in $parents) {
            try { $attributes = [IO.File]::GetAttributes($parent) }
            catch [IO.FileNotFoundException], [IO.DirectoryNotFoundException] { break }
            if ($attributes -band [IO.FileAttributes]::ReparsePoint) {
                throw 'Choose install and configuration directories without symbolic links or junctions.'
            }
        }
        return $full.TrimEnd([IO.Path]::DirectorySeparatorChar)
    }

    function Get-PhoneInstallDirectory {
        $dir = $env:AGE_PLUGIN_PHONE_INSTALL_DIR
        if (-not $dir) {
            if (-not $env:LOCALAPPDATA) { throw 'Set LOCALAPPDATA or AGE_PLUGIN_PHONE_INSTALL_DIR.' }
            $dir = [IO.Path]::Combine($env:LOCALAPPDATA, 'Programs', 'age-plugin-phone')
        }
        $dir = Resolve-PhoneDirectory $dir
        if (-not [IO.Path]::GetFileName($dir)) { throw 'Choose a dedicated installation directory.' }
        $roots = @($env:AGE_PLUGIN_PHONE_CONFIG_DIR)
        if ($env:LOCALAPPDATA) { $roots += [IO.Path]::Combine($env:LOCALAPPDATA, 'age-plugin-phone') }
        foreach ($root in $roots) {
            if (-not $root) { continue }
            $state = Resolve-PhoneDirectory $root
            if ($dir -eq $state -or $dir.StartsWith($state + [IO.Path]::DirectorySeparatorChar, [StringComparison]::OrdinalIgnoreCase)) {
                throw 'Choose an install directory outside the plugin configuration directory.'
            }
        }
        return $dir
    }

    function Read-PhoneChecksums($path) {
        $hashes = @{}
        foreach ($line in [IO.File]::ReadAllLines($path)) {
            if ($line -cnotmatch '\A([0-9a-f]{64})  ([A-Za-z0-9][A-Za-z0-9._-]*)\z' -or $hashes.ContainsKey($Matches[2])) {
                throw 'Invalid or duplicate SHA256SUMS.txt entry.'
            }
            $hashes[$Matches[2]] = $Matches[1]
        }
        foreach ($name in @($zipName, $exe)) {
            if ($hashes.Keys -cnotcontains $name) { throw "Missing checksum for $name." }
        }
        return $hashes
    }

    function Get-PhoneSha256([string]$path) {
        # Use the same streaming API on Windows PowerShell 5.1 and PowerShell 7.
        $sha256 = [Security.Cryptography.SHA256]::Create()
        try {
            $stream = [IO.File]::OpenRead($path)
            try {
                return [BitConverter]::ToString($sha256.ComputeHash($stream)).Replace('-', '').ToLowerInvariant()
            } finally {
                $stream.Dispose()
            }
        } finally {
            $sha256.Dispose()
        }
    }

    function Confirm-PhoneHash($path, $expected) {
        if ((Get-PhoneSha256 $path) -cne $expected) {
            throw "SHA-256 mismatch for $([IO.Path]::GetFileName($path))."
        }
    }

    function Expand-PhoneExecutable($archive, $output) {
        Add-Type -AssemblyName System.IO.Compression.FileSystem
        $zip = [IO.Compression.ZipFile]::OpenRead($archive)
        try {
            # Match the flat release layout. Never extract to a path supplied by the ZIP.
            $names = @($exe, 'LICENSE', "v$version.md", 'windows-beta-quickstart.md',
                'windows-wifi.md', 'windows-wifi-firewall.ps1', 'windows-minimal-acceptance.ps1')
            foreach ($entry in $zip.Entries) {
                if ($names -cnotcontains $entry.FullName -or $entry.Length -le 0) {
                    throw 'Unexpected or duplicate Windows ZIP entry.'
                }
                $names = @($names | Where-Object { $_ -cne $entry.FullName })
            }
            if ($names.Count) { throw 'Incomplete Windows ZIP.' }
            $binary = $zip.GetEntry($exe)
            if ($binary.Length -gt 128MB) { throw 'Unexpected executable size.' }
            [IO.Compression.ZipFileExtensions]::ExtractToFile($binary, $output, $false)
        } finally {
            $zip.Dispose()
        }
    }

    function Install-PhoneExecutable($source, $target) {
        if (-not [IO.File]::Exists($target)) {
            [IO.File]::Move($source, $target)
            return
        }
        if ([IO.File]::GetAttributes($target) -band [IO.FileAttributes]::ReparsePoint) {
            throw 'Refusing to replace a linked executable.'
        }
        if ((Get-PhoneSha256 $target) -ceq $hashes[$exe]) { return }

        # Stage and back up on the same volume. Never delete the working copy first.
        $backup = "$target.$([Guid]::NewGuid()).bak"
        try {
            [IO.File]::Replace($source, $target, $backup)
        } catch {
            if ([IO.File]::Exists($backup)) {
                if ([IO.File]::Exists($target)) {
                    throw "Replacement failed. Check the previous copy at $backup."
                }
                try { [IO.File]::Move($backup, $target) }
                catch { throw "Could not restore $target. The previous copy is at $backup." }
            }
            throw
        }
        try { [IO.File]::Delete($backup) }
        catch { Write-Warning "Installed successfully, but could not remove backup $backup." }
    }

    # PSReadLine 2.0 can shadow RuntimeInformation in Windows PowerShell 5.1.
    $runtime = if ($PSVersionTable.PSEdition -eq 'Desktop') {
        [object].Assembly.GetType('System.Runtime.InteropServices.RuntimeInformation', $true)
    } else {
        [System.Runtime.InteropServices.RuntimeInformation]
    }
    if ([Environment]::OSVersion.Platform -ne [PlatformID]::Win32NT -or
        $runtime::OSArchitecture.ToString() -cne 'X64') {
        throw 'This installer requires Windows x64.'
    }
    $directory = Get-PhoneInstallDirectory
    $version = Resolve-PhoneVersion
    $zipName = "age-plugin-phone-$version-windows-x64.zip"
    $base = "https://github.com/$repo/releases/download/v$version"
    $target = [IO.Path]::Combine($directory, $exe)
    $stage = [IO.Path]::Combine($directory, ".install-$([Guid]::NewGuid())")
    $sums = [IO.Path]::Combine($stage, 'SHA256SUMS.txt')
    $archive = [IO.Path]::Combine($stage, $zipName)
    $staged = [IO.Path]::Combine($stage, $exe)

    Write-Host "Downloading age-plugin-phone $version for Windows x64 (unsigned)."
    [void][IO.Directory]::CreateDirectory($stage)
    try {
        Invoke-WebRequest -UseBasicParsing -TimeoutSec 60 -Uri "$base/SHA256SUMS.txt" -OutFile $sums
        $hashes = Read-PhoneChecksums $sums
        Invoke-WebRequest -UseBasicParsing -TimeoutSec 120 -Uri "$base/$zipName" -OutFile $archive
        Confirm-PhoneHash $archive $hashes[$zipName]
        Expand-PhoneExecutable $archive $staged
        Confirm-PhoneHash $staged $hashes[$exe]
        $actual = & $staged --version
        if ($LASTEXITCODE -ne 0 -or $actual -isnot [string] -or $actual -cne "age-plugin-phone $version") {
            throw 'Downloaded executable version mismatch.'
        }
        Install-PhoneExecutable $staged $target
    } finally {
        try { [IO.Directory]::Delete($stage, $true) }
        catch { Write-Warning "Could not remove staging directory $stage." }
    }

    Write-Host "Installed age-plugin-phone $version at $target"
    try {
        $copies = @(Get-Command -Name $exe -CommandType Application -All -ErrorAction SilentlyContinue)
        $apps = @(Get-Command -Name age-plugin-phone -CommandType Application -All -ErrorAction SilentlyContinue)
        if ($copies.Count) { Write-Host "First executable on the current PATH: $($copies[0].Source)" }
        if ($apps.Count) { Write-Host "Application lookup for age-plugin-phone: $($apps[0].Source)" }
        elseif ($copies.Count) { Write-Warning 'No application found for age-plugin-phone without .exe. Check PATHEXT.' }
        $seen = @{}
        foreach ($copy in ($copies + $apps)) {
            if ($copy.Source -ne $target -and -not $seen.ContainsKey($copy.Source)) {
                Write-Warning "Another copy on PATH: $($copy.Source)"
            }
            $seen[$copy.Source] = $true
        }
        if (-not $seen.ContainsKey($target)) {
            Write-Warning "Add the installation directory to your user PATH: $directory"
        }
        if (($copies.Count -and $copies[0].Source -ne $target) -or ($apps.Count -and $apps[0].Source -ne $target)) {
            Write-Warning 'Check PATH order, including system and application entries, before using age or Shine.'
        }
    } catch {
        Write-Warning 'Could not inspect PATH. Verify the installed command manually.'
    }
    Write-Host 'PATH was not changed. Reopen your shell and Shine after changes. Check with where.exe age-plugin-phone.'
}
