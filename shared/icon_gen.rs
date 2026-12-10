//! The cutie icon, drawn from signed-distance shapes (no image assets):
//! a five-petal sakura blossom with notched petal tips on a plum squircle,
//! a cream disc in its heart holding a small download arrow.
//!
//! Shared by build.rs (writes the .ico) and the app (window icons).

use std::io::{self, Write};
use std::path::Path;

/// Every size Windows asks for in Explorer, the taskbar and Start.
const SIZES: [usize; 7] = [16, 20, 24, 32, 48, 64, 256];

pub fn write_ico_file(path: &Path) -> io::Result<()> {
    let mut out = Vec::new();
    write_ico(&mut out)?;
    let mut f = std::fs::File::create(path)?;
    f.write_all(&out)
}

pub fn write_ico(out: &mut Vec<u8>) -> io::Result<()> {
    let images: Vec<(usize, Vec<u8>)> = SIZES.iter().map(|&s| (s, bmp_entry(s))).collect();

    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&(images.len() as u16).to_le_bytes());

    let mut offset = 6 + 16 * images.len() as u32;
    for (size, data) in &images {
        let dim = if *size >= 256 { 0u8 } else { *size as u8 };
        out.extend_from_slice(&[dim, dim, 0, 0]);
        out.extend_from_slice(&1u16.to_le_bytes());
        out.extend_from_slice(&32u16.to_le_bytes());
        out.extend_from_slice(&(data.len() as u32).to_le_bytes());
        out.extend_from_slice(&offset.to_le_bytes());
        offset += data.len() as u32;
    }
    for (_, data) in &images {
        out.extend_from_slice(data);
    }
    Ok(())
}

/// Straight-alpha RGBA, row-major, top row first.
pub fn render_rgba(size: usize) -> Vec<u8> {
    // more samples where one pixel covers more of the drawing
    let ss = if size <= 32 { 5 } else { 4 };
    let n = (ss * ss) as f32;
    let mut rgba = vec![0u8; size * size * 4];
    for y in 0..size {
        for x in 0..size {
            // premultiplied accumulation so edges don't pick up dark fringes
            let (mut r, mut g, mut b, mut a) = (0.0, 0.0, 0.0, 0.0);
            for sy in 0..ss {
                for sx in 0..ss {
                    let u = (x as f32 + (sx as f32 + 0.5) / ss as f32) / size as f32;
                    let v = (y as f32 + (sy as f32 + 0.5) / ss as f32) / size as f32;
                    let (pr, pg, pb, pa) = sample(u * 2.0 - 1.0, v * 2.0 - 1.0);
                    r += pr * pa;
                    g += pg * pa;
                    b += pb * pa;
                    a += pa;
                }
            }
            let i = (y * size + x) * 4;
            if a > 0.0 {
                rgba[i] = (r / a * 255.0).round() as u8;
                rgba[i + 1] = (g / a * 255.0).round() as u8;
                rgba[i + 2] = (b / a * 255.0).round() as u8;
            }
            rgba[i + 3] = (a / n * 255.0).round() as u8;
        }
    }
    rgba
}

/// One BMP-in-ICO image: BITMAPINFOHEADER, bottom-up BGRA, AND mask.
fn bmp_entry(size: usize) -> Vec<u8> {
    let rgba = render_rgba(size);
    let header_size = 40u32;
    let xor_size = (size * size * 4) as u32;
    let mask_row = size.div_ceil(32) * 4;
    let and_size = (mask_row * size) as u32;
    let mut out = vec![0u8; (header_size + xor_size + and_size) as usize];

    out[0..4].copy_from_slice(&40u32.to_le_bytes());
    out[4..8].copy_from_slice(&(size as i32).to_le_bytes());
    out[8..12].copy_from_slice(&((size * 2) as i32).to_le_bytes());
    out[12..14].copy_from_slice(&1u16.to_le_bytes());
    out[14..16].copy_from_slice(&32u16.to_le_bytes());
    out[20..24].copy_from_slice(&xor_size.to_le_bytes());

    let xor_off = header_size as usize;
    for y in 0..size {
        let src = (size - 1 - y) * size * 4;
        let dst = xor_off + y * size * 4;
        for x in 0..size {
            let (s, d) = (src + x * 4, dst + x * 4);
            out[d] = rgba[s + 2];
            out[d + 1] = rgba[s + 1];
            out[d + 2] = rgba[s];
            out[d + 3] = rgba[s + 3];
        }
    }

    let and_off = xor_off + xor_size as usize;
    for y in 0..size {
        let row = and_off + y * mask_row;
        for x in 0..size {
            // the mask is bottom-up as well
            let alpha = rgba[((size - 1 - y) * size + x) * 4 + 3];
            if alpha < 128 {
                out[row + x / 8] |= 0x80 >> (x % 8);
            }
        }
    }
    out
}

type Rgb = (f32, f32, f32);

const PLUM_TOP: Rgb = (0.36, 0.19, 0.47);
const PLUM_BOTTOM: Rgb = (0.17, 0.11, 0.27);
const PETAL_EDGE: Rgb = (1.00, 0.86, 0.92);
const PETAL_HEART: Rgb = (1.00, 0.45, 0.66);
const CREAM: Rgb = (1.00, 0.97, 0.92);
const ARROW: Rgb = (0.36, 0.19, 0.47);

