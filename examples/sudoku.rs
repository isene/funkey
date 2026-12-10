//! sudoku: nine digits in nine colours, with a teacher beside you.
//!
//! Fill the grid so that every row, every column and every box of three by
//! three holds the digits 1 to 9 once. Every digit has a colour of its own,
//! so a row that misses its blue shows at a glance.
//!
//!     cargo run --release --example sudoku
//!
//! The arrows move. 1 to 9 write a digit; the same digit again, 0 or
//! Backspace take it out. Space switches between pen and notes: in notes a
//! digit is pencilled in small, and the same digit again rubs it out. A
//! pencils in every digit that still fits. H shows the next step and says
//! why; H again writes it. U takes back. Q goes to the menu, where the
//! puzzle waits.
//!
//! Every puzzle is made fresh. A full grid is made, clues come out two at
//! a time, mirrored through the centre, for as long as the answer stays the
//! only one, and a solver that works the way a person does grades it:
//! - Easy keeps 36 clues and needs only singles.
//! - Medium keeps as few clues as it can and still needs only singles.
//! - Hard needs a digit locked in a line, or a pair.
//! - Fiendish needs a triple or a fish.
//!
//! A puzzle solved scores 100, 200, 400 or 800 by its level, less a tenth
//! for each hint, and goes to the top ten.
//!
//! `SUDOKU_START=<level 1 to 4>,<number>` starts a puzzle by its number;
//! `SUDOKU_BENCH=<frames>` times the game with no terminal.

use funkey::particles::Particle;
use funkey::*;
use std::f32::consts::TAU;
use std::sync::OnceLock;

const W: i32 = 960;
const H: i32 = 600;
const GAME: &str = "sudoku";
/// The game's own version; the engine has its own.
const VERSION: &str = "1.0";

/// A cell's side, and where the board and the panel beside it sit.
const CELL: i32 = 60;
const GX: i32 = 36;
const GY: i32 = 30;
const SIDE: i32 = CELL * 9;
const PX: i32 = GX + SIDE + 40;
const PW: i32 = W - PX - 30;
const PCX: i32 = PX + PW / 2;

const BG_TOP: Rgb = 0x10152a;
const BG_LOW: Rgb = 0x07090f;
const BOX: [Rgb; 2] = [0x141a2b, 0x1a2135];
const LINE: Rgb = 0x262e48;
const THICK: Rgb = 0x56628c;
const TEXT: Rgb = 0xe3e6f2;
const DIM: Rgb = 0x7a82a0;
const FAINT: Rgb = 0x343b5a;
const GOLD: Rgb = 0xffd166;
const RED: Rgb = 0xff4d6a;
const CREAM: Rgb = 0xfaf3e0;

/// The colour of each digit, a rainbow from 1 to 9.
const HUE: [Rgb; 10] = [0, 0xff6b6b, 0xffa94d, 0xffd43b, 0xa9e34b, 0x38d9a9, 0x4dabf7, 0x748ffc, 0xb197fc, 0xf783ac];

struct Level {
    name: &'static str,
    color: Rgb,
    points: u32,
}

const LEVELS: [Level; 4] = [
    Level { name: "EASY", color: 0x51cf66, points: 100 },
    Level { name: "MEDIUM", color: 0x4dabf7, points: 200 },
    Level { name: "HARD", color: 0xffa94d, points: 400 },
    Level { name: "FIENDISH", color: 0xf06595, points: 800 },
];

// ---------------------------------------------------------------------
// The puzzle itself: grids, answers, a solver that thinks like a person.

/// 81 cells, row by row; 0 is an empty cell.
type Grid = [u8; 81];
/// The digits 1 to 9 as bits 1 to 9.
const ALL: u16 = 0x3fe;

fn bit(d: u8) -> u16 { 1 << d }

/// The cell at place `k` of unit `u`. Units 0 to 8 are the rows, 9 to 17
/// the columns and 18 to 26 the boxes.
fn unit_cell(u: usize, k: usize) -> usize {
    match u / 9 {
        0 => u * 9 + k,
        1 => k * 9 + u % 9,
        _ => {
            let b = u % 9;
            (b / 3) * 27 + (b % 3) * 3 + (k / 3) * 9 + k % 3
        }
    }
}

/// The row, column and box a cell is in, as units.
fn units_of(i: usize) -> [usize; 3] { [i / 9, 9 + i % 9, 18 + (i / 27) * 3 + (i % 9) / 3] }

struct Tables {
    units: [[usize; 9]; 27],
    peers: [[usize; 20]; 81],
}

fn tables() -> &'static Tables {
    static T: OnceLock<Tables> = OnceLock::new();
    T.get_or_init(|| {
        let mut units = [[0; 9]; 27];
        for (u, cells) in units.iter_mut().enumerate() {
            for (k, c) in cells.iter_mut().enumerate() { *c = unit_cell(u, k); }
        }
        let mut peers = [[0; 20]; 81];
        for (i, list) in peers.iter_mut().enumerate() {
            let mut n = 0;
            for j in 0..81 {
                if j != i && units_of(j).iter().zip(units_of(i)).any(|(a, b)| *a == b) {
                    list[n] = j;
                    n += 1;
                }
            }
        }
        Tables { units, peers }
    })
}

/// The 20 cells that share a row, a column or a box with a cell.
fn peers(i: usize) -> &'static [usize; 20] { &tables().peers[i] }
fn unit(u: usize) -> &'static [usize; 9] { &tables().units[u] }

/// The digits a cell can still take, given the digits around it.
fn free(g: &Grid, i: usize) -> u16 {
    let mut m = ALL;
    for &p in peers(i) { m &= !bit(g[p]); }
    m
}

/// A search for answers by trying digits, the cell with fewest choices
/// first, that stops after `limit` answers.
struct Search {
    g: Grid,
    rows: [u16; 9],
    cols: [u16; 9],
    boxes: [u16; 9],
    found: u32,
    limit: u32,
    first: Option<Grid>,
}

impl Search {
    fn free(&self, i: usize) -> u16 { ALL & !(self.rows[i / 9] | self.cols[i % 9] | self.boxes[(i / 27) * 3 + (i % 9) / 3]) }

    fn run(&mut self) {
        let (mut best, mut most) = (81, 10);
        for i in 0..81 {
            if self.g[i] != 0 { continue; }
            let n = self.free(i).count_ones();
            if n < most {
                (best, most) = (i, n);
                if n <= 1 { break; }
            }
        }
        if best == 81 {
            self.found += 1;
            if self.first.is_none() { self.first = Some(self.g); }
            return;
        }
        let (r, c, x) = (best / 9, best % 9, (best / 27) * 3 + (best % 9) / 3);
        let mut m = self.free(best);
        while m != 0 {
            let d = m.trailing_zeros() as u8;
            m &= m - 1;
            let b = bit(d);
            self.g[best] = d;
            (self.rows[r], self.cols[c], self.boxes[x]) = (self.rows[r] | b, self.cols[c] | b, self.boxes[x] | b);
            self.run();
            self.g[best] = 0;
            (self.rows[r], self.cols[c], self.boxes[x]) = (self.rows[r] & !b, self.cols[c] & !b, self.boxes[x] & !b);
            if self.found >= self.limit { return; }
        }
    }
}

/// How many answers a grid has, counted no further than `limit`, and the
/// first of them.
fn answers(g: &Grid, limit: u32) -> (u32, Option<Grid>) {
    let mut s = Search { g: *g, rows: [0; 9], cols: [0; 9], boxes: [0; 9], found: 0, limit, first: None };
    for (i, &d) in g.iter().enumerate() {
        if d == 0 { continue; }
        let ([r, c, x], b) = (units_of(i), bit(d));
        let (c, x) = (c - 9, x - 18);
        if (s.rows[r] | s.cols[c] | s.boxes[x]) & b != 0 { return (0, None); }
        (s.rows[r], s.cols[c], s.boxes[x]) = (s.rows[r] | b, s.cols[c] | b, s.boxes[x] | b);
    }
    s.run();
    (s.found, s.first)
}

fn shuffle<T>(v: &mut [T], rng: &mut Rng) {
    for i in (1..v.len()).rev() { v.swap(i, rng.below(i as u32 + 1) as usize); }
}

/// A full grid: the three boxes on the diagonal share no row or column,
/// so they are filled at random, and the search fills the rest.
fn full_grid(rng: &mut Rng) -> Grid {
    let mut g = [0u8; 81];
    for b in [18, 22, 26] {
        let mut ds: Vec<u8> = (1..=9).collect();
        shuffle(&mut ds, rng);
        for (k, d) in ds.into_iter().enumerate() { g[unit_cell(b, k)] = d; }
    }
    answers(&g, 1).1.expect("three boxes on the diagonal always have an answer")
}

/// Take clues out two at a time, mirrored through the centre, as long as
/// the answer stays the only one, until `keep` clues are left or none
/// more can go.
fn carve(full: &Grid, keep: usize, rng: &mut Rng) -> Grid {
    let mut g = *full;
    let mut order: Vec<usize> = (0..41).collect();
    shuffle(&mut order, rng);
    let mut clues = 81;
    for i in order {
        if clues <= keep { break; }
        let j = 80 - i;
        let (a, b) = (g[i], g[j]);
        (g[i], g[j]) = (0, 0);
        if answers(&g, 2).0 == 1 { clues -= if i == j { 1 } else { 2 }; } else { (g[i], g[j]) = (a, b); }
    }
    g
}

/// How a digit was found: it is the only one left in its cell, or its
/// unit has only that one cell left for it.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Single {
    Naked,
    Hidden(usize),
}

