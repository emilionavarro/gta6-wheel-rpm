// Modified 2026-12-19 for the independent RPM Dial fork. See NOTICE.md.
// SPDX-License-Identifier: GPL-3.0-or-later
//! Original compact tachometer for the existing, click-through driving HUD.
//! All drawing is on the HUD thread. Cache the face, tick marks and numerals.
use super::{refresh, Canvas, GdiFlush, HudFrame, Painter, HFONT};
use std::f32::consts::TAU;

pub(super) const SIDE: f32 = 264.0;
const MID: f32 = SIDE * 0.5;
const START: f32 = 139.0 * TAU / 360.0;
const SWEEP: f32 = 262.0 * TAU / 360.0;
const ICE: u32 = 0xF5FBFF;
const MUTED: u32 = 0xB8CBD2;
const SEA: u32 = 0x37F3D5;
const HOT: u32 = 0xFF4661;
const VERMILION: u32 = 0xFF6739;

/// Preserve measured engine speeds. Never infer RPM from vehicle speed.
pub(super) fn reading(rpm: f32, limit: f32) -> (u32, u32) {
    if !rpm.is_finite() || !limit.is_finite() || !(500.0..=40_000.0).contains(&limit) {
        return (0, 0);
    }
    (
        rpm.max(0.0).min(99999.0).round() as u32,
        limit.round() as u32,
    )
}

fn division(ceiling: u32) -> u32 {
    match ceiling {
        0..=11000 => 1000,
        11001..=24000 => 2000,
        _ => 5000,
    }
}

fn scale_end(limit: u32) -> u32 {
    // A whole-division scale with some room beyond the actual redline.
    let step = division(limit + 250);
    (limit + 250).div_ceil(step).max(4) * step
}

fn angle(part: f32) -> f32 {
    START + SWEEP * part.clamp(0.0, 1.0)
}

fn point(k: f32, a: f32, r: f32) -> (f32, f32) {
    let (sn, cs) = a.sin_cos();
    (k * (MID + r * cs), k * (MID + r * sn))
}

fn polar_stroke(
    c: &mut Canvas<'_>,
    k: f32,
    a: f32,
    radii: (f32, f32),
    widths: (f32, f32),
    color: u32,
    opacity: u32,
) {
    let (x, y) = point(k, a, radii.0);
    let (u, v) = point(k, a, radii.1);
    let (dx, dy) = (u - x, v - y);
    let inv = 1.0 / (dx * dx + dy * dy).max(0.001);
    let ext = widths.0.max(widths.1) * k * 0.5 + 1.0;
    for j in ((y.min(v) - ext).floor() as i32).max(0)..((y.max(v) + ext).ceil() as i32).min(c.h) {
        for i in ((x.min(u) - ext).floor() as i32).max(0)..((x.max(u) + ext).ceil() as i32).min(c.w)
        {
            let (rx, ry) = (i as f32 + 0.5 - x, j as f32 + 0.5 - y);
            let t = ((rx * dx + ry * dy) * inv).clamp(0.0, 1.0);
            let width = (widths.0 + t * (widths.1 - widths.0)) * k * 0.5;
            let d2 = (rx - t * dx).powi(2) + (ry - t * dy).powi(2);
            if d2 < (width + 0.5).powi(2) {
                let a = (width + 0.5 - d2.sqrt()).min(1.0) * opacity as f32;
                c.blend(i, j, color, a.round() as u32);
            }
        }
    }
}

#[derive(Default)]
pub(super) struct Face {
    size: i32,
    limit: u32,
    background: u8,
    pixels: Vec<u32>,
    track: Vec<(i32, i32, u16, u8)>,
}

fn rect(k: f32, x: f32, y: f32, width: f32, height: f32) -> (i32, i32, i32, i32) {
    let p = |v: f32| (v * k).round() as i32;
    (
        p(x - width * 0.5),
        p(y - height * 0.5),
        p(width).max(1),
        p(height).max(1),
    )
}

