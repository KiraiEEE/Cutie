//! Skins (colour themes), animation curves and the small drawing helpers the
//! popup and the settings window share.

use std::sync::atomic::{AtomicUsize, Ordering};

use eframe::egui::{
    self, epaint::RectShape, Color32, ColorImage, CornerRadius, Painter, Rect, Stroke,
    TextureHandle, TextureOptions, Vec2,
};

pub const BOLD_FONT: &str = "cutie_bold";
pub const POP_DUR: f32 = 0.42;
pub const OUT_DUR: f32 = 0.22;

/// Window inset around the card: room for the shadow and the pop overshoot.
pub const MARGIN: Vec2 = Vec2::new(16.0, 16.0);

/// What floats around when a download finishes.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Particle {
    Petal,
    Sparkle,
    Leaf,
    Heart,
    None,
}

/// One skin. Every colour the UI paints comes from here.
#[derive(Clone, Copy, Debug)]
pub struct Skin {
    pub id: &'static str,
    pub name: &'static str,
    pub blurb: &'static str,
    pub dark: bool,
    pub bg: Color32,
    pub border: Color32,
    pub text: Color32,
    pub dim: Color32,
    pub track: Color32,
    pub hover: Color32,
    pub ok: Color32,
    pub err: Color32,
    pub accent_a: Color32,
    pub accent_b: Color32,
    pub particle: Particle,
    /// Particle colours, one picked per particle.
    pub confetti: [Color32; 3],
}

const fn rgb(r: u8, g: u8, b: u8) -> Color32 {
    Color32::from_rgb(r, g, b)
}

pub const SKINS: [Skin; 7] = [
    Skin {
        id: "sakura",
        name: "Sakura",
        blurb: "plum night, pink petals",
        dark: true,
        bg: rgb(30, 24, 38),
        border: rgb(62, 50, 76),
        text: rgb(248, 242, 250),
        dim: rgb(166, 150, 180),
        track: rgb(52, 42, 64),
        hover: rgb(48, 39, 61),
        ok: rgb(126, 232, 176),
        err: rgb(255, 122, 138),
        accent_a: rgb(255, 121, 170),
        accent_b: rgb(167, 112, 255),
        particle: Particle::Petal,
        confetti: [rgb(255, 183, 213), rgb(255, 214, 230), rgb(255, 143, 186)],
    },
    Skin {
        id: "midnight",
        name: "Midnight",
        blurb: "deep navy, starlight",
        dark: true,
        bg: rgb(15, 21, 36),
        border: rgb(40, 53, 82),
        text: rgb(234, 242, 255),
        dim: rgb(138, 154, 190),
        track: rgb(31, 42, 66),
        hover: rgb(28, 38, 60),
        ok: rgb(112, 232, 196),
        err: rgb(255, 124, 124),
        accent_a: rgb(94, 204, 255),
        accent_b: rgb(126, 110, 255),
        particle: Particle::Sparkle,
        confetti: [rgb(255, 255, 255), rgb(170, 225, 255), rgb(255, 236, 160)],
    },
    Skin {
        id: "matcha",
        name: "Matcha",
        blurb: "calm green, falling leaves",
        dark: true,
        bg: rgb(23, 31, 26),
        border: rgb(50, 67, 55),
        text: rgb(238, 246, 238),
        dim: rgb(152, 172, 154),
        track: rgb(39, 52, 43),
        hover: rgb(35, 47, 39),
        ok: rgb(150, 230, 140),
        err: rgb(255, 128, 118),
        accent_a: rgb(178, 228, 120),
        accent_b: rgb(78, 190, 150),
        particle: Particle::Leaf,
        confetti: [rgb(170, 220, 120), rgb(120, 200, 140), rgb(220, 236, 150)],
    },
    Skin {
        id: "bubblegum",
        name: "Bubblegum",
        blurb: "candy pink, hearts",
        dark: true,
        bg: rgb(40, 22, 40),
        border: rgb(84, 48, 82),
        text: rgb(255, 240, 250),
        dim: rgb(196, 152, 188),
        track: rgb(66, 38, 66),
        hover: rgb(58, 33, 58),
        ok: rgb(140, 236, 200),
        err: rgb(255, 120, 130),
        accent_a: rgb(255, 110, 200),
        accent_b: rgb(255, 170, 110),
        particle: Particle::Heart,
        confetti: [rgb(255, 120, 190), rgb(255, 190, 120), rgb(255, 230, 240)],
    },
    Skin {
        id: "peach",
        name: "Peach",
        blurb: "warm cream, light",
        dark: false,
        bg: rgb(255, 249, 244),
        border: rgb(240, 220, 208),
        text: rgb(70, 46, 42),
        dim: rgb(156, 122, 112),
        track: rgb(247, 229, 219),
        hover: rgb(251, 237, 228),
        ok: rgb(58, 168, 108),
        err: rgb(222, 72, 82),
        accent_a: rgb(255, 150, 120),
        accent_b: rgb(255, 92, 148),
        particle: Particle::Petal,
        confetti: [rgb(255, 170, 150), rgb(255, 205, 170), rgb(255, 130, 160)],
    },
    Skin {
        id: "lavender",
        name: "Lavender",
        blurb: "soft lilac, light",
        dark: false,
        bg: rgb(248, 245, 255),
        border: rgb(225, 217, 247),
        text: rgb(46, 38, 72),
        dim: rgb(126, 116, 160),
        track: rgb(235, 229, 251),
        hover: rgb(240, 235, 253),
        ok: rgb(60, 168, 118),
        err: rgb(220, 78, 100),
        accent_a: rgb(186, 140, 255),
        accent_b: rgb(110, 150, 255),
        particle: Particle::Sparkle,
        confetti: [rgb(196, 160, 255), rgb(255, 160, 210), rgb(150, 180, 255)],
    },
    Skin {
        id: "graphite",
        name: "Graphite",
        blurb: "quiet and professional",
        dark: true,
        bg: rgb(30, 30, 32),
        border: rgb(56, 56, 60),
        text: rgb(242, 242, 244),
        dim: rgb(152, 152, 158),
        track: rgb(50, 50, 54),
        hover: rgb(44, 44, 48),
        ok: rgb(96, 204, 144),
        err: rgb(240, 104, 104),
        accent_a: rgb(108, 162, 255),
        accent_b: rgb(84, 140, 245),
        particle: Particle::None,
        confetti: [rgb(200, 200, 205); 3],
    },
];