/// All `k`-sized picks out of `n` things, as index lists.
fn combos(n: usize, k: usize) -> Vec<Vec<usize>> {
    let mut out = Vec::new();
    if k == 0 || k > n { return out; }
    let mut idx: Vec<usize> = (0..k).collect();
    loop {
        out.push(idx.clone());
        let Some(i) = (0..k).rev().find(|&i| idx[i] < n - k + i) else { return out };
        idx[i] += 1;
        for j in i + 1..k { idx[j] = idx[j - 1] + 1; }
    }
}

/// A grid with the digits every empty cell can still take: the solver
/// that works the way a person does, one way of thinking at a time.
#[derive(Clone)]
struct Logic {
    g: Grid,
    c: [u16; 81],
}

impl Logic {
    fn new(g: &Grid) -> Logic {
        let mut c = [0; 81];
        for i in 0..81 { if g[i] == 0 { c[i] = free(g, i); } }
        Logic { g: *g, c }
    }

    fn place(&mut self, i: usize, d: u8) {
        (self.g[i], self.c[i]) = (d, 0);
        for &p in peers(i) { self.c[p] &= !bit(d); }
    }

    /// Strike digits from a cell; true when one was there.
    fn cut(&mut self, i: usize, m: u16) -> bool {
        let had = self.c[i];
        self.c[i] &= !m;
        had != self.c[i]
    }

    /// Every digit that has one place to go now.
    fn singles(&self) -> Vec<(usize, u8, Single)> {
        let mut out = Vec::new();
        for i in 0..81 {
            if self.g[i] == 0 && self.c[i].count_ones() == 1 { out.push((i, self.c[i].trailing_zeros() as u8, Single::Naked)); }
        }
        for u in 0..27 {
            for d in 1..=9u8 {
                if unit(u).iter().any(|&i| self.g[i] == d) { continue; }
                let mut places = unit(u).iter().filter(|&&i| self.c[i] & bit(d) != 0);
                if let (Some(&i), None) = (places.next(), places.next()) { out.push((i, d, Single::Hidden(u))); }
            }
        }
        out
    }

    /// The cells of a unit that can still take a digit.
    fn places(&self, u: usize, d: u8) -> Vec<usize> { unit(u).iter().copied().filter(|&i| self.c[i] & bit(d) != 0).collect() }

    /// A digit locked in a line: when a box has all its places for a digit
    /// in one row, the rest of that row cannot have it; and the other way
    /// round, from a row or column into a box.
    fn locked(&mut self) -> bool {
        let mut any = false;
        for d in 1..=9u8 {
            for u in 0..27 {
                let at = self.places(u, d);
                if at.len() < 2 { continue; }
                for other in units_of(at[0]) {
                    if other == u || !at.iter().all(|&i| units_of(i).contains(&other)) { continue; }
                    for &i in unit(other) { if !at.contains(&i) { any |= self.cut(i, bit(d)); } }
                }
            }
        }
        any
    }

    /// Pairs and triples: `n` cells of a unit with only `n` digits between
    /// them keep those digits to themselves, and `n` digits with only `n`
    /// cells between them keep those cells to themselves.
    fn subsets(&mut self, n: usize) -> bool {
        let mut any = false;
        for u in 0..27 {
            let open: Vec<usize> = unit(u).iter().copied().filter(|&i| self.g[i] == 0).collect();
            if open.len() <= n { continue; }
            for set in combos(open.len(), n) {
                let m = set.iter().fold(0, |m, &k| m | self.c[open[k]]);
                if m.count_ones() as usize != n { continue; }
                for (k, &i) in open.iter().enumerate() { if !set.contains(&k) { any |= self.cut(i, m); } }
            }
            let digits: Vec<u8> = (1..=9).filter(|&d| open.iter().any(|&i| self.c[i] & bit(d) != 0)).collect();
            if digits.len() <= n { continue; }
            for set in combos(digits.len(), n) {
                let m: u16 = set.iter().fold(0, |m, &k| m | bit(digits[k]));
                let cells: Vec<usize> = open.iter().copied().filter(|&i| self.c[i] & m != 0).collect();
                if cells.len() == n { for i in cells { any |= self.cut(i, ALL & !m); } }
            }
        }
        any
    }

    /// A fish: when a digit can go in `n` rows only in the same `n`
    /// columns, those columns cannot have it anywhere else (and the other
    /// way round). Two rows is an X-wing, three a swordfish.
    fn fish(&mut self, n: usize) -> bool {
        let mut any = false;
        for d in 1..=9u8 {
            for across in [true, false] {
                let at = |l: usize, k: usize| if across { l * 9 + k } else { k * 9 + l };
                let lines: Vec<(usize, u16)> = (0..9)
                    .filter_map(|l| {
                        let m = (0..9).filter(|&k| self.c[at(l, k)] & bit(d) != 0).fold(0u16, |m, k| m | 1 << k);
                        (2..=n as u32).contains(&m.count_ones()).then_some((l, m))
                    })
                    .collect();
                for set in combos(lines.len(), n) {
                    let m = set.iter().fold(0u16, |m, &k| m | lines[k].1);
                    if m.count_ones() as usize != n { continue; }
                    for l in (0..9).filter(|l| !set.iter().any(|&k| lines[k].0 == *l)) {
                        for k in (0..9).filter(|k| m >> k & 1 == 1) { any |= self.cut(at(l, k), bit(d)); }
                    }
                }
            }
        }
        any
    }

    /// The next way of thinking that strikes a digit, easiest first, by
    /// its name in a hint and its rank: 2 locked, 3 a pair, 4 a triple or
    /// an X-wing, 5 a swordfish.
    fn harder(&mut self) -> Option<(&'static str, u8)> {
        if self.locked() { return Some(("a digit locked in a line", 2)); }
        if self.subsets(2) { return Some(("a pair", 3)); }
        if self.subsets(3) { return Some(("a triple", 4)); }
        if self.fish(2) { return Some(("an X-wing", 4)); }
        if self.fish(3) { return Some(("a swordfish", 5)); }
        None
    }

    /// Solve the way a person would, the easiest way first. The rank of
    /// the hardest way that was needed (1 for singles), or None when the
    /// ways run out.
    fn grade(mut self) -> Option<u8> {
        let mut hardest = 1;
        loop {
            if !self.g.contains(&0) { return Some(hardest); }
            if (0..81).any(|i| self.g[i] == 0 && self.c[i] == 0) { return None; }
            if let Some(&(i, d, _)) = self.singles().first() {
                self.place(i, d);
                continue;
            }
            hardest = hardest.max(self.harder()?.1);
        }
    }
}

/// The clues a level keeps at most, and the ranks of the hardest way it
/// asks for.
fn wanted(level: usize) -> (usize, u8, u8) {
    match level {
        0 => (36, 1, 1),
        1 => (0, 1, 1),
        2 => (0, 2, 3),
        _ => (0, 4, 5),
    }
}

/// One try at a puzzle of a level: the clues and the answer, or None when
/// it came out too easy or too hard.
fn attempt(level: usize, rng: &mut Rng) -> Option<(Grid, Grid)> {
    let full = full_grid(rng);
    let (keep, lo, hi) = wanted(level);
    let g = carve(&full, keep, rng);
    let r = Logic::new(&g).grade()?;
    (lo..=hi).contains(&r).then_some((g, full))
}

/// A puzzle number turned into a seed: funkey's Rng gives alike runs for
/// close seeds, so the number is stirred first.
fn stir(n: u64) -> u64 {
    let mut z = n.wrapping_add(0x9e37_79b9_7f4a_7c15);
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

// ---------------------------------------------------------------------
// The look: digits drawn from strokes, smooth at any size.

/// The strokes of a digit in a box 100 wide and 160 high, y down: each a
/// line through points.
fn strokes(d: u8) -> Vec<Vec<(f32, f32)>> {
    // An arc of an ellipse, angles in degrees counter-clockwise from three
    // o'clock.
    let arc = |cx: f32, cy: f32, rx: f32, ry: f32, a0: f32, a1: f32| -> Vec<(f32, f32)> {
        let n = ((a1 - a0).abs() / 6.0).ceil().max(2.0) as usize;
        (0..=n)
            .map(|k| {
                let a = (a0 + (a1 - a0) * k as f32 / n as f32).to_radians();
                (cx + rx * a.cos(), cy - ry * a.sin())
            })
            .collect()
    };
    let join = |mut a: Vec<(f32, f32)>, b: Vec<(f32, f32)>| {
        a.extend(b);
        a
    };
    let six = || vec![arc(50.0, 112.0, 42.0, 44.0, 0.0, 360.0), arc(96.0, 112.0, 88.0, 104.0, 112.0, 180.0)];
    match d {
        1 => vec![vec![(24.0, 32.0), (56.0, 4.0), (56.0, 156.0)]],
        2 => vec![join(arc(50.0, 46.0, 40.0, 42.0, 160.0, -38.0), vec![(10.0, 156.0), (92.0, 156.0)])],
        3 => vec![join(arc(50.0, 42.0, 36.0, 37.0, 150.0, -90.0), arc(50.0, 117.0, 42.0, 39.0, 90.0, -150.0))],
        4 => vec![vec![(72.0, 156.0), (72.0, 4.0), (6.0, 112.0), (96.0, 112.0)]],
        5 => vec![join(vec![(88.0, 4.0), (24.0, 4.0), (19.0, 77.0)], arc(50.0, 110.0, 42.0, 46.0, 135.0, -150.0))],
        6 => six(),
        7 => vec![vec![(8.0, 4.0), (92.0, 4.0), (40.0, 156.0)]],
        8 => vec![arc(50.0, 42.0, 34.0, 38.0, 0.0, 360.0), arc(50.0, 117.0, 42.0, 39.0, 0.0, 360.0)],
        // A 6 turned upside down.
        _ => six().into_iter().map(|s| s.into_iter().map(|(x, y)| (100.0 - x, 160.0 - y)).collect()).collect(),
    }
}

/// A digit ready to paint: how much ink each pixel takes, and how much of
/// the glow around it.
struct Mask {
    w: i32,
    h: i32,
    ink: Vec<f32>,
    glow: Vec<f32>,
}

fn seg_dist(p: (f32, f32), a: (f32, f32), b: (f32, f32)) -> f32 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let len = dx * dx + dy * dy;
    let t = if len > 0.0 { (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / len).clamp(0.0, 1.0) } else { 0.0 };
    let (x, y) = (a.0 + t * dx - p.0, a.1 + t * dy - p.1);
    (x * x + y * y).sqrt()
}

