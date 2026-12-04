# Mandatory local checks. Run from the repository root.
$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
Push-Location (Join-Path $root "app")
try {
    cargo fmt --check
    cargo check --all-targets --all-features --locked
    cargo clippy --all-targets --all-features --locked -- -D warnings
    cargo test --all-features --locked
    $env:RUSTDOCFLAGS = "-D warnings"
    cargo doc --no-deps --all-features --locked
    $nsh = Get-Command nsh -ErrorAction SilentlyContinue
    if ($null -eq $nsh) {
        $nsh = Join-Path $env:LOCALAPPDATA "nsh\bin\nsh.exe"
    } else {
        $nsh = $nsh.Source
    }
    & $nsh check
    & $nsh test
    deslop-please --lang rust
} finally {
    Pop-Location
}

Push-Location (Join-Path $root "app/gdi-font")
try {
    cargo fmt --check
    cargo check --all-targets
    cargo clippy --all-targets -- -D warnings
    cargo test
} finally {
    Pop-Location
}
