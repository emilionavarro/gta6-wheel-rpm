// Modified 2026-12-19 for the independent RPM Dial fork. See NOTICE.md.
// SPDX-License-Identifier: GPL-3.0-or-later
//! Timing and opacity for the shifter's existing Windows overlay.
use std::time::{Duration, Instant};
use wheel_core::{
    hud::{HudFrame, HUD_HZ},
    log,
};

#[derive(Default)]
pub(super) struct Cadence {
    // Units are milliseconds multiplied by the requested refresh rate.
    // An exact frame is 1000 units even when the step is fractional in ms.
    due_at: u64,
}

impl Cadence {
    pub(super) fn due(&mut self, now_ms: u64) -> bool {
        let now = now_ms.saturating_mul(HUD_HZ);
        if now < self.due_at {
            return false;
        }
        // Carry tick rounding forward. After a stall start fresh, never burst.
        if self.due_at == 0 || now - self.due_at > 500 {
            self.due_at = now;
        }
        self.due_at = self.due_at.saturating_add(1000);
        true
    }
}

/// Keep the numeric RPM, shift warning and pedal inputs immediate. For a slow
/// engine feed split a small needle step over two paints. No prediction.
#[derive(Default)]
pub(super) struct Needle {
    last: Option<(u32, u32, u64)>,
    gear: String,
}

impl Needle {
    pub(super) fn sample(&mut self, f: &HudFrame, now: u64) -> Option<u32> {
        let Some((rpm, limit)) = f.tach.filter(|&(_, limit)| limit != 0) else {
            self.last = None;
            return None;
        };
        let changed_gear = self.gear != f.gear;
        if changed_gear {
            self.gear.clone_from(&f.gear);
        }
        let old = self.last;
        if let Some((previous, top, _)) = old {
            if !changed_gear && previous == rpm && top == limit {
                return None;
            }
        }
        self.last = Some((rpm, limit, now));
        let (previous, top, time) = old?;
        let delta = previous.abs_diff(rpm);
        if top != limit
            || changed_gear
            || f.shift
            || previous >= limit
            || !(24..=80).contains(&now.saturating_sub(time))
            || !(25..=limit / 10).contains(&delta)
        {
            return None;
        }
        Some((previous + rpm * 3 + 2) / 4)
    }
}

pub(super) fn shade(value: u32, percent: u8) -> u32 {
    (value * u32::from(percent.min(100)) + 50) / 100
}

pub(super) fn alpha(percent: u8) -> u8 {
    shade(255, percent) as u8
}

/// Measure actual successful layered-window submissions while visible.
/// Equal frames are intentionally skipped, so this is not monitor FPS.
#[derive(Default)]
pub(super) struct Stats {
    start: Option<Instant>,
    paints: u32,
    changes: u32,
    last: Option<(u32, u32)>,
    cost: Duration,
}

impl Stats {
    pub(super) fn painted(&mut self, started: Instant, frame: &HudFrame) {
        let now = Instant::now();
        let span = now.duration_since(*self.start.get_or_insert(started));
        self.paints += 1;
        self.cost += now.duration_since(started);
        if self.last != frame.tach {
            self.changes += 1;
            self.last = frame.tach;
        }
        if span >= Duration::from_secs(10) {
            let seconds = span.as_secs_f64();
            log::line(format!(
                "hud: {:.1} paints/s, {:.1} RPM changes/s, {:.2} ms/paint over {:.1}s ({} Hz target, unchanged frames skipped)",
                f64::from(self.paints) / seconds,
                f64::from(self.changes) / seconds,
                1000.0 * self.cost.as_secs_f64() / f64::from(self.paints),
                seconds, HUD_HZ
            ));
            self.start = Some(now);
            self.paints = 0;
            self.changes = 0;
            self.cost = Duration::ZERO;
        }
    }
}
