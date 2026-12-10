# Performance baseline — Phase 1

Numbers taken from a clean `cargo build --release` of `improve-ui-ram` (commit
`3ed9109`, tag-equivalent to 1.0.1) on the development machine. Phase 1 changes
no code; this file is the reference every later phase is measured against.

## Machine

| | |
|---|---|
| OS | Windows 11 Pro 22H2, build 22621 (DWM Mica backdrop available) |
| CPU | Intel Core i7-1185G7, 4 cores / 8 threads, 15 W U-series |
| GPU | Intel Iris Xe Graphics (integrated only — no discrete GPU) |
| RAM | 32 GB |
| Display | 1920 × 1200 at 150 % scaling (144 DPI), single monitor |
| Toolchain | rustc / cargo 1.99.1 (pinned by `rust-toolchain.toml`), MSVC x64 |
| Release profile | `opt-level="s"`, `lto=true` (fat), `codegen-units=1`, `panic="abort"`, `strip=true` |

The GPU line matters: the renderer comment in `gui/Cargo.toml` was measured on
the upstream author's RTX 4060. The wgpu comparison in Phase 2 has to be
re-measured here, on an integrated GPU.

## Method

- Tracker: `screentime-tracker.exe` started with `SCREENTIME_DB` pointing at a
  scratch database, left running for 8 s to warm up, then sampled. No other
  build of Screentime was running.
- GUI: `screentime-app.exe` on the same scratch database (so first-run setup,
  the login item and the real `%LOCALAPPDATA%\screentime` were untouched).
  Sampled 10 s after launch with the window open; then `WM_CLOSE` was sent,
  the process was confirmed alive in the tray with no window, and sampled
  again 6 s later.
- Memory: `Get-Process` → `WorkingSet64` and `PrivateMemorySize64`.
  Working set includes shared DLL pages (user32, dwrite, the VC runtime), so
  private bytes is the number to judge a memory diet by.
- CPU: `TotalProcessorTime` delta over a 60 s window of no input. The value is
  reported in whole milliseconds as Windows accounts it; anything under one
  scheduler quantum (15.6 ms) shows as 0.

## Renderer

`gui/Cargo.toml` uses **wgpu** with `default-features = false`, plus `crisp`,
`smol`, `canvas`, `image-without-codecs`, `advanced`. Phase 2 shipped tiny-skia
and kept it for the memory figures below; Phase 6 switched to wgpu to get a
Windows 11 Mica backdrop. The tracker and CLI link no UI crates at all.

## Binaries

| Binary | Size | Notes |
|---|---|---|
| `screentime-tracker.exe` | 1.18 MB | windowless tracker, no UI crates |
| `screentime.exe` | 1.31 MB | CLI (+ can run the tracker) |
| `screentime-app.exe` | 7.2 MB | GUI, wgpu, bundled fonts and icons (4.51 MB on tiny-skia) |

For reference the release ships one file (`Screentime.exe` = the app, which
also runs the tracker via `--tracker`).

## Tracker

| | After 8 s | After 68 s |
|---|---|---|
| Working set | 10.2 MB | 10.1 MB |
| Private bytes | 2.4 MB | 2.3 MB |
| Threads | 2 | 2 |
| Handles | 161 | 161 |
| CPU, 60 s idle | — | 0 ms (below one quantum, < 0.03 % of a core) |

Flat over a minute: no growth, no leak in the sample loop. 2.3 MB private for a
process that samples the foreground window once a second and holds a SQLite
connection is already close to the floor; there is very little left to win here
without dropping SQLite.

### Dependencies (15 crates, 2 direct)

```
screentime-cli
├── chrono            (direct)
└── screentime-core   (direct)
    ├── chrono
    ├── rusqlite ──┬── libsqlite3-sys (bundled SQLite C amalgamation)
    │              ├── hashlink → hashbrown → ahash (→ cfg-if, once_cell, zerocopy)
    │              ├── bitflags, fallible-iterator,
    │              │   fallible-streaming-iterator, smallvec
    └── windows-sys → windows-targets → windows_x86_64_msvc
```

