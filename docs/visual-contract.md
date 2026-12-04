# Visual contract and P4 status

This document records what was actually measured and checked. It does not
replace [`app/tests/visual/README.md`](../app/tests/visual/README.md), which is
the operational guide.

## Layers

1. **Design contract** — `app/tests/visual/contract/` is generated from
   `design/preview.html` with Playwright: full-viewport PNGs, computed styles,
   bounding rects, CSS variables, `theme.ts` exports, breakpoints and geometry.
   `app/tests/visual/check.mjs` verifies 266 invariants (source hashes, every
   declared state, per-state token snapshots, palette mirror, breakpoints,
   geometry, manifest hashes).
2. **Native contract** — `app/tests/visual_contract.rs` compares
   `src/ui/theme.rs` colors and `src/ui/tokens.rs` geometry with the generated
   tokens. It fails when the preview changes without the Rust tokens changing.
3. **Native goldens** — `app/tests/visual/golden/native/` has 11 checked-in
   Win32 client-area screenshots (empty light/dark, demo, aggregate light/dark,
   single, coverage, engines, backend menu, empty search, pack setup).
   `native/run.ps1` recaptures them and `compare.mjs` writes `diff.json` +
   `diff.html`.
4. **Functional** — `cargo test` (65 unit tests plus 25 integration tests),
   `nsh test` (96 tests: 92 passed, 4 skipped) and the existing oracle suites
   remain the behavioral gates.

## What the spikes established

- `nsh test --target windows` opens the real Win32 host and
  `app.screenshot(path)` returns the client area at the requested viewport
  (`setViewport(1440, 900)` → 1440×900 PNG). The first run builds the Windows
  development host (about 25 minutes on a cold cache); later runs take seconds.
- Screenshot paths are relative to the `app/` working directory and nested
  paths work with backslashes. A missing directory reports `os error 3`; the
  harness keeps `tests/visual/native/` checked in.
- `app.dropFiles` is explicitly unsupported on Windows, so the native harness
  cannot inject `.ass` files through drag/drop. Debug builds accept
  `ASSF_VISUAL_FIXTURES` (semicolon-separated paths) and feed the ordinary
  import path after the first frame; release builds do not compile the hook.
  No URL parameter, production flag or fixture data is shipped.
- The font index load is blocking. The app now paints its empty state first and
  starts `SystemFontProvider`/provider loading on the next frame, so a cold
  start never shows an unpainted window. A full index takes several seconds on
  this machine; fontconfig's first index still needs a progress/cancel UI (P4).
- The preview data is simulated; the native app uses real DirectWrite faces and
  paths. Design-vs-native pixel comparison is therefore not meaningful. The
  gate is token/geometry equality; native screenshots are app-vs-app regression.
- Pixel diff (pixelmatch 7, threshold 0.1, `includeAA: false`): after adding a
  300 ms settle after theme changes, repeated Windows captures are byte-identical
  (11/11 on 2026-12-01). Edge-only differences from a capture taken mid-frame
  are a harness timing bug, not a design difference; `run.ps1` fails above 40
  pixels or 0.05 % of the viewport.

## Platform-inherent differences

Registered in `app/tests/visual/README.md` and masked/excluded from design
comparison:

- Native window chrome: the screenshots are the client area, not the preview's
  rounded 2 px card with drop shadow and Windows traffic-light buttons.
- DirectWrite glyph rasterization and system UI fonts vs Chromium's rasterizer.
- Real system font count, real file names/paths (for example `ARIAL.TTF` and
  `C:\WINDOWS\FONTS`), real statuses and real metadata/license text.
- The preview's dotted dropzone texture is not reproduced; the dashed ink frame
  and physical shadow are.
- Scrollbars are native; the preview draws browser scrollbars.
- The native preview uses −/+ buttons instead of an HTML range input.

## P4 status

| Item | Status | Evidence |
|---|---|---|
| Large-table virtualization | Not implemented | Preview contract has 68 px rows; a virtual list needs an nsh spike and a large fixture |
| Background provider load / cold start | Partial | `Ui::warm_start` paints first, loads the index on the next frame; no progress/cancel UI yet |
| First fontconfig index progress/cancel | Not implemented | Needs a Linux run and a cancellable index |
| Compare-all mode (libass vs VSFilter/GDI/fontdb) | Existing | Inspector “查找对比” tab, all engines with availability notes |
| TTC exact-face preview | Not implemented | Metadata shows face index/count; `register_font` has no face index |
| Variable-font axis preview | Not implemented | Metadata lists axes; no per-axis controls |
| Responsive layout | Implemented | `Layout::for_window` + `tokens.rs` tests; 1440/1200/900 preview captures |
| Inline SVG icons | Implemented | `ui/widgets.rs`, used by title bar, toolbar, table, inspector and pack |
| Shortcuts/focus/ARIA | Partial | Escape closes the backend menu, theme action has an accessible label; the full §7.5 shortcut set is not wired |
| Subsetting / `[Fonts]` write-back | Not started | Needs a license/`fsType` decision first (open decision 5) |
| Oracle/CI expansion (real mpv/xy-VSFilter, cross-platform) | Partial | Existing libass/GDI/fontconfig/registry/metadata oracles; native visual harness is Windows-only |

## Open product decisions

These are deliberately not decided in code:

1. Pixel-exact vs design-intent tolerance for font AA/native chrome.
2. Primary acceptance viewport/DPI and which states are release gates.
3. Native OS title bar vs the preview's simulated traffic lights.
4. Accept GDI approximate semantics or build/register xy-VSFilter for exact
   comparison.
5. License/product scope for subsetting and `[Fonts]` write-back.
6. Release platform priority: Windows only this round, or macOS/Linux visual
   acceptance too.

Until 1–3 are answered, the contract keeps the preview's full card as reference
(not a pixel gate), captures at DPR 1, and uses the native client area for
app-vs-app goldens.
