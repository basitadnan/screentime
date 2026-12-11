# Screentime

![GitHub downloads](https://img.shields.io/github/downloads/StarKnightt/screentime/total?label=github%20downloads)

See where your day goes. A small, private screen time tracker for Windows, written in Rust.

<a href="https://peerlist.io/prasen/project/screentime-for-windows">
	<picture>
		<source media="(prefers-color-scheme: dark)" srcset="docs/images/peerlist/peerlist-badge-dark.svg">
		<img src="docs/images/peerlist/peerlist-badge-light.svg" height="48" alt="Live on Peerlist Launchpad"/>
	</picture>
</a>

<a href="https://apps.microsoft.com/detail/9PBJ3RV1TPC5">
	<img src="https://get.microsoft.com/images/en-us%20dark.svg" width="200" alt="Get it from Microsoft"/>
</a>

Installs from the Microsoft Store and updates on its own.

### [Or download for Windows](https://github.com/StarKnightt/screentime/releases/latest/download/Screentime.exe)

One file, no installer, free. For 64-bit Windows 11 (see [Supported Windows versions](#supported-windows-versions)).

![Your day on a 24-hour dial](docs/images/day.jpg)

<a href="https://buymeacoffee.com/prasenx"><img src="https://raw.githubusercontent.com/StarKnightt/StarKnightt/main/assets/support/bmc-button.png" alt="Buy me a coffee" height="40"></a>&nbsp;<a href="https://github.com/sponsors/StarKnightt"><img src="https://raw.githubusercontent.com/StarKnightt/StarKnightt/main/assets/support/github-sponsor.svg" alt="Sponsor on GitHub" height="40"></a>

## Install

Two ways, same app:

- **Installer.** Download `Screentime-<version>-setup.exe` and run it. It installs for the
  current user only (no admin prompt) into `%LOCALAPPDATA%\Programs\Screentime`, adds
  Start-menu and optional desktop shortcuts, and starts the tracker at login. Uninstalling
  in Settings → Apps removes the login entry and the programs, and leaves your data in
  `%LOCALAPPDATA%\screentime` alone.
- **Portable.** Download `Screentime.exe` and put it somewhere you will keep it, for
  example a folder in Documents. Double-click it. The window opens and tracking starts.
  Screentime asks once whether to start when you sign in; it only does if you say yes, and
  you can change it any time in Settings.

The exe is not code signed, so Windows may show "Windows protected your PC". Click **More info**, then **Run anyway**. See [Windows says it's unsafe?](#windows-says-its-unsafe)

Closing the window quits the app. Tracking carries on: the tray icon belongs to
the small tracker process, not to the window. Click the icon to open the window
again, or right-click it to pause or stop.

## Features

- **Your day on a 24-hour dial.** Every app gets its own colour, taken from its icon, so you can see at a glance what filled each hour.
- **Time per app.** A ranked list with the total for today.
- **Pick an app, see exactly when.** Click an app and the dial shows only its slices.
- **Week view.** The last seven days side by side, plus your most used apps.
- **Counts only real use.** Idle time is subtracted (you choose after how long), locked screens are not counted, and pop-ups and hidden windows are ignored.
- **Smooth scrolling** with a mouse wheel or touchpad.
- **Pause** from the tray or Settings, **light and dark** themes, and **export** of every session to CSV or JSON.

![Every app, its own colour](docs/images/apps.jpg)

![Pick an app, see exactly when](docs/images/focus.jpg)

## Light on your PC

Measured on Windows 11 while tracking normal use:

| | |
|---|---|
| Memory | 2.3 MB while it runs in the background |
| Memory, window open | 130 MB (only while you are looking at it; pays for the real Windows Acrylic glass renderer) |
| CPU | ~0% |
| Threads | 2 |
| Network | none (0 connections) |

It is pure Rust and native Windows code: no browser engine and no background service.

## Privacy

Everything stays on your PC. Screentime makes no network connections at all: no account, no telemetry, no updates check.

Your data lives in one SQLite file:

```
%LOCALAPPDATA%\screentime\data.db
```

Settings are in `config.ini` in the same folder.

## What it never stores

Screentime never records window titles, web addresses (URLs), keystrokes or screenshots. For each app it stores only the app's name and the path of its exe, and for each stretch of use only a start and an end time. To notice when you are idle it asks Windows how long ago your last input was, never what it was.

Next to the database there is a small `config.ini` with your settings, and a `tracker.log` that is only written if something goes wrong (it may name an exe path).

## How it works

A small windowless tracker checks the foreground window once a second and records which app it belongs to. It only counts a window that is visible, not minimized, not hidden by Windows, and not a tool window or pop-up, and it stops counting when you are idle or the screen is locked. Sessions are written to the database every 30 seconds and when the tracker stops, so a crash loses at most half a minute.

The tracker also owns the tray icon. The window you see is a separate process that reads the same database read-only and exits the moment you close it, so nothing stays resident but the tracker. "Start at login" runs only the tracker (`Screentime.exe --tracker`), using a normal entry under `HKEY_CURRENT_USER\...\Run`. No admin rights are needed.

## Supported Windows versions

- **Windows 11, 64-bit:** tested.
- **Windows 10, 64-bit:** should work (it is the oldest version the Rust toolchain supports), but it has not been tested yet. If you try it, please open an issue either way.
- **Windows 8.1 and older, 32-bit and ARM:** not supported.

## Windows says it's unsafe?

Screentime is not code signed, because a signing certificate costs money every year. Windows SmartScreen warns about any unsigned exe it has not seen many times before, and shows "Windows protected your PC".

To run it anyway, click **More info**, then **Run anyway**. You only need to do this once.

If you want to check the file first:

- VirusTotal scan of 1.0.1: [0 of 71 engines flag it](https://www.virustotal.com/gui/file/b9e24ebd0a2b6ddcd689ed4cc826ba2a8bd71b813947e0dfaf1c5ea23804db11)
- The SHA256 hash of each release file is in the [release notes](https://github.com/StarKnightt/screentime/releases/latest). In PowerShell: `Get-FileHash .\Screentime.exe`
- Or [build it from source](#build-from-source).

## Updates

No auto-update, on purpose: Screentime never connects to the internet. Watch or star the repo to hear about new releases.

## Feedback

Found a bug? [Open an issue](https://github.com/StarKnightt/screentime/issues).

## Uninstall

1. Open Screentime, go to **Settings** and turn off **Start at login**.
2. Right-click the tray icon and choose **Stop tracking and quit**.
3. Delete `Screentime.exe`.
4. To remove your data too, delete the folder `%LOCALAPPDATA%\screentime`.

If you moved `Screentime.exe` after the first run, turn **Start at login** off and on again in Settings so it points to the new place.

## Build from source

You need [Rust](https://rustup.rs) (the toolchain version is pinned in `rust-toolchain.toml`) and the MSVC build tools.

```
git clone https://github.com/StarKnightt/screentime
cd screentime
cargo build --release
```

This builds three programs in `target\release`:

- `screentime-app.exe`: the app. This is the file released as `Screentime.exe`. It also runs the tracker when started with `--tracker`.
- `screentime-tracker.exe`: the tracker on its own. If it sits next to the app, the app uses it instead of `--tracker`.
- `screentime.exe`: a command line tool (`screentime today`, `week`, `status`, `run`, `stop`, `pause`, `resume`, `startup on|off`, `export --csv|--json`).

Run the tests with `cargo test --workspace`.

The installer is an [Inno Setup](https://jrsoftware.org/isinfo.php) script, kept out of the
Rust workspace so it costs the app nothing:

```
iscc installer\screentime.iss
```

It compresses the three binaries from `target\release` into
`dist\Screentime-<version>-setup.exe` (per-user install, no admin prompt).

Code layout:

- `core`: the tracker state machine, Win32 probes, SQLite storage, reports, export, settings and the tray icon.
- `gui`: the desktop app, built with [iced](https://iced.rs).
- `cli`: the command line tool and the standalone tracker.

## License

MIT. See [LICENSE](LICENSE). The bundled Bricolage Grotesque font is under the SIL Open Font License (`gui/assets/fonts/OFL-Bricolage.txt`).
