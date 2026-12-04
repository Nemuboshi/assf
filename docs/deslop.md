# deslop-please exceptions

The project runs `deslop-please --lang rust` from `app/`.

Policy: no allowlist by default. If an exception is unavoidable, record:

- the diagnostic and file/module,
- why the structure is intentional,
- the proposed long-term fix.

Current exceptions: none.
## Windows FFI boundary

`app/gdi-font` is intentionally a separate crate: it is the only place with
`unsafe` (GDI/DirectWrite FFI), and the app crate keeps `unsafe_code = "forbid"`.
`deslop-please` reports no cycle or field leak through this boundary; the helper
exposes behavior (`select_face`, `covered_chars`, `fallback_family`,
`find_face`), not its raw COM fields. See `docs/lint-exceptions.md` for the
lint/unsafe registration.