static CURRENT: AtomicUsize = AtomicUsize::new(0);

/// The active skin.
pub fn skin() -> &'static Skin {
    &SKINS[CURRENT.load(Ordering::Relaxed).min(SKINS.len() - 1)]
}

/// Switch skins by id; an unknown id falls back to the first skin.
pub fn set_skin(id: &str) {
    let idx = SKINS.iter().position(|s| s.id == id).unwrap_or(0);
    CURRENT.store(idx, Ordering::Relaxed);
}

pub fn accent_a() -> Color32 {
    skin().accent_a
}
pub fn accent_b() -> Color32 {
    skin().accent_b
}
pub fn bg() -> Color32 {
    skin().bg
}
pub fn border() -> Color32 {
    skin().border
}
pub fn text_c() -> Color32 {
    skin().text
}
pub fn dim_c() -> Color32 {
    skin().dim
}
pub fn track() -> Color32 {
    skin().track
}
pub fn ok_c() -> Color32 {
    skin().ok
}
pub fn err_c() -> Color32 {
    skin().err
}
pub fn hover_bg() -> Color32 {
    skin().hover
}

/// `c` with its alpha scaled by `a8`.
pub fn alpha_c(c: Color32, a8: u8) -> Color32 {
    let a = (u16::from(c.a()) * u16::from(a8) / 255) as u8;
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), a)
}

