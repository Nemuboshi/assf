# ASSF visual contract

The visual source of truth is `design/preview.html` plus `src/ui/theme.ts`.
This directory turns both into checked-in, executable evidence:

- `contract/tokens.json` — `theme.ts` exports, every light/dark CSS variable,
  the preview's breakpoints, and measured geometry.
- `contract/states/` — full-viewport PNGs and per-state JSON (bounding rects,
  computed styles, text) for the agreed states.
- `contract/manifest.json` — source hashes, browser/Playwright versions,
  capture matrix and SHA-256 for every checked-in artifact.
- `../visual_contract.rs` — the Rust test that fails when `src/ui/theme.rs` or
  `src/ui/tokens.rs` no longer match the generated tokens.

Nothing here is shipped. `app/tests/visual/package.json` is test-only.

## Regenerate the contract

```powershell
cd app/tests/visual
npm ci
npm run capture
npm run check
```

`npm run capture` uses Playwright 1.65.1 and the Chromium build in the local
Playwright cache. Pass `--browser <chrome.exe>` if Playwright cannot find one.

Determinism: viewport `1440x900`, `1200x800`, `900x800`; device scale factor 1;
locale `zh-CN`; timezone `Asia/Shanghai`; `?nomotion=1`; explicit light/dark;
animations disabled; caret hidden. Screenshots are full viewport, so the
preview's centered window card and its shadow are part of the reference.

`npm run check` verifies source hashes, that every declared state exists, that
state token snapshots equal `tokens.json`, that the `theme.ts` palette still
mirrors the preview skin, that measured geometry matches `Layout`, and that
every checked-in file matches its manifest hash.

## States

| id | URL / action | Covers |
|---|---|---|
| `empty` | `?empty=1` | empty state, no inspector/filters |
| `single` | `?doc=2` | single file, selected row, metadata tab |
| `aggregate` | default | aggregate rows and the “用于” column |
| `filter-missing` | click `未安装` | filter highlight and counts |
| `filter-glyph` | click `缺字` | glyph filter |
| `search-empty` | fill search | compact empty card, no header/grid |
| `search-filtered` | fill `yahei` | search hit |
| `sort-status` | click result header | sort arrow |
| `scanning` | click `重新扫描` | progress line and skeleton rows |
| `inspector-meta` | `?select=Chinese&tab=meta` | metadata, TTC note |
| `inspector-glyph` | `?select=Chinese&tab=glyph` | coverage bar, missing boxes |
| `inspector-engines` | `?select=Chinese&tab=engines` | engine comparison |
| `inspector-embedded` | `?select=Insert%20Song&tab=meta` | embedded font row |
| `backend-menu` | `?menu=1` | backend menu, disabled items |
| `pack-setup` | `?dialog=pack` | pack list, destination, mode, options |
| `pack-zip` | `?dialog=pack&packmode=zip` | ZIP mode |
| `pack-running` | click `开始打包` | progress, disabled primary |
| `pack-success` | click `开始打包`, wait | success page |
| `pack-zip-success` | ZIP + wait | ZIP success page |
| `tooltip-used` | hover `用于` | “used in” tooltip |
| `long-names` | drop long fixture | long filename/style/family ellipsis |

`1440x900` gets every state in both themes. `1200x800` and `900x800` cover the
states whose layout changes with the breakpoints (`empty`, `single`,
`aggregate`, `filter-missing`, `search-empty`, `pack-setup`, inspector tabs).
The preview has no pack **error** page; the native result page owns that state
and it is not part of this contract yet.

The native window's own chrome is not in the preview: screenshots are of the
client area, so the preview's rounded outer card, drop shadow and Windows
traffic-light buttons have no native counterpart. That is a `platform-inherent`
difference, not a drift. The same goes for DirectWrite glyph rasterization,
system scrollbars, the real system font count and real lookup paths/statuses
(the preview simulates fonts). The preview's 760×800 breakpoint is not part of
this matrix; it is covered by `src/ui/tokens.rs` tests and needs a product
decision before it becomes a screenshot gate.

## Native screenshots

`native/run.ps1` runs the Rust app on the Win32 host through
`nsh test --target windows` and saves the client area into `native/`:

```powershell
pwsh -NoProfile -File app/tests/visual/native/run.ps1
```

Two passes:

1. `Empty.test.tsx` without fixtures: empty state, light and dark.
2. `Data.test.tsx` with `ASSF_VISUAL_FIXTURES` set to
   `fixtures/[Subs] Frieren - 01.ass` and `fixtures/MV - 03.ass`: aggregate,
   single file, metadata/coverage/engines, backend menu, search-empty and dark.

The fixture hook is compiled only in debug builds (`#[cfg(debug_assertions)]`
in `src/ui/app.rs`), takes the same import path as drag/drop, and is never read
in release builds. `nsh test --target windows` does not support `dropFiles`, so
this is the data-alignment mechanism for the Windows harness. The test files
are normal `nsh test` files; no production flag or URL parameter exists.

The first run builds the Windows development host (about 25 minutes on a cold
target). Screenshot paths are relative to `app/`, so they land in
`app/tests/visual/native/`. The default headless `nsh test` pass runs the same
test files as no-ops: `app.screenshot()` rejects without a real platform and the
test returns before capturing, so CI without a desktop still passes.

### What to compare

- **Design vs native:** tokens and box geometry. A native client area cannot
  match the preview pixel-for-pixel because the data and text rasterizer are
  real, not simulated. `visual_contract.rs` and `check.mjs` are the gates:
  zero token drift, key boxes within 1 px.
- **Native vs native:** pixel diff with `compare.mjs` and a checked-in native
  golden set. Thresholds are documented per comparison; `pixelmatch` runs with
  `threshold 0.1`, `includeAA: false` and a max diff ratio of 0.05 % plus 40
  pixels. Font AA on the same machine should be identical; a new Windows/DirectWrite
  version is a documented platform change, not a silent pass.

```powershell
node compare.mjs --golden golden/native --actual native --out .run/reports
```

Reports are `diff.json` and `diff.html`; both are CI-readable. `run.ps1` runs
this comparison automatically after both capture passes. The 11 checked-in
screenshots in [`golden/native/`](golden/native/) cover empty light/dark, demo,
aggregate light/dark, single, coverage, engines, backend menu, empty search
and pack setup.

## Known gaps

- Native pack pages are not captured yet (pack writes files).
- The native harness runs at 1440×900 only; 1200/900 widths are covered by the
  preview contract and `Layout` tests, not by native screenshots.
- TTC face-index preview and variable-axis controls are P4 follow-ups; the
  inspector shows metadata but the preview still uses the collection's default
  face.
- `cargo test` and `nsh test` remain the functional gates; this directory only
  owns the visual contract and its evidence.
