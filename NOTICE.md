# Modification notice

RPM Dial for gta6-wheel is an independent, modified source release dated **December 19, 2026**.
It is based on **[kipavy/gta6-wheel v0.8.4](https://github.com/kipavy/gta6-wheel/releases/tag/v0.8.4)**,
revision [a22a4a4](https://github.com/kipavy/gta6-wheel/tree/a22a4a4f74aa387b8ea792d434ce59cd565a3436).
The upstream authors retain their rights. The upstream project has no responsibility for these modifications.

The fork adds an original round instrument, two opacity settings, paced sampling, overlay timing diagnostics and tests. It also adds an optional shared SDL3 reader and an example G29 profile. DirectInput remains the default. The version suffix identifies this fork. This source package omits upstream development notes, automation and marketing images. The two gauge illustrations are rendered with simulated telemetry.

This work is free software under the **GNU General Public License, version 3 or any later version** (`GPL-3.0-or-later`). It comes without warranty. See [LICENSE](LICENSE) for the full terms. No license to the game, the runtime, or their branding is granted here. All third-party names belong to their respective owners.

## Changed or added build inputs

- Cargo.lock
- Cargo.toml
- crates/port-vodka/Cargo.toml
- crates/port-vodka/src/g29.rs
- crates/port-vodka/src/g29_tests.rs
- crates/port-vodka/src/hud.rs
- crates/port-vodka/src/lib.rs
- crates/port-vodka/src/overlay.rs
- crates/port-vodka/src/refresh.rs
- crates/port-vodka/src/runtime.rs
- crates/port-vodka/src/tach.rs
- crates/port-vodka/src/tach_tests.rs
- crates/wheel-core/src/hud.rs
- crates/wheel-core/src/menu.rs
- crates/wheel-core/src/settings.rs
- dist/README.md
- profiles/shared-g29.ini

## Original project credits

- [Manual-6](https://github.com/jackonick/Manual-6) by jackonick: gearbox hook and game research (GPL-3.0).
- [wheel-support](https://github.com/ChuangHoward902/wheel-support) by ChuangHoward902: DirectInput force feedback (GPL-3.0).
- [VODKA](https://github.com/skuza-oss/vodka) and the VIctory family of runtimes; seat detection ported from VODKA (GPL-3.0).
- ikt, *Manual Transmission & Steering Wheel Support* for GTA V, as the model for force feedback.
- [Wheel Bridge](https://github.com/maruyamajin/wheel-bridge) by maruyamajin (GPL-3.0): inspiration for several features (safety, effects, presets, HUD) and the MOZA shift-light protocol.
- [WheelFFB](https://github.com/gorys4121/Larp-FFB-mod) by gorys4121: inspiration for several features (ABS pulse, driving assists, clutch bite point, HUD).
