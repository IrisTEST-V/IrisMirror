# Validation notes

[English](../README.md) · [Русский](../README.ru.md)

## 0.1.11 · Windows 11 Pro 25H2

Build 26200.10251, two 2560×1440 monitors at 125%, 60 px taskbars, secondary monitor to the left. The release executable was built with Rust 1.100.1 for x86_64-pc-windows-gnullvm. Windows CI also exercises the hosted Windows toolchain. Different toolchains can produce different executable hashes.

| Check | Observation |
| --- | --- |
| Local unit tests | 18 passed, including a 35 px expansion and scaled coordinates |
| Clock and calendar | 122 paired measurements before, during and after a calendar toggle, no overlap or hidden mirror. The bell did not change during this specific run |
| Clock and notification bell | The right edge of the mirror and the left edge of the native clock both measured −91 px, later both −126 px while the primary tray was covered. A fresh capture was unavailable as expected. The full transition was not recorded |
| Borderless viewer | A test window filled the secondary monitor without taking focus. The mirror hid in about 32 ms and returned about 25 ms after close in one run. This was a synthetic viewer, not a Telegram session |

These measurements describe one setup. Mixed DPI, other Shell languages, anti-cheat software and games were not validated. Asynchronous events can miss an individual display frame.

## Earlier baseline · 0.1.10

Physical holds on the native clock (5.64 s and 6.59 s) and the mirrored chevron (4.31 s) yielded 2,206 visibility samples without a missing chevron or an obscuring taskbar. A separate narrow strip above the source controls showed no change in 1,372 samples during four open/close sequences. This baseline predates the geometry changes. It is not a claim about every frame in 0.1.11.

## Running tests

`cargo test --locked --offline` runs the automated suite. Ignored tests run against the signed-in desktop. Run one at a time from a temporary working directory with no sensitive content on the taskbar. Use `cargo test --no-run` to locate the test executable, then pass `--ignored --nocapture --exact win::TEST_NAME`.

| Conditions | Tests |
| --- | --- |
| Running release | current_overlay, hold_probe, observe, clock_probe_live, fullscreen_probe |
| Read-only inspection | desktop_state, bars_geometry, live |
| Stop the running mirror and close Shell panels first | transitions, native_panels, tip_probe, continuity, flash_probe, lab |

Some probes open and close real system panels. The fullscreen probe briefly covers the secondary display. The hold probe expects physical mouse input. The lab test writes tray fragments as BGRA files to the working directory. The optional pointer-test build writes diagnostic messages to pointer.log. Never attach raw logs or tray captures to issues without checking their contents.
