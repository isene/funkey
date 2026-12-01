//! proof: the three papers on free will as a walk over a floating island.
//! The island is existence, everything that has properties: fractal
//! hills, woods and rocks. Past its rim there is only light. A path runs
//! along the rim and climbs to the summit past a standing stone for each
//! step of the papers. Each stone shows the paper's own words and the
//! objections the paper answers there. The text comes from the papers by
//! build_proof.py in the FreeWill folder; nothing on a stone is written
//! here.
//!
//!     cargo run --release --example proof
//!
//! Right walks on to the next stone, Left goes back, Up and Down scroll
//! the text, O shows the objections one by one, 1, 2 and 3 go to a
//! paper's first stone, Q quits. Standing still costs nothing: the
//! picture waits for a key. `PROOF_STOP=<n>` starts at stone n (from 1),
//! `PROOF_STOP=end` at the end; `PROOF_BENCH=<frames>` times a walk with
//! no terminal.
//!
//! Built with `PROOF_COURSE=1` in the environment it is the course
//! version: it names no source, so the papers are parts and the title
//! has no author.

mod text;

use funkey::noise::{hash, noise2, ridged, smooth};
use funkey::*;
use std::f32::consts::{PI, TAU};
use text::STOPS;

const W: i32 = 960;
const H: i32 = 600;
// A web page has one core, so there the land is painted at half size.
#[cfg(not(target_arch = "wasm32"))]
const DOWN: i32 = 1;
#[cfg(target_arch = "wasm32")]
const DOWN: i32 = 2;
const SW: i32 = W / DOWN;
const SH: i32 = H / DOWN;
/// The walk's own version; the engine has its own.
const VERSION: &str = "0.1";
const I: M4 = M4([[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [0.0, 0.0, 0.0, 1.0]]);

const ZENITH: Rgb = 0x3a72c2;
const HAZE: Rgb = 0xe4e0d6;
const GLOW: Rgb = 0xfffcf4;
const SUNCOL: Rgb = 0xfff1c9;
const CLOUD: usize = 256;
const INK: Rgb = 0xeee8dc;
const QUIET: Rgb = 0x9aa0aa;
const OBJECTION: Rgb = 0xf08a6c;
const SHADE: Rgb = 0x0b0f16;
/// The reading panel starts this far down.
const PANEL: i32 = 372;
const LINE: i32 = 19;
const MARGIN: i32 = 28;
/// Characters on a line of text at twice the font's size.
const COLS: usize = ((W - 2 * MARGIN) / 12) as usize;
/// Lines of text the panel shows at once.
const ROWS: usize = ((H - 24 - (PANEL + 44)) / LINE) as usize;
/// The camera looks this much lower than its target, so the target sits
/// above the panel.
const ABOVE_PANEL: f32 = 0.15;
/// The course version, set when built (see the top of this file).
const COURSE: bool = option_env!("PROOF_COURSE").is_some();
/// What the walk calls a paper.
const PART: &str = if COURSE { "part" } else { "paper" };
/// A web page has no quitting: Q starts the walk again there.
const QUIT: &str = if cfg!(target_arch = "wasm32") { "" } else { "     Q quits" };

/// What a stone's view shows besides the stone.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Look { Stone, Books, Sundial, Tree, Candidates, Edge, Fork, Wall, Drift, Gate, Chess, Lego, View, Lines, Summit }

pub struct Stop {
    pub paper: u8,
    pub head: &'static str,
    pub look: Look,
    pub text: &'static str,
    pub objections: &'static [(&'static str, &'static str)],
}

fn paper_color(p: u8) -> Rgb {
    match p {
        1 => 0xf2b544,
        2 => 0x56b6ee,
        _ => 0xc590f2,
    }
}

/// Text as the course shows it: "paper" becomes "part".
fn as_course(s: &str) -> String {
    s.replace("the paper's", "this part's").replace("the paper ", "this part ").replace("paper", "part").replace("Paper", "Part")
}

/// Text as this build shows it.
fn say(s: &str) -> std::borrow::Cow<'_, str> {
    if COURSE { as_course(s).into() } else { s.into() }
}

/// A paper's title is the heading of its first stone.
fn paper_title(p: u8) -> &'static str { STOPS.iter().find(|s| s.paper == p).map(|s| s.head).unwrap_or("") }

fn sun() -> V3 { V3::new(-0.5, 0.48, -0.72).norm() }

// ─────────────────────────────── helpers ─────────────────────────────

fn fbm(x: f32, y: f32, octaves: u32, seed: u32) -> f32 { funkey::noise::fbm(x, y, octaves, seed, 64) }
fn tnoise(u: f32, v: f32, octaves: u32, seed: u32) -> f32 { funkey::noise::fbm(u * 8.0, v * 8.0, octaves, seed, 8) }
fn lerp(a: Rgb, b: Rgb, t: f32) -> Rgb { funkey::raster::blend(a, b, t.clamp(0.0, 1.0)) }
fn scale(c: Rgb, k: f32) -> Rgb {
    let (r, g, b) = parts(c);
    rgb((r as f32 * k).clamp(0.0, 255.0) as u8, (g as f32 * k).clamp(0.0, 255.0) as u8, (b as f32 * k).clamp(0.0, 255.0) as u8)
}
fn mul3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] { [a[0] * b[0], a[1] * b[1], a[2] * b[2]] }
fn lerp3(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] { [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t] }
/// The way from angle `a` to angle `b`, the short way round.
fn turn(a: f32, b: f32) -> f32 { (b - a + PI).rem_euclid(TAU) - PI }
fn alerp(a: f32, b: f32, t: f32) -> f32 { a + turn(a, b) * t }
fn flat(x: f32, z: f32) -> V3 { V3::new(x, ground(x, z), z) }

// ───────────────────────────── textures ──────────────────────────────

fn grass_tex() -> Texture {
    Texture::from_fn(256, 256, |x, y| {
        let (u, v) = (x as f32 / 256.0, y as f32 / 256.0);
        let n1 = tnoise(u, v, 5, 31);
        let n2 = tnoise(u, v, 3, 33);
        let n3 = noise2(u * 64.0, v * 64.0, 64, 64, 35);
        let mut c = lerp(0x4a7a2c, 0x7fa546, n1);
        if n2 < 0.42 { c = lerp(c, 0x365c22, (0.42 - n2) * 6.0); }
        if n2 > 0.66 { c = lerp(c, 0x8a7a48, (n2 - 0.66) * 4.0); }
        scale(c, 0.85 + n3 * 0.3)
    })
}

fn dirt_tex() -> Texture {
    Texture::from_fn(128, 128, |x, y| {
        let (u, v) = (x as f32 / 128.0, y as f32 / 128.0);
        let n1 = tnoise(u, v, 5, 41);
        let n3 = noise2(u * 32.0, v * 32.0, 32, 32, 45);
        let mut c = lerp(0x75603f, 0x9a8158, n1);
        if hash(x as i32, y as i32, 47) > 0.99 { c = 0xa49e92; }
        scale(c, 0.85 + n3 * 0.3)
    })
}

fn rock_tex() -> Texture {
    Texture::from_fn(256, 256, |x, y| {
        let (u, v) = (x as f32 / 256.0, y as f32 / 256.0);
        let n1 = tnoise(u, v, 6, 61);
        let n2 = noise2(u * 32.0, v * 32.0, 32, 32, 63);
        let strata = ((v * 24.0 + n1 * 3.0).sin() * 0.5 + 0.5) * 0.12;
        scale(lerp(0x7d7770, 0x9c968c, n1), 0.8 + n2 * 0.4 - strata)
    })
}

/// Grey granite for the standing stones, with flecks and lichen.
fn granite_tex() -> Texture {
    Texture::from_fn(128, 128, |x, y| {
        let (u, v) = (x as f32 / 128.0, y as f32 / 128.0);
        let n = tnoise(u, v, 5, 81);
        let lichen = tnoise(u * 0.5, v * 0.5, 3, 83);
        let mut c = lerp(0x77736c, 0xa8a398, n);
        let h = hash(x as i32, y as i32, 85);
        if h > 0.93 { c = scale(c, 0.7); } else if h < 0.05 { c = scale(c, 1.2); }
        if lichen > 0.6 { c = lerp(c, 0x9aa25a, (lichen - 0.6) * 2.5); }
        c
    })
}

fn pine_tex() -> Texture {
    Texture::from_fn(128, 256, |x, y| {
        let (u, v) = ((x as f32 + 0.5) / 128.0, (y as f32 + 0.5) / 256.0);
        let cx = (u - 0.5) * 2.0;
        if v > 0.86 { return if cx.abs() < 0.07 { lerp(0x4a3320, 0x6b4a2e, hash(x as i32, y as i32, 3)) } else { CUTOUT }; }
        if v < 0.04 { return CUTOUT; }
        let t = (v - 0.04) / 0.82;
        let saw = (t * 6.0).fract();
        let width = t.powf(0.8) * 0.95 * (0.55 + 0.45 * saw);
        let edge = noise2(u * 16.0, v * 32.0, 16, 32, 71) * 0.14;
        if cx.abs() > width + edge - 0.07 { return CUTOUT; }
        let n = noise2(u * 32.0, v * 64.0, 32, 64, 73);
        scale(lerp(0x22441a, 0x3f6b2a, n), (1.0 - 0.3 * cx) * (0.72 + 0.28 * saw))
    })
}