impl Painter {
    fn dial_face(&mut self, fonts: [HFONT; 8], w: i32, limit: u32, background: u8) {
        if self
            .face
            .as_ref()
            .is_some_and(|old| old.size == w && old.limit == limit && old.background == background)
        {
            return;
        }
        let k = w as f32 / SIDE;
        let end = scale_end(limit);
        let red_at = limit as f32 / end as f32;
        let step = division(end);
        let Some(sf) = self.surface.as_mut() else {
            return;
        };
        let mut face = Face {
            size: w,
            limit,
            background,
            ..Default::default()
        };
        let mut c = Canvas {
            px: sf.pixels(),
            w,
            h: w,
        };
        c.px.fill(0);
        for y in 0..w {
            for x in 0..w {
                let (dx, dy) = ((x as f32 + 0.5) / k - MID, (y as f32 + 0.5) / k - MID);
                let r = (dx * dx + dy * dy).sqrt();
                if r > 131.5 {
                    continue;
                }
                let cov = |edge: f32| ((edge * k + 0.5).clamp(0.0, 1.0) * 255.0).round() as u32;
                let ring = |radius: f32, half: f32| cov(half - (r - radius).abs());
                let falloff = ((131.5 - r) * 0.20).clamp(0.0, 1.0);
                c.blend(x, y, 0x02070D, (falloff * falloff * 92.0) as u32);
                let light = ((124.0 - dy - dx * 0.30) / 255.0).clamp(0.0, 1.0);
                let shine = (light.powi(2) * 18.0) as u32;
                c.blend(x, y, 0x07101B + shine * 0x010101, cov(125.5) * 189 / 255);
                c.blend(
                    x,
                    y,
                    0xC2E0E6,
                    ring(125.0, 0.52) * (42 + (light * 55.0) as u32) / 255,
                );
                c.blend(x, y, 0x040913, cov(58.0) * 128 / 255);
                c.blend(x, y, 0xCAE5EF, ring(58.0, 0.49) * 48 / 255);
                // Fade the assembled, premultiplied face exactly once before
                // adding the scale, text, needle, LEDs or pedal bars.
                if background < 100 {
                    let idx = (y * w + x) as usize;
                    let px = c.px[idx]
                        .to_le_bytes()
                        .map(|v| refresh::shade(u32::from(v), background) as u8);
                    c.px[idx] = u32::from_le_bytes(px);
                }
                if !(95.0..=122.0).contains(&r) {
                    continue;
                }
                let t = (dy.atan2(dx) - START).rem_euclid(TAU) / SWEEP;
                if t > 1.0 {
                    continue;
                }
                let high = limit != 0 && t >= red_at;
                if high {
                    c.blend(x, y, HOT, ring(111.0, 10.0) * 68 / 255);
                }
                let a = ring(117.0, 2.75);
                if a > 0 {
                    c.blend(
                        x,
                        y,
                        if high { HOT } else { 0xCCEBED },
                        a * if high { 238 } else { 43 } / 255,
                    );
                    if !high && limit != 0 {
                        face.track
                            .push((x, y, (t * 65535.0).round() as u16, a as u8));
                    }
                }
            }
        }
        if limit != 0 {
            for tick in 0..=end / (step / 5) {
                let v = tick * (step / 5);
                let major = tick % 5 == 0;
                let (from, width, opacity) = if major {
                    (100.0, 2.4, 250)
                } else {
                    (106.0, 1.05, 160)
                };
                polar_stroke(
                    &mut c,
                    k,
                    angle(v as f32 / end as f32),
                    (from, 110.6),
                    (width, width),
                    if v >= limit { 0xFF94A7 } else { ICE },
                    opacity,
                );
            }
            for v in (0..=end).step_by(step as usize) {
                let (x, y) = point(1.0, angle(v as f32 / end as f32), 86.0);
                self.text(
                    &(v / 1000).to_string(),
                    fonts[5],
                    if v >= limit { 0xFF7488 } else { ICE },
                    rect(k, x, y, 32.0, 23.0),
                );
            }
            self.text("×1000", fonts[6], MUTED, rect(k, MID, 66.0, 72.0, 16.0));
        }
        if let Some(sf) = self.surface.as_mut() {
            face.pixels = sf.pixels().to_vec();
        }
        self.face = Some(face);
    }

