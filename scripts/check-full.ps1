$ErrorActionPreference = "Stop"
& (Join-Path $PSScriptRoot "check.ps1")
$root = Split-Path -Parent $PSScriptRoot
Push-Location (Join-Path $root "app")
try {
    cargo deny check
    cargo audit --ignore RUSTSEC-2026-0192 --ignore RUSTSEC-2026-0543
    cargo machete
} finally {
    Pop-Location
}
