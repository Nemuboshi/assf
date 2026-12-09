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
    $nshVersion = (& $nsh --version) -join " "
    if ($nshVersion -notmatch '^nsh 0\.8\.1(\s|$)') {
        throw "nsh 0.8.1 is required, found: $nshVersion"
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
