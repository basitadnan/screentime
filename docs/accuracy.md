# Accuracy audit

Phase 3. One row per case from the plan: what the tracker does, how it is
proven, and what is left. "Test" means `cargo test` covers it; "code" means it
is handled in a path only real hardware reaches (a suspend broadcast, a locked
workstation), with the test covering the part that can be simulated.

| Case | Behaviour | Proof |
|---|---|---|
| Sleep / hibernate / shutdown | `WM_QUERYENDSESSION`, `WM_ENDSESSION` and `PBT_APMSUSPEND` all close the open session and flush **before** the machine goes away, so the session ends at suspend, not at wake. On resume the first tick sees a gap of more than one second and starts a new session instead of filling it. | code + `jitter_is_absorbed_but_real_gaps_split` |
| Sessions crossing midnight | Every tick splits the open session at the next local midnight, and the head keeps the row id so the part already on disk is updated rather than duplicated. | `session_is_split_at_midnight`, `last_second_before_midnight_is_not_split`, `jitter_fill_across_midnight_still_splits`, `idle_across_midnight_cuts_both_days` |
| Clock or time zone change | A backwards jump starts a new session rather than extending one into the past. A local midnight that moves backwards under an open session no longer splits it (see the fix below), so no time is invented or lost. Queries clip to the requested range, so days already on disk stay correct. | `clock_going_backwards_starts_a_new_session`, `a_moved_midnight_never_inverts_a_session` |
| Store / UWP apps | `ApplicationFrameHost.exe` is replaced by the pid of the child window that owns the real app, so the time lands on the app and not on the host. | code; manual test below |
| Passive use: video, lecture, slides | A window covering its whole monitor keeps the clock running and is never cut back by idle subtraction. | `fullscreen_keeps_counting_and_is_never_subtracted` |
| Passive use: audio only (music, podcast) | **Not handled.** Nothing in front, so the idle limit applies as usual and playback time is dropped. See the decision below. | — |
| Multiple monitors | `is_fullscreen` compares the window's rectangle with the monitor the window is on (`MonitorFromWindow`), so a fullscreen window on a second monitor counts. The foreground app is counted wherever it is. | code; `real_windows_are_judged_by_what_win32_reports` |
| Fullscreen games | Same path as video: an exclusive-fullscreen window covers its monitor, so it counts and is never subtracted. | same test |
| Crash recovery | Sessions are written every 30 s and on pause/lock/shutdown, so a crash loses at most half a minute. Writes are `synchronous=FULL` in WAL, so a power cut cannot corrupt the file. | `store::data_survives_reopen_and_reads_read_only` |
| Friendly names | Display name comes from the exe's version info, falling back to the file stem. Names are refreshed once per tracker start so renames and updates reach old rows. | `real_executables_get_friendly_names` |

## Fixed in this phase

`split_at_midnight` split whenever the session end was past the boundary,
without checking that the boundary was after the session start. A clock or
time-zone change that moved local midnight *backwards* under an open session
produced an empty head and a tail longer than the time actually counted — i.e.
invented screen time. The guard `boundary <= cur.start` now leaves the session
whole and lets a later tick split it correctly. Covered by
`a_moved_midnight_never_inverts_a_session`, which fails without the guard.

## Decision needed: audio-only passive use

Fullscreen already covers video, lectures, slides and games. Music or a podcast
in the background is the remaining gap: the app is not in front, no input is
arriving, so after the idle limit the time stops counting.

Handling it means asking Windows which audio sessions are playing
(`IAudioSessionManager2`, COM) once a second, and treating "something is
playing" like fullscreen. Costs, honestly:

- a COM apartment and an interface tree in the tracker, ~150 lines;
- one COM call per second, on a process that currently makes ~5 Win32 calls;
- it would count time when you left music playing and walked away — which is
  exactly the thing idle subtraction exists to prevent.

**Recommendation: leave it.** The gap only matters if you spend hours listening
to audio with the window behind something else, and the fix makes the tracker
both bigger and wrong in a new way. Fullscreen covers the case people actually
notice (a lecture or a film). If you want it anyway, say so and it becomes a
setting: "count time while audio is playing", off by default.

## Manual tests worth running once on real hardware

1. **UWP**: open Settings (a Store app), use it for a minute, check it appears
   as "Settings" and not "Application Frame Host".
2. **Suspend**: start a video, sleep the machine, wake it after a minute, and
   confirm the gap is not counted and the session before it ends at suspend.
3. **Lock**: lock the workstation (Win+L) for a minute; the time must not be
   counted and the row before the lock must be on disk within 30 s.
4. **Second monitor**: fullscreen a video on monitor 2 and leave it playing
   with no input for longer than the idle limit; it must keep counting.
