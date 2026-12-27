# Repository policy

## Scope and approval

- Before code changes, read `README.md`, `docs/ARCHITECTURE.md`,
  `docs/MODULE_SDK.md` and `docs/LLM_RULES.md`.
- Preserve other contributors' work; use small patches and regression tests for fixes.
- Push, publication, tags, release-asset edits and software installation require
  explicit approval. Reuse approval within its stated scope; do not ask again.
- Dependency, backend, plugin ABI or platform changes require maintainer approval.
- New modules: follow `docs/MODULE_SDK.md`; no undocumented parallel framework,
  assumed stable dynamic plugin SDK or unapproved DLL loading.
- Blocked constraint: stop the affected operation, report the blocker; never
  bypass denied permissions.

## Boundaries

| Scope | Contract |
| --- | --- |
| `crates/calc-app` | Dependency-free numerical logic and sessions; no UI, Win32, filesystem, network or system clock. Adapters supply dates. |
| Win32 dependencies | Local `rustic-calc-app` + `windows-sys 0.59` only. |
| `editions/slint`, `editions/gpui`, `editions/rune` | Separate manifests/lockfiles; preserve reviewed dependency sets enforced by `tools/check_project.py`. |
| `src/platform/` | Native API boundary; HWND/message/control/resource lifetimes. |
| `src/ui/` | Reusable rendering, DPI, geometry, palettes and semantic controls. |
| `src/views/` | Composition and input→action/state wiring through safe platform helpers; no unsafe blocks or direct OS calls in production views. |
| `src/app.rs`, `src/main.rs`, edition adapters | Coordination/registration; domain algorithms stay in `crates/calc-app`. |
| Visible strings / shared geometry | `crates/calc-app/src/i18n.rs` and its submodules / `src/ui/metrics.rs`. |

## Invariants

- Release platform: Windows x64. No Linux/macOS claims from Windows EXEs or
  core-only tests; porting requires a real backend and test matrix.
- Preserve all eleven modes including WGS84→MSK, RU default + EN,
  System/White/Dark, `Ctrl+1..0`, `Ctrl+U/E`, `Ctrl+G`, native field editing and
  CLI screenshot flags.
- Apply `src/ui/content_scale.rs` once to content (linear through 100%, cube
  root above 100%). Keep DP and physical PX distinct. Native Windows
  measurements/suggested rectangles are already PX.
- Calculations: no telemetry, network calls, shell execution or registry writes.
  The explicit Help-menu updater is the sole network exception: only this
  repository's stable GitHub Releases, matching edition/package, bounded
  download and SHA-256 verification, no automatic or silent install. It must
  remain outside the calculation core and require confirmation before launch.
  Distributed builds: no `target-cpu=native`.
- Registry integration: opt-in per-user installer/command helper only; no
  System32 replacement, HKLM changes or persistent PATH rewrites.
- Git: no original executables, resource dumps, decompiled code, credentials,
  proprietary captures, private paths or local investigation ledgers.

## Proof

```text
cargo fmt --check
python tools/check_project.py
cargo test --locked
cargo build --release --locked
```

- Shared-code/edition changes: require Windows CI for all four editions;
  root Cargo commands exclude the Slint/GPUI/Rune workspaces.
- Command/installer changes: isolated PowerShell tests; follow
  `scripts/README.md` and `docs/RELEASING.md`.
- UI changes: capture affected modes in RU/EN and light/dark; test native
  focus/editing and DPI 72/96/120/144/168/192/240/288/384.
- Allocation changes: follow `docs/PERFORMANCE.md`; run
  `cargo test -p rustic-calc-app --locked --test allocations -- --nocapture`.
  Preserve arithmetic, rounding, input and draft semantics; report measured
  operations/units, not inferred total-memory or latency gains.
- Report actual commands/results and blocked checks. Distinguish core tests,
  hidden/synthetic UI tests, physical multi-monitor tests and completed CI/release
  publication. Never invent test counts, platform support, sizes or checksums.
