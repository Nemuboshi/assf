# Oracle-driven verification

This file records the external ground truth used for every P1/P2/P3 behavior,
the exact commands that regenerate it, and the observed provider differences.
It is intentionally separate from the README: a claim is only accepted here
when a golden, a differential test, or a native API call backs it.

## 1. Environment

| Tool | Version / source |
|---|---|
| OS | Windows 11 (build from `[System.Environment]::OSVersion.VersionString`) |
| ffmpeg | 9.1-full_build-www.gyan.dev |
| libass in ffmpeg | `0.17.5-25-g21b5a54fceff49c126c201d4b51c6445287a5072` |
| libass provider | DirectWrite with GDI fallback |
| Rust | 1.100.1, edition 2024 |
| fontTools | 4.69.1 (`uv run --with fonttools`) |
| fontconfig | 2.18.4 (MSYS2 UCRT64, used only for `fc-match` cross-checks) |
| GDI oracle | C# P/Invoke to `CreateFontIndirectW` / `GetTextFaceW` |

The libass logs are captured at `-loglevel info` from ffmpeg's `ass` filter;
`fontselect:` and `Glyph 0x… not found` are the `ass_fontselect.c` /
`ass_font.c` messages. The DirectWrite provider prints the PostScript name in
the `path` slot because it supplies memory fonts, so goldens compare face
identity, not a file path. File paths are resolved by ASSF's own DirectWrite
index and are separately checked against the registry, fontTools and `fc-match`.

## 2. Golden corpus

Run the differential test without ffmpeg:

```powershell
cd app
cargo test --test libass_oracle libass_goldens_match_platform_provider
```

Regenerate the goldens (requires `ffmpeg` on `PATH`):

```powershell
cargo test --test libass_oracle collect_libass_goldens -- --ignored --nocapture
```

| Case | Fixture | libass result | ASSF result |
|---|---|---|---|
| `arial_mixed` | Arial + `ABC 中文 😀 かな 한글 Ω Ж` | `ArialMT` 0; append `MicrosoftYaHeiUI` 1, `SegoeUIEmoji` 0, `MalgunGothic` 0 | same |
| `arial_bold_italic` | Arial, Bold+Italic | `Arial-BoldItalicMT` 0 | same |
| `arial_full_name` | Fontname `Arial Bold` | `Arial-BoldMT` 0 (full-name match) | same |
| `yahei_ui_ttc` | `Microsoft YaHei UI` | `MicrosoftYaHeiUI` 1 (TTC face 1) | same |
| `missing_family` | unknown family, `Hello 中文` | `ArialMT` 0 (default), append YaHei UI 1 | same |
| `embedded_oracle` | `[Fonts]` synthetic TTF, text `A` | embedded `ASSFEmbeddedTest-Regular` 0 | same |
| `many_scripts` | Arial + 16 scripts | 7 appended faces | same |
| `ten_faces` | Arial + 18 scripts | 9 appended faces, then U+1820/U+12CD unresolved | same; libass's 10-face limit reproduced |

`ten_faces` is the external proof of `ASS_FONT_MAX_FACES = 10`: 1 initial face
+ 9 appended faces, after which libass logs missing glyphs but adds no more
faces. The test asserts both sides have exactly the same fallback count, the
same resolved characters, and the same unresolved characters.

The `embedded_oracle` case is the external proof of the `[Fonts]` decoder:
libass reads 1595 encoded characters into 1196 bytes and selects the embedded
face's PostScript name. `tests/parsing.rs::embedded_font_fixture_decodes_uu_data`
asserts those bytes are exactly the source TTF; the malformed-data test asserts
a decode error is recorded without rejecting the subtitle.

## 3. GDI / VSFilter truth

The repository does not build the DirectShow filter from the vendored
`xy-VSFilter` snapshot (that needs the full DirectShow SDK and COM registration).
The selection path under test is the one `Renderer.cpp` uses:
`CreateFontIndirectW` with `lfCharSet = Encoding`, then `GetTextFaceW`.
`tests/oracle/collect_gdi.ps1` calls those Win32 functions directly through
C# P/Invoke; it is independent of `app/gdi-font`.