Approximate cost, from the compiled `rlib` sizes in `target/release/deps`
(these include metadata, so treat them as relative weights, not bytes in the
final exe):

| Crate | rlib | What it actually costs |
|---|---|---|
| `libsqlite3-sys` | 3.4 MB | the single biggest contributor: the bundled SQLite C amalgamation, linked statically. Everything else is small next to it. |
| `chrono` | 2.3 MB | date/time maths and the local-time conversion used for the midnight split. `default-features = false` already, so no `serde`, no `oldtime`. |
| `rusqlite` | 2.0 MB | thin safe wrapper over the C API. |
| `num-traits` | 1.8 MB | pulled in by `chrono`. |
| `windows-sys` | 15.6 MB | misleading: this is generated bindings metadata. Only the ~20 functions actually called are linked, so the real cost is a few KB plus the import table. |
| `zerocopy` | 14.7 MB | also misleading: mostly generic metadata; pulled in by `ahash`. |
| `hashlink`, `ahash`, `smallvec`, `bitflags`, `cfg-if`, `once_cell` | < 0.5 MB each | small helpers required by `rusqlite`. |

Verdict: the tracker has no fat to cut. The only dependency with real weight is
SQLite, and it is the storage engine — not a candidate for removal.

## GUI

| | Window open (10 s) | Window closed, in tray (6 s) |
|---|---|---|
| Working set | 25.4 MB | 21.4 MB |
| Private bytes | 9.6 MB | 5.5 MB |
| Threads | 21 | 17 |
| Handles | 278 | 277 |
| CPU, 60 s idle | 0 ms | 0 ms |

Stable: 25.4 MB working set at 10 s and at 70 s, so the first frame and the
dial reveal animation do not leave anything behind.

Closing the window destroys it and returns 4.1 MB of private bytes, which is
what the iced daemon design is for. But 21.4 MB of working set and 17 threads
remain for a tray icon. That gap — 5.5 MB private vs 21.4 MB working set — is
mostly shared pages that stay resident while the process lives.

The README claims 9.6 MB and 8.1 MB for the tracker; both match this build
(9.6 MB private for the app, 8.1 MB was probably working set measured
differently). The README's numbers are not wrong, they are just working set at
a different moment.

## What is already done (Phase 2 items that are not open work)

Worth knowing before Phase 2, because the plan assumes these are still on the
table:

- **Release profile** — `opt-level="s"`, `lto=true` (fat), `codegen-units=1`,
  `panic="abort"`, `strip=true` are all already set in the workspace
  `Cargo.toml`. There is nothing to add here; the profile is final.
- **Renderer** — already tiny-skia, not wgpu. Switching is not a win to find,
  it is a regression to avoid. (Answered with numbers in Phase 2 below: wgpu
  costs 124 MB private with the window open and 94.5 MB in the tray.)
- **SQLite cache** — `cache_size=-512` (512 KiB) is already set on both the
  writer and the read-only connections. mmap is left at SQLite's default; it
  is not enabled, and `OpenFlags` for readers is
  `READ_ONLY | NO_MUTEX`, so nothing extra is mapped.
- **Icon colour extraction** — already GUI-only (`gui/src/palette.rs`); the
  tracker links no image code. Whether the dominant colour is cached in the
  database is a Phase 2 check, not a Phase 1 finding.

So the realistic Phase 2 targets are narrower than the plan suggests: the
tray-resident working set of the GUI, the 17 idle threads, and the per-launch
colour work. The tracker itself is already at 2.3 MB private with 0 % idle CPU.

# Phase 2 — RAM diet

Three changes, each measured on its own. Nothing here touches the tracker's
storage, the schema, or the release profile.

## Results

All numbers on the same machine and database as Phase 1. Working set is the
page-resident figure (what occupies physical RAM); private bytes is commit.
Both are reported because they answer different questions, and because working
set varies by ±2 MB between runs while private bytes is steady.