    pub(super) fn draw_tach(
        &mut self,
        f: &HudFrame,
        rpm: u32,
        limit: u32,
        fonts: [HFONT; 8],
        w: i32,
    ) {
        // SAFETY: drain the scratch DC before writing this memory surface.
        unsafe { GdiFlush() };
        self.dial_face(fonts, w, limit, f.background);
        let (Some(sf), Some(face)) = (self.surface.as_mut(), self.face.as_ref()) else {
            return;
        };
        let mut c = Canvas {
            px: sf.pixels(),
            w,
            h: w,
        };
        c.px.copy_from_slice(&face.pixels);
        let k = w as f32 / SIDE;
        let part = (f.needle.unwrap_or(rpm) as f32 / scale_end(limit) as f32).min(1.0);
        let shift = f.shift && limit > 0;
        let color = if shift { HOT } else { SEA };
        if limit > 0 {
            let stop = (part * 65535.0).round() as u16;
            for &(x, y, at, a) in &face.track {
                if at <= stop {
                    c.blend(x, y, color, u32::from(a));
                }
            }
            let a = angle(part);
            // Ride just outside the numerals so all markings remain legible.
            polar_stroke(&mut c, k, a, (99.0, 120.5), (12.8, 5.0), 0x050B10, 208);
            polar_stroke(&mut c, k, a, (99.0, 120.5), (9.5, 1.8), VERMILION, 255);
            polar_stroke(&mut c, k, a, (98.0, 118.0), (3.6, 0.8), 0xFFF5DF, 255);
            let progress = rpm as f32 / limit as f32;
            for (i, threshold) in [0.55, 0.68, 0.78, 0.85, 0.92].iter().enumerate() {
                if shift && (1..=3).contains(&i) {
                    continue;
                }
                let spacing = if shift { 14.0 } else { 10.0 };
                let (x, y, ww, hh) = rect(k, MID + (i as f32 - 2.0) * spacing, 86.0, 7.0, 4.0);
                let lit = progress >= *threshold;
                let rgb = if shift {
                    HOT
                } else if i >= 3 {
                    0xFFC559
                } else {
                    SEA
                };
                c.round_rect(
                    x,
                    y,
                    ww,
                    hh,
                    1.6 * k,
                    if lit { rgb } else { ICE },
                    if lit { 255 } else { 48 },
                );
            }
        }
        // Pedal traces mirror physical order: clutch, brake, accelerator.
        for (i, (level, rgb)) in f.pedals.into_iter().zip([0x70ABFF, HOT, SEA]).enumerate() {
            let (x, y, ww, hh) = rect(k, MID + (i as f32 - 1.0) * 22.0, 174.0, 19.0, 3.4);
            c.round_rect(x, y, ww, hh, 1.5 * k, rgb, 60);
            if level > 0 {
                c.round_rect(
                    x,
                    y,
                    (ww * i32::from(level) / 100).max(1),
                    hh,
                    1.5 * k,
                    rgb,
                    255,
                );
            }
        }
        let gear_col = if shift {
            0xFF586B
        } else if f.gear == "N" {
            SEA
        } else {
            ICE
        };
        self.text(&f.gear, fonts[3], gear_col, rect(k, MID, 119.0, 98.0, 72.0));
        if limit > 0 {
            if shift {
                self.text("SHIFT", fonts[6], 0xFF7285, rect(k, MID, 86.0, 49.0, 16.0));
            }
            let label = format!("{rpm} RPM");
            self.text(
                &label,
                fonts[7],
                if shift { 0xFF8293 } else { MUTED },
                rect(k, MID, 156.0, 108.0, 21.0),
            );
        }
        self.text(&f.speed, fonts[4], ICE, rect(k, MID, 207.0, 116.0, 51.0));
        self.text(
            &f.unit.to_ascii_uppercase(),
            fonts[6],
            SEA,
            rect(k, MID, 233.0, 64.0, 17.0),
        );
    }
}

#[cfg(test)]
#[path = "tach_tests.rs"]
mod tests;