/// A broad tree: a trunk under a round, lumpy crown.
fn oak_tex() -> Texture {
    Texture::from_fn(128, 128, |x, y| {
        let (u, v) = ((x as f32 + 0.5) / 128.0, (y as f32 + 0.5) / 128.0);
        let cx = u - 0.5;
        if v > 0.62 { return if cx.abs() < 0.05 + (v - 0.62) * 0.15 { lerp(0x3e2c1c, 0x5e4430, hash(x as i32, y as i32, 5)) } else { CUTOUT }; }
        let (dx, dy) = (cx * 1.05, v - 0.36);
        let n = noise2(u * 10.0, v * 10.0, 10, 10, 91);
        if (dx * dx + dy * dy).sqrt() > 0.36 + n * 0.12 { return CUTOUT; }
        let g = noise2(u * 24.0, v * 24.0, 24, 24, 93);
        scale(lerp(0x2f5a24, 0x6a9c42, g), 0.62 + 0.55 * (0.62 - v) + 0.25 * (0.3 - dx))
    })
}

fn bush_tex() -> Texture {
    Texture::from_fn(64, 64, |x, y| {
        let (u, v) = ((x as f32 + 0.5) / 64.0, (y as f32 + 0.5) / 64.0);
        let (dx, dy) = ((u - 0.5) * 1.1, v - 0.62);
        let n = noise2(u * 8.0, v * 8.0, 8, 8, 101);
        if (dx * dx + dy * dy).sqrt() > 0.36 + n * 0.1 || v > 0.97 { return CUTOUT; }
        let g = noise2(u * 16.0, v * 16.0, 16, 16, 103);
        scale(lerp(0x2c5a26, 0x5a9440, g), 0.6 + 0.5 * (1.0 - v) + 0.2 * (0.5 - dx))
    })
}

fn boulder_tex() -> Texture {
    Texture::from_fn(64, 32, |x, y| {
        let (u, v) = ((x as f32 + 0.5) / 64.0, (y as f32 + 0.5) / 32.0);
        let (dx, dy) = ((u - 0.5) * 1.05, (v - 0.75) * 1.6);
        let n = noise2(u * 8.0, v * 8.0, 8, 8, 111);
        if (dx * dx + dy * dy).sqrt() > 0.42 + n * 0.08 { return CUTOUT; }
        let g = noise2(u * 16.0, v * 16.0, 16, 16, 113);
        scale(lerp(0x6e6a64, 0x9b968e, g), 0.75 + 0.35 * (1.0 - v) + 0.15 * (0.5 - dx))
    })
}

struct Tx { grass: usize, dirt: usize, rock: usize, granite: usize, pine: usize, oak: usize, bush: usize, boulder: usize }

// ─────────────────────────────── the land ────────────────────────────

/// How far the rim lies from the middle at angle `a`.
fn rim(a: f32) -> f32 { 300.0 + 16.0 * (a * 3.0 + 0.4).sin() + 9.0 * (a * 7.0 + 1.3).sin() + 4.0 * (a * 13.0).sin() }

/// The ground: fractal hills, rising to a ridged peak in the middle, and
/// a rounded lip at the rim.
fn ground(x: f32, z: f32) -> f32 {
    let r = (x * x + z * z).sqrt();
    let (fx, fz) = (x / 150.0 + 20.0, z / 150.0 + 20.0);
    let hills = fbm(fx, fz, 6, 11);
    let peak = (-(r / 125.0).powi(2)).exp();
    let crags = ridged(fx * 0.8, fz * 0.8, 5, 29) * smooth((r / 45.0).clamp(0.0, 1.0));
    let lip = smooth(((r - rim(z.atan2(x)) + 26.0) / 26.0).clamp(0.0, 1.0));
    4.0 + hills * 24.0 + peak * (78.0 + crags * 60.0) - lip * 7.0
}

fn normal_at(x: f32, z: f32, e: f32) -> V3 {
    let (dx, dz) = (ground(x + e, z) - ground(x - e, z), ground(x, z + e) - ground(x, z - e));
    V3::new(-dx, 2.0 * e, -dz).norm()
}

/// How much sun reaches a point: marched over the ground towards the sun.
fn shadow(p: V3) -> f32 {
    let s = sun();
    let mut q = p;
    for _ in 0..40 {
        q = q.add(s.mul(6.0));
        if q.y > 160.0 { break; }
        if ground(q.x, q.z) > q.y { return 0.0; }
    }
    1.0
}

/// The light at a surface: warm sun where it falls, cool sky elsewhere.
fn light(n: V3, shade: f32) -> [f32; 3] {
    let d = n.dot(sun()).max(0.0) * shade * 0.95;
    let sky = 0.52;
    [sky * 0.62 + d, sky * 0.68 + d * 0.94, sky * 0.82 + d * 0.82]
}

const SPOKES: usize = 160;
const RINGS: usize = 50;

/// The island's top as rings round the middle, out to the rim, cut into
/// slices the scene can skip.
fn build_land(tx: &Tx) -> Vec<Model> {
    let corner = |k: usize, j: usize| {
        let a = k as f32 / SPOKES as f32 * TAU;
        let r = j as f32 / RINGS as f32 * rim(a);
        let (x, z) = (r * a.cos(), r * a.sin());
        let h = ground(x, z);
        let n = normal_at(x, z, 2.5);
        let patch = fbm(x / 90.0 + 23.0, z / 90.0 + 27.0, 3, 121);
        let dry = lerp3([0.92, 0.97, 0.9], [1.14, 1.05, 0.78], smooth(((patch - 0.42) * 3.5).clamp(0.0, 1.0)));
        Vert { p: V3::new(x, h, z), u: x / 7.0, v: z / 7.0, lit: mul3(light(n, shadow(V3::new(x, h + 0.5, z))), dry) }
    };
    let verts: Vec<Vert> = (0..=RINGS).flat_map(|j| (0..=SPOKES).map(move |k| (k, j))).map(|(k, j)| corner(k % SPOKES, j)).collect();
    let at = |k: usize, j: usize| verts[j * (SPOKES + 1) + k];
    let mut out = Vec::new();
    let (ks, js) = (16, 10);
    for j0 in (0..RINGS).step_by(js) {
        for k0 in (0..SPOKES).step_by(ks) {
            let mut m = Model::new();
            for j in j0..(j0 + js).min(RINGS) {
                for k in k0..k0 + ks {
                    let (a, b, c, d) = (at(k, j), at(k + 1, j), at(k + 1, j + 1), at(k, j + 1));
                    let up = b.p.sub(a.p).cross(c.p.sub(a.p)).norm().y.max(d.p.sub(a.p).cross(c.p.sub(a.p)).norm().y.abs());
                    let high = (a.p.y + c.p.y) / 2.0 > 96.0;
                    let mat = if high || up < 0.78 { Mat::Tex(tx.rock) } else { Mat::Tex(tx.grass) };
                    m.quad(a, b, c, d, mat);
                }
            }
            m.bound();
            out.push(m);
        }
    }
    out
}

/// Under the rim: a cliff, then rock tapering to a point far below.
fn build_underside(tx: &Tx) -> Model {
    let mut m = Model::new();
    let n = SPOKES;
    let ring = |k: usize, depth: f32, shrink: f32| {
        let a = (k % n) as f32 / n as f32 * TAU;
        let r = rim(a) * shrink;
        let (x, z) = (rim(a) * a.cos(), rim(a) * a.sin());
        let jag = hash(k as i32 % n as i32, (depth * 10.0) as i32, 7) * 8.0;
        let y = if depth == 0.0 { ground(x, z) } else { ground(x, z) - depth - jag };
        let p = V3::new(r * a.cos(), y, r * a.sin());
        let out = V3::new(a.cos(), -0.2 * depth.min(1.0), a.sin()).norm();
        Vert { p, u: a * 40.0 / 7.0, v: -y / 7.0, lit: light(out, 1.0) }
    };
    let levels = [(0.0, 1.0), (22.0, 0.97), (60.0, 0.86), (120.0, 0.62), (190.0, 0.34), (250.0, 0.1)];
    for w in levels.windows(2) {
        for k in 0..n {
            let (a, b) = (ring(k, w[0].0, w[0].1), ring(k + 1, w[0].0, w[0].1));
            let (c, d) = (ring(k + 1, w[1].0, w[1].1), ring(k, w[1].0, w[1].1));
            // Seen from outside: the faces wind outwards.
            m.quad(b, a, d, c, Mat::Tex(tx.rock));
        }
    }
    m.bound();
    m
}

