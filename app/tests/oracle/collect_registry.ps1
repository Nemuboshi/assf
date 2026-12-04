# Dump the Windows font registry entries used to cross-check reverse lookup.
# Run from app/: pwsh -File tests/oracle/collect_registry.ps1

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
$target = Join-Path $root 'tests/golden/registry'
New-Item -ItemType Directory -Force $target | Out-Null

$keys = @(
    'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Fonts',
    'HKCU:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Fonts'
)
$entries = @()
foreach ($key in $keys) {
    if (-not (Test-Path $key)) { continue }
    $properties = Get-ItemProperty -Path $key
    foreach ($property in $properties.PSObject.Properties) {
        if ($property.Name -like 'PS*') { continue }
        $entries += [ordered]@{
            key = $key
            label = $property.Name
            file = [string]$property.Value
        }
    }
}
$entries | ConvertTo-Json -Depth 4 | Set-Content -Path (Join-Path $target 'fonts.json') -Encoding utf8NoBOM
Write-Output ("registry entries: {0}" -f $entries.Count)
