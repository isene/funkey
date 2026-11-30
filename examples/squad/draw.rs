//! Pictures: the ground painted once per mission, the men as discs, and
//! the marks on hexes.

use super::map::{each_pixel, inside, Ground, Map};
use super::missions::Mission;
use funkey::*;

pub const OUTSIDE: Rgb = 0x161a1f;
pub const GERMAN: Rgb = 0x707a72;

/// A number from a pixel or a hex, the same every time.
fn hash(a: i32, b: i32, s: u32) -> u32 {
    let mut h = (a as u32).wrapping_mul(0x9e37_79b1) ^ (b as u32).wrapping_mul(0x85eb_ca77) ^ s.wrapping_mul(0xc2b2_ae3d);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2c1b_3c6d);
    h ^= h >> 12;
    h
}

/// A number 0..1 from a pixel.
fn noise(x: i32, y: i32, s: u32) -> f32 { (hash(x, y, s) & 0xffff) as f32 / 65535.0 }

fn base(snow: bool, g: Ground) -> Rgb {
    match (snow, g) {
        (false, Ground::Open) => 0x8fb062,
        (false, Ground::Road) => 0xc9b48a,
        (false, Ground::Hedge) => 0x6f9a4c,
        (false, Ground::Woods) => 0x6e9450,
        (false, Ground::House) => 0x8fb062,
        (false, Ground::Trench) => 0x8fb062,
        (false, Ground::Wall) => 0x8fb062,
        (false, Ground::Orchard) => 0x94b866,
        (true, Ground::Road) => 0xb3b2ae,
        (true, Ground::Hedge) => 0xcdd6d2,
        (true, Ground::Woods) => 0xd2dad8,
        (true, _) => 0xe8edf1,
        (_, Ground::Water) => 0x3d6f9e,
        (_, Ground::Bridge) => 0x3d6f9e,
    }
}

/// A line `w` pixels wide.
pub fn thick(fr: &mut Frame, a: (f32, f32), b: (f32, f32), w: i32, c: Rgb) {
    let n = ((b.0 - a.0).abs().max((b.1 - a.1).abs()) * 2.0) as i32 + 1;
    for s in 0..=n {
        let t = s as f32 / n as f32;
        let (x, y) = (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t);
        let (x0, y0) = ((x - w as f32 / 2.0).round() as i32, (y - w as f32 / 2.0).round() as i32);
        fr.rect(x0, y0, w, w, c);
    }
}

/// A tree seen from above: a dark disc with a lighter top.
fn tree(fr: &mut Frame, x: i32, y: i32, r: i32, dark: Rgb, light: Rgb) {
    fr.circle(x, y, r, dark);
    fr.circle(x - r / 3, y - r / 3, (r * 2 / 3).max(1), light);
}