/// A digit `height` pixels tall with strokes `stroke` pixels wide, and a
/// glow that fades over `glow` pixels.
fn mask(d: u8, height: f32, stroke: f32, glow: f32) -> Mask {
    let s = height / 160.0;
    let pad = (stroke / 2.0 + glow * 3.0 + 2.0).ceil();
    let (w, h) = ((100.0 * s + 2.0 * pad).ceil() as i32, (height + 2.0 * pad).ceil() as i32);
    let at = |p: (f32, f32)| (p.0 * s + pad, p.1 * s + pad);
    let segs: Vec<_> = strokes(d).iter().flat_map(|l| l.windows(2).map(|w| (at(w[0]), at(w[1]))).collect::<Vec<_>>()).collect();
    let (mut ink, mut gl) = (vec![0.0; (w * h) as usize], vec![0.0; (w * h) as usize]);
    for y in 0..h {
        for x in 0..w {
            let p = (x as f32 + 0.5, y as f32 + 0.5);
            let dist = segs.iter().map(|&(a, b)| seg_dist(p, a, b)).fold(f32::MAX, f32::min);
            let i = (y * w + x) as usize;
            ink[i] = (stroke / 2.0 + 0.5 - dist).clamp(0.0, 1.0);
            if glow > 0.0 { gl[i] = (-(dist - stroke / 2.0).max(0.0) / glow).exp(); }
        }
    }
    Mask { w, h, ink, glow: gl }
}

/// Light added on top: a glow brightens what is under it.
fn add(a: Rgb, c: Rgb, k: f32) -> Rgb {
    let ((ar, ag, ab), (cr, cg, cb)) = (parts(a), parts(c));
    let f = |x: u8, y: u8| (x as f32 + y as f32 * k).min(255.0) as u8;
    rgb(f(ar, cr), f(ag, cg), f(ab, cb))
}

/// Paint a digit centred on a point, in a colour, with `glow` of its halo,
/// all of it at strength `k`.
fn ink(f: &mut Frame, m: &Mask, cx: i32, cy: i32, c: Rgb, glow: f32, k: f32) {
    let (x0, y0) = (cx - m.w / 2, cy - m.h / 2);
    for y in 0..m.h {
        let py = y0 + y;
        if py < 0 || py >= f.h { continue; }
        for x in 0..m.w {
            let px = x0 + x;
            if px < 0 || px >= f.w { continue; }
            let i = (y * m.w + x) as usize;
            let (a, g) = (m.ink[i] * k, m.glow[i] * glow * k);
            if a <= 0.0 && g < 0.004 { continue; }
            let o = &mut f.px[(py * f.w + px) as usize];
            if g >= 0.004 { *o = add(*o, c, g); }
            if a > 0.0 { *o = mix(*o, c, a.min(1.0)); }
        }
    }
}

/// Blend a rectangle over what is there.
fn veil(f: &mut Frame, x: i32, y: i32, w: i32, h: i32, c: Rgb, k: f32) {
    for py in y.max(0)..(y + h).min(f.h) {
        for px in x.max(0)..(x + w).min(f.w) {
            let o = &mut f.px[(py * f.w + px) as usize];
            *o = mix(*o, c, k);
        }
    }
}

/// The outline of a rectangle, `t` pixels thick, blended at `k`.
fn outline(f: &mut Frame, x: i32, y: i32, w: i32, h: i32, t: i32, c: Rgb, k: f32) {
    veil(f, x, y, w, t, c, k);
    veil(f, x, y + h - t, w, t, c, k);
    veil(f, x, y + t, t, h - 2 * t, c, k);
    veil(f, x + w - t, y + t, t, h - 2 * t, c, k);
}

/// A thin ring of light around a point.
fn ring(f: &mut Frame, cx: f32, cy: f32, r: f32, c: Rgb, k: f32) {
    let n = r.ceil() as i32 + 2;
    for y in (cy as i32 - n)..=(cy as i32 + n) {
        for x in (cx as i32 - n)..=(cx as i32 + n) {
            if x < 0 || y < 0 || x >= f.w || y >= f.h { continue; }
            let d = ((x as f32 + 0.5 - cx).powi(2) + (y as f32 + 0.5 - cy).powi(2)).sqrt();
            let a = (1.6 - (d - r).abs()).clamp(0.0, 1.0) * k;
            if a > 0.0 {
                let o = &mut f.px[(y * f.w + x) as usize];
                *o = add(*o, c, a);
            }
        }
    }
}

/// Every digit drawn once at every size the game shows, and the backdrop.
struct Art {
    given: Vec<Mask>,
    pen: Vec<Mask>,
    note: Vec<Mask>,
    pad: Vec<Mask>,
    big: Vec<Mask>,
    back: Frame,
}

impl Art {
    fn new() -> Art {
        let set = |h: f32, s: f32, g: f32| (0..=9u8).map(|d| if d == 0 { mask(1, 1.0, 0.0, 0.0) } else { mask(d, h, s, g) }).collect();
        let mut back = Frame::new(W, H);
        let (bx, by) = ((GX + SIDE / 2) as f32, (GY + SIDE / 2) as f32);
        for y in 0..H {
            for x in 0..W {
                let mut c = mix(BG_TOP, BG_LOW, y as f32 / H as f32);
                let d = ((x as f32 - bx).powi(2) + (y as f32 - by).powi(2)).sqrt() / 560.0;
                c = add(c, 0x1c2c5c, (1.0 - d).max(0.0).powi(2) * 0.32);
                back.put(x, y, c);
            }
        }
        Art {
            given: set(34.0, 6.2, 0.0),
            pen: set(34.0, 4.6, 3.0),
            note: set(12.5, 2.1, 0.0),
            pad: set(30.0, 4.4, 2.6),
            big: set(46.0, 6.4, 4.0),
            back,
        }
    }
}

// ---------------------------------------------------------------------
// Sounds: every digit rings its own note of a five-note scale.

struct Sounds {
    bell: Vec<Sample>,
    line: Vec<Sample>,
    pencil: Sample,
    rub: Sample,
    clash: Sample,
    hint: Sample,
    deal: Sample,
    solved: Sample,
}

const SCALE: [&str; 10] = ["c5", "c5", "d5", "e5", "g5", "a5", "c6", "d6", "e6", "g6"];

fn bell(hz: f32, secs: f32, vol: f32) -> Sample {
    Sample::synth(secs, move |t, _| {
        let env = (t / 0.004).min(1.0) * (-t * 4.2).exp();
        let w = |k: f32| (TAU * hz * k * t).sin();
        (w(1.0) + 0.35 * w(2.0) + 0.1 * w(3.01)) * env * vol
    })
}

/// A sound that starts `secs` late.
fn late(s: &Sample, secs: f32) -> Sample { Sample::from_i16(vec![0; (secs * audio::RATE as f32) as usize]).then(s) }

impl Sounds {
    fn new() -> Sounds {
        let hz = |d: usize| audio::note_hz(SCALE[d]);
        let bell_of = |d: usize| bell(hz(d), 1.0, 0.33);
        let line = (0..10)
            .map(|d| {
                let f = hz(d.max(1));
                bell(f, 1.1, 0.25).mixed(&late(&bell(f * 1.5, 1.0, 0.22), 0.07)).mixed(&late(&bell(f * 2.0, 1.0, 0.2), 0.14))
            })
            .collect();
        let mut solved = Sample::from_i16(Vec::new());
        for d in 1..=9 { solved = solved.mixed(&late(&bell(hz(d), 1.2, 0.18), d as f32 * 0.085)); }
        let chord = ["c5", "e5", "g5", "c6"].iter().fold(Sample::from_i16(Vec::new()), |s, n| s.mixed(&bell(audio::note_hz(n), 2.6, 0.12)));
        Sounds {
            bell: (0..10).map(bell_of).collect(),
            line,
            pencil: Sample::synth(0.05, |t, r| ((TAU * 1900.0 * t).sin() * 0.7 + r * 0.3) * (-t * 70.0).exp() * 0.16),
            rub: Sample::sweep(Wave::Triangle, 520.0, 240.0, 0.09, 0.16),
            clash: Sample::synth(0.3, |t, _| ((TAU * 140.0 * t).sin() + (TAU * 147.0 * t).sin()) * (-t * 11.0).exp() * 0.3),
            hint: bell(hz(4), 0.9, 0.2).mixed(&late(&bell(hz(6), 0.9, 0.2), 0.12)),
            deal: ["c5", "e5", "g5"].iter().fold(Sample::from_i16(Vec::new()), |s, n| {
                let f = audio::note_hz(n);
                s.mixed(&Sample::synth(1.4, move |t, _| (TAU * f * t).sin() * (t / 0.15).min(1.0) * (-t * 2.2).exp() * 0.13))
            }),
            solved: solved.mixed(&late(&chord, 0.85)),
        }
    }
}

// ---------------------------------------------------------------------
// The game.

#[derive(Clone, Copy, PartialEq, Debug)]
enum Mode {
    Title,
    Deal,
    Play,
    Solved,
}

/// What the player has written: digits, and pencilled notes as bits.
#[derive(Clone, PartialEq, Debug)]
struct Board {
    val: Grid,
    notes: [u16; 81],
}

