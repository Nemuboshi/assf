# Collect fc-match truth for representative families. Run from app/:
#   pwsh -File tests/oracle/collect_fontconfig.ps1
# Fontconfig is part of the MSYS2 UCRT64 install used for local oracle work;
# the script skips if it is absent instead of failing the repository.

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
$target = Join-Path $root 'tests/golden/fontconfig'
New-Item -ItemType Directory -Force $target | Out-Null
$bash = Join-Path $env:USERPROFILE 'msys64/usr/bin/bash.exe'
if (-not (Test-Path $bash)) {
    Write-Output 'skip: msys64 bash not found'
    exit 0
}
$families = @(
    'Arial',
    'Times New Roman',
    'Courier New',
    'Microsoft YaHei UI',
    'SimHei'
)
$entries = @()
foreach ($family in $families) {
    $line = & $bash -lc "/ucrt64/bin/fc-match -f '%{file}|%{index}|%{family}|%{postscriptname}' '$family'" 2>$null
    $parts = ([string]$line).Split('|')
    if ($parts.Count -lt 4) { continue }
    $entries += [ordered]@{
        requested = $family
        file = $parts[0]
        index = [int]$parts[1]
        family = $parts[2]
        postscript = $parts[3]
        fontconfig = (& $bash -lc '/ucrt64/bin/fc-match --version' 2>$null)
    }
}
$entries | ConvertTo-Json -Depth 4 | Set-Content -Path (Join-Path $target 'matches.json') -Encoding utf8NoBOM
Write-Output ("fc-match entries: {0}" -f $entries.Count)
