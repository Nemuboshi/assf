# ASSF implementation rules

- Implement behavior in `app/`. `design/preview.html` and `src/ui/` are
  approved visual references, not runtime code.
- Run `pwsh scripts/check.ps1` before reporting. Use `scripts/check-full.ps1`
  for dependency or security changes.
- Keep parsing, font discovery, analysis, packing, and UI state in separate deep
  modules. Fix deslop diagnostics by changing structure, never by moving code or
  muting them.
- Never claim exact libass/VSFilter parity when the active provider cannot make
  that decision.
- Add a fixture and test for every parser, matcher, or pack behavior changed.
- Visual truth is `design/preview.html` plus `src/ui/theme.ts`; token, geometry,
  and empty-state gates live in `app/tests/visual/`.
- Never commit secrets, tokens, or machine-specific paths. Do not commit unless
  the leader asks.