/// The next step, shown before it is taken.
#[derive(Clone, Debug)]
struct Hint {
    cell: usize,
    /// The digit that goes there, or 0 when the digit there is wrong.
    digit: u8,
    /// The unit the step is about, lit up with the cell.
    unit: Option<usize>,
    text: String,
}

/// Light that runs over the board for a moment.
#[derive(Clone, Copy, Debug)]
enum Effect {
    /// A ring that spreads from a digit just written.
    Ring { cell: usize, t0: f32 },
    /// A row, column or box just filled: its cells light one by one.
    Sweep { unit: usize, t0: f32 },
    /// A wave from a cell over the whole board. With `reveal` the clues
    /// appear as it passes.
    Wave { cell: usize, t0: f32, reveal: bool },
    /// A digit that clashes with another shakes.
    Shake { cell: usize, t0: f32 },
}

const RING: f32 = 0.42;
const FADE: f32 = 0.5;
const WAVE_STEP: f32 = 0.055;
const SWEEP_STEP: f32 = 0.035;
const SHAKE: f32 = 0.32;
/// How long the solved board ripples before the card comes up.
const CARD: f32 = 1.5;

impl Effect {
    fn over(&self, now: f32) -> bool {
        match *self {
            Effect::Ring { t0, .. } => now - t0 > RING,
            Effect::Sweep { t0, .. } => now - t0 > 8.0 * SWEEP_STEP + FADE,
            Effect::Wave { t0, .. } => now - t0 > 11.4 * WAVE_STEP + FADE,
            Effect::Shake { t0, .. } => now - t0 > SHAKE,
        }
    }
}

/// How far apart two cells are, in cells.
fn dist(a: usize, b: usize) -> f32 {
    let (dr, dc) = ((a / 9) as f32 - (b / 9) as f32, (a % 9) as f32 - (b % 9) as f32);
    (dr * dr + dc * dc).sqrt()
}

/// A flash of light that comes fast and fades: 0 before it starts.
fn flash(t: f32) -> f32 {
    if t < 0.0 { 0.0 } else if t < 0.05 { t / 0.05 } else { (1.0 - (t - 0.05) / FADE).max(0.0).powi(2) }
}

const ARROWS: [Key; 4] = [Key::Up, Key::Down, Key::Left, Key::Right];

struct Sudoku {
    audio: Audio,
    snd: Sounds,
    art: Art,
    /// Off in the tests, so they write nothing to the home folder.
    keep: bool,
    mode: Mode,
    time: f32,
    /// When the title came up; its letters gleam for a while, then rest.
    title_at: f32,
    /// The row picked on the title: 0 is "continue" when a puzzle waits.
    pick: usize,
    /// A puzzle waits to be continued.
    waiting: bool,
    solved: [u32; 4],
    // The puzzle.
    level: usize,
    number: u32,
    rng: Rng,
    tries: u32,
    given: Grid,
    answer: Grid,
    b: Board,
    undo: Vec<Board>,
    cur: usize,
    /// Where the cursor is drawn, in cells: it slides to `cur`.
    slide: (f32, f32),
    notes_mode: bool,
    /// The digit lit up across the board when the cursor's cell is empty.
    last: u8,
    hints: u32,
    hint: Option<Hint>,
    effects: Vec<Effect>,
    particles: Particles,
    /// For each arrow: time until it moves again while held.
    repeat: [f32; 4],
    solved_at: f32,
    /// The level and number of the puzzle that waits, kept while a new one
    /// is made, so leaving the making brings it back.
    back: (usize, u32),
    score: u32,
    scored: bool,
}

impl Sudoku {
    fn new(keep: bool) -> Sudoku {
        let mut particles = Particles::new();
        particles.gravity = 170.0;
        let mut g = Sudoku {
            audio: Audio::off(),
            snd: Sounds::new(),
            art: Art::new(),
            keep,
            mode: Mode::Title,
            time: 0.0,
            title_at: 0.0,
            pick: 0,
            waiting: false,
            solved: [0; 4],
            level: 0,
            number: 0,
            rng: Rng::new(1),
            tries: 0,
            given: [0; 81],
            answer: [0; 81],
            b: Board { val: [0; 81], notes: [0; 81] },
            undo: Vec::new(),
            cur: 40,
            slide: (4.0, 4.0),
            notes_mode: false,
            last: 0,
            hints: 0,
            hint: None,
            effects: Vec::new(),
            particles,
            repeat: [0.0; 4],
            solved_at: 0.0,
            back: (0, 0),
            score: 0,
            scored: false,
        };
        if keep {
            if let Some(s) = store::load(GAME, "solved") {
                for (k, n) in s.split_whitespace().take(4).enumerate() { g.solved[k] = n.parse().unwrap_or(0); }
            }
            if let Some(s) = store::load(GAME, "puzzle") { g.waiting = g.restore(&s); }
        }
        g
    }

    /// The rows of the title menu: "continue" first when a puzzle waits,
    /// then the levels.
    fn menu(&self) -> Vec<Option<usize>> {
        let mut m: Vec<Option<usize>> = if self.waiting { vec![None] } else { Vec::new() };
        m.extend((0..4).map(Some));
        m
    }

    // --- Keeping a puzzle between runs.

    fn text(&self) -> String {
        let digits = |g: &Grid| g.iter().map(|&d| char::from(b'0' + d)).collect::<String>();
        let notes: String = self.b.notes.iter().map(|n| format!("{n:03x}")).collect();
        format!("{} {} {} {} {} {}", self.level, self.number, self.hints, digits(&self.given), digits(&self.b.val), notes)
    }

    /// Take a kept puzzle back. False when the text is not one.
    fn restore(&mut self, s: &str) -> bool {
        let w: Vec<&str> = s.split_whitespace().collect();
        if w.len() != 6 || w[3].len() != 81 || w[4].len() != 81 || w[5].len() != 243 { return false; }
        let grid = |t: &str| -> Option<Grid> {
            let mut g = [0u8; 81];
            for (i, b) in t.bytes().enumerate() {
                if !b.is_ascii_digit() { return None; }
                g[i] = b - b'0';
            }
            Some(g)
        };
        let (Ok(level), Ok(number), Ok(hints), Some(given), Some(val)) = (w[0].parse::<usize>(), w[1].parse(), w[2].parse(), grid(w[3]), grid(w[4])) else { return false };
        let mut notes = [0u16; 81];
        for (i, n) in notes.iter_mut().enumerate() {
            match u16::from_str_radix(&w[5][i * 3..i * 3 + 3], 16) {
                Ok(v) => *n = v & ALL,
                Err(_) => return false,
            }
        }
        let (n, answer) = answers(&given, 2);
        if n != 1 || level > 3 || (0..81).any(|i| given[i] != 0 && val[i] != given[i]) { return false; }
        (self.level, self.number, self.hints, self.given, self.answer) = (level, number, hints, given, answer.unwrap());
        self.b = Board { val, notes };
        self.undo.clear();
        self.hint = None;
        true
    }

    fn save(&self) {
        if self.keep { store::save(GAME, "puzzle", &self.text()); }
    }

    // --- Starting.

    fn title(&mut self) {
        self.mode = Mode::Title;
        self.title_at = self.time;
        self.pick = 0;
    }

    /// Start making a puzzle of a level, by its number or a new one.
    fn deal(&mut self, level: usize, number: Option<u32>) {
        self.back = (self.level, self.number);
        self.level = level;
        self.number = number.unwrap_or_else(|| Rng::from_time().below(90_000) + 10_000);
        self.rng = Rng::new(stir(self.number as u64 * 4 + level as u64));
        self.tries = 0;
        self.mode = Mode::Deal;
        self.effects.clear();
        self.particles = Particles::new();
        self.particles.gravity = 170.0;
    }

    /// One try at the puzzle being made. True when it is done.
    fn deal_step(&mut self) -> bool {
        self.tries += 1;
        let Some((given, answer)) = attempt(self.level, &mut self.rng) else { return false };
        (self.given, self.answer) = (given, answer);
        self.b = Board { val: given, notes: [0; 81] };
        self.undo.clear();
        (self.cur, self.slide, self.notes_mode, self.last, self.hints, self.hint) = (40, (4.0, 4.0), false, 0, 0, None);
        self.mode = Mode::Play;
        self.waiting = true;
        self.effects.push(Effect::Wave { cell: 40, t0: self.time, reveal: true });
        self.audio.play(&self.snd.deal, 1.0);
        self.save();
        true
    }

    // --- Playing.

    fn clashes(&self, i: usize) -> bool {
        let d = self.b.val[i];
        d != 0 && peers(i).iter().any(|&p| self.b.val[p] == d)
    }

    fn push_undo(&mut self) {
        self.undo.push(self.b.clone());
        if self.undo.len() > 2000 { self.undo.remove(0); }
    }

    fn step(&mut self, way: usize) {
        let (r, c) = (self.cur / 9, self.cur % 9);
        let (r, c) = match way {
            0 => ((r + 8) % 9, c),
            1 => ((r + 1) % 9, c),
            2 => (r, (c + 8) % 9),
            _ => (r, (c + 1) % 9),
        };
        let to = r * 9 + c;
        // Across the edge the cursor jumps; inside it slides.
        if (self.cur / 9).abs_diff(r) > 1 || (self.cur % 9).abs_diff(c) > 1 { self.slide = (c as f32, r as f32); }
        self.cur = to;
    }