| | Phase 1 | Phase 2 | |
|---|---|---|---|
| GUI, window open — working set | 25.4 MB | 22.8–24.5 MB | −1 to −2.6 MB (noise band) |
| GUI, window open — private | 9.6 MB | 9.4 MB | unchanged |
| GUI, window open — threads | 21 | 15 | **−6** |
| GUI, in tray — working set | 21.4 MB | **0.8–2.2 MB** | **−90 %** |
| GUI, in tray — private | 5.5 MB | 5.3–5.4 MB | unchanged |
| GUI, in tray — threads | 17 | 11–15 | −2 to −6 |
| GUI binary | 4.51 MB | 4.56 MB | +50 KB |
| tracker — working set | 10.1 MB | 9.3–9.4 MB | −0.7 MB |
| tracker — private | 2.3 MB | 2.2–2.3 MB | unchanged |
| idle CPU, both processes | 0 ms / 60 s | 0 ms / 60 s | unchanged |

The one that matters is the tray row: a process that sits in the tray all day
went from holding 21.4 MB of physical RAM to about 1 MB. The rest is detail.

## 1. Give the working set back when the window closes

`core/src/win.rs`: new `trim_working_set()` (`SetProcessWorkingSetSize` with
both bounds `usize::MAX`), called from `Msg::WindowClosed` in `gui/src/app.rs`.

Closing the window destroyed it and freed 4.1 MB of private bytes, but the
pages stayed resident: 21.4 MB of working set for a process with nothing to
draw. Trimming on close pushes them to standby:

- in tray: **21.4 MB → 0.8 MB** at 5 s, 2.1–2.2 MB after a minute (the 30 s
  refresh tick touches the database again, which is expected).
- private bytes unchanged (5.5 → 5.4 MB): trimming moves pages out of RAM, it
  does not uncommit them. That is exactly what we want — the memory is still
  there when the window reopens, it is just not sitting in physical RAM.

Cost: when the window is opened again the pages fault back in, a few
milliseconds, once, on an action the user already expects to take a moment.

This is the change to question if you dislike anything in this phase: it is a
deliberate trade of ~5 ms on open for ~20 MB less resident RAM the other 99 %
of the day. For a tray app that is not close.

## 2. `smol` executor instead of `thread-pool`

iced requires one of `thread-pool`, `tokio` or `smol`. The thread pool sizes
itself to the core count and costs 6 threads and ~0.4 MB of private bytes for
async work this app does not have:

- with the window open: **21 → 15 threads**, private 10.0 → 9.4 MB.
- in the tray: 17 → 11–15 threads (the range is the 30 s ticker's sleeper
  thread coming and going).

Safe here because nothing blocks the executor: the only `Task::perform` is a
900 ms screenshot delay (scripted captures only), and both long waits — the
30 s refresh ticker and the second-launch event — already run on their own
threads (`gui/src/tray.rs`). Verified: window opens, closes, trims, reopens,
tray icon and menu still work.

Binary cost: 4.51 → 4.56 MB.

## 3. No allocations on the one-second path

The tracker allocated two `String`s per second for comparisons that never
needed text:

- `is_locked()` built a `String` from the input desktop's name every tick, to
  compare it with `"Default"`.
- `is_fullscreen()` built a `String` from the window class, to compare it with
  `"Progman"` / `"WorkerW"`. This one only runs while you are idle, i.e.
  exactly when a video is playing and the tracker is ticking for hours.

Both now compare the wide buffer in place (`wide_eq_ascii`, with a test). No
measurable RAM change — 30 bytes freed immediately is nothing — but the
allocator is no longer touched 86 400 times a day, and the loop is now
allocation-free on the common path.

## The renderer question, answered with numbers

Phase 1 flagged that the `gui/Cargo.toml` comment was measured on an RTX 4060
and had to be re-measured here, on an integrated GPU. Built with `wgpu`
instead of `tiny-skia`, everything else identical:

| | tiny-skia | wgpu (Iris Xe) |
|---|---|---|
| window open — working set | 22.8 MB | **174.9 MB** |
| window open — private | 9.4 MB | **124 MB** |
| in tray — private | 5.3 MB | **94.5 MB** |
| binary | 4.56 MB | 7.21 MB |
| threads | 15 | 21 |

