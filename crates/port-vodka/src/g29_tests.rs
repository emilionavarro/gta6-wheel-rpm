// Modified 2026-12-19 for the independent RPM Dial fork. See NOTICE.md.
// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use wheel_core::menu;
use wheel_core::settings::Settings;
use wheel_core::shaping::{to_input, to_pad};
use wheel_core::shifter::Shifter;
use wheel_core::stall::{Stall, StallEvent, StallIn};
use wheel_core::types::{GearCommand, GearMode};

fn profile() -> Settings {
    let (s, warnings) = Settings::parse(include_str!("../../../profiles/shared-g29.ini"));
    assert!(warnings.is_empty(), "{warnings:?}");
    assert!(s.require_clutch && s.stall && !s.ffb && !s.steer_direct);
    assert_eq!(s.default_mode, GearMode::HPattern);
    s
}

#[test]
fn neutral_has_no_assisted_throttle_but_accepts_the_pedal() {
    use crate::drive::{drive_pad, Driving};
    use wheel_core::creep::{coast_triggers, Creep, CreepIn};

    let s = profile();
    // In 0.8.4 the Freewheel branch runs after drive_pad, even at rest.
    assert_eq!(coast_triggers(0.0), (0, 40));
    assert!(!s.freewheel);
    assert!(s.creep);
    let mut shifter = Shifter::new(s.default_mode);
    let mut creep = Creep::default();
    for clutch in [i16::MAX, i16::MIN] {
        for gas in [i16::MAX, 0, i16::MAX] {
            let raw = convert(0, [gas, i16::MAX, clutch], 0);
            let input = to_input(&raw, &s);
            let out = shifter.update(&input, &s);
            assert_eq!(out.command, GearCommand::Hold(0));
            creep.update(&CreepIn {
                gear: 0,
                clutch: input.clutch,
                brake: input.brake,
                speed_kmh: 0.0,
                idle_kmh: None,
                dt_s: 0.004,
            });
            assert_eq!(creep.throttle(0.0), 0.0);
            let d = drive_pad(&Driving {
                input: &input,
                s: &s,
                out: &out,
                command: out.command,
                in_car: true,
                car: None,
                matrix: Some((0.0, 0.0)),
                handbrake_held: Default::default(),
                steer: None,
                fake_real: None,
            });
            assert_eq!(d.pad.lt, 0);
            if gas == i16::MAX {
                assert_eq!(d.pad.rt, 0);
            } else {
                assert!(d.pad.rt > 0);
            }
        }
    }
}

#[test]
fn measured_gates_clutch_then_neutral() {
    let s = profile();
    let mut shifter = Shifter::new(s.default_mode);
    for (button, gear) in [
        (13, 1),
        (14, 2),
        (15, 3),
        (16, 4),
        (17, 5),
        (18, 6),
        (19, -1),
    ] {
        let mut shift = |down, lever| {
            let pedal = if down { i16::MIN } else { i16::MAX };
            let raw = convert(0, [i16::MAX, i16::MAX, pedal], lever);
            let input = to_input(&raw, &s);
            let out = shifter.update(&input, &s);
            assert_eq!(out.clutch_disengaged, down);
            assert_eq!(to_pad(&input, &s, true, out.consumed, None).buttons, 0);
            out.command
        };
        let held = 1u128 << (button - 1);
        assert_eq!(shift(false, held), GearCommand::Hold(0));
        assert_eq!(shift(true, held), GearCommand::Hold(gear));
        assert_eq!(shift(false, held), GearCommand::Hold(gear));
        assert_eq!(shift(false, 0), GearCommand::Hold(0));
    }
}

#[test]
fn steering_already_scaled_and_pedals_independent() {
    let s = profile();
    for steer in [-32767, -16000, 0, 16000, 32767] {
        for n in 0..3 {
            let mut pedals = [i16::MAX; 3];
            pedals[n] = i16::MIN;
            let inp = to_input(&convert(steer, pedals, 0), &s);
            let pad = to_pad(&inp, &s, true, 0, None);
            assert!(pad.lx.abs_diff(steer) <= 1);
            assert_eq!(
                (pad.rt > 0, pad.lt > 0, inp.clutch > 0.99),
                (n == 0, n == 1, n == 2)
            );
            assert_eq!(to_pad(&inp, &s, false, 0, None).lx, 0);
        }
    }
}

#[test]
fn menu_toggles_stalling_without_releasing_clutch_requirement() {
    let mut s = profile();
    let item = menu::item("stall").unwrap();
    assert_eq!(item.label.1, "Engine stall");
    assert_eq!(item.group.title(menu::Lang::En), "Gearbox & clutch");
    let mut engine = Stall::default();
    let mut tick = StallIn {
        gear: 1,
        clutch_in: true,
        gas: 0.0,
        brake: 0.0,
        speed_kmh: Some(0.0),
        creeping: false,
        dt_s: 0.016,
    };
    engine.update(&tick);
    tick.clutch_in = false;
    for _ in 0..60 {
        engine.update(&tick);
    }
    assert!(engine.stalled());
    for expected in [false, true] {
        let v = menu::accept_value(item.kind, menu::value(&s, "stall").unwrap()).unwrap();
        s.set("stall", &menu::ini_value(item.kind, v)).unwrap();
        assert_eq!(s.stall, expected);
        assert!(s.require_clutch);
        if !s.stall {
            assert_eq!(engine.off(), Some(StallEvent::Restart));
            assert!(!engine.stalled());
        }
    }
    tick.clutch_in = true;
    engine.update(&tick);
    tick.clutch_in = false;
    for _ in 0..60 {
        engine.update(&tick);
    }
    tick.clutch_in = true;
    tick.gas = 0.25;
    assert_eq!(engine.update(&tick), Some(StallEvent::Restart));
}