/// Colour + coverage of one point; `x`, `y` in -1..1, y pointing down.
fn sample(x: f32, y: f32) -> (f32, f32, f32, f32) {
    let tile = sd_squircle(x, y, 0.92);
    let tile_a = fill(tile);
    if tile_a <= 0.0 {
        return (0.0, 0.0, 0.0, 0.0);
    }
    let t = (y * 0.5 + 0.5).clamp(0.0, 1.0);
    let mut c = mix(PLUM_TOP, PLUM_BOTTOM, t);
    // a soft light from the top, and a faint rim just inside the edge
    let glow = (1.0 - ((x * x + (y + 0.9) * (y + 0.9)).sqrt() / 1.3)).clamp(0.0, 1.0);
    c = mix(c, (0.62, 0.36, 0.72), glow * 0.35);
    let rim = fill(-(tile + 0.035)) * (1.0 - fill(-(tile + 0.07)));
    c = mix(c, (0.75, 0.50, 0.85), rim * 0.25 * (1.0 - t));

    // petals, heart-pink at the centre fading to blush at the tips
    let petals = sd_blossom(x, y + 0.03);
    let r = (x * x + (y + 0.03) * (y + 0.03)).sqrt();
    let petal_c = mix(PETAL_HEART, PETAL_EDGE, smoothstep(0.12, 0.62, r));
    // a darker hairline at the petal boundary keeps them apart on small sizes
    c = mix(c, mix(petal_c, PETAL_HEART, 0.35), fill(petals));
    c = mix(c, petal_c, fill(petals + 0.025));

    let disc = r - 0.215;
    c = mix(c, CREAM, fill(disc));
    c = mix(c, ARROW, fill(sd_arrow(x, y + 0.03)));

    (c.0, c.1, c.2, tile_a)
}

/// Five petals, each an ellipse pointing outwards with a notch bitten out of
/// its tip — the shape that makes it read as a cherry blossom.
fn sd_blossom(x: f32, y: f32) -> f32 {
    let mut d = f32::MAX;
    for k in 0..5 {
        let a = (-90.0 + 72.0 * k as f32).to_radians();
        let (dx, dy) = (a.cos(), a.sin());
        let (cx, cy) = (dx * 0.36, dy * 0.36);
        // petal-local coordinates: `along` points outwards
        let (px, py) = (x - cx, y - cy);
        let along = px * dx + py * dy;
        let across = -px * dy + py * dx;
        let (ra, rc) = (0.30, 0.215);
        let k_len = ((along / ra).powi(2) + (across / rc).powi(2)).sqrt();
        let mut petal = (k_len - 1.0) * rc;
        // the notch
        let (tx, ty) = (dx * 0.69, dy * 0.69);
        let notch = 0.085 - ((x - tx).powi(2) + (y - ty).powi(2)).sqrt();
        petal = petal.max(notch);
        d = d.min(petal);
    }
    d
}

/// A short, chunky download arrow sized for the cream disc.
fn sd_arrow(x: f32, y: f32) -> f32 {
    let shaft = sd_box(x, y + 0.045, 0.034, 0.075);
    let head = sd_triangle((x, y), [(0.0, 0.125), (-0.10, 0.02), (0.10, 0.02)]);
    shaft.min(head)
}

/// A superellipse (|x|^5 + |y|^5 = r^5) — softer corners than a rounded rect,
/// the shape Windows 11 app tiles use.
fn sd_squircle(x: f32, y: f32, r: f32) -> f32 {
    let p = 5.0;
    (x.abs().powf(p) + y.abs().powf(p)).powf(1.0 / p) - r
}

fn sd_box(x: f32, y: f32, hw: f32, hh: f32) -> f32 {
    let qx = x.abs() - hw;
    let qy = y.abs() - hh;
    let outside = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt();
    outside + qx.max(qy).min(0.0)
}

type Pt = (f32, f32);

/// Signed distance to a triangle; negative inside.
fn sd_triangle(p: Pt, tri: [Pt; 3]) -> f32 {
    let [a, b, c] = tri;
    let d1 = side(p, a, b);
    let d2 = side(p, b, c);
    let d3 = side(p, c, a);
    let inside = (d1 >= 0.0 && d2 >= 0.0 && d3 >= 0.0) || (d1 <= 0.0 && d2 <= 0.0 && d3 <= 0.0);
    let nearest = edge_dist(p, a, b)
        .min(edge_dist(p, b, c))
        .min(edge_dist(p, c, a));
    if inside {
        -nearest
    } else {
        nearest
    }
}

fn side(p: Pt, a: Pt, b: Pt) -> f32 {
    (p.0 - b.0) * (a.1 - b.1) - (a.0 - b.0) * (p.1 - b.1)
}

fn edge_dist(p: Pt, a: Pt, b: Pt) -> f32 {
    let (ex, ey) = (b.0 - a.0, b.1 - a.1);
    let len2 = (ex * ex + ey * ey).max(1e-8);
    let t = (((p.0 - a.0) * ex + (p.1 - a.1) * ey) / len2).clamp(0.0, 1.0);
    let (dx, dy) = (p.0 - (a.0 + ex * t), p.1 - (a.1 + ey * t));
    (dx * dx + dy * dy).sqrt()
}

/// Coverage of a shape at a sample point (the supersampling does the AA).
fn fill(d: f32) -> f32 {
    smoothstep(0.004, -0.004, d)
}

fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    (
        a.0 + (b.0 - a.0) * t,
        a.1 + (b.1 - a.1) * t,
        a.2 + (b.2 - a.2) * t,
    )
}

fn smoothstep(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