// ─────────────────────────────── the path ────────────────────────────

/// The path: along the rim for the first paper, then a spiral up to the
/// summit.
fn way() -> Vec<(f32, f32)> {
    let (a1, turns) = (2.7f32, 1.35f32);
    let a2 = a1 + TAU * turns;
    let mut v = Vec::new();
    let mut a = 0.0f32;
    while a < a2 {
        let r = if a < a1 { 266.0 } else { 266.0 - (a - a1) / (a2 - a1) * 246.0 };
        v.push((r * a.cos(), r * a.sin()));
        a += 4.0 / r;
    }
    v.push((0.0, 0.0));
    v
}

/// A strip of dirt along `pts`, `half` metres either side.
fn strip(m: &mut Model, pts: &[(f32, f32)], half: f32, tx: &Tx) {
    let mut along = 0.0f32;
    for w in pts.windows(2) {
        let ((x0, z0), (x1, z1)) = (w[0], w[1]);
        let (dx, dz) = (x1 - x0, z1 - z0);
        let len = (dx * dx + dz * dz).sqrt().max(1e-3);
        let (nx, nz) = (dz / len * half, -dx / len * half);
        let at = |x: f32, z: f32, side: f32, s: f32| {
            let (x, z) = (x + nx * side, z + nz * side);
            let y = ground(x, z) + 0.08;
            Vert { p: V3::new(x, y, z), u: side * 0.5 + 0.5, v: s / 4.0, lit: light(normal_at(x, z, 2.0), shadow(V3::new(x, y + 0.3, z))) }
        };
        m.quad(at(x1, z1, -1.0, along + len), at(x1, z1, 1.0, along + len), at(x0, z0, 1.0, along), at(x0, z0, -1.0, along), Mat::Tex(tx.dirt));
        along += len;
    }
}

// ─────────────────────────────── the props ───────────────────────────

/// A box `w` wide, `h` high and `d` deep standing on `base`, turned
/// `yaw` round its middle.
fn boxed(m: &mut Model, base: V3, w: f32, h: f32, d: f32, yaw: f32, mat: Mat) {
    let b = Model::block(V3::new(-w / 2.0, 0.0, -d / 2.0), V3::new(w / 2.0, h, d / 2.0), mat, 2.0, 2.0);
    m.extend(&b, &M4::rotate_y(yaw).then(&M4::translate(base)));
}

/// A post: a tube with a cone for a lid.
fn post(m: &mut Model, base: V3, r: f32, h: f32, lid: f32, mat: Mat) {
    m.extend(&Model::cylinder(base, r, h, 10, mat, 2.0), &I);
    m.extend(&Model::cone(V3::new(base.x, base.y + h, base.z), r, lid.max(0.02), 10, mat, 2.0), &I);
}

/// A standing stone facing `eye`, with a band of its paper's colour on top.
fn standing_stone(m: &mut Model, at: V3, eye: V3, paper: u8, big: f32, tx: &Tx) {
    let yaw = (-(eye.x - at.x)).atan2(-(eye.z - at.z));
    let (w, h, d) = (1.5 * big, 3.2 * big, 0.6 * big);
    let base = V3::new(at.x, at.y - 0.4, at.z);
    boxed(m, base, w, h, d, yaw, Mat::Tex(tx.granite));
    boxed(m, V3::new(at.x, base.y + h, at.z), w * 0.94, 0.16 * big, d * 0.94, yaw, Mat::Flat(paper_color(paper)));
}

/// Where the ground is highest under a square `half` wide round `c`.
fn top_under(c: V3, half: f32) -> f32 {
    let mut y = f32::MIN;
    for i in -2..=2 { for j in -2..=2 { y = y.max(ground(c.x + i as f32 * half / 2.0, c.z + j as f32 * half / 2.0)); } }
    y
}

/// The geometry books, each copied from the one before, in a row that
/// runs out over the rim into the light with no first copy.
fn books(m: &mut Model, start: V3, dir: (f32, f32)) {
    let covers = [0x7a2e22, 0x2e4a6a, 0x3f5a2a, 0x6a4a1e, 0x502848, 0x8a6a2a];
    let yaw = dir.0.atan2(dir.1);
    let level = start.y;
    for i in 0..140 {
        let d = 1.2 + i as f32 * 1.1;
        let (x, z) = (start.x + dir.0 * d, start.z + dir.1 * d);
        let under = ground(x, z);
        let y = if (x * x + z * z).sqrt() < rim(z.atan2(x)) - 1.0 { under.max(level - 6.0) } else { level };
        let c = covers[(hash(i, 3, 9) * covers.len() as f32) as usize % covers.len()];
        boxed(m, V3::new(x, y, z), 0.75, 1.05, 0.24, yaw + PI / 2.0, Mat::Flat(c));
        boxed(m, V3::new(x, y + 1.05, z), 0.7, 0.03, 0.2, yaw + PI / 2.0, Mat::Flat(0xe8dcc0));
    }
}

fn sundial(m: &mut Model, at: V3, tx: &Tx) {
    m.extend(&Model::cylinder(V3::new(at.x, at.y - 0.3, at.z), 0.4, 1.0, 12, Mat::Tex(tx.granite), 2.0), &I);
    let top = at.y + 0.7;
    let face = Mat::Flat(0xd8cfb8);
    m.extend(&Model::cylinder(V3::new(at.x, top, at.z), 1.0, 0.1, 24, face, 2.0), &I);
    m.extend(&Model::cone(V3::new(at.x, top + 0.1, at.z), 1.0, 0.01, 24, face, 2.0), &I);
    // The hours round the edge, and the gnomon, a thin wedge.
    for k in 0..12 {
        let a = k as f32 / 12.0 * TAU;
        boxed(m, V3::new(at.x + a.cos() * 0.82, top + 0.1, at.z + a.sin() * 0.82), 0.05, 0.03, 0.2, PI / 2.0 - a, Mat::Flat(0x3a3028));
    }
    let v = |x: f32, y: f32, z: f32| Vert::new(V3::new(at.x + x, top + 0.11 + y, at.z + z), 0.0, 0.0, 1.0);
    m.tri(v(0.0, 0.0, -0.7), v(0.0, 0.0, 0.5), v(0.0, 0.55, -0.7), Mat::Flat(0x8a6a3a));
    m.tri(v(0.0, 0.0, 0.5), v(0.0, 0.0, -0.7), v(0.0, 0.55, -0.7), Mat::Flat(0x8a6a3a));
}

/// The eight candidates that fail, in a ring: each a pillar with a top of
/// its own, and every one standing on the island.
fn candidates(m: &mut Model, c: V3, tx: &Tx) {
    for i in 0..8 {
        let a = i as f32 / 8.0 * TAU;
        let (x, z) = (c.x + a.cos() * 8.0, c.z + a.sin() * 8.0);
        let y = ground(x, z) - 0.3;
        let h = 2.4 + (i % 3) as f32 * 0.5;
        boxed(m, V3::new(x, y, z), 1.1, h, 1.1, a, Mat::Tex(tx.granite));
        let t = V3::new(x, y + h, z);
        match i {
            0 => { m.extend(&Model::cone(t, 0.7, 1.4, 10, Mat::Flat(0xd8ac3a), 2.0), &I); }
            1 => boxed(m, t, 0.9, 0.9, 0.9, a + 0.6, Mat::Flat(0x4c7fd0)),
            2 => post(m, t, 0.5, 0.9, 0.5, Mat::Flat(0x9a9aa6)),
            3 => post(m, t, 0.6, 0.3, 0.9, Mat::Flat(0x30384a)),
            4 => { for k in 0..3 { boxed(m, V3::new(x + (k as f32 - 1.0) * 0.35, t.y + k as f32 * 0.32, z), 0.4, 0.4, 0.4, a + k as f32, Mat::Flat(0xb05a9a)); } }
            5 => { for (k, col) in [0xd03028, 0xf2c81e, 0x1e5ab4, 0x2a9a3a].iter().enumerate() { boxed(m, V3::new(x, t.y + k as f32 * 0.4, z), 0.9, 0.4, 0.5, a, Mat::Flat(*col)); } }
            6 => boxed(m, t, 0.5, 2.6, 0.5, a, Mat::Flat(0xeeeae0)),
            _ => { for k in 0..5 { let b = k as f32 / 5.0 * TAU; boxed(m, V3::new(x + b.cos() * 0.4, t.y, z + b.sin() * 0.4), 0.18, 0.5, 0.18, b, Mat::Flat(0xe0b040)); } }
        }
    }
}

/// A wall across the end of a side path: something inside the ground
/// that binds the causing goes nowhere.
fn wall(m: &mut Model, at: V3, yaw: f32, tx: &Tx) {
    let (c, s) = (yaw.cos(), yaw.sin());
    let low = [-5.5f32, 0.0, 5.5].iter().map(|&d| ground(at.x + c * d, at.z - s * d)).fold(f32::MAX, f32::min);
    boxed(m, V3::new(at.x, low - 1.0, at.z), 11.0, 6.0, 1.4, yaw, Mat::Tex(tx.granite));
}

