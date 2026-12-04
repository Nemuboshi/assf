# ASSF implementation rules

This repository has two layers:

- `design/preview.html`, `docs/`, `src/ui/` — the approved HTML/TSX design artifacts.
- `app/` — the real Rust + NSH application. **Implement here.**

Read `docs/app-design.md` (especially §5–§7 and §9), `design/preview.html`, and `src/ui/theme.ts` before writing code.

## Toolchain and scope

- Rust **stable latest** (currently 1.100.1), edition 2024.
- `nsh` CLI 0.7.2 and the `nsh-*` crates 0.7.2; do not silently upgrade one without the other.
- Target a **vertical slice**: nsh window, drop/file import, `.ass`/`.ssa` parse, platform font providers behind the `FontProvider` trait, table/filter/search, right inspector, copy path, font-index rebuild, metadata/preview, backend switching, and copy/ZIP/manifest packing.
- Platform providers are DirectWrite (Windows), CoreText (macOS) and fontconfig (Linux) through font-kit, with `fontdb` as the portable fallback. GDI/VSFilter is follow-up work; keep the trait and document the gap in `app/README.md`. Do not claim exact libass parity where the provider differs.
- Use `font-kit` + `fontdb` + `ttf-parser`; no shelling out to system tools for core behavior.

## Architecture

- Deep modules, narrow interfaces. Keep parsing, font discovery, analysis, packing and UI state separate.
- No field leaks: other modules call behavior, not another module's raw fields.
- No module cycles or tangles. If a new module needs a lower layer, move the shared concept down rather than importing sideways.
- Errors are typed with `thiserror`; no `anyhow` in core modules.
- No `unwrap`, `expect`, `panic!`, `todo!`, `unimplemented!`, `dbg!`, unchecked indexing/slicing, raw `as` casts, or unchecked arithmetic in production code. Tests may use `assert!` and `?`; clippy's test allowances are intentionally disabled.
- Use `checked_*`, `get`, `try_from`, explicit conversion helpers, and `NonZero*` where appropriate.
- Every `#[allow(...)]` needs `reason = "..."` and a note in `docs/deslop.md`. Never weaken the workspace lint table to make a warning disappear. The crate-wide exception is `clippy::multiple_crate_versions`; the declarative-UI local exceptions are listed in `docs/lint-exceptions.md`.

## Strict checks

Run from `app/` unless noted:

```powershell
cargo fmt --check
cargo check --all-targets --all-features --locked
cargo clippy --all-targets --all-features --locked -- -D warnings
cargo test --all-features --locked
$env:RUSTDOCFLAGS = "-D warnings"
cargo doc --no-deps --all-features --locked
nsh check
deslop-please --lang rust
cargo deny check
cargo audit
cargo machete
```

`scripts/check.ps1` (repo root) runs the mandatory set; `scripts/check-full.ps1` adds supply-chain checks.

## deslop-please

<https://github.com/deterministic-machines/deslop-please>

- Run it on every implementation pass.
- Errors must be fixed **from first principles**, not mechanically moved or muted.
- `module-cycle` / `tangle`: decide the correct abstraction layer and restructure.
- `field-leak` / `shallow-module`: hide fields behind behavior; collapse wide interfaces into a narrow one.
- `wide-directory` / `long-file`: split by responsibility, not by line count.
- Do not create `.deslop-please.allow` unless an exception is documented and approved. `docs/deslop.md` is the register.

## UI rules

- The visual source of truth is `design/preview.html` and `src/ui/theme.ts`: ink borders, hard key shadows, paper panels, blue primary keycaps, 14pt minimum copy.
- Deep/shallow switching lives in the title bar only.
- No sidebar theme switch.
- No “requested font / actual font” copy in the preview panel; status only.
- Empty lists use a compact empty card, no header/grid and no horizontal scroll.
- Multi-file mode: aggregate vs single file; aggregate rows group by style and expose “used in which files” via tooltip.
- No distribution/license warnings or confirmation gates. License names are font metadata only.
- No reminder/bell feature.

## Workflow

- Keep changes inside `app/` unless a doc or root script must be updated.
- Add fixtures and tests for every parser/matcher/pack behavior.
- Run the checks before reporting; include exact commands and results.
- Never commit secrets, tokens or machine-specific paths.
- Do not commit unless the leader asks.