    /// Write a digit in the cursor's cell, or pencil it in.
    fn write(&mut self, d: u8) {
        let i = self.cur;
        self.last = d;
        if self.given[i] != 0 {
            self.effects.push(Effect::Shake { cell: i, t0: self.time });
            return;
        }
        self.hint = None;
        if self.notes_mode {
            if self.b.val[i] != 0 { return; }
            self.push_undo();
            self.b.notes[i] ^= bit(d);
            self.audio.play(&self.snd.pencil, 1.0);
            self.save();
            return;
        }
        self.push_undo();
        if self.b.val[i] == d {
            self.b.val[i] = 0;
            self.audio.play(&self.snd.rub, 1.0);
            self.save();
            return;
        }
        self.b.val[i] = d;
        self.b.notes[i] = 0;
        for &p in peers(i) { self.b.notes[p] &= !bit(d); }
        self.effects.push(Effect::Ring { cell: i, t0: self.time });
        self.audio.play(&self.snd.bell[d as usize], 1.0);
        if self.clashes(i) {
            self.effects.push(Effect::Shake { cell: i, t0: self.time });
            self.audio.play(&self.snd.clash, 1.0);
        } else {
            let mut filled = false;
            for u in units_of(i) {
                let cells = unit(u);
                if cells.iter().all(|&j| self.b.val[j] != 0 && !self.clashes(j)) {
                    self.effects.push(Effect::Sweep { unit: u, t0: self.time });
                    filled = true;
                }
            }
            if filled { self.audio.play(&self.snd.line[d as usize], 1.0); }
            if !self.b.val.contains(&0) && !(0..81).any(|j| self.clashes(j)) { return self.win(); }
        }
        self.save();
    }

    fn erase(&mut self) {
        let i = self.cur;
        if self.given[i] != 0 || (self.b.val[i] == 0 && self.b.notes[i] == 0) { return; }
        self.push_undo();
        self.hint = None;
        if self.b.val[i] != 0 { self.b.val[i] = 0; } else { self.b.notes[i] = 0; }
        self.audio.play(&self.snd.rub, 1.0);
        self.save();
    }

    /// Pencil in every digit that still fits, in every empty cell.
    fn all_notes(&mut self) {
        self.push_undo();
        self.hint = None;
        for i in 0..81 { if self.b.val[i] == 0 { self.b.notes[i] = free(&self.b.val, i); } }
        self.effects.push(Effect::Wave { cell: self.cur, t0: self.time, reveal: false });
        self.audio.play(&self.snd.pencil, 1.0);
        self.save();
    }

    fn take_back(&mut self) {
        if let Some(b) = self.undo.pop() {
            self.b = b;
            self.hint = None;
            self.audio.play(&self.snd.rub, 1.0);
            self.save();
        }
    }

    /// The next step from where the board stands: a wrong digit first,
    /// then the easiest single near the cursor.
    fn find_hint(&self) -> Option<Hint> {
        let wrong = (0..81).filter(|&i| self.given[i] == 0 && self.b.val[i] != 0 && self.b.val[i] != self.answer[i]);
        if let Some(i) = wrong.min_by(|&a, &b| dist(a, self.cur).total_cmp(&dist(b, self.cur))) {
            return Some(Hint { cell: i, digit: 0, unit: None, text: format!("This {} does not belong here.", self.b.val[i]) });
        }
        if !self.b.val.contains(&0) { return None; }
        let mut l = Logic::new(&self.b.val);
        let mut first: Option<&str> = None;
        for _ in 0..40 {
            // A box is the easiest place to see a single, a line the next.
            let ease = |s: &Single| match s { Single::Hidden(u) if *u >= 18 => 0, Single::Hidden(_) => 1, Single::Naked => 2 };
            let best = l.singles().into_iter().min_by(|a, b| (ease(&a.2), dist(a.0, self.cur)).partial_cmp(&(ease(&b.2), dist(b.0, self.cur))).unwrap());
            if let Some((i, d, how)) = best {
                let text = match (first, how) {
                    (Some(way), _) => format!("Look for {way}. Then {d} goes here."),
                    (None, Single::Naked) => format!("Only {d} fits in this cell."),
                    (None, Single::Hidden(u)) => format!("{d} has one place left in this {}.", ["row", "column", "box"][u / 9]),
                };
                let unit = match (first, how) {
                    (None, Single::Hidden(u)) => Some(u),
                    _ => None,
                };
                return Some(Hint { cell: i, digit: d, unit, text });
            }
            match l.harder() {
                Some((way, _)) => { first.get_or_insert(way); }
                None => break,
            }
        }
        let i = (0..81).filter(|&i| self.b.val[i] == 0).min_by(|&a, &b| dist(a, self.cur).total_cmp(&dist(b, self.cur)))?;
        Some(Hint { cell: i, digit: self.answer[i], unit: None, text: format!("{} goes here.", self.answer[i]) })
    }

    /// H: show the next step, or take the one shown.
    fn hint_key(&mut self) {
        if let Some(h) = self.hint.take() {
            self.cur = h.cell;
            if h.digit == 0 {
                self.erase();
            } else {
                let keep_mode = self.notes_mode;
                self.notes_mode = false;
                self.write(h.digit);
                self.notes_mode = keep_mode;
            }
            return;
        }
        if let Some(h) = self.find_hint() {
            self.cur = h.cell;
            self.hints += 1;
            self.hint = Some(h);
            self.audio.play(&self.snd.hint, 1.0);
            self.save();
        }
    }

    fn win(&mut self) {
        self.mode = Mode::Solved;
        self.solved_at = self.time;
        self.scored = false;
        self.waiting = false;
        self.hint = None;
        let base = LEVELS[self.level].points;
        self.score = base.saturating_sub(base / 10 * self.hints).max(base / 5);
        self.solved[self.level] += 1;
        self.effects.push(Effect::Wave { cell: self.cur, t0: self.time, reveal: false });
        self.audio.play(&self.snd.solved, 1.0);
        if self.keep {
            store::save(GAME, "puzzle", "");
            store::save(GAME, "solved", &self.solved.iter().map(|n| n.to_string()).collect::<Vec<_>>().join(" "));
        }
    }

    /// The arrows: a press moves once, a held arrow keeps moving.
    fn arrows(&mut self, input: &Input, dt: f32) -> bool {
        let mut held = false;
        for (k, &key) in ARROWS.iter().enumerate() {
            if input.pressed(key) {
                self.step(k);
                self.repeat[k] = if input.exact() { 0.3 } else { 0.0 };
            } else if input.repeating(key) {
                held = true;
                self.repeat[k] -= dt;
                while self.repeat[k] <= 0.0 {
                    self.step(k);
                    self.repeat[k] += 0.075;
                }
            }
            held |= input.exact() && input.held(key);
        }
        held
    }

    fn char_pressed(input: &Input, c: char) -> bool { input.pressed(Key::Char(c)) || input.pressed(Key::Char(c.to_ascii_uppercase())) }

    fn fireworks(&mut self) {
        let t = self.time - self.solved_at;
        if t > 1.8 || self.rng.float() > 0.16 { return; }
        let i = self.rng.below(81) as usize;
        let (x, y) = (GX as f32 + (i % 9) as f32 * CELL as f32 + 30.0, GY as f32 + (i / 9) as f32 * CELL as f32 + 30.0);
        let c = HUE[self.answer[i] as usize];
        for _ in 0..40 {
            let (a, s) = (self.rng.range(0.0, TAU), self.rng.range(40.0, 230.0));
            let life = self.rng.range(0.6, 1.3);
            self.particles.spawn(Particle { x, y, vx: a.cos() * s, vy: a.sin() * s - 60.0, life, color: c, size: 2 + self.rng.below(2) as i32 });
        }
    }

    fn update_play(&mut self, input: &Input, dt: f32) -> Flow {
        let held = self.arrows(input, dt);
        for d in 1..=9u8 { if input.pressed(Key::Char(char::from(b'0' + d))) { self.write(d); } }
        if input.pressed(Key::Char('0')) || input.pressed(Key::Backspace) { self.erase(); }
        if input.pressed(Key::Space) {
            self.notes_mode = !self.notes_mode;
            self.audio.play(&self.snd.pencil, 0.6);
        }
        if Sudoku::char_pressed(input, 'a') { self.all_notes(); }
        if Sudoku::char_pressed(input, 'h') { self.hint_key(); }
        if Sudoku::char_pressed(input, 'u') { self.take_back(); }
        if Sudoku::char_pressed(input, 'p') { return Flow::Pause; }
        if self.mode == Mode::Play && (Sudoku::char_pressed(input, 'q') || input.pressed(Key::Escape)) {
            self.save();
            self.title();
            return Flow::Continue;
        }
        if held { Flow::Continue } else { self.settle() }
    }

    /// Keep drawing while something moves, then sleep until a key.
    fn settle(&self) -> Flow {
        let still = (self.slide.0 - (self.cur % 9) as f32).abs() < 0.01 && (self.slide.1 - (self.cur / 9) as f32).abs() < 0.01;
        if self.effects.is_empty() && self.particles.is_empty() && still { Flow::Wait } else { Flow::Continue }
    }

    fn update_title(&mut self, input: &Input) -> Flow {
        let rows = self.menu();
        if input.pressed(Key::Up) { self.pick = (self.pick + rows.len() - 1) % rows.len(); }
        if input.pressed(Key::Down) { self.pick = (self.pick + 1) % rows.len(); }
        if input.pressed(Key::Enter) || input.pressed(Key::Space) {
            match rows[self.pick.min(rows.len() - 1)] {
                None => {
                    self.mode = Mode::Play;
                    self.slide = ((self.cur % 9) as f32, (self.cur / 9) as f32);
                }
                Some(level) => self.deal(level, None),
            }
            return Flow::Continue;
        }
        if Sudoku::char_pressed(input, 'q') || input.pressed(Key::Escape) { return Flow::Quit; }
        if self.time - self.title_at < 4.2 { Flow::Continue } else { Flow::Wait }
    }
}

