//! Little animations: blossom/sparkle/leaf/heart particles and text that
//! morphs (cross-fades with a small slide) when it changes.
//!
//! Everything is plain vector shapes on the egui painter — no textures, a few
//! dozen triangles per frame at most.

use std::f32::consts::{PI, TAU};

use eframe::egui::{Color32, Painter, Pos2, Rect, Shape, Stroke, Vec2};

use crate::theme::{alpha_c, ease_out_cubic, lerp_color, Particle};

/// Tiny xorshift — particles need variety, not quality randomness.
pub struct Rng(u64);

impl Rng {
    pub fn seeded() -> Self {
        let t = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0x9e37_79b9);
        Self(t | 1)
    }

    /// Uniform in `lo..hi`.
    pub fn range(&mut self, lo: f32, hi: f32) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        let unit = (self.0 >> 40) as f32 / (1u64 << 24) as f32;
        lo + (hi - lo) * unit
    }

    pub fn pick<T: Copy>(&mut self, items: &[T]) -> T {
        let i = (self.range(0.0, items.len() as f32) as usize).min(items.len() - 1);
        items[i]
    }
}

struct Bit {
    pos: Pos2,
    vel: Vec2,
    rot: f32,
    spin: f32,
    size: f32,
    born: f32,
    life: f32,
    color: Color32,
    kind: Particle,
    /// Phase of the side-to-side flutter.
    phase: f32,
    /// Drawn above the content (bursts) or behind it (ambient drift).
    front: bool,
    max_alpha: f32,
    gravity: f32,
}

pub struct Blossoms {
    bits: Vec<Bit>,
    rng: Rng,
    next_drift: f32,
}

impl Default for Blossoms {
    fn default() -> Self {
        Self {
            bits: Vec::new(),
            rng: Rng::seeded(),
            next_drift: 0.0,
        }
    }
}

impl Blossoms {
    /// A celebratory burst from `origin`.
    pub fn burst(&mut self, origin: Pos2, n: usize, now: f32, kind: Particle, colors: &[Color32]) {
        if kind == Particle::None {
            return;
        }
        for _ in 0..n {
            let a = self.rng.range(-PI * 0.92, -PI * 0.08);
            let speed = self.rng.range(70.0, 210.0);
            self.bits.push(Bit {
                pos: origin + Vec2::new(self.rng.range(-6.0, 6.0), self.rng.range(-4.0, 4.0)),
                vel: Vec2::new(a.cos() * speed * 1.25, a.sin() * speed),
                rot: self.rng.range(0.0, TAU),
                spin: self.rng.range(-5.0, 5.0),
                size: self.rng.range(3.6, 6.4),
                born: now,
                life: self.rng.range(1.5, 2.4),
                color: self.rng.pick(colors),
                kind,
                phase: self.rng.range(0.0, TAU),
                front: true,
                max_alpha: 1.0,
                gravity: 150.0,
            });
        }
    }

    /// Now and then let one particle drift down across `area` (behind the
    /// content) — called every frame while a download runs.
    pub fn drift(&mut self, area: Rect, now: f32, kind: Particle, colors: &[Color32]) {
        if kind == Particle::None || now < self.next_drift {
            return;
        }
        self.next_drift = now + self.rng.range(0.7, 1.5);
        let speed = self.rng.range(14.0, 26.0);
        self.bits.push(Bit {
            pos: Pos2::new(self.rng.range(area.left(), area.right()), area.top() - 6.0),
            vel: Vec2::new(self.rng.range(-12.0, 12.0), speed),
            rot: self.rng.range(0.0, TAU),
            spin: self.rng.range(-1.5, 1.5),
            size: self.rng.range(3.0, 5.0),
            born: now,
            life: (area.height() + 12.0) / speed,
            color: self.rng.pick(colors),
            kind,
            phase: self.rng.range(0.0, TAU),
            front: false,
            max_alpha: 0.32,
            gravity: 0.0,
        });
    }

    pub fn is_active(&self) -> bool {
        !self.bits.is_empty()
    }

    pub fn clear(&mut self) {
        self.bits.clear();
    }

    /// Advance the simulation by `dt` seconds.
    pub fn step(&mut self, now: f32, dt: f32) {
        self.bits.retain(|b| now - b.born < b.life);
        for b in &mut self.bits {
            let t = now - b.born;
            b.vel.y += b.gravity * dt;
            // air drag, so bursts float instead of falling like stones
            let drag = if b.gravity > 0.0 { (-2.2 * dt).exp() } else { 1.0 };
            b.vel *= drag;
            let flutter = (t * 3.4 + b.phase).sin() * 22.0;
            b.pos += (b.vel + Vec2::new(flutter, 0.0)) * dt;
            b.rot += b.spin * dt;
        }
    }

