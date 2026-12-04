# Lint exceptions

Strict lints are the default. Accepted exceptions:

## `clippy::multiple_crate_versions`

- Applies to the whole crate (`src/lib.rs`, `src/main.rs`).
- Reason: nsh 0.8.1's platform/rendering dependency graph pins incompatible major
  versions of `windows-sys`/`windows-targets`, `toml_edit`, `thiserror`, `webpki-roots`
  and `winnow`. These are transitive dependencies the app cannot unify.
- The crate-level `#[allow(..., reason = "...")]` is intentional; do not add
  per-module copies.

## Declarative UI allowances

These are local to `ui::app`, `ui::chrome`, `ui::table` and the inspector/pack
panels, and each carries a reason in the source:

- `clippy::too_many_lines` on `Ui::new`, `Ui::root`, `Ui::body`, `Ui::sidebar`,
  `inspector_body`, `table_row`, `coverage_tab` and `setup_view`: each is one
  declarative pane/state tree, table row or inspector panel. Splitting the
  builder would scatter the mode, file, filter, preview and inspector hierarchy
  (or the coverage summary, progress bar, missing-character chips and script
  line) across helpers without adding a narrow interface.
- `clippy::needless_pass_by_value` on `doc_row`, `drop_zone` and
  `inspector_body`: `Ui` is a cheap cloneable handle captured by independent
  reactive closures; `TableRow` is consumed into a static inspector view so its
  closures own their strings. `doc_row` and `drop_zone` live in `ui::chrome`
  after the shell split; `inspector_body` stays in `ui::app`.


No other exception is approved. Any new exception needs a reason here and in the
attribute, plus review by the leader.

## Newly denied lints

`unused_results`, `missing_debug_implementations` and
`missing_copy_implementations` are denied crate-wide in `app/Cargo.toml`; no
allowance exists for them.

- `unused_results`: every discarded value is spelled out. Cache inserts and set
  mutations use `let _ = ...` because the returned previous value is `Copy` or a
  reference; `spawn`/`set_timeout` handles use `drop(...)` because `Spawned<T>`
  is an owned future that `let _ =` would not release.
- `missing_debug_implementations`: `FaceCache`, `PlatformProvider`,
  `ProviderSet`, `PackUi` and `Ui` carry hand-written `Debug` impls in the
  `SystemFontProvider` style, because their fields are nsh `Signal`/`Memo` or
  font-kit handles that do not implement `Debug`. Each prints counts and flags
  through `finish_non_exhaustive`, never font bytes or paths.
- `missing_copy_implementations`: `DecodeError` derives `Copy`; it is a plain
  data enum whose only field is a `&'static str`.

## Windows FFI boundary

`app/gdi-font` is a separate, Windows-only crate with
`#![allow(unsafe_code, reason = "the single Windows FFI boundary for GDI and
DirectWrite; the public API is safe")]`. The main crate keeps
`unsafe_code = "forbid"` and depends on it only under
`cfg(target_os = "windows")`. The wrapper's public functions return `Result` or
`Option`; raw pointers and COM calls never cross the crate boundary. Its
`windows-core` dependency is required by `#[implement]` macro expansion and is
listed in `[package.metadata.cargo-machete]`; it is not an unused dependency.

The crate also carries a crate-level
`#![allow(clippy::inline_always, reason = "...")]`. The `windows`
`#[implement]` macro expands to `#[inline(always)]` on the `from`,
`as_interface_ref` and `as_impl_ptr` items it generates for
`SingleCharSource`; that code is macro output, not written in this crate, and
the span does not map to an attribute the crate controls.