impl Game for Sudoku {
    fn update(&mut self, input: &Input, dt: f32) -> Flow {
        self.time += dt;
        let now = self.time;
        self.effects.retain(|e| !e.over(now));
        self.particles.update(dt);
        let k = (dt * 22.0).min(1.0);
        let to = ((self.cur % 9) as f32, (self.cur / 9) as f32);
        self.slide = (self.slide.0 + (to.0 - self.slide.0) * k, self.slide.1 + (to.1 - self.slide.1) * k);
        if (self.slide.0 - to.0).abs() < 0.01 && (self.slide.1 - to.1).abs() < 0.01 { self.slide = to; }
        match self.mode {
            Mode::Title => self.update_title(input),
            Mode::Deal => {
                if input.pressed(Key::Escape) || Sudoku::char_pressed(input, 'q') {
                    (self.level, self.number) = self.back;
                    self.title();
                    return Flow::Continue;
                }
                // A few tries a frame: a fiendish puzzle can take hundreds.
                for _ in 0..8 { if self.deal_step() { break; } }
                Flow::Continue
            }
            Mode::Play => self.update_play(input, dt),
            Mode::Solved => {
                self.fireworks();
                let t = self.time - self.solved_at;
                if t > CARD && !self.scored {
                    self.scored = true;
                    if self.keep { scores::record(GAME, self.score); }
                }
                if t > CARD {
                    if input.pressed(Key::Enter) || Sudoku::char_pressed(input, 'n') {
                        self.deal(self.level, None);
                        return Flow::Continue;
                    }
                    if Sudoku::char_pressed(input, 'q') || input.pressed(Key::Escape) {
                        self.title();
                        return Flow::Continue;
                    }
                }
                if t < CARD + 0.1 || !self.particles.is_empty() { Flow::Continue } else { self.settle() }
            }
        }
    }

    fn draw(&mut self, f: &mut Frame) {
        f.px.copy_from_slice(&self.art.back.px);
        match self.mode {
            Mode::Title => self.draw_title(f),
            Mode::Deal => {
                self.draw_board(f);
                self.draw_panel(f);
            }
            Mode::Play | Mode::Solved => {
                self.draw_board(f);
                self.draw_panel(f);
                self.particles.draw(f, 0, 0);
                if self.mode == Mode::Solved && self.time - self.solved_at > CARD { self.draw_card(f); }
            }
        }
    }
}

// ---------------------------------------------------------------------
// Drawing.

/// The top left corner of a cell's inside.
fn cell_xy(i: usize) -> (i32, i32) { (GX + (i % 9) as i32 * CELL + 1, GY + (i / 9) as i32 * CELL + 1) }

/// Text cut into lines of at most `width` letters, at the spaces.
fn wrap(s: &str, width: usize) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for word in s.split(' ') {
        match lines.last_mut() {
            Some(l) if l.len() + 1 + word.len() <= width => {
                l.push(' ');
                l.push_str(word);
            }
            _ => lines.push(word.to_string()),
        }
    }
    lines
}

impl Sudoku {
    /// How much light the passing effects throw on a cell, and its colour.
    fn light(&self, i: usize) -> (f32, Rgb) {
        let mut best = (0.0, WHITE);
        for e in &self.effects {
            let (k, c) = match *e {
                Effect::Sweep { unit: u, t0 } => match unit(u).iter().position(|&j| j == i) {
                    Some(n) => (flash(self.time - t0 - n as f32 * SWEEP_STEP), HUE[self.b.val[i] as usize]),
                    None => (0.0, WHITE),
                },
                Effect::Wave { cell, t0, reveal } => {
                    let k = flash(self.time - t0 - dist(cell, i) * WAVE_STEP);
                    (k * if reveal { 0.7 } else { 1.0 }, HUE[self.answer[i] as usize])
                }
                _ => (0.0, WHITE),
            };
            if k > best.0 { best = (k, c); }
        }
        best
    }

    /// True while the opening wave has not reached a clue yet.
    fn hidden(&self, i: usize) -> bool {
        self.effects.iter().any(|e| matches!(*e, Effect::Wave { cell, t0, reveal: true } if self.time < t0 + dist(cell, i) * WAVE_STEP))
    }

    fn shake(&self, i: usize) -> i32 {
        self.effects.iter().fold(0, |x, e| match *e {
            Effect::Shake { cell, t0 } if cell == i => {
                let t = self.time - t0;
                x + ((t * 55.0).sin() * 5.0 * (1.0 - t / SHAKE)) as i32
            }
            _ => x,
        })
    }

    fn draw_board(&self, f: &mut Frame) {
        let dealing = self.mode == Mode::Deal;
        let focus = if dealing { 0 } else if self.b.val[self.cur] != 0 { self.b.val[self.cur] } else { self.last };
        let cu = units_of(self.cur);
        f.rect(GX - 4, GY - 4, SIDE + 9, SIDE + 9, THICK);
        f.rect(GX, GY, SIDE + 1, SIDE + 1, LINE);
        for i in 0..81 {
            let (x, y) = cell_xy(i);
            let bx = units_of(i)[2] - 18;
            let d = self.b.val[i];
            let mut c = BOX[bx % 2];
            if dealing {
                // While the puzzle is made, light runs round the board.
                let a = ((i / 9) as f32 - 4.0).atan2((i % 9) as f32 - 4.0);
                let k = (0.5 + 0.5 * (a - self.time * 5.0).sin()).powi(6);
                c = mix(c, HUE[1 + (i * 7 + bx) % 9], k * 0.4);
            } else {
                if self.given[i] != 0 { c = mix(c, 0x2a3352, 0.55); }
                if units_of(i).iter().any(|u| cu.contains(u)) && self.mode == Mode::Play { c = mix(c, 0x2b3760, 0.45); }
                if focus != 0 && d == focus { c = mix(c, HUE[focus as usize], 0.2); }
                if let Some(h) = &self.hint {
                    if h.unit.is_some_and(|u| unit(u).contains(&i)) { c = mix(c, GOLD, 0.12); }
                    if h.cell == i { c = mix(c, if h.digit == 0 { RED } else { GOLD }, 0.3); }
                }
                if self.clashes(i) && self.given[i] == 0 { c = mix(c, RED, 0.32); }
                let (k, lc) = self.light(i);
                if k > 0.0 { c = mix(c, lc, k * 0.45); }
            }
            f.rect(x, y, CELL - 1, CELL - 1, c);
            if dealing || (self.given[i] != 0 && self.hidden(i)) { continue; }
            let (cx, cy) = (x + CELL / 2 - 1 + self.shake(i), y + CELL / 2 - 1);
            if d != 0 {
                if self.given[i] != 0 {
                    ink(f, &self.art.given[d as usize], cx, cy, mix(HUE[d as usize], CREAM, 0.42), 0.0, 1.0);
                } else {
                    ink(f, &self.art.pen[d as usize], cx, cy, HUE[d as usize], 0.38, 1.0);
                }
            } else if self.b.notes[i] != 0 {
                for n in 1..=9u8 {
                    if self.b.notes[i] & bit(n) == 0 { continue; }
                    let (nx, ny) = (x + 10 + ((n - 1) % 3) as i32 * 19, y + 10 + ((n - 1) / 3) as i32 * 19);
                    let lit = n == focus;
                    if lit { f.rect(nx - 8, ny - 8, 17, 17, mix(c, HUE[n as usize], 0.3)); }
                    ink(f, &self.art.note[n as usize], nx, ny, if lit { WHITE } else { mix(HUE[n as usize], DIM, 0.35) }, 0.0, 1.0);
                }
            }
        }
        // The lines of the boxes go over the cells.
        for k in 1..3 {
            f.rect(GX + k * 3 * CELL - 1, GY, 3, SIDE + 1, THICK);
            f.rect(GX, GY + k * 3 * CELL - 1, SIDE + 1, 3, THICK);
        }
        for e in &self.effects {
            if let Effect::Ring { cell, t0 } = *e {
                let t = (self.time - t0) / RING;
                let (x, y) = cell_xy(cell);
                ring(f, (x + CELL / 2) as f32, (y + CELL / 2) as f32, 14.0 + t * 40.0, HUE[self.b.val[cell] as usize], (1.0 - t).powi(2) * 0.9);
            }
        }
        if self.mode == Mode::Play {
            let (x, y) = (GX + (self.slide.0 * CELL as f32) as i32, GY + (self.slide.1 * CELL as f32) as i32);
            let c = if self.notes_mode { 0x9ad1ff } else { GOLD };
            outline(f, x - 3, y - 3, CELL + 7, CELL + 7, 2, c, 0.25);
            outline(f, x - 1, y - 1, CELL + 3, CELL + 3, 3, c, 1.0);
        }
    }

