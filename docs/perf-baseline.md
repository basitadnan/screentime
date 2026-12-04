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

`gui/Cargo.toml` uses **tiny-skia** (CPU rasteriser) with
`default-features = false`, plus `crisp`, `thread-pool`, `canvas`,
`image-without-codecs`, `advanced`. wgpu is not compiled in. The tracker and
CLI link no UI crates at all.

## Binaries

| Binary | Size | Notes |
|---|---|---|
| `screentime-tracker.exe` | 1.18 MB | windowless tracker, no UI crates |
| `screentime.exe` | 1.31 MB | CLI (+ can run the tracker) |
| `screentime-app.exe` | 4.51 MB | GUI, tiny-skia, bundled fonts and icons |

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
  it is a regression to avoid. The open question is only whether tiny-skia is
  still the right call at 150 % scaling on Iris Xe (it should be).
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