/// egui visuals that match the skin (text fields, sliders, scroll bars…).
pub fn apply_visuals(ctx: &egui::Context) {
    let s = skin();
    let mut v = if s.dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };
    v.panel_fill = s.bg;
    v.window_fill = s.bg;
    v.extreme_bg_color = s.track;
    v.faint_bg_color = s.hover;
    v.override_text_color = Some(s.text);
    v.hyperlink_color = s.accent_a;
    v.selection.bg_fill = alpha_c(s.accent_b, 110);
    v.selection.stroke = Stroke::new(1.0, s.accent_a);
    v.text_cursor.stroke = Stroke::new(1.5, s.accent_a);
    v.window_stroke = Stroke::new(1.0, s.border);
    for w in [
        &mut v.widgets.noninteractive,
        &mut v.widgets.inactive,
        &mut v.widgets.hovered,
        &mut v.widgets.active,
        &mut v.widgets.open,
    ] {
        w.corner_radius = CornerRadius::same(6);
        w.fg_stroke.color = s.text;
    }
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, s.border);
    v.widgets.noninteractive.fg_stroke.color = s.dim;
    v.widgets.inactive.bg_fill = s.track;
    v.widgets.inactive.weak_bg_fill = s.track;
    v.widgets.inactive.bg_stroke = Stroke::NONE;
    v.widgets.hovered.bg_fill = lerp_color(s.track, s.text, 0.10);
    v.widgets.hovered.weak_bg_fill = lerp_color(s.track, s.text, 0.10);
    v.widgets.hovered.bg_stroke = Stroke::new(1.0, alpha_c(s.accent_a, 140));
    v.widgets.active.bg_fill = s.accent_b;
    v.widgets.active.weak_bg_fill = s.accent_b;
    v.widgets.active.bg_stroke = Stroke::new(1.0, s.accent_a);
    v.widgets.open.weak_bg_fill = s.hover;
    ctx.set_visuals(v);
}

// ---------------- animation ----------------

pub fn ease_out_cubic(x: f32) -> f32 {
    1.0 - (1.0 - x.clamp(0.0, 1.0)).powi(3)
}

/// Overshoots a little before settling — the "pop".
pub fn ease_out_back(x: f32) -> f32 {
    const C1: f32 = 1.55;
    const C3: f32 = C1 + 1.0;
    let x = x.clamp(0.0, 1.0);
    1.0 + C3 * (x - 1.0).powi(3) + C1 * (x - 1.0).powi(2)
}

/// Window opening: (alpha, scale, lift in px) for progress `p` in 0..=1.
pub fn pop_in(p: f32) -> (f32, f32, f32) {
    let p = p.clamp(0.0, 1.0);
    let alpha = ease_out_cubic((p * 1.6).min(1.0));
    let scale = 0.86 + 0.14 * ease_out_back(p);
    let lift = 14.0 * (1.0 - ease_out_cubic(p));
    (alpha, scale, lift)
}

/// Window closing: (alpha, scale, lift in px) for progress `q` in 0..=1.
pub fn pop_out(q: f32) -> (f32, f32, f32) {
    let q = q.clamp(0.0, 1.0);
    let e = q * q;
    (1.0 - e, 1.0 - 0.07 * e, -8.0 * e)
}

/// Alpha channel of an f32 alpha in 0..=1, as u8.
pub fn alpha8(alpha: f32) -> u8 {
    (alpha.clamp(0.0, 1.0) * 255.0).round() as u8
}

// ---------------- drawing ----------------

