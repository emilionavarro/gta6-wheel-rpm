// Modified 2026-12-19 for the independent RPM Dial fork. See NOTICE.md.
// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use wheel_core::{
    hud::{Hud, HudIn},
    menu,
    settings::Settings,
};

#[test]
fn sixty_hz_on_four_ms_ticks_and_no_burst_after_a_pause() {
    let mut clock = refresh::Cadence::default();
    let ticks: Vec<_> = (0..60_000).step_by(4).filter(|&ms| clock.due(ms)).collect();
    let mut old_due = 0;
    let old = (0..60_000)
        .step_by(4)
        .filter(|&ms| {
            if ms < old_due {
                return false;
            }
            old_due = ms + 33;
            true
        })
        .count();
    eprintln!(
        "Simulated 60 s on 4 ms ticks: {old} previous samples, {} current",
        ticks.len()
    );
    assert_eq!(ticks.len(), 3600);
    assert!(ticks.windows(2).all(|p| [16, 20].contains(&(p[1] - p[0]))));
    assert!(clock.due(100_000));
    assert!(!clock.due(100_004));
    assert!(clock.due(100_020));
}

#[test]
fn slow_rpm_feed_moves_immediately_and_reaches_reading_next_tick() {
    let mut needle = refresh::Needle::default();
    let mut observe = |gear, rpm, time| {
        let f = frame(Some(gear), rpm, 7000, 50.0, 0.3);
        let n = needle.sample(&f, time).unwrap_or(rpm);
        assert_eq!(f.tach, Some((rpm, 7000)));
        n
    };
    assert_eq!(observe(3, 3000, 0), 3000);
    assert_eq!(observe(3, 3200, 36), 3150);
    assert_eq!(observe(3, 3200, 52), 3200);
    assert_eq!(observe(3, 3000, 68), 3050);
    assert_eq!(observe(4, 2700, 104), 2700);
    assert_eq!(observe(4, 6300, 140), 6300);
    assert_eq!(observe(4, 6500, 176), 6500);
    assert_eq!(observe(4, 6000, 1000), 6000);
    assert_eq!(observe(4, 6100, 1016), 6100);
}

#[test]
fn opacity_is_live_round_trips_and_preserves_the_driving_profile() {
    let mut ini = include_bytes!("../../../profiles/shared-g29.ini").to_vec();
    for (key, target) in [("hud_background", 40), ("hud_opacity", 85)] {
        let (s, w) = Settings::parse(std::str::from_utf8(&ini).unwrap());
        assert!(w.is_empty());
        let it = menu::item(key).unwrap();
        assert_eq!(it.group.title(menu::Lang::En), "HUD & LEDs");
        let mut val = menu::value(&s, key).unwrap();
        assert_eq!(menu::ini_value(it.kind, val), "100");
        for _ in 0..(100 - target) / 5 {
            val = menu::step_value(it.kind, val, -1);
        }
        let v = menu::ini_value(it.kind, val);
        assert_eq!(v, target.to_string());
        ini = wheel_core::settings::ini_set(&ini, key, &v);
    }
    let (mut s, w) = Settings::parse(std::str::from_utf8(&ini).unwrap());
    assert!(
        w.is_empty()
            && s.hud
            && s.hud_dial
            && s.hud_mph
            && !s.freewheel
            && s.require_clutch
            && s.stall
    );
    assert_eq!((s.hud_background, s.hud_opacity), (40, 85));
    assert!(s.set("hud_opacity", "101").is_err());
    assert!(s.set("hud_background", "-1").is_err());
    assert_eq!([0, 50, 100].map(refresh::alpha), [0, 128, 255]);
}

#[test]
fn backing_alpha_can_be_removed_without_dimming_text_or_changing_inputs() {
    let mut painter = Painter::default();
    let mut f = frame(Some(3), 4200, 7000, 64.0, 0.68);
    let mut at = |pct| {
        f.background = pct;
        assert!(painter.compose(&f, 1.0, 264, 264));
        painter.surface.as_mut().unwrap().pixels().to_vec()
    };
    let original = at(100);
    let bare = at(0);
    let half = at(50);
    assert!(original == at(100));
    let blank = 120 * 264 + 93;
    assert!(original[blank] >> 24 > 180);
    assert_eq!(bare[blank], 0);
    assert_eq!(half[blank] >> 24, (1 + (original[blank] >> 24)) / 2);
    assert!(
        bare.iter()
            .zip(original.iter())
            .filter(|(x, y)| *x == *y && **x >> 24 == 255)
            .count()
            > 500
    );
}

#[test]
fn scale_covers_each_car_and_invalid_readings_do_not_invent_data() {
    assert_eq!(reading(f32::NAN, 8000.0), (0, 0));
    assert_eq!(reading(3100.0, f32::INFINITY), (0, 0));
    assert_eq!(reading(-1.0, 5800.0), (0, 5800));
    assert_eq!(reading(3795.49, 6250.0), (3795, 6250));
    for top in [
        1200, 3500, 6000, 6750, 9000, 10500, 11000, 16000, 24000, 40000,
    ] {
        let end = scale_end(top);
        assert!(end > top);
        assert_eq!(end % division(end), 0);
        assert!(angle(0.0) < angle(top as f32 / end as f32));
        assert_eq!(angle(2.0), angle(1.0));
    }
}