    fn draw_panel(&self, f: &mut Frame) {
        let lv = &LEVELS[self.level];
        f.fancy_text(PCX, GY + 4, "SUDOKU", 7, 1.98, (0xfff3c4, 0xffa94d));
        f.text_scaled(PX, GY + 70, lv.name, lv.color, true, 2);
        let num = format!("#{}", self.number);
        f.text_scaled(PX + PW - Frame::text_width(&num, true, 2), GY + 70, &num, DIM, true, 2);
        // The nine digits: how many of each are on the board.
        let (tw, th, gap) = (92, 78, 10);
        let x0 = PX + (PW - 3 * tw - 2 * gap) / 2;
        let y0 = GY + 104;
        let focus = if self.b.val[self.cur] != 0 { self.b.val[self.cur] } else { self.last };
        for d in 1..=9u8 {
            let (x, y) = (x0 + ((d - 1) % 3) as i32 * (tw + gap), y0 + ((d - 1) / 3) as i32 * (th + gap));
            let n = if self.mode == Mode::Deal { 0 } else { (0..81).filter(|&i| self.b.val[i] == d).count() };
            let done = n == 9 && !(0..81).any(|i| self.b.val[i] == d && self.clashes(i));
            let hue = HUE[d as usize];
            f.rect(x, y, tw, th, if done { mix(0x151b2c, hue, 0.22) } else { 0x151b2c });
            if d == focus && self.mode != Mode::Deal { outline(f, x, y, tw, th, 2, hue, 1.0); }
            let k = if done { 0.55 } else { 1.0 };
            ink(f, &self.art.pad[d as usize], x + 30, y + th / 2, hue, 0.4, k);
            for s in 0..9 {
                let (sx, sy) = (x + 58 + (s % 3) * 10, y + 22 + (s / 3) * 12);
                if (s as usize) < n.min(9) { f.rect(sx, sy, 7, 7, if done { GOLD } else { hue }); } else { outline(f, sx, sy, 7, 7, 1, FAINT, 1.0); }
            }
        }
        // Pen or notes.
        let y = y0 + 3 * th + 2 * gap + 22;
        for (k, (name, on)) in [("PEN", !self.notes_mode), ("NOTES", self.notes_mode)].into_iter().enumerate() {
            let x = PX + k as i32 * 150;
            let c = if k == 0 { GOLD } else { 0x9ad1ff };
            if on { f.rect(x, y, 140, 30, c); } else { outline(f, x, y, 140, 30, 2, FAINT, 1.0); }
            f.text_centered(x + 70, y + 8, name, if on { 0x10131f } else { DIM }, true, 2);
        }
        f.text_centered(PCX, y + 38, "Space switches", DIM, true, 1);
        // The hint, or what the keys do.
        let y = y + 64;
        match &self.hint {
            Some(h) => {
                for (n, line) in wrap(&h.text, 25).iter().enumerate() { f.text_scaled(PX, y + n as i32 * 20, line, GOLD, true, 2); }
                f.text_scaled(PX, y + 66, "H writes it.", DIM, true, 2);
            }
            None if self.mode == Mode::Deal => {
                f.text_scaled(PX, y, &format!("Making a {} one", lv.name.to_lowercase()), TEXT, true, 2);
                let dots = ".".repeat(1 + (self.time * 3.0) as usize % 3);
                f.text_scaled(PX, y + 20, &dots, TEXT, true, 2);
            }
            None => {
                let rows = [("1-9", "write"), ("0", "rub out"), ("A", "all notes"), ("H", "a hint"), ("U", "take back"), ("Q", "menu")];
                for (n, (k, what)) in rows.iter().enumerate() {
                    let (x, yy) = (PX + (n % 2) as i32 * 156, y + (n / 2) as i32 * 20);
                    let w = x + f.text_scaled(x, yy, k, TEXT, true, 2);
                    f.text_scaled(w + 8, yy + 4, what, DIM, true, 1);
                }
            }
        }
        if self.hints > 0 && self.mode != Mode::Deal {
            let s = format!("Hints {}", self.hints);
            f.text_scaled(PX + PW - Frame::text_width(&s, true, 1), H - 22, &s, DIM, true, 1);
        }
    }

    fn draw_card(&self, f: &mut Frame) {
        let (x, y, w, h) = (GX + 70, GY + 150, SIDE - 140, 230);
        veil(f, x, y, w, h, 0x0a0d18, 0.86);
        outline(f, x, y, w, h, 2, LEVELS[self.level].color, 1.0);
        let cx = x + w / 2;
        f.fancy_text(cx, y + 26, "SOLVED", 7, self.time - self.solved_at, (0xfff3c4, 0xffa94d));
        let lv = &LEVELS[self.level];
        f.text_centered(cx, y + 92, &format!("{} #{}", lv.name, self.number), lv.color, true, 2);
        let hints = match self.hints {
            0 => "no hints".to_string(),
            1 => "1 hint".to_string(),
            n => format!("{n} hints"),
        };
        f.text_centered(cx, y + 124, &format!("Score {}, {}", self.score, hints), TEXT, true, 2);
        f.text_centered(cx, y + 176, &format!("Enter: a new {} one", lv.name.to_lowercase()), DIM, true, 2);
        f.text_centered(cx, y + 198, "Q: the menu", DIM, true, 2);
    }

    fn draw_title(&self, f: &mut Frame) {
        let t = self.time - self.title_at;
        let gleam = if t < 4.0 { t } else { 1.98 };
        f.fancy_text(W / 2, 46, "SUDOKU", 16, gleam, (0xfff3c4, 0xffa94d));
        // The nine digits in their colours, rising one after another.
        for d in 1..=9u8 {
            let rise = ((t * 3.0 - d as f32 * 0.25).clamp(0.0, 1.0) * std::f32::consts::PI).sin();
            let x = W / 2 + (d as i32 - 5) * 64;
            ink(f, &self.art.big[d as usize], x, 206 - (rise * 10.0) as i32, HUE[d as usize], 0.5, 1.0);
        }
        f.text_centered(W / 2, 252, "Nine colours, and a teacher beside you", DIM, true, 2);
        let rows = self.menu();
        let (mx, my) = (150, 300);
        for (n, row) in rows.iter().enumerate() {
            let y = my + n as i32 * 44;
            let (name, color, right) = match row {
                None => ("CONTINUE".to_string(), GOLD, format!("{} #{}", LEVELS[self.level].name, self.number)),
                Some(l) => (LEVELS[*l].name.to_string(), LEVELS[*l].color, format!("{} solved", self.solved[*l])),
            };
            if n == self.pick {
                f.rect(mx - 16, y - 8, 420, 38, mix(0x10152a, color, 0.22));
                f.rect(mx - 16, y - 8, 5, 38, color);
            }
            f.text_scaled(mx, y, &name, if n == self.pick { color } else { mix(color, DIM, 0.4) }, true, 3);
            f.text_scaled(mx + 400 - 20 - Frame::text_width(&right, true, 1), y + 7, &right, DIM, true, 1);
        }
        // The top ten.
        let (tx, ty) = (650, 300);
        f.text_scaled(tx, ty, "TOP TEN", GOLD, true, 2);
        let list = if self.keep { scores::list(GAME) } else { Vec::new() };
        if list.is_empty() { f.text_scaled(tx, ty + 30, "No scores yet", DIM, true, 2); }
        for (n, e) in list.iter().enumerate() {
            let y = ty + 30 + n as i32 * 20;
            f.text_scaled(tx, y, &format!("{:>2}", n + 1), DIM, true, 2);
            f.text_scaled(tx + 40, y, &e.name, TEXT, true, 2);
            let s = e.score.to_string();
            f.text_scaled(tx + 200 - Frame::text_width(&s, true, 2), y, &s, GOLD, true, 2);
        }
        f.text_centered(W / 2, H - 34, "Up and down pick, Enter plays, Q leaves", DIM, true, 2);
        let v = format!("v{VERSION}");
        f.text(W - 8 - Frame::text_width(&v, false, 1), H - 10, &v, FAINT);
    }
}

fn sudoku() -> Sudoku {
    let mut game = Sudoku::new(true);
    game.audio = Audio::open();
    game.title();
    if let Ok(s) = std::env::var("SUDOKU_START") {
        let mut w = s.split(',').map(|p| p.trim().parse::<u32>().ok());
        let level = w.next().flatten().unwrap_or(1).clamp(1, 4) as usize - 1;
        game.deal(level, w.next().flatten());
    }
    game
}

#[cfg(not(target_arch = "wasm32"))]
fn main() {
    // SUDOKU_BENCH=<frames> plays a hard puzzle with no terminal and prints
    // the time one frame takes.
    if let Ok(n) = std::env::var("SUDOKU_BENCH") {
        let mut game = Sudoku::new(false);
        game.deal(2, Some(12345));
        while game.mode == Mode::Deal { game.deal_step(); }
        let frame = bench(&mut game, &Input::new(), Config { width: W, height: H, fps: 60 }, n.parse().unwrap_or(600));
        if let Ok(p) = std::env::var("SUDOKU_SHOT") { let _ = std::fs::write(p, frame.to_ppm()); }
        return;
    }
    let mut game = sudoku();
    run(&mut game, Config { width: W, height: H, fps: 60 });
}