```powershell
cd app
pwsh -NoProfile -File tests/oracle/collect_gdi.ps1
cargo test --test gdi_oracle
```

| Case | Request | Charset | Actual GDI face | Reverse-resolved file |
|---|---|---|---|---|
| `arial_regular` | Arial | 1 | Arial | `arial.ttf` |
| `arial_bold` | Arial, bold | 1 | Arial | `arial.ttf` |
| `arial_bold_italic` | Arial, bold+italic | 1 | Arial | `arial.ttf` |
| `yahei_ui` | Microsoft YaHei UI | 1 | Microsoft YaHei UI | `msyh.ttc` face 1 |
| `simhei_gb2312` | SimHei | 134 | 黑体 | `simhei.ttf` |
| `missing_arial_cyrillic` | unknown family | 204 | Arial | `arial.ttf` |

The test also reads the resolved file with `ttf-parser` and requires the actual
GDI face name to occur in the file's family/full/PostScript/subfamily names.
That proves the reverse lookup is a real file, not a fabricated path.
`gdi_has_no_per_glyph_fontlink_plan` locks the provider difference: GDI has no
per-glyph fallback plan, so missing characters stay unresolved and the UI says
so instead of pretending to mirror libass.

`Encoding → charset` is locked by
`core::provider::gdi_lookup::tests::charset_mapping_matches_vsfilter_table`
(0/1/2/128/129/
130/134/136/161/162/163/177/178/186/204/222/238/255, default 1).

## 4. Metadata and reverse-lookup cross-checks

```powershell
cd app
uv run --with fonttools python tests/oracle/collect_metadata.py
cargo test --test metadata_oracle
pwsh -NoProfile -File tests/oracle/collect_registry.ps1
cargo test --test registry_oracle
pwsh -NoProfile -File tests/oracle/collect_fontconfig.ps1
cargo test --test fontconfig_oracle
```

- `metadata_matches_fonttools`: Arial, YaHei UI face 1, SimHei, the synthetic
  embedded face and Bahnschrift (variable) match fontTools for family,
  subfamily, full name, PostScript name, weight, UPM, glyph count,
  ascender/descender, face count/index, color flag and variable axes.
- `directwrite_paths_agree_with_registry`: Arial, SimHei and Microsoft YaHei UI
  resolve to the registry's file (`arial.ttf`, `simhei.ttf`, `msyh.ttc`).
- `directwrite_faces_agree_with_fc_match`: five direct family hits agree on
  file, face index and PostScript name with `fc-match 2.18.4`.

## 5. Experiments and measurements

All timings are debug builds on the machine above; they are budgets, not
publication benchmarks. Commands:

```powershell
cargo test --test perf_probe report_font_index_timings -- --ignored --nocapture
cargo test --test perf_probe report_reverse_lookup_timings -- --ignored --nocapture
cargo test --test perf_probe report_pack_timings -- --ignored --nocapture
```

| Question | Observed data | Decision |
|---|---|---|
| fontdb full-name index startup | 1015 faces, **245–350 ms** including reading every face's `name` table | build eagerly at `SystemFontProvider::load`; it is small next to provider load |
| DirectWrite startup | `all_families()` 234 families, **2.8–6.7 ms**; `ProviderSet::load` **230–263 ms** | count families at startup; do not walk every face |
| DirectWrite lookup | Arial + `永` **50–63 ms** including reading the selected files; GDI selection+reverse **1 ms** | acceptable for interactive selection |
| GDI reverse lookup: DirectWrite vs registry | DirectWrite **6/6 in 35 ms**; registry + `ttf-parser` **5/6 in 14 ms** (localized `黑体` is the miss) | DirectWrite primary, registry/file parse as documented fallback; do not rely on registry alone |
| per-glyph aggregation / 10-face limit | libass appends 9 faces in `ten_faces`, then reports U+1820/U+12CD missing; ASSF matches | keep a flat ordered `Vec<GlyphFallback>` with a dedup check; no per-code-point map needed at this scale |
| embedded UUdecode | 1595 encoded chars → 1196 bytes exactly; libass selects `ASSFEmbeddedTest-Regular` | decode `[Fonts]` in the parser; keep malformed data as a per-attachment error |
| ZIP/manifest reproducibility | two runs with the same `generated_at` and sources are byte-identical | fixed ZIP timestamp (1980-01-01), sorted manifest, stable SHA-256 |
| pack throughput | 20 × 1 MiB: copy **480 ms**, ZIP **1.22 s** | synchronous pack is acceptable for a subtitle's font set; progress text is shown while it runs |

