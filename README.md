# Rustic Calc

[![Windows CI](https://github.com/boogy777-lgtm/rustic-calc/actions/workflows/ci.yml/badge.svg)](https://github.com/boogy777-lgtm/rustic-calc/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

Rustic Calc is a Windows calculator with 11 modes and Russian and English
interfaces. Win32, Slint, GPUI and Rune share the same Rust calculations and
layout. A fifth, experimental [Blood + Rune build](docs/BLOOD_RUNE.md) keeps
the Rune interface and runs selected calculations in native
[Anomaly Blood](https://github.com/anomalyco/blood).

## Compare the five builds

[![Windows x64 portable size and median screenshot time for five editions](docs/images/editions.svg)](docs/BLOOD_RUNE.md#measurements)

The [Windows run](https://github.com/boogy777-lgtm/rustic-calc/actions/runs/52251821023)
measured all five builds on the same machine. Portable size includes the Blood
DLL. Screenshot timings include each renderer’s capture delay. See the
[raw samples](docs/editions.json) and [separate arithmetic benchmark](docs/BLOOD_RUNE.md#measurements).

## Interface

Scientific and programmer modes share a 604-pixel client width at 100%.
Switching between them keeps the width, even after you widen the window.
When changing between compact and wide modes, the keypad moves with the
right edge. The slide follows the Windows animation setting.
The [equals key](docs/ARCHITECTURE.md#win32-presentation-contract)
turns pale orange on hover and deep orange while pressed.

![Scientific mode, dark theme](docs/images/scientific-dark.png)

### Compare the four interfaces

Download [RusticCalc-Compare.html](docs/RusticCalc-Compare.html) using
**Download raw file** and open it locally in a modern browser. This offline
[reference build](https://github.com/boogy777-lgtm/rustic-calc/actions/runs/50279672084)
contains 264 Windows captures. Choose a mode, language and theme, then compare
four interfaces side by side or drag the divider over Win32 and one other edition.
Each successful four-edition CI build provides a fresh **RusticCalc-Compare**
artifact. Still images show the layout. They cannot demonstrate switching speed.

## Download

Check [Releases](https://github.com/boogy777-lgtm/rustic-calc/releases) for published builds.
The table lists build outputs. Availability varies by release.

| Edition | Portable | Per-user installer |
| --- | --- | --- |
| Win32 | `RusticCalc.exe` | `RusticCalc-Setup.exe` |
| Slint | `RusticCalc-Slint.exe` | `RusticCalc-Slint-Setup.exe` |
| GPUI | `RusticCalc-GPUI.exe` | `RusticCalc-GPUI-Setup.exe` |
| Rune | `RusticCalc-Rune.exe` | `RusticCalc-Rune-Setup.exe` |
| Blood + Rune (experimental) | `RusticCalc-BloodRune.exe` + `rustic_blood.dll` | — |

For the experiment, open a successful [Windows CI run](https://github.com/boogy777-lgtm/rustic-calc/actions/workflows/ci.yml)
and extract **RusticCalc-BloodRune-windows-x64**. Keep the two binaries together.
[Build instructions and operation coverage](docs/BLOOD_RUNE.md).

`SHA256SUMS-Editions.txt` identifies the files in each bundle. Older Win32-only
releases have a separate `SHA256SUMS.txt`.

In the four standard builds, choose **Help → Check for updates…** (in Russian:
**Справка → Проверить обновления…**). The check is explicit, runs in the
background, compares the current version with the latest stable GitHub release,
and offers only the matching edition and package. Download requires confirmation;
the updater checks the release SHA-256, preserves the Windows internet-origin
mark and saves the file under the current user’s local application data before
offering to launch the downloaded EXE or installer. It does not silently replace portable binaries, force close
other applications, or run on startup. Calculations remain offline.

The binaries are currently **unsigned**: Windows SmartScreen may display a warning.
Verify the download source and SHA-256. Do not disable security software globally.

## Supported platforms

| Platform | Status |
| --- | --- |
| Windows 10/11 x64 | Official build and installer |
| Windows x86 / native ARM64 | Not released/tested yet; PRs welcome |
| Linux | Not supported; a native UI backend is needed. PRs welcome |
| macOS | Not supported; a native UI backend is needed. PRs welcome |

The original frontend uses Win32/GDI. A Windows executable is **not** a Linux or
macOS build; Wine/emulation is not part of the support promise. Portability PRs
should follow [the module contract](docs/MODULE_SDK.md), keep the mathematical
engine independent, and discuss any dependency changes before implementation.

## Features

- Standard, scientific, programmer and statistics calculators.
- Bidirectional unit/process/DCS conversion: edit either value field; the last
  edited field is the input and the other is calculated immediately.
- Date calculations and four worksheets.
- 64-bit programmer mode with fixed two-row bit layout.
- Mortgage, vehicle lease, MPG and L/100 km worksheets, including inverse targets.
- DCS loop-resistor helper with E24 suggestion and power estimate.
- System, light and dark themes; shared selection/focus styling.
- Compact per-monitor scaling, keyboard shortcuts and screenshot CLI.
  Above 100%, the interface grows by the cube root of the Windows scale.
  At 150%, the 287 × 286 logical pixel keypad occupies about 329 × 327
  physical pixels. All builds measure the Windows menu font in both
  languages to fit the window around the controls and the longer menu.
- Offline WGS84 → MSK: region/zone templates, editable PROJ parameters and
  custom definitions. 262 community templates cover 79 regions; other regional
  groups allow manual definitions. [Usage, sources and accuracy limits](docs/COORDINATES.md).

`Ctrl+1`…`Ctrl+0` select the ten modes; `Ctrl+U`/`Ctrl+E` are aliases for units/dates.
`Ctrl+G` opens the eleventh mode, WGS84 → MSK; F2 shows its help/source/license.
Forms support Tab and Enter. Native inputs retain normal editing/clipboard behavior.

```bat
RusticCalc.exe --mode scientific --lang en --theme dark
RusticCalc.exe --mode programmer --screenshot programmer.png
```

Modes: `standard`, `scientific`, `programmer`, `statistics`, `unit`, `date`,
`mortgage`, `lease`, `mpg`, `l100`, `coordinates` (`wgs84`/`msk` aliases).
Languages: `ru` (default), `en`.
Themes: `system` (default), `white`, `dark`.

## Build and test

Requires Windows, Git, Rust/rustup, Visual Studio Build Tools (MSVC x64) and a
Windows SDK including `rc.exe`. The Rust version is pinned in `rust-toolchain.toml`.

```powershell
cargo fmt --check
python tools/check_project.py
cargo test --locked
cargo build --release --locked
```

The internal build filename remains `target/x86_64-pc-windows-msvc/release/calc1.exe`
for compatibility with existing scripts. Release packaging renames that same
binary to `RusticCalc.exe`; this is not a second application. Use
`scripts/Build-Portable.ps1` before packaging to link the MSVC CRT statically.

The Win32 edition depends only on **`windows-sys 0.59`** externally. Its binary
links the local, dependency-free `rustic-calc-app` crate for calculations,
calculator sessions, and the common CLI. Release builds use a portable x86-64
baseline, not `target-cpu=native`.

Slint, GPUI and Rune are independent Windows x64 targets under `editions/`.
Their dependencies are isolated from the standard Win32 build. See
[edition packaging](docs/RELEASING.md#local-four-edition-bundle).

### Rune

This edition uses [Anomaly's Rune](https://github.com/anomalyco/rune) for its
window, graphics, grid, input fields and keyboard handling. The Win32 menu
bar offers View, Edit, Language, Theme and Help. Use View to change modes,
toggle grouping or open calculator history with Ctrl+H.
Screenshots use the same view tree
through Rune's CPU rasterizer. The project pins Rust 1.99.1 to match the Rune
workspace. Cargo 1.98.1 cannot load its inherited feature settings.

```powershell
cargo test --locked --manifest-path editions/rune/Cargo.toml
cargo run --release --locked --manifest-path editions/rune/Cargo.toml -- --mode standard
```

The application is MIT; the embedded MSK catalogue retains Apache-2.0
([notices](NOTICE.md)). Community templates are not certified survey parameters.
Verify official parameters/control points for cadastral work. Coordinate drafts
are kept only for the current session; results use X=Northing, Y=Easting.

## CMD integration

Select the optional CMD task in any edition's installer, then open a **new CMD**
and type `calc` or `калькулятор`. Both names launch the last edition selected
for the task. Uninstalling a different edition leaves those commands intact.
The helper changes only the current user's CMD initialization. It leaves
System32 and the persistent PATH unchanged. See [scripts/README.md](scripts/README.md)
for command arguments, limitations and removal.

## Contributing and LLM-assisted work

Start with [CONTRIBUTING.md](CONTRIBUTING.md), [AGENTS.md](AGENTS.md),
[architecture](docs/ARCHITECTURE.md), [module SDK](docs/MODULE_SDK.md) and
[release procedure](docs/RELEASING.md). New backends/modules are welcome; do not
claim unsupported platforms or unverified test results.

This project is not affiliated with Microsoft. It ships no Microsoft executable,
MUI/resource dump or decompiled source. See [NOTICE.md](NOTICE.md).
