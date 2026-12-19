# RPM Dial for gta6-wheel

An optional tachometer for the [gta6-wheel](https://github.com/kipavy/gta6-wheel) driving overlay. Read the current gear, engine speed and road speed at a glance. Three bars track clutch, brake and accelerator from left to right.

![Cruising in third at 4270 RPM](docs/cruise.png) ![Fourth gear near redline with the shift light on](docs/shift.png)

These previews use simulated inputs. The dial reads the current car's engine speed and redline. **SHIFT** appears at 92% of redline. When engine data is unavailable, the scale and needle disappear. The original bars remain available.

This is **0.8.4-rpm.1**, an independent source fork of [kipavy’s v0.8.4](https://github.com/kipavy/gta6-wheel/releases/tag/v0.8.4). It targets Windows x64 and the upstream story-mode environment for game build 1.0.2.1. You need your own game and a compatible runtime. The archive contains source, documentation and two rendered previews. It includes no game files or prebuilt executables.

## Build

Use Rust for x86_64-pc-windows-msvc with Visual Studio C++ Build Tools and a Windows SDK. From the directory containing Cargo.toml, run the following in PowerShell. Cargo downloads the locked dependencies on the first build.

```powershell
cargo test --locked --workspace -- --test-threads=1
cargo build --locked --release -p port-vodka
```

The default build keeps the upstream DirectInput reader, including normal wheel support. The result is `target\release\gta6_wheel.dll`. The optional G29 build below writes to a different target directory.

## Try the dial

1. Save and exit the game and launcher. Back up your saves and any existing `gta6_wheel.dll` and `gta6_wheel.ini` outside the runtime's mods directory.
2. Put one copy of the built DLL in the runtime's `mods` folder. Keep your existing wheel configuration. Avoid loading two versions of the plugin together. Keep the wheel clear during startup and calibration.
3. In story mode open **Home → HUD & LEDs**, turn on **Driving HUD** and **RPM dial**, then close the menu. Drive a car with the game in focus. The HUD stays hidden on foot and while the menu is open.
4. For an unobtrusive display, try **HUD background** at 40% with **HUD opacity** at 100%. Adjust with the arrow keys during play. Turn off **RPM dial** to get the original layout with wheel force and G-meter.

| Menu control | INI key | Effect |
| --- | --- | --- |
| Driving HUD | `hud` | Master switch. Off on a fresh default profile. |
| RPM dial | `hud_dial` | 1 selects the dial, 0 restores the original bars. |
| HUD background | `hud_background` | Fades the backing from 100% to 0% while keeping the markings bright. |
| HUD opacity | `hud_opacity` | Fades the entire overlay. At 0% use Home to bring it back. |
| Speed in mph | `hud_mph` | 1 selects mph, 0 selects km/h. |

Both opacity settings start at 100% and move in 5% steps. The overlay targets 60 samples per second and skips identical frames. During driving, the `hud:` entries in `gta6_wheel.log` report Windows overlay submissions, changes in reported RPM and time per paint. These rates can differ from game FPS. Small needle movements on a slower feed can span two updates. Gear, shift warning, pedal indicators and numeric RPM use the most recent sample.

## Optional shared G29 input

Use this variant only when the host already has a Logitech G29 open as a mapped SDL3 gamepad. It replaces the primary DirectInput reader. It borrows that handle and leaves motor effects to the host. This variant does not provide a driver, configure the host mapping or generate centering force. If the expected SDL device is missing, wheel input will be unavailable. Use the default build for other setups.

```powershell
cargo test --locked -p port-vodka --features shared-g29 -- --test-threads=1
cargo build --locked --release -p port-vodka --features shared-g29 --target-dir target/shared
```

The optional DLL is `target\shared\release\gta6_wheel.dll`. Compare [the example profile](profiles/shared-g29.ini) with your own settings. For a new, compatible setup, copy the example alongside the DLL as `gta6_wheel.ini`. This switches to H-pattern shifting, requires the clutch, enables stalling and disables Freewheel. Check the neutral position and each pedal before driving.

The supported USB ID is `046D:C24F`. The mapping expects scaled steering on SDL gamepad left X, inverted raw axes 1–3 for throttle, brake and clutch, and zero-based buttons 12–17 for forward gears and 18 for reverse. The example passes the host steering range through unchanged. Devices and mappings can vary.

## Restore and report issues

Exit the game and launcher before removing the fork. Restore the original DLL and INI together or remove the added pair if starting from a fresh install. Changes to the HUD do not require deleting saves or rebuilding the runtime.

For reports, include the fork version, feature choice, wheel model, display size, game and runtime versions, and a short description of what happened. Redact account names and paths. Avoid uploading saves, full logs, dumps or game content.

See the [settings reference](dist/README.md) and [modification notice and credits](NOTICE.md). Released under [GPL-3.0-or-later](LICENSE), without warranty.
