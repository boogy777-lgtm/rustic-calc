# Changelog

## Unreleased

- Unit conversion in all four editions accepts edits in either value field,
  with the last edited field driving the conversion.
- Added a shared, opt-in GitHub Releases update check from Help, with matching
  edition/package selection, SHA-256 verification and explicit launch confirmation.

- Matched the scientific and programmer window widths. The two programmer
  selectors now share a column as wide as two keys. Changing window width
  slides the numeric keypad with the right edge when Windows animations are on.
- The equals key gains a light orange tint on hover. Pressing it deepens the
  color, darkens the outline and moves the label down one logical pixel.
- Added a fourth Windows edition with Anomaly Rune, shared calculator
  sessions, native Rune text editors, headless screenshots and an installer.
- Rune switches modes without animating controls through the previous layout.
  Forms of equal size keep the current window dimensions.
- Added an offline comparison of all four interfaces and a new HTML report
  for each successful four-edition build.
- Reduced high-DPI growth in all editions and compacted the standard layouts
  in GPUI and Slint. At 150%, content scales to approximately 114.5%.
- All four installers offer per-user `calc` and `калькулятор` commands in CMD.
  The selected edition owns both aliases, including upgrades from `calc` alone.

## 0.5.0

- Three separate Windows x64 editions: Win32, Slint and GPUI, each with a
  standalone executable and a per-user installer.
- All editions share the dependency-free calculation library, eleven modes,
  Russian and English, three themes and the screenshot CLI.
- The Win32 installer keeps its existing identity and the optional `calc` CMD
  integration; Slint and GPUI install independently.
- Portable builds no longer require a separate Microsoft Visual C++ runtime.

## 0.4.0 — 2026-11-09

- Eleventh mode: offline WGS84 → MSK, region/system/zone selection, Ctrl+G,
  and `--mode coordinates` (`wgs84`/`msk` aliases).
- Editable PROJ templates, custom definitions, per-template/session drafts,
  strict validation, explicit ellipsoidal height and selectable X/Y results.
- 262 Apache-2.0 community definitions covering 79 regions. All 89 regional
  groups are selectable; missing definitions require manual input, not invented
  parameters. Source revision, limitations and full license are embedded in F2 help.
- Independent proj4.js numerical fixtures for every template. These are not
  surveying/control-point certification; no legal/cadastral accuracy is promised.

The application remains MIT, with no additional runtime Rust dependencies.

## 0.3.0 — 2026-11-08

First public Rustic Calc release, for Windows x64.

- Native Win32/GDI UI, ten modes, RU/EN and three themes.
- Correct inverse financial/fuel calculations and strict date input handling.
- Consistent field/drop-down frames and native editing behavior.
- Shared DPI multiplier, complete fractional-DPI key grids, monitor-aware menus.
- Reversible per-user CMD integration, portable EXE and per-user installer.
- Contributor/LLM module contracts, regression tests and release automation.

Linux, macOS and additional native Windows architectures are not released yet;
contributions are welcome.