/// The end of a side path that keeps nothing: its slabs drift off.
fn drift(m: &mut Model, at: V3, dir: (f32, f32), tx: &Tx) {
    for i in 0..18 {
        let d = i as f32 * 1.6;
        let side = (hash(i, 1, 21) - 0.5) * (1.0 + d * 0.3);
        let (x, z) = (at.x + dir.0 * d + dir.1 * side, at.z + dir.1 * d - dir.0 * side);
        let y = ground(x, z) + d * d * 0.012 + hash(i, 2, 21) * d * 0.15;
        let slab = Model::block(V3::new(-1.0, -0.15, -1.0), V3::new(1.0, 0.15, 1.0), Mat::Tex(tx.dirt), 2.0, 2.0);
        let spin = M4::rotate_x((hash(i, 3, 21) - 0.5) * d * 0.06).then(&M4::rotate_z((hash(i, 4, 21) - 0.5) * d * 0.06)).then(&M4::rotate_y(hash(i, 5, 21) * TAU));
        m.extend(&slab, &spin.then(&M4::translate(V3::new(x, y, z))));
    }
}

/// An open gate over the path: what is left when the binder is gone.
fn gate(m: &mut Model, at: V3, yaw: f32, tx: &Tx) {
    let (s, c) = (yaw.sin(), yaw.cos());
    for side in [-1.0f32, 1.0] {
        let (x, z) = (at.x + c * 4.2 * side, at.z - s * 4.2 * side);
        boxed(m, V3::new(x, ground(x, z) - 0.5, z), 1.5, 8.0, 1.5, yaw, Mat::Tex(tx.granite));
    }
    let top = ground(at.x + c * 4.2, at.z - s * 4.2).max(ground(at.x - c * 4.2, at.z + s * 4.2)) + 7.5;
    boxed(m, V3::new(at.x, top, at.z), 11.0, 1.3, 1.8, yaw, Mat::Tex(tx.granite));
    boxed(m, V3::new(at.x, top + 1.3, at.z), 11.0, 0.2, 1.8, yaw, Mat::Flat(paper_color(2)));
}

/// A chess board with a game under way: rules that bind while the game
/// is played.
fn chess(m: &mut Model, c: V3, yaw: f32) {
    let sq = 2.0;
    let y = top_under(c, 9.0) + 0.2;
    boxed(m, V3::new(c.x, y - 9.0, c.z), 8.0 * sq + 1.2, 9.0, 8.0 * sq + 1.2, yaw, Mat::Flat(0x5a3a20));
    let (s, co) = (yaw.sin(), yaw.cos());
    let place = |i: f32, j: f32| V3::new(c.x + (i - 3.5) * sq * co + (j - 3.5) * sq * s, y, c.z - (i - 3.5) * sq * s + (j - 3.5) * sq * co);
    for i in 0..8 {
        for j in 0..8 {
            let col = if (i + j) % 2 == 0 { 0x2a2622 } else { 0xe8e0cc };
            boxed(m, place(i as f32, j as f32), sq, 0.06, sq, yaw, Mat::Flat(col));
        }
    }
    // (file, rank, piece, white): pawns, rooks, a knight, the queens and kings.
    let pieces = [(0, 1, 'p', true), (1, 1, 'p', true), (2, 3, 'p', true), (4, 3, 'p', true), (5, 1, 'p', true), (6, 2, 'p', true), (7, 1, 'p', true),
        (0, 0, 'r', true), (5, 0, 'r', true), (6, 0, 'k', true), (3, 2, 'q', true), (2, 2, 'n', true),
        (0, 6, 'p', false), (1, 5, 'p', false), (3, 4, 'p', false), (5, 6, 'p', false), (6, 6, 'p', false), (7, 5, 'p', false),
        (0, 7, 'r', false), (7, 7, 'r', false), (4, 7, 'k', false), (3, 6, 'q', false), (5, 5, 'n', false)];
    for (i, j, kind, white) in pieces {
        let p = place(i as f32, j as f32);
        let p = V3::new(p.x, y + 0.06, p.z);
        let mat = Mat::Flat(if white { 0xf2ecdc } else { 0x24201c });
        match kind {
            'p' => post(m, p, 0.32, 0.7, 0.45, mat),
            'r' => { post(m, p, 0.45, 1.2, 0.02, mat); boxed(m, V3::new(p.x, p.y + 1.2, p.z), 1.0, 0.3, 1.0, yaw, mat); }
            'n' => { post(m, p, 0.42, 0.9, 0.02, mat); boxed(m, V3::new(p.x, p.y + 0.9, p.z), 0.5, 0.8, 0.9, yaw + 0.5, mat); }
            'q' => post(m, p, 0.48, 1.7, 0.8, mat),
            _ => { post(m, p, 0.5, 2.0, 0.3, mat); boxed(m, V3::new(p.x, p.y + 2.3, p.z), 0.18, 0.7, 0.18, yaw, mat); boxed(m, V3::new(p.x, p.y + 2.65, p.z), 0.6, 0.18, 0.18, yaw, mat); }
        }
    }
}

/// A castle of toy bricks on a green base: more bricks, never another
/// kind of thing.
fn lego(m: &mut Model, c: V3, yaw: f32) {
    let y0 = top_under(c, 9.0) + 0.1;
    boxed(m, V3::new(c.x, y0 - 9.0, c.z), 17.0, 9.0, 17.0, yaw, Mat::Flat(0x2a9a3a));
    let colors = [0xd03028, 0xf2c81e, 0x1e5ab4, 0xf0f0f0, 0xd03028, 0x2a9a3a];
    let (s, co) = (yaw.sin(), yaw.cos());
    let at = |i: f32, j: f32, k: f32| V3::new(c.x + i * co + j * s, y0 + k * 1.0, c.z - i * s + j * co);
    let mut brick = |i: f32, j: f32, k: i32, along: bool, top: bool| {
        let col = colors[(hash(i as i32 * 7 + j as i32, k, 31) * colors.len() as f32) as usize % colors.len()];
        let p = at(i, j, k as f32);
        let (w, d) = if along { (2.0, 1.0) } else { (1.0, 2.0) };
        boxed(m, p, w * 0.98, 0.98, d * 0.98, yaw, Mat::Flat(col));
        if top {
            for n in [-0.5f32, 0.5] {
                let (di, dj) = if along { (n, 0.0) } else { (0.0, n) };
                let q = at(i + di, j + dj, k as f32 + 0.98);
                post(m, q, 0.28, 0.2, 0.02, Mat::Flat(col));
            }
        }
    };
    // Walls between four towers.
    for k in 0..4 {
        let off = if k % 2 == 0 { 0.0 } else { 1.0 };
        let mut i = -4.0 + off;
        while i <= 4.0 - off {
            for j in [-5.0f32, 5.0] { brick(i, j, k, true, k == 3); brick(j, i, k, false, k == 3); }
            i += 2.0;
        }
    }
    for (ti, tj) in [(-5.0f32, -5.0f32), (5.0, -5.0), (-5.0, 5.0), (5.0, 5.0)] {
        for k in 0..7 {
            let off = if k % 2 == 0 { 0.5 } else { -0.5 };
            brick(ti + off, tj - 0.5, k, true, k == 6);
            brick(ti - off, tj + 0.5, k, true, k == 6);
        }
    }
}

/// Two lines of small stones, each a line of kept commitments, running
/// to the stone from two sides.
fn lines(m: &mut Model, at: V3, eye: V3, tx: &Tx) {
    let away = (at.x - eye.x).atan2(at.z - eye.z);
    for side in [-1.0f32, 1.0] {
        let a = away + side * 0.75;
        for i in 1..16 {
            let d = 2.4 + i as f32 * 2.6;
            let (x, z) = (at.x + a.sin() * d, at.z + a.cos() * d);
            let s = 0.45 + hash(i, side as i32, 41) * 0.25;
            boxed(m, V3::new(x, ground(x, z) - 0.1, z), s, s * 1.3, s, hash(i, 2, 41) * TAU, Mat::Tex(tx.granite));
        }
    }
}

// ─────────────────────────────── the walk ────────────────────────────

/// Where the camera stands and looks.
#[derive(Clone, Copy, PartialEq, Debug)]
struct View { pos: V3, yaw: f32, pitch: f32 }

