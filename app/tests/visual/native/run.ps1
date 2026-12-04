# Native visual harness (Windows).
#
# Runs the Rust app on the Win32 host, captures its client area and writes
# PNGs into `app/tests/visual/native/`. The empty run leaves
# ASSF_VISUAL_FIXTURES unset; the data run points the debug-only fixture hook
# at the two preview-equivalent `.ass` files.
#
#   pwsh -NoProfile -File app/tests/visual/native/run.ps1
#
# The first run builds the Windows development host (about 25 minutes on a
# cold target); later runs reuse it.

$ErrorActionPreference = "Stop"
$visual = Split-Path -Parent $PSScriptRoot
$app = (Resolve-Path (Join-Path $visual "../..")).Path
$fixtures = @(
    (Resolve-Path -LiteralPath (Join-Path $visual "fixtures/[Subs] Frieren - 01.ass")).Path,
    (Resolve-Path -LiteralPath (Join-Path $visual "fixtures/MV - 03.ass")).Path
)
$nsh = Get-Command nsh -ErrorAction SilentlyContinue
if ($null -eq $nsh) {
    $nsh = Join-Path $env:LOCALAPPDATA "nsh\bin\nsh.exe"
} else {
    $nsh = $nsh.Source
}

Push-Location $app
try {
    Remove-Item Env:ASSF_VISUAL_FIXTURES -ErrorAction SilentlyContinue
    & $nsh test --target windows --filter "native visual: empty" "tests\visual\Empty.test.tsx"
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

    $env:ASSF_VISUAL_FIXTURES = $fixtures -join ";"
    & $nsh test --target windows --filter "native visual: data" "tests\visual\Data.test.tsx"
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

    Push-Location $visual
    try {
        node compare.mjs --golden golden/native --actual native --out .run/reports
        exit $LASTEXITCODE
    } finally {
        Pop-Location
    }
} finally {
    Remove-Item Env:ASSF_VISUAL_FIXTURES -ErrorAction SilentlyContinue
    Pop-Location
}