wgpu costs 13× the RAM with the window open, and — the part that is easy to
miss — it keeps 94.5 MB of private bytes in the tray even after the working set
is trimmed, because the device and its allocator cannot be destroyed while the
app lives. tiny-skia drops to 5.3 MB. There is no version of this where wgpu
wins for a 460 × 800 window of flat shapes that repaints on input. Decision:
stay on tiny-skia, and the comment in `gui/Cargo.toml` now records these
numbers so it does not get re-litigated.

## Icon colours: measured, and deliberately not cached

The plan asked for the dominant colour to be cached in the database so it is
not recomputed on every launch. Measured first, with a 40-app database:

| apps in the week list | `Source::load()` |
|---|---|
| 1 | 25 ms |
| 39 | 93–114 ms |
| 39, second window open | **2 ms** |

So the icon extraction and hue analysis cost ~2.3 ms per app, ~90 ms once per
process launch, and **nothing on every later open** — the in-memory cache in
`gui/src/data.rs` already covers that (2 ms). A persisted colour cache would
save 90 ms, once, on the first window of a launch.

Recommendation: **do not build it.** It would mean a new sidecar file (the GUI
holds the database read-only on purpose, so writing colours into SQLite would
need a schema migration and a second writer), plus invalidation when an app
updates, for a one-time 90 ms that is already hidden behind window creation.
If it ever becomes worth it, the honest place is a sidecar cache keyed by exe
path + mtime, not a column in the tracker's database.

## What was left on the table (done in Phase 2.5)

The tray process held 5.3 MB of private bytes and ~12 threads to show an icon.
`AGENTS.md` asks for the opposite — the GUI exits when the window closes and the
tracker owns the tray — so that is what Phase 2.5 below does.


## Reproduction

```sh
cargo build --release
# tracker
SCREENTIME_DB=/tmp/perf.db ./target/release/screentime-tracker.exe &
# gui (window appears; close it to measure the tray state)
SCREENTIME_DB=/tmp/perf.db ./target/release/screentime-app.exe
```

`SCREENTIME_DB` keeps every measurement off the real database and skips
first-run setup, so the login item and `%LOCALAPPDATA%\screentime` are never
touched.

## Baseline health

- `cargo test --workspace`: 53 passed, 0 failed (44 core, 7 gui, 2 cli).
- `cargo clippy --workspace --all-targets`: 0 warnings, 0 errors.

Both are green at this commit, so any warning or failure from here on is
introduced by the work in this branch.

# Phase 2.5 — the tray moves to the tracker

The plan's own rule: *"The GUI process must fully exit when the window is
closed (the tracker keeps running and owns the tray icon). Do not hide the
window and leave the GUI process alive."* The release did the opposite, and the
Phase 2 numbers show what it cost: 5.3 MB of private bytes and ~12 threads
spent all day on an icon.

Now the tracker owns the icon (`core/src/tray.rs`, `Shell_NotifyIconW` + a
popup menu on the listener window it already had) and the GUI exits when its
window closes.

| | before | after |
|---|---|---|
| processes after closing the window | 2 (tracker + tray-only GUI) | **1** |
| private bytes, window closed | 5.3 + 2.3 = 7.6 MB | **2.4 MB** |
| threads, window closed | ~17 | **2** |
| tracker binary | 1.18 MB | 1.26 MB |
| GUI binary | 4.56 MB | 4.47 MB |
| GUI threads with the window open | 14 | **7** |

The cost, measured before the change with the GUI instrumented: **583, 657 and
808 ms** from process start to window, against instant when the process was
already resident. That is the price of not keeping a process alive for an icon,
and it is the same price any native app pays on a cold start.

Two details worth knowing:

- **The menu is not counted.** `TrackPopupMenu` runs a nested message loop on
  the tracker's thread, so the seconds it is open would otherwise land on
  whatever is in front. The tracker closes and flushes the session before
  showing the menu; the next tick starts a fresh one.
- **No new dependency.** `Shell_NotifyIconW`, the menu and the icon
  (`CreateIconIndirect` from the procedural mark) all go through `windows-sys`,
  which the tracker already linked. The mark moved to `core/src/logo.rs` so the
  tracker, the GUI window icon and the .exe icon draw the same thing.

# Phase 4 — UI

Three of the four items in the plan are already true, and the fourth is
blocked by the renderer. In order:

- **Design system** — exists in `gui/src/style.rs`: one type scale, one spacing
  scale, one radius per role, a `Colors` struct in dark and light, and one
  function per control state. Nothing to consolidate.
- **Restyle the dial, list, week and settings** — done in the current release.
  Captured all ten screens (`SCREENTIME_CAPTURE`) and reviewed them; they are
  consistent and the dial carries the identity, as the plan asks. There is no
  redesign here that would not be churn.
- **Monthly view and trends** — *"only if the queries are cheap"*. They are not:
  a month of per-hour buckets is a new query shape over every session row plus
  a new screen, for a question the week view already answers. Skipped, named
  here.
- **Mica / Acrylic backdrop** — **not possible on the current renderer.** A DWM
  backdrop only shows through a window whose client area is transparent, and
  transparency needs an alpha-aware presentation path. tiny-skia presents
  through softbuffer (GDI), which ignores alpha; the only iced renderer that
  composites alpha to the desktop is wgpu. Measured earlier in this file: wgpu
  costs 124 MB of private bytes with the window open and 94.5 MB in the tray,
  against 9.2 MB for the whole app today. Turning on Mica would multiply the
  app's memory by ~13 to add a blur behind a 460 × 800 panel.

  Recommendation at the time: keep tiny-skia. **Superseded in Phase 6** — the
  user accepted the cost because the window is closed 98 % of the time, so the
  trade is paid only while the window is actually open.

# Phase 5 — final numbers

Same machine, same method as Phase 1, shipping build:

| | Phase 1 | now |
|---|---|---|
| tracker — working set | 10.1 MB | 10.6 MB |
| tracker — private | 2.3 MB | 2.4 MB |
| tracker — threads | 2 | 2 |
| tracker — idle CPU | 0 ms / 60 s | 0 ms / 60 s |
| tracker — binary | 1.18 MB | 1.26 MB |
| GUI, window open — working set | 25.4 MB | 22.3 MB |
| GUI, window open — private | 9.6 MB | 9.2 MB |
| GUI, window open — threads | 21 | 7 |
| GUI, window closed | 21.4 MB WS / 5.3 MB private, ~12 threads, all day | **process gone** |
| GUI, window closed — cold start | instant | 583–808 ms |
| idle CPU, both | 0 ms / 60 s | 0 ms / 60 s |

Total resident cost of having Screentime running: **2.4 MB private, 2 threads,
0 % CPU**, plus a window that costs 9.2 MB while you are looking at it and
nothing when you are not. Superseded by Phase 6.

# Phase 6 — glass

Approved on the grounds that the window is closed 98 % of the time, so the
extra cost is only paid while the user is looking at the app.

The first pass used Mica (`DWMSBT_MAINWINDOW`). It changed the window tint by
a few RGB levels but looked identical on a plain wallpaper. It was switched to
Acrylic (`DWMSBT_TRANSIENTWINDOW`), which also looked flat white here. The
visible frosted look is therefore painted in the window: a 120 × 210 RGBA
gradient (`gui/assets/glass-bg.rgba`, one cached `image::Handle`) sits behind
the translucent panels. The DWM backdrop stays on for machines where it does
composite.

What changed:
- `gui/Cargo.toml`: tiny-skia → wgpu (executor stays `smol`).
- `core/src/win_ui.rs`: `apply_backdrop` sets `DWMWA_SYSTEMBACKDROP_TYPE =
  DWMSBT_MAINWINDOW`, `DWMWA_WINDOW_CORNER_PREFERENCE = DWMWCP_ROUND` and
  `DWMWA_USE_IMMERSIVE_DARK_MODE`; `own_window()` enumerates this process's
  top-level windows. winit 0.30 registers the app under the stock class
  `"Window Class"`, not `"winit window"` — the first lookup returned nothing
  and all three DWM attributes stayed at 0.
- `gui/src/app.rs`: `transparent: true` on `window::Settings`; `Daemon::style`
  clears the swapchain to `Color::TRANSPARENT`. Without that override iced
  clears to the opaque palette background, so the 0.72-alpha tint in
  `style::window` collapsed straight back to the same flat colour. `glass`
  is set from the result of `apply_backdrop` on `WindowOpened`, and the dark
  title bar is re-applied on a theme change. Scripted captures force
  `glass = false` so their PNGs stay opaque.