The fontdb full-name index is eager because the measured 245–350 ms is only
about 0.1× of the DirectWrite provider startup and removes a slow first-miss
path for the portable backend. The DirectWrite provider's full face walk is
deliberately avoided: font-kit creates a face per handle and the measured cost
is seconds, so a name miss instead asks DirectWrite metadata through
`gdi-font::probe::find_face` and caches the answer.

## 6. Provider-inherent differences (asserted, not hidden)

| Difference | Why | Assertion / documentation |
|---|---|---|
| GDI has no per-glyph `FontLink` plan | GDI does not expose the FontLink decisions; VSFilter's result depends on the machine's font-link registry | `gdi_has_no_per_glyph_fontlink_plan`; UI coverage note says so |
| GDI file paths are reverse lookups | `GetTextFaceW` returns a face name, not a path; aliases and TTCs are ambiguous | `gdi_oracle` verifies the resolved file contains the actual name; UI labels the source as GDI/reverse |
| `fontdb` has no native `get_fallback(codepoint)` | fontdb is a portable index, not a platform matcher | `fontdb` uses a small script→family heuristic and reports unresolved characters; not claimed as libass parity |
| DirectWrite/fontconfig alias differences | fontconfig has alias rules (e.g. Arial→Liberation Sans on Linux); DirectWrite does not | `fontconfig_oracle` only compares direct family hits; README says the backends differ |
| `libass` DirectWrite log has no file path | the provider supplies memory fonts; `ass_fontselect.c` prints the PostScript name in the path slot | compare face identity; validate files via registry/fontTools/GDI tests |
| TTC preview uses `register_font` without a face index | nsh 0.8.1 exposes bytes only | preview note says “当前字面”; metadata shows the true face index |
| VSFilter build | the vendored snapshot needs DirectShow; no filter binary is registered in this workspace | GDI P/Invoke is the external truth; the decision is recorded in `docs/p1-p2-audit.md` §10 |

## 7. Product decisions that experiments cannot make

These are listed with recommendations; they do not block the implementation.

| Decision | Options | Recommendation |
|---|---|---|
| Accept GDI reverse-lookup semantics as “VSFilter mode” | exact upstream filter vs native GDI wrapper | accept the GDI wrapper, labeled “GDI 实际选择 + 反查”; the upstream filter's DirectShow build is out of scope |
| License/legal wording | name-only metadata vs legal interpretation | keep metadata name + `fsType` as attributes only; no legal conclusion (already implemented) |
| Minimum Windows version | Windows 10 1809+ vs older | keep nsh's Windows 10+ target; `IDWriteFactory2`/fallback requires Windows 8.1+ |
| Helper crate identity | name/version for the Windows FFI crate | `app/gdi-font` 0.1.0, path dependency, Windows-only; approved by the unsafe boundary in `docs/lint-exceptions.md` |
| UI copy for GDI/VSFilter | “别名/替换” vs a dedicated “反查” badge | use existing status colors and the reason text; no new badge until P4 |
| Keep import/analysis on the UI thread | synchronous (measured) vs a `Send` provider rewrite | accept the measured 230–263 ms provider load and millisecond parsing; detail jobs already use generation tokens. A future provider refactor can move enumeration to `spawn` without changing the UI contract. |
