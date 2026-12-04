# P1–P3 acceptance record

Scope: `docs/app-design.md` Phase 1–3 in `app/`. P4 (comparison mode, subsetting,
virtualization, per-axis preview controls) is deliberately out of scope.
Evidence is a golden file, a differential test, a native API call, or a
reproducible command; a README statement alone is not evidence. The full
oracle corpus and regeneration commands are in [`oracle.md`](oracle.md).

## 1. P1 — minimum usable version

| Item | Status | Evidence |
|---|---|---|
| Window, drag/drop, file dialog | ✔ | `nsh test` (86 tests) + `src/main.rs` + `ui/app.rs`; `App.test.tsx` opens the root |
| `.ass`/`.ssa` parse, styles/events/`[Fonts]` markers | ✔ | `tests/parsing.rs` 9 fixtures (UTF-8/BOM/UTF-16/GBK/Big5/Shift-JIS/V4/V4+/comma/embedded); `nsh test` |
| Encoding: BOM→UTF-16→strict UTF-8→chardetng+encoding_rs | ✔ | 6 `core::encoding` unit tests + 5 real-byte fixtures |
| libass name/style scoring | ✔ | 6 `core::matching` tests + 8 libass golden cases (`libass_oracle`) |
| Platform provider (DirectWrite/CoreText/fontconfig) via font-kit | ✔ | `directwrite_provider_is_available`, `directwrite_metadata_is_parsed`, `fontconfig_oracle`, libass goldens |
| Table, filter, search, right inspector, copy path | ✔ | `ui/model` tests, `nsh test`, inspector code; `/copy path` uses `set_clipboard` |
| System font list cache + rebuild | ✔ | `ProviderSet::rebuild`, `Ui::rebuild_index`; measured `ProviderSet::load` 230–263 ms |
| ttf-parser metadata | ✔ | `metadata_oracle` against fontTools for 5 faces, including variable Bahnschrift axes |
| Core has no nsh dependency; UI reads narrow records | ✔ | `cargo check`; `core/*` has no `use nsh`; `ui/model` is pure records |
| Visual system: ink borders, paper panels, blue keycaps, ≥14 px, status text + dot, compact empty state, aggregate “used in” tooltip | ✔ (text controls; inline SVG icon layer P4) | `ui/theme.rs`, `ui/app.rs`, `ui/inspector.rs`; `nsh test`; no character/emoji icons (controls are text labels) |
| Async detail jobs discard stale results | ✔ (detail jobs) | metadata/preview effects use a monotonically increasing `detail_generation` token and drop stale task results |
| Import/analysis thread placement | accepted budget | nsh's platform `SystemSource` is not `Send`; import/analysis stays on the UI thread. Measured provider load 230–263 ms; parsing fixtures are millisecond-scale. This is recorded as a performance tradeoff, not claimed as background work. |

## 2. P2 — details and preview

| Item | Status | Evidence |
|---|---|---|
| Real-font preview through `register_font` | ✔ | `ui/app.rs` preview effect; `nsh test`; TTC note |
| Editable preview text, 16–64 px, light/dark/checker | ✔ | `PreviewState`/`size_button`/`bg_button`, `nsh test` |
| No requested/actual font copy in preview | ✔ | inspector title + status only; code review |
| TTC preview limitation documented | ✔ | preview note “TTC · 第 i / n 个字面”; `docs/p1-p2-audit.md` §5 |
| Metadata groups + conditional style/full-name rows | ✔ | `inspector.rs::metadata_groups`; `metadata_oracle` |
| Weight description, glyph count, UPM, ascender/descender, embedding, format, face index | ✔ | `metadata.rs` + `metadata_oracle` |
| Variable axes, color font, script coverage | ✔ | `metadata.rs` `axes`/`color_font`/`scripts`; Bahnschrift axes in `metadata_oracle`; UI “扩展” group |
| Coverage summary, progress bar, missing-character boxes, script line | ✔ | `inspector.rs::coverage_tab`; `nsh test` |
| Per-glyph fallback (libass ≤10 faces, ordered) | ✔ | `core::fallback` tests + `ten_faces` libass golden: 9 appended faces, 2 unresolved, same in ASSF |
| `fontdb` full-name index | ✔ | eager name-table index; `fontdb_full_name_request_finds_the_bold_face`; measured 245–350 ms for 1015 faces |
| Provider first-miss lazy `match_fonts` retry | ✔ | `PlatformProvider::find_face_cached` enumerates DirectWrite metadata on a miss; `arial_full_name` libass golden |
| GDI/VSFilter mode (classic Encoding→charset) | ✔ | `app/gdi-font` + `Backend::Gdi` + `gdi_oracle` 6/6; charset mapping test |
| Find-comparison panel: all engines, current highlighted, unavailable reasons | ✔ | `ProviderSet::compare`, `inspector::engines_tab`, `nsh test` |
| Aliases/fallback/unavailable semantics | ✔ | `LookupStatus` + GDI alias tests + libass/fontconfig goldens |