/// The ground of a mission with the grid, the board's corner at (ox, oy).
pub fn board(m: &Mission, map: &Map) -> Frame {
    let (w, h) = map.pixels();
    let mut fr = Frame::new(w, h);
    fr.clear(OUTSIDE);
    for i in 0..map.len() {
        let g = map.ground[i];
        let (cx, cy) = map.center(i);
        let c = base(m.snow, g);
        let (col, row) = map.cr(i);
        each_pixel(cx, cy, 0.0, |x, y| {
            let n = noise(x, y, 7) - 0.5;
            let mut p = tint(c, 1.0 + n * 0.10);
            if !inside(x as f32 + 0.5, y as f32 + 0.5, cx, cy, 1.0) { p = tint(p, 0.86); }
            fr.put(x, y, p);
        });
        let (x, y) = (cx as i32, cy as i32);
        let seed = hash(col, row, 3);
        let (green, light) = if m.snow { (0x2f4a34, 0x5d7a62) } else { (0x2f5a2c, 0x4f7f3c) };
        match g {
            Ground::Woods => {
                for k in 0..6 {
                    let a = k as f32 * 1.05 + (seed % 7) as f32;
                    let rr = if k == 0 { 0.0 } else { 9.0 };
                    let (tx, ty) = (x + (a.cos() * rr) as i32, y + (a.sin() * rr * 0.8) as i32);
                    tree(&mut fr, tx, ty, 5 + (hash(k, row, seed) % 2) as i32, green, light);
                    if m.snow { fr.put(tx - 1, ty - 2, 0xf2f6f8); fr.put(tx + 1, ty - 1, 0xf2f6f8); }
                }
            }
            Ground::Hedge => {
                for k in 0..14 {
                    let a = hash(k, col, seed);
                    let (dx, dy) = ((a % 27) as i32 - 13, ((a >> 8) % 23) as i32 - 11);
                    if !inside((x + dx) as f32, (y + dy) as f32, cx, cy, 4.0) { continue; }
                    fr.circle(x + dx, y + dy, 3, if k % 3 == 0 { light } else { green });
                }
            }
            Ground::Orchard => {
                for k in 0..4 {
                    let (dx, dy) = ([-8, 8, -8, 8][k], [-6, -6, 6, 6][k]);
                    tree(&mut fr, x + dx, y + dy, 3, green, light);
                }
            }
            Ground::House => {
                let (roof, ridge) = if m.snow { (0x7c8894, 0x3e4650) } else { (0xa5553c, 0x6a3020) };
                fr.rect(x - 12, y - 9, 24, 18, 0x2e241e);
                fr.rect(x - 11, y - 8, 22, 16, roof);
                fr.hline(x - 11, y, 22, ridge);
                if m.snow {
                    // Snow on the half of the roof that faces north.
                    fr.rect(x - 11, y - 8, 22, 7, 0xf2f5f8);
                    for k in 0..6 { fr.put(x - 10 + k * 4, y - 1, 0xf2f5f8); }
                }
            }
            Ground::Trench => {
                let pts = [(-14.0, -3.0), (-7.0, 4.0), (0.0, -3.0), (7.0, 4.0), (14.0, -3.0)];
                for w in pts.windows(2) {
                    thick(&mut fr, (cx + w[0].0, cy + w[0].1), (cx + w[1].0, cy + w[1].1), 4, 0x4a3a28);
                    thick(&mut fr, (cx + w[0].0, cy + w[0].1 + 1.0), (cx + w[1].0, cy + w[1].1 + 1.0), 2, 0x2c2218);
                }
            }
            Ground::Wall => {
                for k in 0..6 {
                    let sx = x - 15 + k * 5;
                    let jit = (hash(k, row, seed) % 3) as i32 - 1;
                    fr.rect(sx, y - 3 + jit, 5, 6, if k % 2 == 0 { 0x8f8c84 } else { 0x7a776f });
                    fr.rect(sx, y - 3 + jit, 5, 1, 0xb8b4aa);
                }
            }
            Ground::Water => {
                for k in 0..4 {
                    let yy = y - 10 + k * 6 + (seed % 3) as i32;
                    let xx = x - 8 + (hash(k, col, seed) % 6) as i32;
                    fr.hline(xx, yy, 7, 0x6c9cc8);
                }
            }
            Ground::Bridge => {
                each_pixel(cx, cy, 0.0, |px, py| {
                    if (py - y).abs() <= 9 {
                        let plank = if (px.rem_euclid(5)) == 0 { 0x5e4430 } else { 0x8a6a48 };
                        fr.put(px, py, plank);
                    }
                });
                fr.hline(x - 20, y - 10, 41, 0x30302e);
                fr.hline(x - 20, y + 10, 41, 0x30302e);
            }
            Ground::Road => {
                for k in 0..3 {
                    let a = hash(k, row, seed);
                    fr.put(x - 10 + (a % 20) as i32, y - 8 + ((a >> 8) % 16) as i32, tint(c, 0.8));
                }
            }
            Ground::Open => {
                if !m.snow {
                    for k in 0..5 {
                        let a = hash(k, col * 31 + row, seed);
                        fr.put(x - 12 + (a % 24) as i32, y - 10 + ((a >> 8) % 20) as i32, 0x6f9248);
                    }
                }
            }
        }
    }
    if m.night {
        for p in fr.px.iter_mut() { *p = mix(*p, 0x0c1430, 0.55); }
    }
    fr
}