// With the verified local SDL and the launcher's mapping, drive only a
// process-local, virtual device. No hardware acquisition or motor calls.
#[test]
#[ignore = "requires G29_TEST_SDL and G29_TEST_MAP"]
fn virtual_sdl_reader() {
    use std::ffi::CString;
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::System::LibraryLoader::LoadLibraryExW;
    let dll = std::env::var_os("G29_TEST_SDL").unwrap();
    let path: Vec<_> = dll.encode_wide().chain([0]).collect();
    let mapping = CString::new(std::env::var("G29_TEST_MAP").unwrap()).unwrap();
    let cfg = profile();
    let mut shifter = Shifter::new(cfg.default_mode);
    #[repr(C)]
    struct VirtualDesc {
        version: u32,
        fields: [u16; 12],
        masks: [u32; 2],
        name: *const u8,
        unused: [usize; 11],
    }
    assert_eq!(std::mem::size_of::<VirtualDesc>(), 136);
    let desc = VirtualDesc {
        version: 136,
        fields: [2, 0, 0x046d, 0xc24f, 4, 25, 0, 1, 0, 0, 0, 0],
        masks: [0; 2],
        name: b"Logitech G29 Driving Force\0".as_ptr(),
        unused: [0; 11],
    };
    // SAFETY: absolute path to the matching SDL3. All calls below have
    // SDL 3.4.20's signatures and refer only to the returned virtual ID.
    unsafe {
        let module = LoadLibraryExW(path.as_ptr(), std::ptr::null_mut(), 0x900);
        assert!(!module.is_null());
        macro_rules! api {
            ($name:literal, $ty:ty) => {{
                let raw = GetProcAddress(module, concat!("SDL_", $name, "\0").as_ptr()).unwrap();
                std::mem::transmute::<unsafe extern "system" fn() -> isize, $ty>(raw)
            }};
        }
        api!("SetMainReady", Lock)();
        assert!(api!("Init", unsafe extern "C" fn(u32) -> bool)(0x2000));
        let id = api!(
            "AttachVirtualJoystick",
            unsafe extern "C" fn(*const VirtualDesc) -> u32
        )(&desc);
        assert_ne!(id, 0);
        assert!(api!("IsJoystickVirtual", unsafe extern "C" fn(u32) -> bool)(id));
        assert!(api!(
            "SetGamepadMapping",
            unsafe extern "C" fn(u32, *const i8) -> bool
        )(id, mapping.as_ptr()));
        let pad = api!("OpenGamepad", unsafe extern "C" fn(u32) -> Ptr)(id);
        assert!(!pad.is_null());
        let joy = api!("GetGamepadJoystick", unsafe extern "C" fn(Ptr) -> Ptr)(pad);
        let axis = api!(
            "SetJoystickVirtualAxis",
            unsafe extern "C" fn(Ptr, i32, i16) -> bool
        );
        let button = api!(
            "SetJoystickVirtualButton",
            unsafe extern "C" fn(Ptr, i32, bool) -> bool
        );
        let update = api!("UpdateGamepads", Lock);
        let mut reader = Reader::default();
        assert!(reader.poll(false).is_none());
        for n in 1..=3 {
            assert!(axis(joy, n, i16::MAX));
        }
        update();
        let parked = reader.poll(true).unwrap();
        assert_eq!(reader.id, id);
        assert_eq!(parked.buttons, 0);
        for n in 1..=3 {
            assert!(axis(joy, n, i16::MIN));
            update();
            let inp = to_input(&reader.poll(true).unwrap(), &cfg);
            assert_eq!(
                (inp.gas > 0.99, inp.brake > 0.99, inp.clutch > 0.99),
                (n == 1, n == 2, n == 3)
            );
            assert!(axis(joy, n, i16::MAX));
            update();
        }
        assert!(axis(joy, 3, i16::MIN));
        for n in 12..=18 {
            assert!(button(joy, n, true));
            update();
            let input = to_input(&reader.poll(true).unwrap(), &cfg);
            let out = shifter.update(&input, &cfg);
            assert_eq!(
                out.command,
                GearCommand::Hold(if n == 18 { -1 } else { n - 11 })
            );
            assert!(button(joy, n, false));
            update();
            let input = to_input(&reader.poll(true).unwrap(), &cfg);
            assert_eq!(shifter.update(&input, &cfg).command, GearCommand::Hold(0));
        }
        for n in 21..=23 {
            assert!(button(joy, n, true));
        }
        update();
        assert_eq!(reader.poll(true).unwrap().buttons, 0);
        api!("CloseGamepad", unsafe extern "C" fn(Ptr))(pad);
        assert!(api!(
            "DetachVirtualJoystick",
            unsafe extern "C" fn(u32) -> bool
        )(id));
        update();
        assert!(reader.poll(true).is_none());
        api!("Quit", Lock)();
    }
}
