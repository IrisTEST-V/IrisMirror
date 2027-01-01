# Inside IrisMirror

[English](../README.md) · [Русский](../README.ru.md) · [Tests](TESTING.md)

## Two paths through the taskbar

```text
Main taskbar ── UI Automation + cropped GDI pixels ──► last usable frame
                                                           │
Secondary clock ── measured right edge ────────────────────►│
                                                           ▼
                                               Local layered window
                                                           │ click
                                                           ▼
Original button ◄── verify process, identity and bounds ────┘
       │
       └── Shell flyout ── verify and request move ──► clicked display
```

**Reading.** The worker reads accessible button geometry and labels outside the window thread. It samples only the relevant part of the taskbar and removes per-column background color. The last valid frame remains available during a flyout or an invalid read. Secondary monitors can have negative desktop coordinates. Their own clocks and notification controls stay outside the drawing bounds.

**Positioning.** A wider primary notification area can signal that a bell has appeared. Until a fresh secondary measurement is available, the mirror reserves the increase scaled by the taskbar heights. A smaller area only frees space after remeasurement. The secondary clock can move even while a fullscreen window prevents capturing the main display. A temporary gap is possible if another icon caused the change.

**Visibility.** The overlay is an owned, non-activating layered popup. It checks which window occupies the tray before correcting the order relative to its owner. A foreground event and a fallback timer check fullscreen coverage. Two hit tests detect a borderless viewer without reading its contents. Window coverage is a heuristic. Shell transitions and overlays can still affect it.

**Click handling.** A worker resolves the original UI Automation element again and invokes its supported action. The mirror verifies the process, window class and work area of the resulting flyout. It uses [SetWindowPos](https://learn.microsoft.com/windows/win32/api/winuser/nf-winuser-setwindowpos) to request a move, then checks the result. The input switcher's dismiss layer is left to Windows. Other app windows are not moved.

**Events.** [Out-of-context WinEvents](https://learn.microsoft.com/windows/win32/api/winuser/nf-winuser-setwineventhook) arrive asynchronously. The program can suppress a newly created source tooltip if the owner or thread, timing and geometry identify it, with a UI Automation fallback. A visible first frame on the source monitor is still possible. Shell class names are implementation details that may change with Windows updates.

## Source map

| File | Responsibility |
| --- | --- |
| [main.rs](../src/main.rs) | Win32 ABI, UI Automation, DPI and message loop |
| [source.rs](../src/source.rs) | Button discovery, pixel extraction and frame publication |
| [geometry.rs](../src/geometry.rs) | Independent clock edges and desktop event notifications |
| [paint.rs](../src/paint.rs) | Input states, layered drawing, tooltip and arrow animation |
| [actions.rs](../src/actions.rs) | Validated invocation and placement of supported panels |
| [events.rs](../src/events.rs) | Temporary window observers and bounded waits |
| [tests.rs](../src/tests.rs) | Unit tests and optional desktop probes |
| [pointer.rs](../src/pointer.rs) | Optional diagnostics enabled by the pointer-test feature |

The release has no telemetry, updater or startup registration. It uses Win32 UI Automation and capture APIs in the current desktop session. Diagnostic builds and explicit desktop tests have different data handling. See [testing notes](TESTING.md) before running them.