    /// Paint the front (bursts) or back (drift) layer.
    pub fn paint(&self, p: &Painter, now: f32, a8: u8, front: bool) {
        for b in self.bits.iter().filter(|b| b.front == front) {
            let t = (now - b.born) / b.life;
            let fade_in = (t * 10.0).min(1.0);
            let fade_out = ((1.0 - t) / 0.4).clamp(0.0, 1.0);
            let a = fade_in * fade_out * b.max_alpha;
            let col = alpha_c(b.color, ((a * f32::from(a8)) as u8).max(0));
            if col.a() == 0 {
                continue;
            }
            // a gentle twirl: the shape squashes as it turns over
            let squash = 0.55 + 0.45 * (now * 2.6 + b.phase).cos().abs();
            shape(p, b.kind, b.pos, b.size, b.rot, squash, col, now + b.phase);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn shape(p: &Painter, kind: Particle, at: Pos2, size: f32, rot: f32, squash: f32, col: Color32, t: f32) {
    let (s, c) = rot.sin_cos();
    let tr = |x: f32, y: f32| -> Pos2 {
        let y = y * squash;
        at + Vec2::new(x * c - y * s, x * s + y * c)
    };
    match kind {
        Particle::Petal => {
            // a teardrop: round at one end, tapered at the other
            let pts: Vec<Pos2> = (0..14)
                .map(|i| {
                    let a = i as f32 / 14.0 * TAU;
                    let taper = 0.62 + 0.38 * (1.0 - a.cos()) * 0.5;
                    tr(a.cos() * size, a.sin() * size * 0.62 * taper)
                })
                .collect();
            p.add(Shape::convex_polygon(pts, col, Stroke::NONE));
        }
        Particle::Leaf => {
            // pointed at both ends, with a darker midrib
            let pts: Vec<Pos2> = (0..16)
                .map(|i| {
                    let a = i as f32 / 16.0 * TAU;
                    tr(a.cos() * size * 1.15, a.sin() * size * 0.5 * a.sin().abs().sqrt())
                })
                .collect();
            p.add(Shape::convex_polygon(pts, col, Stroke::NONE));
            let rib = lerp_color(col, Color32::from_black_alpha(col.a()), 0.25);
            p.line_segment([tr(-size, 0.0), tr(size, 0.0)], Stroke::new(0.8, rib));
        }
        Particle::Sparkle => {
            // a four-point star that twinkles
            let tw = 0.75 + 0.25 * (t * 9.0).sin();
            let (l, w) = (size * 1.3 * tw, size * 0.32);
            for (x, y) in [(1.0f32, 0.0f32), (0.0, 1.0)] {
                let pts = vec![
                    tr(x * l, y * l),
                    tr(-y * w, x * w),
                    tr(-x * l, -y * l),
                    tr(y * w, -x * w),
                ];
                p.add(Shape::convex_polygon(pts, col, Stroke::NONE));
            }
        }
        Particle::Heart => {
            // two lobes and a point, each piece convex
            let r = size * 0.55;
            p.circle_filled(tr(-size * 0.48, -size * 0.2), r, col);
            p.circle_filled(tr(size * 0.48, -size * 0.2), r, col);
            let pts = vec![
                tr(-size * 1.0, 0.0),
                tr(size * 1.0, 0.0),
                tr(0.0, size * 1.05),
            ];
            p.add(Shape::convex_polygon(pts, col, Stroke::NONE));
        }
        Particle::None => {}
    }
}

/// Text that cross-fades with a little slide when it changes.
#[derive(Default)]
pub struct Morph {
    cur: String,
    prev: String,
    changed_at: Option<f32>,
}

/// One piece of morphing text to draw: what, how opaque, how far shifted.
pub struct MorphFrame<'a> {
    pub text: &'a str,
    pub alpha: f32,
    pub dy: f32,
}

const MORPH_DUR: f32 = 0.34;

impl Morph {
    /// Change the text; a no-op when it is the same.
    pub fn set(&mut self, text: &str, now: f32) {
        if self.cur != text {
            self.prev = std::mem::replace(&mut self.cur, text.to_string());
            self.changed_at = Some(now);
        }
    }

    pub fn current(&self) -> &str {
        &self.cur
    }

    pub fn animating(&self, now: f32) -> bool {
        self.changed_at.is_some_and(|t| now - t < MORPH_DUR)
    }

    /// The outgoing text (if still visible) and the incoming one.
    pub fn frames(&self, now: f32, enabled: bool) -> (Option<MorphFrame<'_>>, MorphFrame<'_>) {
        let k = match self.changed_at {
            Some(t) if enabled => ease_out_cubic((now - t) / MORPH_DUR),
            _ => 1.0,
        };
        let old = (k < 1.0 && !self.prev.is_empty()).then(|| MorphFrame {
            text: &self.prev,
            alpha: (1.0 - k * 1.4).max(0.0),
            dy: -7.0 * k,
        });
        let new = MorphFrame {
            text: &self.cur,
            alpha: k,
            dy: 7.0 * (1.0 - k),
        };
        (old, new)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rng_stays_in_range() {
        let mut r = Rng::seeded();
        for _ in 0..1000 {
            let v = r.range(-2.0, 3.0);
            assert!((-2.0..3.0).contains(&v));
        }
        assert_eq!(r.pick(&[7]), 7);
    }

    #[test]
    fn bursts_settle_and_vanish() {
        let mut b = Blossoms::default();
        b.burst(Pos2::new(50.0, 50.0), 12, 0.0, Particle::Petal, &[Color32::WHITE]);
        assert!(b.is_active());
        let mut t = 0.0;
        while t < 3.0 {
            t += 1.0 / 60.0;
            b.step(t, 1.0 / 60.0);
        }
        assert!(!b.is_active(), "particles must die out");
        b.burst(Pos2::ZERO, 5, 0.0, Particle::None, &[Color32::WHITE]);
        assert!(!b.is_active(), "the plain skin has no particles");
    }

    #[test]
    fn morph_cross_fades() {
        let mut m = Morph::default();
        m.set("one", 0.0);
        m.set("two", 1.0);
        let (old, new) = m.frames(1.05, true);
        assert_eq!(old.as_ref().map(|f| f.text), Some("one"));
        assert!(new.alpha < 1.0);
        let (old, new) = m.frames(2.0, true);
        assert!(old.is_none());
        assert_eq!((new.text, new.alpha), ("two", 1.0));
        // reduced motion: straight to the new text
        let (old, new) = m.frames(1.01, false);
        assert!(old.is_none() && new.alpha == 1.0);
    }
}