/// A stone's place: where it stands, where the camera stands to read it.
#[derive(Clone, Copy)]
struct Spot {
    s: f32,
    view: View,
    #[allow(dead_code)] // the tests read it
    stone: V3,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Kind { Walk, Fly }

#[derive(Clone, Copy, Debug)]
struct Move { kind: Kind, from: View, to: Target, s0: f32, s1: f32, t: f32, dur: f32 }

#[derive(Clone, Copy, PartialEq, Debug)]
enum Target { Stop(usize), End }

#[derive(Clone, Copy, Debug)]
enum Mode { Title, Stand, Moving(Move), End }

/// Something standing on the ground as a picture: a pine, an oak, a bush, a rock.
struct Plant { pos: V3, w: f32, h: f32, tex: usize, lit: [f32; 3], far: f32 }

struct Walk {
    scene: Scene,
    land: Vec<Model>,
    under: Model,
    path: Model,
    props: Vec<Model>,
    plants: Vec<Plant>,
    clouds: Vec<f32>,
    pts: Vec<(f32, f32)>,
    cum: Vec<f32>,
    spots: Vec<Spot>,
    mode: Mode,
    /// The stone last stood at, or about to be.
    at: usize,
    page: usize,
    scroll: usize,
    scroll_t: f32,
    small: Frame,
    /// The land as last painted, and from where: reading and scrolling
    /// paint only the text.
    cache: Frame,
    cached: Option<View>,
    paint_ms: f64,
}

fn title_view() -> View { View { pos: V3::new(0.0, 215.0, -680.0), yaw: 0.0, pitch: -0.30 - ABOVE_PANEL } }
fn end_view() -> View { look(V3::new(-90.0, 470.0, -560.0), V3::new(0.0, 20.0, 0.0)) }

/// The view from `eye` with `target` a little above the panel.
fn look(eye: V3, target: V3) -> View {
    let (dx, dy, dz) = (target.x - eye.x, target.y - eye.y, target.z - eye.z);
    View { pos: eye, yaw: dx.atan2(dz), pitch: dy.atan2((dx * dx + dz * dz).sqrt()) - ABOVE_PANEL }
}

impl Walk {
    fn new() -> Walk {
        #[cfg(not(target_arch = "wasm32"))]
        let t0 = std::time::Instant::now();
        let mut scene = Scene::new(SW, SH);
        scene.fog = Some((HAZE, 1300.0));
        scene.smooth = true;
        let tx = Tx {
            grass: scene.texture(grass_tex()), dirt: scene.texture(dirt_tex()), rock: scene.texture(rock_tex()), granite: scene.texture(granite_tex()),
            pine: scene.texture(pine_tex()), oak: scene.texture(oak_tex()), bush: scene.texture(bush_tex()), boulder: scene.texture(boulder_tex()),
        };
        let pts = way();
        let mut cum = vec![0.0f32];
        for w in pts.windows(2) { cum.push(cum.last().unwrap() + ((w[1].0 - w[0].0).powi(2) + (w[1].1 - w[0].1).powi(2)).sqrt()); }
        let clouds = (0..CLOUD * CLOUD).map(|i| fbm((i % CLOUD) as f32 / CLOUD as f32 * 8.0, (i / CLOUD) as f32 / CLOUD as f32 * 8.0, 5, 5)).collect();
        let mut w = Walk {
            scene, land: build_land(&tx), under: build_underside(&tx), path: Model::new(), props: Vec::new(), plants: Vec::new(), clouds, pts, cum,
            spots: Vec::new(), mode: Mode::Title, at: 0, page: 0, scroll: 0, scroll_t: 0.0,
            small: Frame::new(SW, SH), cache: Frame::new(W, H), cached: None, paint_ms: 0.0,
        };
        w.place(&tx);
        #[cfg(not(target_arch = "wasm32"))]
        if std::env::var_os("PROOF_BENCH").is_some() { eprintln!("built in {:.2} s", t0.elapsed().as_secs_f64()); }
        match std::env::var("PROOF_STOP").ok().as_deref() {
            Some("end") => { w.at = STOPS.len() - 1; w.mode = Mode::End; }
            Some(n) => if let Ok(n) = n.parse::<usize>() { w.at = n.clamp(1, STOPS.len()) - 1; w.mode = Mode::Stand; },
            None => {}
        }
        w
    }

    fn total(&self) -> f32 { *self.cum.last().unwrap() }

    /// The point `s` metres along the path.
    fn point(&self, s: f32) -> (f32, f32) {
        let s = s.clamp(0.0, self.total());
        let i = self.cum.partition_point(|&c| c < s).clamp(1, self.pts.len() - 1);
        let t = (s - self.cum[i - 1]) / (self.cum[i] - self.cum[i - 1]).max(1e-3);
        let (a, b) = (self.pts[i - 1], self.pts[i]);
        (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t)
    }

    fn heading(&self, s: f32) -> f32 {
        let (a, b) = (self.point(s - 3.0), self.point(s + 3.0));
        (b.0 - a.0).atan2(b.1 - a.1)
    }

    /// Lay out the stones, their views, the side paths and the props,
    /// then plant the trees where nothing else stands.
    fn place(&mut self, tx: &Tx) {
        let n = STOPS.len();
        let (first, last) = (14.0, self.total() - 18.0);
        let mut side_paths: Vec<Vec<(f32, f32)>> = Vec::new();
        let mut keep_clear: Vec<(f32, f32, f32)> = Vec::new();
        for (i, stop) in STOPS.iter().enumerate() {
            let s = first + i as f32 * (last - first) / (n - 1) as f32;
            let (x, z) = self.point(s);
            let r = (x * x + z * z).sqrt().max(1.0);
            let (inx, inz) = (-x / r, -z / r);
            let h = self.heading(s);
            let (fx, fz) = (h.sin(), h.cos());
            let mut eye = V3::new(x, ground(x, z) + 1.7, z);
            let off = |ds: f32, side: f32| { let (px, pz) = self.point(s + ds); flat(px + inx * side, pz + inz * side) };
            let mut stone = off(12.0, 4.5);
            let mut anchor = stone;
            let mut target = V3::new(stone.x, stone.y + 1.4, stone.z);
            let mut m = Model::new();
            match stop.look {
                Look::Books => {
                    stone = off(10.0, -6.0);
                    anchor = off(13.0, -6.0);
                    books(&mut m, anchor, (-inx, -inz));
                    let t = off(12.0, -18.0);
                    target = V3::new(t.x, eye.y - 1.0, t.z);
                }
                Look::Sundial => {
                    anchor = off(9.0, 2.5);
                    sundial(&mut m, anchor, tx);
                    target = V3::new((stone.x + anchor.x) / 2.0, stone.y + 1.0, (stone.z + anchor.z) / 2.0);
                }
                Look::Tree => {
                    anchor = flat(stone.x + inx * 12.0 + fx * 4.0, stone.z + inz * 12.0 + fz * 4.0);
                    self.plants.push(Plant { pos: V3::new(anchor.x, anchor.y - 0.5, anchor.z), w: 14.0, h: 15.0, tex: tx.oak, lit: [1.0, 1.0, 0.95], far: 900.0 });
                    target = V3::new((stone.x + anchor.x) / 2.0, stone.y + 5.0, (stone.z + anchor.z) / 2.0);
                }
                Look::Candidates => {
                    stone = off(20.0, 9.0);
                    anchor = off(13.0, 17.0);
                    candidates(&mut m, anchor, tx);
                    target = V3::new(anchor.x, anchor.y + 1.6, anchor.z);
                }
                Look::Edge => {
                    stone = off(7.0, -6.0);
                    let a = z.atan2(x);
                    let reach = rim(a) - r + 30.0;
                    target = V3::new(eye.x - inx * reach + fx * 12.0, eye.y - 16.0, eye.z - inz * reach + fz * 12.0);
                }
                Look::Fork => { target = { let p = off(36.0, 0.0); V3::new(p.x, p.y + 1.5, p.z) }; }
                Look::Wall | Look::Drift => {
                    let (sx, sz) = self.point(s - 4.0);
                    let dir = ((-inx * 0.75 + fx * 0.66), (-inz * 0.75 + fz * 0.66));
                    let l = (dir.0 * dir.0 + dir.1 * dir.1).sqrt();
                    let dir = (dir.0 / l, dir.1 / l);
                    let len = 24.0;
                    side_paths.push((0..=8).map(|k| (sx + dir.0 * len * k as f32 / 8.0, sz + dir.1 * len * k as f32 / 8.0)).collect());
                    anchor = flat(sx + dir.0 * len, sz + dir.1 * len);
                    keep_clear.push((anchor.x, anchor.z, 14.0));
                    if stop.look == Look::Wall { wall(&mut m, flat(sx + dir.0 * (len + 1.0), sz + dir.1 * (len + 1.0)), dir.0.atan2(dir.1), tx); } else { drift(&mut m, anchor, dir, tx); }
                    target = V3::new(anchor.x, anchor.y + 2.0, anchor.z);
                }
                Look::Gate => {
                    stone = off(8.0, -4.0);
                    anchor = off(22.0, 0.0);
                    gate(&mut m, anchor, self.heading(s + 22.0), tx);
                    target = V3::new(anchor.x, anchor.y + 4.0, anchor.z);
                }
                Look::Chess => {
                    anchor = off(10.0, -16.0);
                    eye.y += 6.0;
                    chess(&mut m, anchor, h);
                    target = V3::new(anchor.x, top_under(anchor, 9.0), anchor.z);
                }
                Look::Lego => {
                    anchor = off(12.0, -25.0);
                    eye.y += 5.0;
                    lego(&mut m, anchor, h + 0.3);
                    target = V3::new(anchor.x, top_under(anchor, 9.0) + 2.0, anchor.z);
                }
                Look::View => {
                    stone = off(-6.0, 4.0);
                    let reach = rim(z.atan2(x)) - r + 60.0;
                    target = V3::new(eye.x - inx * reach, 0.0, eye.z - inz * reach);
                }
                Look::Lines => lines(&mut m, stone, eye, tx),
                Look::Summit => {
                    let (ex, ez) = *self.pts.last().unwrap();
                    stone = flat(ex, ez);
                    target = V3::new(stone.x, stone.y + 3.0, stone.z);
                }
                Look::Stone => {}
            }
            let big = if stop.look == Look::Summit { 1.7 } else { 1.0 };
            standing_stone(&mut m, stone, eye, stop.paper, big, tx);
            keep_clear.push((stone.x, stone.z, 6.0));
            if !matches!(stop.look, Look::Stone | Look::Edge | Look::Fork | Look::View | Look::Summit) { keep_clear.push((anchor.x, anchor.z, 16.0)); }
            m.relight(|p, nrm| { let l = light(nrm, shadow(V3::new(p.x, p.y + 0.3, p.z))); [l[0] + 0.15, l[1] + 0.15, l[2] + 0.15] });
            m.bound();
            self.props.push(m);
            self.spots.push(Spot { s, view: look(eye, target), stone });
        }
        let mut path = Model::new();
        strip(&mut path, &self.pts, 1.8, tx);
        for sp in &side_paths { strip(&mut path, sp, 1.3, tx); }
        path.bound();
        self.path = path;
        self.plant(tx, &keep_clear, &side_paths);
    }