## 3. P3 — packing

| Item | Status | Evidence |
|---|---|---|
| Pack dialog: file list, dedup, style count, TTC faces, same-name warning, embedded marker | ✔ | `ui/pack_panel.rs`; `dedups_styles_for_the_same_file`, `merges_ttc_face_indices_into_one_file_entry`, `selects_embedded_fonts_with_data`, `marker_without_data_is_not_packable`, `same_file_name_from_different_paths_is_flagged` |
| Destination picker (folder/zip) | ✔ | `OpenDialog::folders` / `pick_save_path`; default `<subtitle>/fonts` or `<stem>.fonts.zip` |
| Copy to `fonts/` | ✔ | `core::pack::pack_copy`; `copy_writes_font_and_manifest` |
| ZIP | ✔ | `pack_zip`; `zip_is_reproducible_and_has_manifest` |
| `manifest.json` with subtitle, timestamp, backend, style→family→file→sha256→license | ✔ | `Manifest` struct; `copy_writes_font_and_manifest`; one row per style/face |
| Reproducible manifest/ZIP | ✔ | fixed `generated_at` in tests; fixed ZIP timestamp 1980-01-01; byte-identical test; `SOURCE_DATE_EPOCH` support |
| Same-name conflict: skip/overwrite/rename | ✔ | `ConflictPolicy`; `skip_overwrite_and_rename_have_distinct_outcomes` |
| `[Fonts]` embedded extraction | ✔ | UUdecode parser + `embedded_font_bytes_are_extracted`; libass selects the same embedded face in `embedded_oracle` |
| Result page: counts, path, failed entries, reveal in folder, done | ✔ | `done_view`; `reveal_path`; per-entry `EntryStatus` |
| zip-slip rejection | ✔ | `sanitize_name`/`is_safe_entry_name`; `zip_slip_and_reserved_names_are_rejected` |
| Long paths | ✔ | `verbatim` `\\?\`/UNC prefix; `long_verbatim_path_round_trips` |
| Read-only/unwritable destination | ✔ | `read_only_destination_file_is_reported_per_entry` and `unwritable_destination_is_a_typed_error`; per-entry failures are listed |
| Disk full | ✔ | `pack_zip_to_writer` + `disk_full_zip_writer_is_reported` (`StorageFull` surfaces as `PackError::Io`) |
| Progress per file | ✔ (core + stage) | `PackProgress` events and `pack_with_progress`; the dialog switches to a running stage before the deferred pack starts and shows per-entry outcomes on the result page |

## 4. Verification commands and observed results

All commands were run from `app/` unless stated.

| Command | Observed |
|---|---|
| `cargo fmt --check` | ✔ (app and `gdi-font`) |
| `cargo check --all-targets --all-features --locked` | ✔ |
| `cargo clippy --all-targets --all-features --locked -- -D warnings` | ✔ |
| `cargo test --all-features --locked` | 82 passed, 0 failed, 4 ignored (manual golden/perf collectors) |
| `RUSTDOCFLAGS="-D warnings" cargo doc --no-deps --all-features --locked` | ✔ |
| `nsh check` | ✔ `checked nsh-app-assf` |
| `nsh test` | ✔ 86 tests: 82 passed, 0 failed, 4 skipped (includes `App.test.tsx`) |
| `deslop-please --lang rust` | ✔ `deslop-please: ok` |
| `cargo deny check` | ✔ advisories/bans/licenses/sources ok |
| `cargo audit --ignore RUSTSEC-2026-0620 --ignore RUSTSEC-2026-0543 --ignore RUSTSEC-2026-0192` | ✔ (documented transitive advisories) |
| `cargo machete` | ✔ no unused dependencies |

`cargo audit` without the documented ignores reports `RUSTSEC-2026-0620`
(`curve25519-dalek` via nsh-updater) and warns about unmaintained
`ttf-parser`/`chrono`; see [`supply-chain.md`](supply-chain.md). No new
advisory was introduced by the P1–P3 implementation.

## 5. Remaining non-goals / provider differences

These are asserted or documented, not silent omissions:

- GDI/VSFilter has no per-glyph FontLink plan (`gdi_has_no_per_glyph_fontlink_plan`);
  the UI says “GDI FontLink 结果随系统配置变化”.
- GDI file paths are reverse lookups; `gdi_oracle` checks the actual face name
  against the resolved file.
- `fontdb` uses a script→family fallback heuristic instead of a native
  `get_fallback(codepoint)`; `fontdb_glyph_fallback_is_bounded_and_ordered`
  only locks the bound/order.
- DirectWrite and fontconfig differ on aliases; only direct family hits are
  compared in `fontconfig_oracle`.
- TTC preview via `register_font` cannot select a face index; metadata shows the
  true index and the preview note says “当前字面”.
- P4 items remain out of scope: per-axis preview controls, subsetting,
  large-table virtualization, full libass-vs-VSFilter comparison view, and the
  inline SVG icon layer (current controls are text labels; no character/emoji
  icons are used).