/// The board small, for the title: each small pixel the mean of the big
/// ones under it.
pub fn mini(g: &Frame, k: i32) -> Frame {
    let (w, h) = (g.w / k, g.h / k);
    let mut fr = Frame::new(w, h);
    for y in 0..h {
        for x in 0..w {
            let mut s = [0u32; 3];
            for sy in 0..k {
                for sx in 0..k {
                    let (r, gg, b) = parts(g.px[((y * k + sy) * g.w + x * k + sx) as usize]);
                    s[0] += r as u32;
                    s[1] += gg as u32;
                    s[2] += b as u32;
                }
            }
            let n = (k * k) as u32;
            fr.px[(y * w + x) as usize] = rgb((s[0] / n) as u8, (s[1] / n) as u8, (s[2] / n) as u8);
        }
    }
    fr
}

/// Copy a picture into the frame with its corner at (x, y).
pub fn paste(fr: &mut Frame, p: &Frame, x: i32, y: i32) {
    for yy in 0..p.h {
        let fy = y + yy;
        if fy < 0 || fy >= fr.h { continue; }
        for xx in 0..p.w {
            let fx = x + xx;
            if fx < 0 || fx >= fr.w { continue; }
            fr.px[(fy * fr.w + fx) as usize] = p.px[(yy * p.w + xx) as usize];
        }
    }
}

/// Colour a whole hex: `k` of `c` mixed into what is there.
pub fn wash(fr: &mut Frame, cx: f32, cy: f32, c: Rgb, k: f32) {
    each_pixel(cx, cy, 1.0, |x, y| {
        let p = fr.get(x, y);
        fr.put(x, y, mix(p, c, k));
    });
}

/// A hex's outline, `w` pixels thick, inside its edge.
pub fn ring(fr: &mut Frame, cx: f32, cy: f32, c: Rgb, w: f32) {
    each_pixel(cx, cy, 0.0, |x, y| {
        if !inside(x as f32 + 0.5, y as f32 + 0.5, cx, cy, w) { fr.put(x, y, c); }
    });
}

/// A dotted line, for the line of sight.
pub fn dotted(fr: &mut Frame, a: (f32, f32), b: (f32, f32), c: Rgb) {
    let n = ((b.0 - a.0).hypot(b.1 - a.1) / 4.0) as i32;
    for s in 0..=n {
        let t = s as f32 / n.max(1) as f32;
        let (x, y) = (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t);
        fr.rect(x as i32 - 1, y as i32 - 1, 2, 2, c);
    }
}

/// How a man is drawn.
pub struct Look<'a> {
    pub paper: Rgb,
    pub mark: &'a str,
    pub leader: bool,
    pub pinned: bool,
    pub wounded: bool,
    pub picked: bool,
    /// A man who has no action points left is drawn a little darker.
    pub spent: bool,
}

/// A man: a disc with his weapon's two letters.
pub fn man(fr: &mut Frame, x: i32, y: i32, l: &Look) {
    if l.picked { fr.circle(x, y, 12, 0xffffff); }
    fr.circle(x, y, 10, if l.leader { 0xe0a830 } else { 0x1a1a1a });
    let paper = if l.spent { tint(l.paper, 0.7) } else { l.paper };
    fr.circle(x, y, 8, paper);
    let ink = if parts(paper).1 > 140 { 0x1a1a1a } else { 0xf4f0e4 };
    fr.text(x - 3, y - 2, l.mark, ink);
    if l.wounded { fr.circle(x + 7, y - 7, 2, 0xe03030); }
    // A pinned man lies flat: a yellow bar under him.
    if l.pinned {
        fr.rect(x - 9, y + 9, 19, 4, 0x1a1a1a);
        fr.rect(x - 8, y + 10, 17, 2, 0xf2d43a);
    }
}