    fn dist_to_path(&self, x: f32, z: f32) -> f32 {
        let mut best = f32::INFINITY;
        for w in self.pts.windows(2) {
            let ((x0, z0), (x1, z1)) = (w[0], w[1]);
            if (x - x0).abs() > best + 6.0 && (z - z0).abs() > best + 6.0 { continue; }
            let (dx, dz) = (x1 - x0, z1 - z0);
            let t = (((x - x0) * dx + (z - z0) * dz) / (dx * dx + dz * dz).max(1e-6)).clamp(0.0, 1.0);
            best = best.min(((x0 + dx * t - x).powi(2) + (z0 + dz * t - z).powi(2)).sqrt());
        }
        best
    }

    fn plant(&mut self, tx: &Tx, clear: &[(f32, f32, f32)], side_paths: &[Vec<(f32, f32)>]) {
        let mut rng = Rng::new(11);
        let free = |w: &Walk, x: f32, z: f32, gap: f32| {
            let r = (x * x + z * z).sqrt();
            r < rim(z.atan2(x)) - 5.0
                && clear.iter().all(|&(cx, cz, cr)| (x - cx).powi(2) + (z - cz).powi(2) > cr * cr)
                && side_paths.iter().flatten().all(|&(px, pz)| (x - px).powi(2) + (z - pz).powi(2) > 25.0)
                && w.dist_to_path(x, z) > gap
        };
        for _ in 0..2600 {
            let (x, z) = (rng.range(-320.0, 320.0), rng.range(-320.0, 320.0));
            let h = ground(x, z);
            if h > 92.0 || normal_at(x, z, 3.0).y < 0.82 { continue; }
            let density = fbm(x / 120.0 + 29.0, z / 120.0 + 24.0, 3, 91);
            if density < 0.46 || rng.float() > (density - 0.46) * 4.0 || !free(self, x, z, 9.0) { continue; }
            let oak = rng.chance(0.25);
            let height = if oak { rng.range(7.0, 11.0) } else { rng.range(9.0, 16.0) };
            let lit = light(V3::new(0.0, 1.0, 0.0), shadow(V3::new(x, h + 5.0, z)));
            self.plants.push(Plant { pos: V3::new(x, h - 0.4, z), w: if oak { height * 0.95 } else { height * 0.5 }, h: height, tex: if oak { tx.oak } else { tx.pine },
                lit: [lit[0] * 0.9, lit[1] * 0.9, lit[2] * 0.9], far: 700.0 });
        }
        for _ in 0..1600 {
            let (x, z) = (rng.range(-320.0, 320.0), rng.range(-320.0, 320.0));
            if !free(self, x, z, 2.8) || self.dist_to_path(x, z) > 50.0 { continue; }
            let h = ground(x, z);
            let rock = h > 80.0 || rng.chance(0.35);
            let w = if rock { rng.range(0.8, 2.4) } else { rng.range(1.2, 2.4) };
            let lit = light(V3::new(0.0, 1.0, 0.0), shadow(V3::new(x, h + 0.8, z)));
            self.plants.push(Plant { pos: V3::new(x, h - 0.15, z), w, h: if rock { w * 0.5 } else { w * 0.9 }, tex: if rock { tx.boulder } else { tx.bush },
                lit: [lit[0] * 0.9, lit[1] * 0.9, lit[2] * 0.9], far: 180.0 });
        }
    }

    /// Where the camera is now.
    fn view(&self) -> View {
        match self.mode {
            Mode::Title => title_view(),
            Mode::Stand => self.spots[self.at].view,
            Mode::End => end_view(),
            Mode::Moving(m) => self.move_view(&m),
        }
    }

    fn target_view(&self, t: Target) -> View {
        match t {
            Target::Stop(i) => self.spots[i].view,
            Target::End => end_view(),
        }
    }

    fn move_view(&self, m: &Move) -> View {
        let e = smooth(m.t.clamp(0.0, 1.0));
        let to = self.target_view(m.to);
        match m.kind {
            Kind::Fly => {
                let span = m.from.pos.sub(to.pos).len();
                let arc = (span * 0.25).min(140.0) * (PI * e).sin();
                let p = m.from.pos.lerp(to.pos, e);
                View { pos: V3::new(p.x, p.y + arc, p.z), yaw: alerp(m.from.yaw, to.yaw, e), pitch: m.from.pitch + (to.pitch - m.from.pitch) * e - 0.25 * (PI * e).sin() * (span / 300.0).min(1.0) }
            }
            Kind::Walk => {
                let s = m.s0 + (m.s1 - m.s0) * e;
                let (x, z) = self.point(s);
                let lift = (m.s1 - m.s0).abs().min(80.0) * 0.07 * (PI * e).sin();
                let pos = V3::new(x, ground(x, z) + 1.7 + lift, z);
                let ahead = if m.s1 >= m.s0 { 0.0 } else { PI };
                let yaw_path = self.heading(s) + ahead;
                let w0 = 1.0 - smooth((m.t / 0.35).clamp(0.0, 1.0));
                let w1 = smooth(((m.t - 0.6) / 0.4).clamp(0.0, 1.0));
                let yaw = alerp(alerp(yaw_path, m.from.yaw, w0), to.yaw, w1);
                let pitch_path = -0.1 - ABOVE_PANEL * 0.5;
                let pitch = {
                    let p = pitch_path + (m.from.pitch - pitch_path) * w0;
                    p + (to.pitch - p) * w1
                };
                // Some stones are read from a rise: ease in and out of it.
                let pos = pos.lerp(m.from.pos, w0).lerp(to.pos, w1);
                View { pos, yaw, pitch }
            }
        }
    }

    /// The path position now, for a walk planned from where the camera is.
    fn s_now(&self) -> Option<f32> {
        match self.mode {
            Mode::Stand => Some(self.spots[self.at].s),
            Mode::Moving(m) if m.kind == Kind::Walk => Some(m.s0 + (m.s1 - m.s0) * smooth(m.t.clamp(0.0, 1.0))),
            _ => None,
        }
    }

    /// Set off for stone `i`: walk if it is the next or the last, fly if
    /// it is further or the walk starts in the air.
    fn go(&mut self, to: Target) {
        let from = self.view();
        let m = match (to, self.s_now()) {
            (Target::Stop(i), Some(s0)) if (i as i32 - self.at as i32).abs() <= 1 => {
                let s1 = self.spots[i].s;
                Move { kind: Kind::Walk, from, to, s0, s1, t: 0.0, dur: ((s1 - s0).abs() / 24.0).clamp(1.6, 3.2) }
            }
            _ => {
                let span = from.pos.sub(self.target_view(to).pos).len();
                Move { kind: Kind::Fly, from, to, s0: 0.0, s1: 0.0, t: 0.0, dur: (span / 130.0).clamp(2.2, 6.0) }
            }
        };
        if let Target::Stop(i) = to { self.at = i; }
        self.page = 0;
        self.scroll = 0;
        self.mode = Mode::Moving(m);
    }

