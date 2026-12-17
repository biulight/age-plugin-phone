param(
    [Parameter(Mandatory)][string]$Version,
    [Parameter(Mandatory)][string]$DestinationPath
)

$ErrorActionPreference = 'Stop'
$exe = (Resolve-Path -LiteralPath 'target/release/age-plugin-phone.exe').Path
$reader = [IO.BinaryReader]::new([IO.File]::OpenRead($exe))
try {
    if ($reader.ReadUInt16() -ne 0x5a4d) { throw 'Missing DOS header' }
    $reader.BaseStream.Position = 0x3c
    $reader.BaseStream.Position = $reader.ReadUInt32()
    if ($reader.ReadUInt32() -ne 0x4550 -or $reader.ReadUInt16() -ne 0x8664) {
        throw 'Expected a Windows x64 executable'
    }
} finally {
    $reader.Dispose()
}
$signature = Get-AuthenticodeSignature -LiteralPath $exe
if ($signature.Status.ToString() -cne 'NotSigned' -or $null -ne $signature.SignerCertificate) {
    throw 'Expected an unsigned Windows executable'
}
$actual = & $exe --version
if ($LASTEXITCODE -ne 0 -or $actual -isnot [string] -or $actual -cne "age-plugin-phone $Version") {
    throw 'Windows executable version mismatch'
}
$files = @(
    $exe
    'LICENSE'
    "docs/releases/v$Version.md"
    'docs/windows-beta-quickstart.md'
    'docs/windows-wifi.md'
    'scripts/windows-wifi-firewall.ps1'
    'scripts/windows-minimal-acceptance.ps1'
)
Compress-Archive -LiteralPath $files -DestinationPath $DestinationPath -ErrorAction Stop
