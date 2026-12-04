# Supply-chain exceptions

`cargo deny` and `cargo audit` run in `scripts/check-full.ps1` and CI. Most
exceptions are transitive through nsh 0.7.2; `ttf-parser` is also a direct
dependency of the app and `app/gdi-font`. All are documented here:

| Advisory | Scope | Reason |
|---|---|---|
| `RUSTSEC-2026-0620` | `curve25519-dalek` 4.1.3 via `nsh-updater` | AVX-512 backend bug; the app builds on stable, where that backend is unavailable. nsh 0.7.2's updater pins `ed25519-dalek` 2.x, which cannot use the patched `curve25519-dalek` 5.1. |
| `RUSTSEC-2026-0192` | `ttf-parser` 0.25.1, direct and via nsh | Unmaintained, no safe upgrade; nsh and fontdb currently expose it. Used only for local font parsing; no untrusted remote font service. |
| `RUSTSEC-2026-0543` | `chrono` via nsh | Unmaintained warning, not a vulnerability; ASSF itself uses `time` 0.3 for timestamps, but `chrono` remains in nsh's rendering/package stack. |

`cargo deny` ignores `RUSTSEC-2026-0620` and `RUSTSEC-2026-0192` in
`app/deny.toml`; `cargo audit` is run with all three ignores in
`scripts/check-full.ps1`. `cargo deny` still enforces license, source,
wildcard and vulnerability policy for everything else.

## Direct dependencies used for the P1–P3 work

- `time` 0.3.55 (`formatting`, `local-offset`) for RFC 3339 manifest timestamps.
- `sha2` 0.11.3 (updated from the yanked 0.11.2) for manifest/ZIP hashing.
- `ttf-parser` 0.25.1 is direct in both the app and `app/gdi-font`; the
  RUSTSEC-2026-0192 warning applies to both.
- `app/gdi-font` adds `windows` 0.101, `windows-core` 0.101 and `dwrote` 0.11.
  `windows-core` is required by `#[implement]` expansion and is registered in
  `[package.metadata.cargo-machete]`; `cargo machete` otherwise reports no
  unused dependency.

A future nsh upgrade must revisit this list; removing it is preferred over
carrying it forward.