thread_local! {
    /// The accent gradient as a texture, per skin — lets egui draw it with
    /// rounded, anti-aliased corners like any other rect.
    static GRADIENT: std::cell::RefCell<Option<(&'static str, TextureHandle)>> =
        const { std::cell::RefCell::new(None) };
}

fn gradient_texture(ctx: &egui::Context, s: &'static Skin) -> egui::TextureId {
    GRADIENT.with(|g| {
        let mut g = g.borrow_mut();
        let stale = match g.as_ref() {
            Some((id, _)) => *id != s.id,
            None => true,
        };
        if stale {
            const W: usize = 64;
            let pixels = (0..W)
                .map(|x| lerp_color(s.accent_a, s.accent_b, x as f32 / (W - 1) as f32))
                .collect();
            let img = ColorImage {
                size: [W, 1],
                pixels,
            };
            *g = Some((
                s.id,
                ctx.load_texture("cutie_gradient", img, TextureOptions::LINEAR),
            ));
        }
        g.as_ref().map(|(_, t)| t.id()).unwrap_or_default()
    })
}

/// Accent gradient (accent_a → accent_b) across `fill`.
pub fn gradient_bar(p: &Painter, fill: Rect, rounding: CornerRadius, a8: u8) {
    gradient_bar_for(p, skin(), fill, rounding, a8);
}

/// [`gradient_bar`] in a given skin (the settings window previews them all).
pub fn gradient_bar_for(p: &Painter, s: &'static Skin, fill: Rect, rounding: CornerRadius, a8: u8) {
    if fill.width() <= 0.5 {
        return;
    }
    let tex = gradient_texture(p.ctx(), s);
    let uv = Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
    p.add(
        RectShape::new(
            fill,
            rounding,
            Color32::from_white_alpha(a8),
            Stroke::NONE,
            egui::StrokeKind::Inside,
        )
        .with_texture(tex, uv),
    );
}

/// The card: soft shadow, rounded fill and hairline border.
pub fn card(p: &Painter, s: &Skin, rect: Rect, radius: u8, a8: u8) {
    let shadow = egui::Shadow {
        offset: [0, 4],
        blur: 14,
        spread: 0,
        color: alpha_c(
            Color32::from_black_alpha(if s.dark { 110 } else { 45 }),
            a8,
        ),
    };
    p.add(shadow.as_shape(rect, CornerRadius::same(radius)));
    p.rect(
        rect,
        CornerRadius::same(radius),
        alpha_c(s.bg, a8),
        Stroke::new(1.0, alpha_c(s.border, a8)),
        egui::StrokeKind::Inside,
    );
}

pub fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let mix = |x: u8, y: u8| (f32::from(x) + (f32::from(y) - f32::from(x)) * t).round() as u8;
    Color32::from_rgba_unmultiplied(
        mix(a.r(), b.r()),
        mix(a.g(), b.g()),
        mix(a.b(), b.b()),
        mix(a.a(), b.a()),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn alpha8_clamps() {
        assert_eq!(alpha8(0.0), 0);
        assert_eq!(alpha8(1.0), 255);
        assert_eq!(alpha8(2.0), 255);
        assert_eq!(alpha8(-1.0), 0);
    }

    #[test]
    fn pop_in_settles_and_out_vanishes() {
        let (a0, s0, l0) = pop_in(0.0);
        let (a1, s1, l1) = pop_in(1.0);
        assert!(a0 < 0.01 && a1 == 1.0);
        assert!(s0 < s1 && (s1 - 1.0).abs() < 1e-4);
        assert!(l0 > 0.0 && l1.abs() < 1e-4);
        // the overshoot stays inside the window margin
        let peak = (0..=100)
            .map(|i| pop_in(i as f32 / 100.0).1)
            .fold(0.0f32, f32::max);
        assert!((peak - 1.0) * 420.0 < MARGIN.x * 2.0, "peak scale {peak}");
        assert!(pop_out(1.0).0 <= 0.0);
    }

    #[test]
    fn skins_are_unique_and_switchable() {
        let mut ids: Vec<&str> = SKINS.iter().map(|s| s.id).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), SKINS.len());
        set_skin("midnight");
        assert_eq!(skin().id, "midnight");
        set_skin("does-not-exist");
        assert_eq!(skin().id, SKINS[0].id);
    }

    #[test]
    fn text_contrasts_with_background() {
        let lum = |c: Color32| {
            (0.2126 * f32::from(c.r()) + 0.7152 * f32::from(c.g()) + 0.0722 * f32::from(c.b()))
                / 255.0
        };
        for s in &SKINS {
            assert!(
                (lum(s.text) - lum(s.bg)).abs() > 0.6,
                "{} text is too close to its background",
                s.id
            );
            assert_eq!(s.dark, lum(s.bg) < 0.5, "{} dark flag", s.id);
        }
    }
}
