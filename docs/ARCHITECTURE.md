# Architecture and dependency direction

```text
Win32: main -> app -> views -> rustic-calc-app
                     |   ui -> platform-safe resources
                     +------> platform (Win32 boundary)
Slint / GPUI / Rune: frontend adapter -> rustic-calc-app
All four renderers -> src/ui/classic.rs -> metrics, palette, menu measurements
```

This is a source-level application architecture, not a stable binary plugin ABI.

| Layer | Responsibility | Must not own |
| --- | --- | --- |
| engine | Arithmetic, scientific/programmer/statistics state | HWNDs, I/O, theme, localization policy |
| units | Unit/date/worksheet calculations and typed IDs | Control layout or message handling |
| coordinates | Strict CRS parsing, WGS84/ECEF/datum/TM math, embedded template data | HWNDs, I/O, network, localization policy |
| `rustic-calc-app::date` | Raw date drafts, typed operations, validation and results | Editor state, translated strings, system clock |
| `rustic-calc-app::keypad` | Semantic calculator commands, arithmetic/programmer state and statistical operations | Native key codes, controls, view lifecycle |
| `rustic-calc-app::{unit_session,worksheet,coordinate_session}` | Editable drafts, typed choices, validation and numerical results | Window handles or toolkit-specific models |
| `rustic-calc-app::startup` / `i18n` | CLI parsing, locale and theme choices, RU/EN strings | Opening windows, selecting a native palette, writing screenshots |
| ui | Canvas, reusable widgets, DPI, metrics, palette | Financial formulas or mode dispatch |
| platform | Native resources, controls, menus, clipboard, screenshots, explicit release update adapter | Domain formulas or view-specific values |
| views | Local view model, field synchronization, actions and layout | New unsafe FFI or registry/network integration |
| app | Active mode, theme/locale, global commands and lifecycle | A second copy of the math engine |

The eleventh view is `views/coordinates.rs`; numerical code is isolated in
`crates/calc-app/src/coordinates/`. The Apache-2.0 catalogue is embedded with its full license, not
downloaded. Visible text/region names are in `i18n/coordinates.rs`. Drafts are
per-template/per-region session state, not filesystem persistence. See
[coordinate contract and provenance](COORDINATES.md).

The Win32 adapter obtains the local date from `platform::local_date()` when it
creates a date session. Tests and other frontends can supply a date directly.
The shared crate is dependency-free; its session exposes raw text and typed
results so a frontend never needs to create another frontend's controls.
The Win32 adapters use the shared calculator state without exporting
`ViewManager`, `Shared`, or the HWND-based control lifecycle. Each frontend
owns widget identity, event delivery, focus and DPI. Different processes have
independent sessions; sharing the library does not synchronize their state.