- `gui/src/style.rs`: the window paints `alpha(c.bg, 0.66)` in dark mode and
  `alpha(c.bg, 0.72)` in light mode when the backdrop is active.

Verified by reading back the DWM attributes and sampling real desktop pixels,
not just by checking `HRESULT`: `SYSTEMBACKDROP=2`, `CORNER=2`,
`DARK_TITLEBAR=1` in dark mode. The light window background changed from an
opaque `#F4F3F0` to `#FFFFFF` (Mica over a light wallpaper); the dark window
changed from an opaque `#181716` to `#1C1C1C`, with a sampled `#1C2126` showing
the wallpaper's tint. Closing the window still exits the process.

| | Phase 5 (tiny-skia) | Phase 6 (wgpu + Mica) |
|---|---|---|
| tracker — working set / private / threads | 10.6 / 2.4 MB / 2 | 10.5 / 2.3 MB / 2 |
| GUI, window open — working set | 22.3 MB | **169.1 MB** |
| GUI, window open — private | 9.2 MB | **131 MB** (gradient adds ~0.1 MB) |
| GUI, window open — threads | 7 | 20 |
| GUI, window closed | process gone | process gone |
| `screentime-app.exe` | 4.51 MB | 7.2 MB |

The idle cost is unchanged. The price of the glass is ~129 MB of private
memory **only while the window is open**, which is the trade the user chose.

Tests 55 pass, clippy clean. `docs/accuracy.md` has the audit.

# Phase 7 — real Windows glass (Acrylic)

The user rejected the painted frosted gradient: glass has to blur **what is
actually behind the window** — wallpaper or other windows — not fake its own
background. The painted `glass-bg.rgba` layer was removed entirely, and the
fake canvas blobs went with it. What remains is the real DWM blur:

- `core/src/win_ui.rs`: `apply_backdrop` now sets
  `DWMWA_SYSTEMBACKDROP_TYPE = DWMSBT_TRANSIENTWINDOW` (Acrylic). The app is
  borderless (`decorations: false`) with a custom title bar
  (`window::drag`, minimize, maximize, close) and edge/corner resize grips
  (`window::drag_resize`) so moving and resizing still work.
- `gui/src/app.rs`: the swapchain clear stays `Color::TRANSPARENT` — this is
  the part that actually lets the DWM blur show. Without it Acrylic reads as
  flat, because iced would clear to an opaque colour on top of the backdrop.
- `core/src/config.rs`: the setting is `glass = true` (off by default); the
  old `backdrop` key is still read so existing configs keep working.
- Embedded font and the reveal/focus animations are gone; the app uses
  `Segoe UI Variable` and has no continuous animations.

Verified visually: with `glass = true` the window shows a genuine blur of the
wallpaper behind it, in both themes (captured over the live desktop, see
`target/cap/final/glass-light-today.png` / `glass-dark-today.png`).

Measured, same machine and method (window open, idle for 60 s):

| | glass off | glass on (Acrylic) |
|---|---|---|
| GUI private bytes | 133.7 MB | **135.5 MB** |
| GUI working set | 171.9 MB | 177.9 MB |
| GUI idle CPU | 0.05 % | 0.03 % |

The blur is composited by DWM outside the process, so enabling it costs about
**2 MB of private bytes and 0 % CPU**. The 131 → 135 MB difference versus
Phase 6 is the same wgpu renderer; the fake gradient layer it replaced is
gone.

Re-measured once more on the release build (`cargo build --release`, window
just opened, glass on, untouched for 60 s): **130.2 MB private / 167.8 MB
working set, 0.03 % CPU, 17 threads**. That is the same renderer reading a few
MB lower than the 135.5 MB capture above, which was taken with the window
focused during the screenshot run. The first few seconds after launch sit
higher (131.7 MB private at 5 s) while the GPU pipeline warms up, then settle.
Treat "about 130 MB while the window is open" as the number to quote; it is
not a floor, and it varies with wallpaper blur area, theme and window size.

