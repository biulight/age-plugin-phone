param(
    [Parameter(Mandatory)][string]$Version,
    [Parameter(Mandatory)][string]$DestinationPath
)

$files = @(
    'target/release/age-plugin-phone.exe'
    'LICENSE'
    "docs/releases/v$Version.md"
    'docs/windows-beta-quickstart.md'
    'docs/windows-wifi.md'
    'scripts/windows-wifi-firewall.ps1'
    'scripts/windows-minimal-acceptance.ps1'
)
Compress-Archive -LiteralPath $files -DestinationPath $DestinationPath -ErrorAction Stop