Slint, GPUI and Rune keep their manifests and lockfiles separate so their dependency
graphs cannot alter a normal Win32 build or the dependency-free application
crate. See [local edition packaging](RELEASING.md#local-four-edition-bundle).
Win32 handle types/notification constants in views are permitted compatibility
types; unsafe API calls stay behind safe helpers.

### Win32 presentation contract

The Win32 interface is the reference for all eleven modes. Every binary compiles
the same [classic.rs](../src/ui/classic.rs). It owns the menu tree and state,
calculator and sidebar dimensions, keypad placement, selector order, button
states and defaults. The key definitions in `rustic_calc_app::actions` supply
labels, spans and commands. The renderers use [metrics.rs](../src/ui/metrics.rs)
for distances and typography and [palette.rs](../src/ui/palette.rs) for color.
The adapters convert GDI COLORREF values at the rendering boundary.

Windows measures Segoe UI once per content scale in
[menu_metrics.rs](../src/platform/menu_metrics.rs). The widest of the Russian
and English menus sets a common minimum width. The measured line height and
padding determine the top of the content. The standard display stretches
between the margins while the centered 5 × 6 keypad retains its design size.
Scientific mode adds the angle selector and functions to its left. Programmer
mode adds two bit rows, base and word-size selectors and an eight-column grid.
Both wide modes use 604 logical pixels across, including margins.
The stacked selectors occupy 110 logical pixels, the width of two keys and
one gap. Three programmer columns and the five numeric columns fill the rest.
The bit rows only increase height. Switching between these modes preserves
any extra width supplied by the user.

The transition follows the [Windows Calculator expansion example](https://learn.microsoft.com/en-us/windows/win32/uxguide/vis-animations).
[slide.rs](../src/ui/slide.rs) computes width from elapsed time over 120 ms
and keeps the numeric columns together at the right edge. Each host schedules
frames on its own event loop. Height changes once. A reversal starts at the
visible width. Startup, screenshots, DPI changes and disabled Windows client
animations bypass the slide.

The equals key uses the operator colors at rest, a pale orange hover fill
and a stronger orange fill with a dark outline while pressed. The equals
sign moves down one logical pixel. Rune moves the key face with it. All
renderers keep the hit rectangle fixed.

Rune headless captures at a simulated 150% show the three pointer states.

| Rest | Hover | Press |
| --- | --- | --- |
| ![Rest](images/rune-equals-rest.png) | ![Hover](images/rune-equals-hover.png) | ![Pressed](images/rune-equals-down.png) |

Statistics uses the history, readout and statistics keys shared by the unit,
date and worksheet sidebars. Coordinates uses the full width for editing.

Each adapter binds this structure to native toolkit controls and events.
The Windows build compares rendered client areas against Win32 with
[scripts/Test-EditionParity.ps1](../scripts/Test-EditionParity.ps1).

### Rune adapter

`editions/rune` pins the Anomaly UI framework by Git revision. The view uses
Rune elements, grid tracks, press handlers and `TextEdit`. A stable field ID
links each editor to a session draft. The window key capture hook switches
modes before field dispatch. Rune handles editing and clipboard shortcuts
within fields. The screenshot path renders the calculator subtree in memory
without reading the desktop. The same view serves interactive and headless tests.

Rune drains key presses and pointer clicks before acquiring the next drawable.
Both paths use the same mode command and settle ongoing layout transitions.
Rune uses instant window resize requests for each sampled width. The native
minimum allows intermediate widths until the slide finishes. Forms use the
target size rounded to device pixels while the native resize is pending.
Later layouts use the actual viewport, including manual resizing.
Switches between equal-size forms keep the current window size.

### Experimental Blood + Rune edition

The opt-in `editions/rune/blood` package shares the Rune entry point, lockfile,
release profile and dependency versions. The default workspace member remains
the ordinary Rust edition. Both numerical builds compile the same
[session modules](../crates/calc-app/src/shared.rs) with unsafe code forbidden.
The default crate binds them to the Rust kernel. The experiment binds them to a
separate C ABI adapter and an ahead-of-time compiled Blood DLL. Only its test
target also links the Rust reference. See the [operation map and measurements](BLOOD_RUNE.md).

## State and lifetime

Unit conversion keeps a single authoritative raw draft and its last-edited
field in `UnitSession`. Both value controls are editable; adapter refreshes
must update only the opposite field and must not generate another user edit.
Unit selection, locale, grouping, and layout changes retain the authoritative
draft. Empty/invalid input clears the calculated field rather than becoming zero.

The four adapters compile the same Windows-only release updater from
`src/platform/updates.rs`. The user invokes the shared Help menu command;
the worker owns network I/O, hash verification, and explicit confirmation.
This boundary is independent of `calc-app`; normal calculations and screenshot
runs do not access the network.

Views are cached by `ViewManager`; native children are created on entry and
destroyed on exit/DPI rebuild. EN_CHANGE must synchronize text immediately so
uncalculated edits survive recreation. Clear/mark results when inputs change.
Never rebuild fields on every keystroke. Preserve native clipboard/caret/selection.

Popup styles borrow cached fonts: close popups before replacing fonts. Destroy
HWND/native state outside active mutable callback borrows. Follow existing
deferred close/select messages rather than freeing a callback's own state.

## Units and layout

Keep source sizes in logical DP. For monitor scale `s = dpi / 96`,
`src/ui/content_scale.rs` returns `s` through 100% and `cbrt(s)` above 100%.
Win32 converts content rectangles once via `DpiScale`. During per-monitor moves
it negotiates the outer size with `WM_GETDPISCALEDSIZE` using real frame DPI.
Slint receives the adjusted content scale. GPUI rem sizes and Rune view zoom
use the ratio of content scale to monitor scale because their hosts already
apply the monitor scale. Window borders and OS metrics use the actual DPI.
Grid partitions
must consume all pixels and span keys must use shared edges. Native RECTs and
font/scrollbar metrics are already physical; never multiply them again.

Use `i18n::Text` for visible strings and stable IDs for categories and commands.
Change shared presentation rules in Win32 first. Derive toolkit sizes from
the same tokens and keep toolkit-specific code limited to rendering and input.