#[cfg(target_arch = "wasm32")]
funkey::web!(sudoku(), Config { width: W, height: H, fps: 60 });

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1.0 / 60.0;

    /// A puzzle from a line of 81 digits, 0 or . for empty.
    fn grid(s: &str) -> Grid {
        let mut g = [0u8; 81];
        for (i, b) in s.bytes().filter(|b| !b.is_ascii_whitespace()).enumerate() { g[i] = if b == b'.' { 0 } else { b - b'0' }; }
        g
    }

    fn made(level: usize, number: u32) -> Sudoku {
        let mut g = Sudoku::new(false);
        g.deal(level, Some(number));
        while g.mode == Mode::Deal { g.update(&Input::new(), DT); }
        g
    }

    fn press(g: &mut Sudoku, key: Key) -> Flow {
        let mut input = Input::new();
        input.inject(key);
        g.update(&input, DT)
    }

    #[test]
    fn every_cell_has_twenty_peers_and_three_units() {
        for i in 0..81 {
            let p = peers(i);
            assert!(p.iter().all(|&j| j != i));
            let mut s = p.to_vec();
            s.sort();
            s.dedup();
            assert_eq!(s.len(), 20);
            for u in units_of(i) { assert!(unit(u).contains(&i)); }
        }
    }

    #[test]
    fn a_known_puzzle_has_one_answer_and_needs_only_singles() {
        let g = grid("530070000600195000098000060800060003400803001700020006060000280000419005000080079");
        let (n, a) = answers(&g, 2);
        assert_eq!(n, 1);
        assert_eq!(&a.unwrap()[..9], &[5, 3, 4, 6, 7, 8, 9, 1, 2]);
        assert_eq!(Logic::new(&g).grade(), Some(1));
    }

    #[test]
    fn a_grid_with_two_answers_says_so() {
        let mut g = grid("530070000600195000098000060800060003400803001700020006060000280000419005000080079");
        g[0] = 0;
        g[1] = 0;
        g[4] = 0;
        assert_eq!(answers(&g, 2).0, 2);
    }

    #[test]
    fn the_x_wing_puzzle_needs_a_fish() {
        // A well-known X-wing example: singles and pairs stall, the fish
        // breaks it.
        let g = grid("1.....569492.561.8.561.924...964.8.1.64.1....218.356.4.4.5...169.5.614.2621.....5");
        assert_eq!(answers(&g, 2).0, 1);
        let r = Logic::new(&g).grade();
        assert!(matches!(r, Some(4) | Some(5)), "graded {r:?}");
    }

    #[test]
    fn every_level_makes_puzzles_with_one_answer_at_its_grade() {
        for level in 0..4 {
            for number in [10_001, 23_456, 77_777] {
                let g = made(level, number);
                assert_eq!(answers(&g.given, 2).0, 1);
                let (_, lo, hi) = wanted(level);
                let r = Logic::new(&g.given).grade().unwrap();
                assert!((lo..=hi).contains(&r), "level {level} graded {r}");
                assert!((0..81).all(|i| g.given[i] == 0 || g.given[i] == g.answer[i]));
                let clues = g.given.iter().filter(|&&d| d != 0).count();
                if level == 0 { assert!((35..=37).contains(&clues), "easy kept {clues}"); }
                eprintln!("level {level} #{number}: {clues} clues after {} tries", g.tries);
            }
        }
    }

    #[test]
    fn the_same_number_makes_the_same_puzzle() {
        assert_eq!(made(2, 31_415).given, made(2, 31_415).given);
        assert_ne!(made(2, 31_415).given, made(2, 31_416).given);
    }

    #[test]
    fn hints_alone_solve_every_level() {
        for level in 0..4 {
            let mut g = made(level, 54_321);
            for _ in 0..200 {
                if g.mode != Mode::Play { break; }
                let h = g.find_hint().expect("a hint while the board is open");
                assert_eq!(h.digit, g.answer[h.cell], "{}", h.text);
                press(&mut g, Key::Char('h'));
                press(&mut g, Key::Char('h'));
            }
            assert_eq!(g.mode, Mode::Solved, "level {level}");
            assert_eq!(g.b.val, g.answer);
            let base = LEVELS[level].points;
            assert_eq!(g.score, base.saturating_sub(base / 10 * g.hints).max(base / 5));
        }
    }

    #[test]
    fn a_wrong_digit_is_the_first_hint_and_the_second_press_rubs_it_out() {
        let mut g = made(1, 11_111);
        let i = (0..81).find(|&i| g.given[i] == 0).unwrap();
        g.cur = i;
        let wrong = (1..=9).find(|&d| d != g.answer[i]).unwrap();
        g.b.val[i] = wrong;
        let h = g.find_hint().unwrap();
        assert_eq!((h.cell, h.digit), (i, 0));
        press(&mut g, Key::Char('h'));
        press(&mut g, Key::Char('h'));
        assert_eq!(g.b.val[i], 0);
    }

    #[test]
    fn writing_the_answer_solves_and_the_digits_clear_notes_around_them() {
        let mut g = made(0, 22_222);
        press(&mut g, Key::Char('a'));
        let open: Vec<usize> = (0..81).filter(|&i| g.given[i] == 0).collect();
        for &i in &open { assert_eq!(g.b.notes[i], free(&g.given, i)); }
        let i = open[0];
        g.cur = i;
        let d = g.answer[i];
        press(&mut g, Key::Char(char::from(b'0' + d)));
        assert!(peers(i).iter().all(|&p| g.b.notes[p] & bit(d) == 0));
        for &i in &open[1..] {
            g.cur = i;
            let d = g.answer[i];
            press(&mut g, Key::Char(char::from(b'0' + d)));
        }
        assert_eq!(g.mode, Mode::Solved);
        assert_eq!(g.score, 100);
    }

    #[test]
    fn notes_and_take_backs() {
        let mut g = made(1, 33_333);
        let i = (0..81).find(|&i| g.given[i] == 0).unwrap();
        g.cur = i;
        let before = g.b.clone();
        press(&mut g, Key::Space);
        press(&mut g, Key::Char('4'));
        press(&mut g, Key::Char('7'));
        assert_eq!(g.b.notes[i], bit(4) | bit(7));
        press(&mut g, Key::Char('4'));
        assert_eq!(g.b.notes[i], bit(7));
        press(&mut g, Key::Space);
        press(&mut g, Key::Char('2'));
        assert_eq!((g.b.val[i], g.b.notes[i]), (2, 0));
        press(&mut g, Key::Char('2'));
        assert_eq!(g.b.val[i], 0);
        for _ in 0..5 { press(&mut g, Key::Char('u')); }
        assert_eq!(g.b, before);
    }

    #[test]
    fn a_clue_cannot_be_written_over() {
        let mut g = made(0, 44_444);
        let i = (0..81).find(|&i| g.given[i] != 0).unwrap();
        g.cur = i;
        let d = g.given[i] % 9 + 1;
        press(&mut g, Key::Char(char::from(b'0' + d)));
        press(&mut g, Key::Char('0'));
        assert_eq!(g.b.val[i], g.given[i]);
    }

    #[test]
    fn a_kept_puzzle_comes_back_the_same() {
        let mut g = made(2, 55_555);
        g.b.notes[3] = bit(1) | bit(9);
        if g.given[3] == 0 { g.b.val[3] = 0; }
        g.hints = 2;
        let text = g.text();
        let mut h = Sudoku::new(false);
        assert!(h.restore(&text));
        assert_eq!((h.level, h.number, h.hints, h.given, h.answer), (2, 55_555, 2, g.given, g.answer));
        assert_eq!(h.b, g.b);
        assert!(!h.restore("1 2 3 junk"));
        assert!(!h.restore(&text.replacen('1', "x", 1)));
    }

    #[test]
    fn the_cursor_wraps_and_the_game_sleeps_when_still() {
        let mut g = made(0, 66_666);
        g.cur = 0;
        g.slide = (0.0, 0.0);
        g.effects.clear();
        press(&mut g, Key::Left);
        assert_eq!(g.cur, 8);
        press(&mut g, Key::Up);
        assert_eq!(g.cur, 80);
        let mut flow = Flow::Continue;
        for _ in 0..120 { flow = g.update(&Input::new(), DT); }
        assert_eq!(flow, Flow::Wait);
    }

    #[test]
    fn the_title_menu_offers_a_waiting_puzzle_first() {
        let mut g = made(1, 77_000);
        press(&mut g, Key::Char('q'));
        assert_eq!(g.mode, Mode::Title);
        assert_eq!(g.menu()[0], None);
        press(&mut g, Key::Enter);
        assert_eq!(g.mode, Mode::Play);
        assert_eq!(g.number, 77_000);
    }

    /// Pictures of the game for judging the look: `SUDOKU_PICS=<folder>`.
    #[test]
    #[ignore]
    fn pictures() {
        let Ok(dir) = std::env::var("SUDOKU_PICS") else { return };
        let mut f = Frame::new(W, H);
        let mut g = made(2, 12_345);
        g.title();
        g.waiting = true;
        g.time += 5.0;
        g.draw(&mut f);
        std::fs::write(format!("{dir}/title.ppm"), f.to_ppm()).unwrap();
        g.mode = Mode::Play;
        g.effects.clear();
        let open: Vec<usize> = (0..81).filter(|&i| g.given[i] == 0).collect();
        for &i in open.iter().take(18) { g.b.val[i] = g.answer[i]; }
        g.b.val[open[18]] = g.answer[open[18]] % 9 + 1;
        for &i in &open[19..] { g.b.notes[i] = free(&g.b.val, i); }
        g.cur = open[25];
        g.slide = ((g.cur % 9) as f32, (g.cur / 9) as f32);
        g.last = g.answer[open[25]];
        g.draw(&mut f);
        std::fs::write(format!("{dir}/play.ppm"), f.to_ppm()).unwrap();
        g.hint = g.find_hint();
        g.draw(&mut f);
        std::fs::write(format!("{dir}/hint.ppm"), f.to_ppm()).unwrap();
        // The picture for the picker and the landing page: no wrong digit,
        // a row just filled lighting up.
        g.hint = None;
        g.b.val[open[18]] = 0;
        g.b.notes[open[18]] = free(&g.b.val, open[18]);
        let row = (0..9).max_by_key(|&r| (0..9).filter(|&c| g.b.val[r * 9 + c] != 0).count()).unwrap();
        for c in 0..9 { g.b.val[row * 9 + c] = g.answer[row * 9 + c]; g.b.notes[row * 9 + c] = 0; }
        g.cur = row * 9 + 4;
        g.slide = (4.0, row as f32);
        g.last = g.b.val[g.cur];
        g.effects = vec![Effect::Sweep { unit: row, t0: g.time - 0.16 }, Effect::Ring { cell: g.cur, t0: g.time - 0.12 }];
        g.draw(&mut f);
        std::fs::write(format!("{dir}/card.ppm"), f.to_ppm()).unwrap();
        g.effects.clear();
        g.b.val = g.answer;
        g.win();
        for _ in 0..70 { g.update(&Input::new(), DT); }
        g.draw(&mut f);
        std::fs::write(format!("{dir}/wave.ppm"), f.to_ppm()).unwrap();
        for _ in 0..60 { g.update(&Input::new(), DT); }
        g.draw(&mut f);
        std::fs::write(format!("{dir}/solved.ppm"), f.to_ppm()).unwrap();
    }
}