#[test]
fn hud_menu_toggle_is_live_and_only_changes_layout() {
    let (mut s, w) = Settings::parse(include_str!("../../../profiles/shared-g29.ini"));
    assert!(w.is_empty() && s.hud && s.hud_dial && !s.freewheel);
    let it = menu::item("hud_dial").unwrap();
    assert_eq!(it.group.title(menu::Lang::En), "HUD & LEDs");
    assert_eq!(it.label.1, "RPM dial");
    for expected in [false, true] {
        let val = menu::accept_value(it.kind, menu::value(&s, it.key).unwrap()).unwrap();
        s.set(it.key, &menu::ini_value(it.kind, val)).unwrap();
        assert_eq!(s.hud_dial, expected);
        assert!(s.hud && s.hud_mph && s.stall && s.require_clutch && !s.freewheel);
    }
}

fn frame(gear: Option<i32>, rpm: u32, limit: u32, speed: f32, gas: f32) -> HudFrame {
    let mut f = Hud::default().update(
        &HudIn {
            gear,
            rpm: rpm as f32,
            top_rpm: limit as f32,
            speed_kmh: Some(speed * 1.609344),
            gas,
            clutch: if gear == Some(0) { 1.0 } else { 0.0 },
            ..Default::default()
        },
        true,
    );
    f.tach = Some((rpm, limit));
    f
}

#[test]
fn draws_dial_and_classic_offscreen() {
    let out = std::env::var_os("G29_HUD_PREVIEW").map(std::path::PathBuf::from);
    let cases = [
        ("cruise", frame(Some(3), 4270, 7000, 64.0, 0.68)),
        ("shift", frame(Some(4), 7050, 7500, 115.0, 1.0)),
        (
            "light",
            HudFrame {
                background: 40,
                ..frame(Some(3), 4270, 7000, 64.0, 0.68)
            },
        ),
        (
            "clear",
            HudFrame {
                background: 0,
                ..frame(Some(3), 4270, 7000, 64.0, 0.68)
            },
        ),
        ("idle", frame(Some(0), 750, 6000, 0.0, 0.0)),
        ("reverse", frame(Some(-1), 1320, 4500, 4.0, 0.2)),
        ("no_data", frame(None, 0, 0, 30.0, 0.45)),
        (
            "classic",
            HudFrame {
                tach: None,
                ..frame(Some(3), 4270, 7000, 64.0, 0.68)
            },
        ),
    ];
    assert!(!cases[0].1.shift && cases[1].1.shift);
    let mut painter = Painter::default();
    for k in [0.66667f32, 1.0, 1.33333, 1.5, 2.0] {
        for (name, f) in &cases {
            let (width, height) = if f.tach.is_some() {
                (SIDE, SIDE)
            } else {
                (380.0, 206.0)
            };
            let w = (width * k).round() as i32;
            let h = (height * k).round() as i32;
            assert!(painter.compose(f, k, w, h));
            let image = painter.surface.as_mut().unwrap().pixels().to_vec();
            assert_eq!(image[0], 0);
            if f.background == 100 {
                assert!(image[image.len() / 2 + w as usize / 2] >> 24 > 115);
            } else {
                assert!(image.iter().filter(|px| **px >> 24 > 235).count() > 100);
            }
            assert!(image
                .iter()
                .all(|v| [0, 8, 16].iter().all(|n| ((v >> n) & 255) <= v >> 24)));
            assert!(painter.compose(f, k, w, h));
            assert!(
                image == painter.surface.as_mut().unwrap().pixels(),
                "Unstable redraw for {name}"
            );
            if let Some(dir) = out.as_ref() {
                let raw: Vec<u8> = image.iter().flat_map(|v| v.to_le_bytes()).collect();
                std::fs::write(dir.join(format!("{name}-{w}-{h}.bgra")), raw).unwrap();
            }
        }
    }
}

#[test]
fn render_a_moving_dial_at_1440p_offscreen() {
    let mut painter = Painter::default();
    let mut f = frame(Some(3), 1350, 7000, 64.0, 0.68);
    f.background = 40;
    assert!(painter.compose(&f, 4.0 / 3.0, 352, 352));
    let mut times = Vec::new();
    for i in 0..240 {
        let rpm = 1350 + i * 23;
        f.tach = Some((rpm, 7000));
        f.shift = rpm >= 6440;
        let start = std::time::Instant::now();
        assert!(painter.compose(&f, 4.0 / 3.0, 352, 352));
        times.push(start.elapsed().as_micros());
    }
    times.sort();
    eprintln!(
        "Offscreen 1440p, 240 changing frames: median {} us, p95 {} us",
        times[119], times[227]
    );
}