    /// The lines the panel shows now.
    fn lines(&self) -> (String, Rgb, Vec<String>) {
        let stop = &STOPS[self.at];
        if self.page == 0 { return (say(stop.head).into_owned(), paper_color(stop.paper), wrap(&say(stop.text), COLS)); }
        let (q, a) = stop.objections[self.page - 1];
        (say(q).into_owned(), OBJECTION, wrap(&say(a), COLS))
    }
}

/// Text cut into lines of at most `cols` characters: paragraphs keep a
/// blank line between them, and a numbered or dashed line keeps its own
/// line with the rest hanging under it.
fn wrap(text: &str, cols: usize) -> Vec<String> {
    let mut out = Vec::new();
    for (pi, para) in text.split("\n\n").enumerate() {
        if pi > 0 { out.push(String::new()); }
        for line in para.split('\n') {
            let hang = if line.starts_with("- ") || line.as_bytes().get(1) == Some(&b'.') { "   " } else { "" };
            let mut cur = String::new();
            for word in line.split_whitespace() {
                let len = cur.chars().count();
                if len > 0 && len + 1 + word.chars().count() > cols {
                    out.push(std::mem::take(&mut cur));
                    cur.push_str(hang);
                }
                if !cur.is_empty() && !cur.ends_with("   ") || (cur.len() == 3 && !hang.is_empty() && cur != hang) { cur.push(' '); }
                cur.push_str(word);
            }
            if !cur.is_empty() { out.push(cur); }
        }
    }
    out
}

/// Text in the 5 by 7 font, `k` times its size. The font has no ö, so
/// an o gets its two dots here.
fn write(f: &mut Frame, x: i32, y: i32, s: &str, c: Rgb, k: i32) -> i32 {
    let mut cx = x;
    for ch in s.chars() {
        if ch == 'ö' {
            f.text_scaled(cx, y, "o", c, true, k);
            f.rect(cx + k, y, k, k, c);
            f.rect(cx + 3 * k, y, k, k, c);
        } else {
            let mut b = [0u8; 4];
            f.text_scaled(cx, y, ch.encode_utf8(&mut b), c, true, k);
        }
        cx += 6 * k;
    }
    cx - x
}

fn write_width(s: &str, k: i32) -> i32 { s.chars().count() as i32 * 6 * k }

/// Darken the rows `y0..y1` towards the panel's colour.
fn shade(f: &mut Frame, y0: i32, y1: i32, k: f32) {
    for y in y0.max(0)..y1.min(f.h) {
        for p in &mut f.px[(y * f.w) as usize..((y + 1) * f.w) as usize] { *p = mix(*p, SHADE, k); }
    }
}

impl Game for Walk {
    fn update(&mut self, input: &Input, dt: f32) -> Flow {
        if input.pressed(Key::Char('q')) || input.pressed(Key::Escape) { return Flow::Quit; }
        let next = input.pressed(Key::Right) || input.pressed(Key::Enter) || input.pressed(Key::Space);
        let back = input.pressed(Key::Left);
        for (k, p) in [('1', 1u8), ('2', 2), ('3', 3)] {
            if input.pressed(Key::Char(k)) {
                if let Some(i) = STOPS.iter().position(|s| s.paper == p) { if !matches!(self.mode, Mode::Stand) || i != self.at { self.go(Target::Stop(i)); } }
            }
        }
        match self.mode {
            Mode::Title => if next { self.go(Target::Stop(0)); },
            Mode::End => {
                if back { self.go(Target::Stop(STOPS.len() - 1)); } else if next { self.mode = Mode::Title; self.at = 0; }
            }
            Mode::Stand => {
                if next {
                    if self.at + 1 < STOPS.len() { self.go(Target::Stop(self.at + 1)); } else { self.go(Target::End); }
                } else if back {
                    if self.at > 0 { self.go(Target::Stop(self.at - 1)); } else { self.mode = Mode::Title; }
                } else if input.pressed(Key::Char('o')) || input.pressed(Key::Tab) {
                    self.page = (self.page + 1) % (1 + STOPS[self.at].objections.len());
                    self.scroll = 0;
                }
            }
            Mode::Moving(mut m) => {
                // A key while walking walks on from where the camera is.
                if next || back {
                    let to = match m.to {
                        Target::Stop(i) if next && i + 1 < STOPS.len() => Some(Target::Stop(i + 1)),
                        Target::Stop(i) if back && i > 0 => Some(Target::Stop(i - 1)),
                        _ => None,
                    };
                    if let Some(to) = to { self.go(to); return Flow::Continue; }
                }
                m.t += dt / m.dur;
                if m.t >= 1.0 {
                    self.mode = if m.to == Target::End { Mode::End } else { Mode::Stand };
                } else {
                    self.mode = Mode::Moving(m);
                    return Flow::Continue;
                }
            }
        }
        if matches!(self.mode, Mode::Moving(_)) { return Flow::Continue; }
        // Scroll while Up or Down is held, a line every tenth of a second.
        if let Mode::Stand = self.mode {
            let dir = input.held(Key::Down) as i32 - input.held(Key::Up) as i32;
            if input.pressed(Key::Down) || input.pressed(Key::Up) { self.scroll_t = 0.0; }
            if dir != 0 {
                if self.scroll_t <= 0.0 {
                    let max = self.lines().2.len().saturating_sub(ROWS);
                    self.scroll = (self.scroll as i32 + dir).clamp(0, max as i32) as usize;
                    self.scroll_t = if input.pressed(Key::Down) || input.pressed(Key::Up) { 0.3 } else { 0.07 };
                }
                self.scroll_t -= dt;
                return Flow::Continue;
            }
        }
        Flow::Wait
    }

    fn draw(&mut self, f: &mut Frame) {
        let v = self.view();
        if self.cached != Some(v) {
            #[cfg(not(target_arch = "wasm32"))]
            let t0 = std::time::Instant::now();
            self.paint(v);
            #[cfg(not(target_arch = "wasm32"))]
            { self.paint_ms += t0.elapsed().as_secs_f64() * 1000.0; }
            self.cached = Some(v);
        }
        f.px.copy_from_slice(&self.cache.px);
        match self.mode {
            Mode::Title => self.draw_title(f),
            Mode::End => self.draw_end(f),
            Mode::Stand => { self.draw_top(f); self.draw_panel(f); }
            Mode::Moving(m) => {
                self.draw_top(f);
                if let Target::Stop(i) = m.to {
                    shade(f, H - 40, H, 0.7);
                    write(f, MARGIN, H - 28, &say(STOPS[i].head), paper_color(STOPS[i].paper), 2);
                }
            }
        }
    }
}

impl Walk {
    /// Paint the island from `v` into the cache.
    fn paint(&mut self, v: View) {
        let cam = Cam3 { pos: v.pos, yaw: v.yaw, pitch: v.pitch, focal: SW as f32 * 0.72 };
        let scene = &mut self.scene;
        scene.begin(&cam);
        for chunk in &self.land { scene.push(chunk, &I); }
        scene.push(&self.under, &I);
        scene.push(&self.path, &I);
        for p in &self.props { scene.push(p, &I); }
        for t in &self.plants {
            let d = (t.pos.x - v.pos.x).powi(2) + (t.pos.z - v.pos.z).powi(2) + (t.pos.y - v.pos.y).powi(2);
            if d < t.far * t.far { scene.billboard(t.pos, t.w, t.h, Mat::Tex(t.tex), t.lit); }
        }
        let clouds = &self.clouds;
        let (eye, sundir) = (v.pos, sun());
        // Above the horizon a sky with the sun and clouds; below it, past
        // the rim, light with nothing in it.
        let sky = move |d: V3| {
            let e = d.y;
            if e < 0.0 { return lerp(HAZE, GLOW, (-e * 3.0).min(1.0).sqrt()); }
            let mut c = lerp(HAZE, ZENITH, e.powf(0.55));
            let s = d.dot(sundir).max(0.0);
            if s > 0.99975 { return SUNCOL; }
            c = lerp(c, SUNCOL, s.powi(40) * 0.9 + s.powi(5) * 0.22);
            if e > 0.015 {
                let dist = (1600.0 - eye.y) / e;
                let (px, pz) = (eye.x + d.x * dist, eye.z + d.z * dist);
                let (tx, tz) = (px / 2600.0 * CLOUD as f32, pz / 2600.0 * CLOUD as f32);
                let (xi, zi) = (tx.floor(), tz.floor());
                let (fx, fz) = (tx - xi, tz - zi);
                let m = CLOUD - 1;
                let (x0, z0) = (xi as i64 as usize & m, zi as i64 as usize & m);
                let (x1, z1) = ((x0 + 1) & m, (z0 + 1) & m);
                let a = clouds[z0 * CLOUD + x0] + (clouds[z0 * CLOUD + x1] - clouds[z0 * CLOUD + x0]) * fx;
                let b = clouds[z1 * CLOUD + x0] + (clouds[z1 * CLOUD + x1] - clouds[z1 * CLOUD + x0]) * fx;
                let n = a + (b - a) * fz;
                let fade = (1.0 - dist / 16000.0).clamp(0.0, 1.0);
                let cover = ((n - 0.5) * 3.4).clamp(0.0, 1.0) * fade;
                if cover > 0.0 { c = lerp(c, 0xfaf5ec, cover * 0.85); }
            }
            c
        };
        if DOWN == 1 {
            scene.render(&mut self.cache, &sky);
        } else {
            scene.render(&mut self.small, &sky);
            for y in 0..H {
                let src = &self.small.px[((y / DOWN) * SW) as usize..((y / DOWN + 1) * SW) as usize];
                let row = &mut self.cache.px[(y * W) as usize..((y + 1) * W) as usize];
                for (x, p) in row.iter_mut().enumerate() { *p = src[x / DOWN as usize]; }
            }
        }
        // The end washes the island in the light round it.
        if let Mode::End = self.mode { for p in &mut self.cache.px { *p = mix(*p, GLOW, 0.25); } }
    }

