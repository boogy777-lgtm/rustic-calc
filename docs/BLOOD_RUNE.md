# Blood + Rune experiment

The experiment keeps the Rune UI fixed and changes how the calculator evaluates
selected operations. The Windows x64 artifact is **RusticCalc-BloodRune-windows-x64**
in [Windows CI](https://github.com/boogy777-lgtm/rustic-calc/actions/workflows/ci.yml).
Extract the whole ZIP to its own directory. Keep `RusticCalc-BloodRune.exe` and
`rustic_blood.dll` together. The EXE imports the DLL at link time. There is no
plugin search, interpreter or compiler to install on the user's PC.

This unsigned portable experiment has no installer, CMD registration or in-app
update channel. The original four installers and release assets are unchanged.
The window caption identifies the experiment in both languages.

## Try it

```powershell
.\RusticCalc-BloodRune.exe --mode unit --lang en --theme dark
```

Select **DCS Signals**. Set the first unit to percent of span and the second to
4–20 mA. Enter `50` in the first field to obtain `12` in the second. Edit the
second field to `20` to obtain `100` in the first. The last edited field remains
the source, including incomplete text. The same 11 modes, 2 languages, 3 themes,
shortcuts and screenshot options as Rune are available.

## What runs where

| Area | Native Blood code | Shared Rust code |
| --- | --- | --- |
| Standard and scientific | Add, subtract, multiply, divide, power, root and remainder | Input, precedence, repeated equals, unary functions, display rounding |
| Programmer | All 12 binary operations, including width-limited rotates | Bases, word selection, bit editor and error handling |
| Statistics | Sum, sum of squares, population and sample standard deviations | Dataset, arithmetic means and history |
| Units | Both directions of linear and affine conversions | Unit catalogue, parsing, draft ownership and loop resistor selection |
| Fuel economy | Three solve targets each for MPG and L/100 km | Input and output validation |
| Dates, mortgage, lease, coordinates | — | All calculations |

The [Blood package](../editions/rune/blood/native/src/calc.blood) exports five
functions through the C ABI with no OS capabilities. The
[Rust adapter](../editions/rune/blood/src/kernel.rs) passes numbers by value and
lends a read-only slice for statistics. It checks the thread's trap code after
each call. A trap cannot become a valid numeric zero. The test binary also
compiles the [Rust reference](../crates/calc-app/src/kernel.rs) to check both
implementations on the same inputs. Production builds select one implementation
at compile time. See [differential tests](../editions/rune/blood/src/parity.rs).

## Build on Windows x64

Use the repository's Rust toolchain, Visual Studio C++ Build Tools, Windows SDK,
Python 3.11+, PowerShell 7 and LLVM with `clang.exe` and `lld-link.exe`. Run from
the repository root with a fresh output directory.

```powershell
./scripts/Build-BloodRune.ps1 -MeasureKernels
./dist/blood-rune/RusticCalc-BloodRune.exe --mode scientific
```

The [build script](../scripts/Build-BloodRune.ps1) downloads
[Anomaly Blood 0.0.25](https://github.com/anomalyco/blood/releases/tag/v0.0.25)
or accepts an existing official ZIP via `-ToolchainArchive`. It verifies the
pinned SHA-256 before extraction and uses a temporary toolchain with an x86-64
CPU baseline. It runs Blood tests, Rust parity and Rune tests, then exercises
all 66 combinations of mode, language and theme against the staged portable.
The output includes notices and SHA-256 checksums. No global PATH changes are needed.

## Measurements

The [README image](images/editions.svg) is a snapshot. The
[raw data](editions.json) records the source run, individual file sizes and
all timed samples. Each full CI run publishes a new **RusticCalc-Metrics**
artifact. A maintainer can review the samples before refreshing the snapshot.

- **Portable size** sums the uncompressed EXE and any required application DLL.
  One MiB is 1,048,576 bytes. Installers, notices, the compiler and shared
  Windows components are excluded.
- **Screenshot** measures elapsed time from process creation through exit,
  including initialization, rendering and PNG output. All five binaries run
  sequentially on one Windows runner, in scientific mode with the dark theme
  and English labels. Each gets one warm-up and ten timed runs in rotating
  order. The chart reports medians. Slint uses its software renderer. Rune
  uses its CPU screenshot path. [Win32](../src/app.rs) schedules capture
  after 700 ms. [GPUI](../editions/gpui/src/main.rs) waits 300 ms after the
  next frame and can retry. These timings do not predict interactive frame
  rate or arithmetic speed.
- **Numerical benchmark** runs separately with `-MeasureKernels`. It measures
  Rust and Blood in one optimized test process. Search the Blood job log for
  `KERNEL_NS`. Each sample covers 1,000,000 conversions from 4–20 mA to percent
  or 1,000 population standard deviations over 4,096 values. The test warms
  both paths and alternates their order for 12 paired samples. Times include
  the Rust adapter, C ABI call and trap check on the Blood path. They exclude
  text input, formatting and rendering. Treat small differences as runner noise.

To reproduce the application chart, extract the two portable artifacts from
the same CI run into `dist/editions` and `dist/blood-rune`. Use that run's
numeric ID. The second command verifies the committed image independently of
Windows binaries.

```powershell
python scripts/measure_editions.py dist/editions dist/blood-rune dist/metrics --run-id $RunId
python scripts/edition_metrics.py docs/editions.json docs/images/editions.svg --check
```


### Numerical example

An independent x86-64 Linux host run of the numerical test only, using Rust
1.99.1 with optimizations and the Blood 0.0.25 release shared library, produced
the following medians. The Windows benchmark runs separately in CI. The
[paired samples](kernel-samples.json) include the complete adapter cost.

| Operation | Rust | Blood via C ABI |
| --- | ---: | ---: |
| 4–20 mA to percent, one value | 1.73 ns | 29.71 ns |
| Population standard deviation, 4,096 values | 8.83 µs | 8.85 µs |

For a single conversion the foreign call and trap check have a visible cost.
The standard deviation uses a single borrowed slice. Its two timings differ
by less than the variation between samples. These measurements describe this
implementation and host only.
