# Allocation budgets

The display/input paths share `rustic-calc-app` across Win32, Slint, GPUI and Rune.
Number formatting now writes, groups and localizes one owned buffer; ordinary
ASCII parsing borrows the input. Programmer input appends in place and rolls
back a rejected digit without cloning the previous entry.

## Measured change

Baseline: commit `6f5de3b27da57c3e8ae58e35ea0bc98af6d453ce`.
The following measurements used Rust 1.100.1 on Linux, 1,000 repetitions per
operation and a counting wrapper around the system allocator. Values count
allocation/reallocation calls per operation, not bytes or elapsed time.

| Operation | Baseline | Updated |
| --- | ---: | ---: |
| Grouped decimal display | 9 | 1 |
| Explicit scientific display | 8 | 1 |
| Automatic scientific display | 9 | 1 |
| Programmer binary display, `u64::MAX` | 6 | 1 |
| Programmer decimal display, `i64::MIN` | 6 | 1 |
| Parse ordinary ASCII number | 2 | 0 |
| Parse localized number | 2 | 1 |
| Display a partially entered number | 4 | 1 |
| Enter 19 decimal digits, buffer already warmed | 37 | 0 |

The regression tests count `alloc`, `alloc_zeroed` and `realloc` on the measured
thread only. Run them on the normal Windows target with:

```powershell
cargo test -p rustic-calc-app --locked --test allocations -- --nocapture
```

The dependency-free application crate can also be tested on a Linux host by
adding `--target x86_64-unknown-linux-gnu`; this does not add Linux application
support. The behavior tests cover rounding, exponents, partial input, Unicode
whitespace/minus, word limits and rejected-digit rollback.

## Frontend work

Win32 text measurement and drawing use a 128-unit stack buffer for UTF-16.
Longer text falls back to one heap allocation without truncation. Isolated
encoding measurements changed from 1 to 0 allocations for `1`, from 2 to 0 for
`Вычислить`, and from 3 to 0 for `1 234 567,89`. A 129-unit string crossing a
surrogate-pair boundary changed from 3 to 1. These count encoding only, not a
whole frame or allocations inside Windows.

The Win32 hit-target vector retains its capacity between paints. Its regression
test also checks that changing modes removes the old targets. Slint updates
computed result rows after text edits without recreating dropdown options or
input models, and attaches existing model handles without an extra `Rc` wrapper.
These changes preserve editor ownership of caret/selection and raw drafts.

The table does not claim an equivalent reduction in total application memory,
startup time or frame latency. Windows rendering and packaging are verified by
the four-edition CI job. Physical multi-monitor and hardware OpenGL tests are
separate from its software-rendered screenshots.
