<p align="center"><img src="docs/irismirror.svg" width="100%" alt="IrisMirror · Windows 11 25H2 · System tray on secondary displays"></p>

<p align="center"><b>English</b> · <a href="README.ru.md">Русский</a>　|　<a href="https://github.com/IrisTEST-V/IrisMirror/releases/tag/v0.1.11">Release notes</a> · <a href="docs/TESTING.md">Test results</a> · <a href="LICENSE">MIT</a></p>

# IrisMirror

Reach hidden icons, switch keyboard layouts and open Quick Settings from a second display. IrisMirror adds the missing notification area controls beside the clock Windows already shows on that taskbar.

**Windows 11 25H2 · x64 · 373 KiB · Rust · Portable**

[**Download IrisTrayMirror.exe**](https://github.com/IrisTEST-V/IrisMirror/releases/download/v0.1.11/IrisTrayMirror.exe)　·　[Portable ZIP](https://github.com/IrisTEST-V/IrisMirror/releases/download/v0.1.11/IrisMirror-0.1.11-win-x64.zip)　·　[GitHub Packages](https://github.com/users/IrisTEST-V/packages/nuget/package/IrisMirror)　·　[SHA-256](release/SHA256SUMS)

<p align="center">
  <img src="docs/tray.png" alt="Secondary Windows 11 taskbar with IrisMirror controls to the left of the clock"><br>
  <sub>Secondary display at 125% scaling. Windows still draws the clock and notifications.</sub>
</p>

## Start in a minute

1. Connect a second display in **Extend** mode. In **Settings → Personalization → Taskbar → Taskbar behaviors**, enable **Show my taskbar on all displays**.
2. Save the EXE in a permanent folder. The filename remains `IrisTrayMirror.exe` for earlier installations. If updating, end the old process first.
3. Run it in your Windows session with the main taskbar visible. Check the space immediately to the left of the secondary clock. There is no setup wizard, console or settings window.

The binary is unsigned. Compare the output below with [the published checksum](release/SHA256SUMS) before running it.

```powershell
Get-FileHash .\IrisTrayMirror.exe -Algorithm SHA256
```

**Optional startup** · Open `shell:startup` in File Explorer and place a shortcut to the EXE there. Use just one startup method. To uninstall, end the process in Task Manager, remove your startup entry and delete the EXE.

## What happens when you click

| Control | What opens |
| --- | --- |
| Chevron | The Windows hidden icons panel |
| Language | The Windows input switcher |
| Network or sound | The same Windows Quick Settings panel |
| Other visible indicators | The original accessible action when available. External windows can open on their usual display |
| Clock and notifications | Windows handles these directly on the secondary taskbar |

## How it works

1. **Find the space.** Win32 enumerates taskbars and monitors. UI Automation measures the clock and accessible buttons. IrisMirror skips a secondary layout that already exposes tray controls.
2. **Draw the icons.** The app samples only the relevant strip of the main taskbar, removes its background and draws a layered window owned by the secondary bar. Hover, press, tooltips and chevron animation are local. The standard build keeps pixels in memory.
3. **Open the Windows panel.** On release, the app verifies the original button and invokes it through UI Automation. It checks the Shell window class, process and coordinates before requesting relocation to the clicked display.
4. **Adapt to changes.** Clock placement updates separately from pixel capture. A foreground change triggers a fullscreen check, with additional checks for borderless viewers that have no focus.

Windows shares its flyouts across monitors. The original panel can briefly appear on the main screen before moving. IrisMirror uses out-of-process window events, does not patch Explorer and installs no input hooks or drivers. See [the implementation guide](docs/ARCHITECTURE.md).

## Compatibility and limitations

- Tested on two 2560×1440 displays at 125%, including a secondary display left of the primary. Controls are recognized primarily on Russian and English systems. Shell updates may change their names or layout.
- If the main tray is covered at launch, expose it briefly. During use the last valid image may persist until the tray is visible again. Fullscreen windows on the target display temporarily hide the mirror.
- A click can dismiss the language switcher before reaching another control. Right-click menus and icon dragging are unsupported. Mixed DPI, games and anti-cheat compatibility are unverified.
- GitHub Packages carries the same EXE in the **IrisMirror** NuGet archive under `tools/win-x64/`. Use the direct download above for a regular desktop installation.

## Build and contribute

With stable Rust and the Windows linker for your target, run from the project root

```powershell
cargo test --locked --offline
cargo build --release --locked --offline
Copy-Item .\target\release\iris_tray_mirror.exe .\IrisTrayMirror.exe
```

There are no third-party Rust crates. [Desktop tests](docs/TESTING.md) are opt-in and some open real Shell panels. Review them before use.

[Report a bug](https://github.com/IrisTEST-V/IrisMirror/issues/new) with your Windows build, language, display arrangement, scaling and reproduction steps. Crop screenshots to the tray and remove personal information. Contributions are welcome under the [MIT license](LICENSE).