    /// The paper's title on the left, a mark per stone on the right.
    fn draw_top(&self, f: &mut Frame) {
        let stop = &STOPS[self.at];
        shade(f, 0, 26, 0.6);
        let name = format!("{}{} {}: {}", PART[..1].to_uppercase(), &PART[1..], stop.paper, paper_title(stop.paper));
        write(f, 12, 9, &name, paper_color(stop.paper), 1);
        let n = STOPS.len() as i32;
        let x0 = W - 14 - n * 12;
        for (i, s) in STOPS.iter().enumerate() {
            let x = x0 + i as i32 * 12;
            if i == self.at { f.rect(x - 2, 6, 12, 14, INK); }
            f.rect(x, 8, 8, 10, if i <= self.at { paper_color(s.paper) } else { scale(paper_color(s.paper), 0.45) });
        }
    }

    fn draw_panel(&self, f: &mut Frame) {
        let stop = &STOPS[self.at];
        let (head, col, lines) = self.lines();
        shade(f, PANEL, H, 0.84);
        f.rect(0, PANEL, W, 3, col);
        if self.page > 0 {
            let tag = format!("Objection {} of {}", self.page, stop.objections.len());
            write(f, W - MARGIN - write_width(&tag, 1), PANEL + 18, &tag, OBJECTION, 1);
        }
        write(f, MARGIN, PANEL + 14, &head, col, 2);
        for (k, line) in lines.iter().skip(self.scroll).take(ROWS).enumerate() {
            write(f, MARGIN, PANEL + 44 + k as i32 * LINE, line, INK, 2);
        }
        // A bar on the right when the text is longer than the panel.
        if lines.len() > ROWS {
            let (top, tall) = (PANEL + 44, ROWS as i32 * LINE - 5);
            f.rect(W - 12, top, 3, tall, 0x30343c);
            let h = (tall * ROWS as i32 / lines.len() as i32).max(10);
            let y = top + (tall - h) * self.scroll as i32 / (lines.len() - ROWS) as i32;
            f.rect(W - 12, y, 3, h, col);
        }
        let mut keys = String::from("LEFT RIGHT walk     UP DOWN read");
        let n = stop.objections.len();
        if n > 0 { keys += &format!("     O shows {n} objection{}", if n > 1 { "s" } else { "" }); }
        keys += &format!("     1 2 3 {PART}s");
        keys += QUIT;
        write(f, MARGIN, H - 15, &keys, QUIET, 1);
        f.text(W - 6 - Frame::text_width(VERSION, false, 1), H - 8, VERSION, 0x5a606a);
    }

    fn draw_title(&self, f: &mut Frame) {
        shade(f, PANEL - 30, H, 0.8);
        let title = "The Trans-Existential Grounding Framework";
        let y = PANEL - 8;
        write(f, (W - write_width(title, 3)) / 2 + 2, y + 2, title, SHADE, 3);
        write(f, (W - write_width(title, 3)) / 2, y, title, INK, 3);
        for p in 1..=3u8 {
            let t = format!("{}  {}", p, paper_title(p));
            write(f, (W - write_width(&t, 2)) / 2, y + 40 + p as i32 * 30, &t, paper_color(p), 2);
        }
        if !COURSE {
            let by = "Geir Isene";
            write(f, (W - write_width(by, 2)) / 2, y + 170, by, INK, 2);
        }
        let keys = format!("RIGHT starts the walk     1 2 3 go to a {PART}{QUIT}");
        write(f, (W - write_width(&keys, 1)) / 2, H - 15, &keys, QUIET, 1);
    }

    fn draw_end(&self, f: &mut Frame) {
        let text = say(STOPS[STOPS.len() - 1].text);
        let lines = wrap(text.rsplit("\n\n").next().unwrap_or(""), 60);
        let h = lines.len() as i32 * 26 + 50;
        let y0 = H - h - 20;
        shade(f, y0, H, 0.8);
        for (k, line) in lines.iter().enumerate() {
            write(f, (W - write_width(line, 2)) / 2, y0 + 20 + k as i32 * 26, line, paper_color(3), 2);
        }
        let keys = format!("LEFT goes back     RIGHT to the start     1 2 3 {PART}s{QUIT}");
        write(f, (W - write_width(&keys, 1)) / 2, H - 15, &keys, QUIET, 1);
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn main() {
    let mut walk = Walk::new();
    if let Ok(n) = std::env::var("PROOF_BENCH") {
        let n: u32 = n.parse().unwrap_or(100);
        let cfg = Config { width: W, height: H, fps: 30 };
        let mut frame = Frame::new(W, H);
        // PROOF_BENCH=0: one picture of where PROOF_STOP stands.
        if n == 0 {
            walk.draw(&mut frame);
            eprintln!("painted in {:.1} ms", walk.paint_ms);
            if let Ok(p) = std::env::var("FUNKEY_SHOT") { let _ = std::fs::write(p, frame.to_ppm()); }
            return;
        }
        // Walk from stone to stone the whole time.
        if matches!(walk.mode, Mode::Title) { walk.mode = Mode::Stand; }
        let t0 = std::time::Instant::now();
        for _ in 0..n {
            if let Mode::Stand = walk.mode { let i = (walk.at + 1) % STOPS.len(); walk.go(Target::Stop(i)); }
            walk.update(&Input::new(), 1.0 / cfg.fps as f32);
            walk.draw(&mut frame);
        }
        eprintln!("{:.1} ms a frame, {:.1} ms of it painting", t0.elapsed().as_secs_f64() * 1000.0 / n as f64, walk.paint_ms / n as f64);
        if let Ok(p) = std::env::var("FUNKEY_SHOT") { let _ = std::fs::write(p, frame.to_ppm()); }
        return;
    }
    run(&mut walk, Config { width: W, height: H, fps: 30 });
}

// In a web page: see web/ in this repo.
#[cfg(target_arch = "wasm32")]
funkey::web!(Walk::new(), Config { width: W, height: H, fps: 30 });

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_line_fits_and_no_word_is_lost() {
        for s in STOPS {
            for text in std::iter::once(s.text).chain(s.objections.iter().map(|o| o.1)) {
                let lines = wrap(text, COLS);
                assert!(lines.iter().all(|l| l.chars().count() <= COLS), "a line is too long in {}", s.head);
                let a: Vec<&str> = text.split_whitespace().collect();
                let joined = lines.join(" ");
                let b: Vec<&str> = joined.split_whitespace().collect();
                assert_eq!(a, b, "words changed in {}", s.head);
            }
        }
    }

    #[test]
    fn the_course_says_part_and_never_paper() {
        for s in STOPS {
            let all = std::iter::once(s.head).chain(std::iter::once(s.text)).chain(s.objections.iter().flat_map(|o| [o.0, o.1]));
            for t in all {
                let c = as_course(t);
                assert!(!c.to_lowercase().contains("paper") && !c.contains("this parts"), "{c}");
                assert!(wrap(&c, COLS).iter().all(|l| l.chars().count() <= COLS));
            }
        }
    }

    #[test]
    fn the_font_has_every_character() {
        for s in STOPS {
            for c in s.head.chars().chain(s.text.chars()).chain(s.objections.iter().flat_map(|o| o.0.chars().chain(o.1.chars()))) {
                assert!(c == 'ö' || c == '\n' || funkey::font::glyph7(c).is_some(), "no glyph for {c:?} in {}", s.head);
            }
        }
    }

    #[test]
    fn the_stones_stand_on_the_island_in_order() {
        let w = Walk::new();
        assert_eq!(w.spots.len(), STOPS.len());
        for (i, sp) in w.spots.iter().enumerate() {
            let (x, z) = (sp.stone.x, sp.stone.z);
            assert!((x * x + z * z).sqrt() < rim(z.atan2(x)) - 2.0, "stone {} is off the island", i + 1);
            if i > 0 { assert!(sp.s > w.spots[i - 1].s); }
        }
    }
}
