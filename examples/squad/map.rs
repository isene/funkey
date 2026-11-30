//! The ground: hexes in columns with a flat side up, every odd column half
//! a hex lower, and what each kind of ground does to a man on it.

/// A hex's corner radius, and its height, in pixels.
pub const S: f32 = 20.0;
pub const HH: f32 = 34.641016;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Ground { Open, Road, Hedge, Woods, House, Trench, Wall, Water, Bridge, Orchard }

impl Ground {
    pub fn from(c: char) -> Ground {
        match c {
            '=' => Ground::Road,
            '#' => Ground::Hedge,
            'T' => Ground::Woods,
            'H' => Ground::House,
            '-' => Ground::Trench,
            'w' => Ground::Wall,
            '~' => Ground::Water,
            'B' => Ground::Bridge,
            'o' => Ground::Orchard,
            _ => Ground::Open,
        }
    }

    /// Action points to step into it; water cannot be crossed.
    pub fn cost(self) -> Option<i32> {
        match self {
            Ground::Water => None,
            Ground::Hedge | Ground::Woods | Ground::House => Some(2),
            _ => Some(1),
        }
    }

    /// What it adds to the number a shot at a man on it must reach.
    pub fn cover(self) -> i32 {
        match self {
            Ground::House => 3,
            Ground::Hedge | Ground::Woods | Ground::Trench => 2,
            Ground::Wall | Ground::Orchard | Ground::Bridge => 1,
            _ => 0,
        }
    }

    /// True when nobody sees through it: a man inside sees out, and is
    /// seen, but nobody sees past it.
    pub fn blocks(self) -> bool { matches!(self, Ground::Hedge | Ground::Woods | Ground::House) }

    pub fn name(self) -> &'static str {
        match self {
            Ground::Open => "OPEN GROUND",
            Ground::Road => "ROAD",
            Ground::Hedge => "HEDGEROW",
            Ground::Woods => "WOODS",
            Ground::House => "HOUSE",
            Ground::Trench => "TRENCH",
            Ground::Wall => "STONE WALL",
            Ground::Water => "WATER",
            Ground::Bridge => "BRIDGE",
            Ground::Orchard => "ORCHARD",
        }
    }
}

pub struct Map {
    pub cols: i32,
    pub rows: i32,
    pub ground: Vec<Ground>,
}

/// Steps to the six neighbours, for even and for odd columns.
const EVEN: [(i32, i32); 6] = [(0, -1), (1, -1), (1, 0), (0, 1), (-1, 0), (-1, -1)];
const ODD: [(i32, i32); 6] = [(0, -1), (1, 0), (1, 1), (0, 1), (-1, 1), (-1, 0)];

impl Map {
    pub fn new(rows: &[&str]) -> Map {
        let cols = rows[0].chars().count() as i32;
        let ground: Vec<Ground> = rows.iter().flat_map(|r| r.chars().map(Ground::from)).collect();
        assert_eq!(ground.len(), rows.len() * cols as usize, "every row has {} hexes", cols);
        Map { cols, rows: rows.len() as i32, ground }
    }

    pub fn len(&self) -> usize { (self.cols * self.rows) as usize }

    pub fn at(&self, c: i32, r: i32) -> Option<usize> {
        (c >= 0 && r >= 0 && c < self.cols && r < self.rows).then(|| (r * self.cols + c) as usize)
    }

    pub fn hex(&self, cr: (i32, i32)) -> usize { self.at(cr.0, cr.1).expect("a hex on the map") }

    pub fn cr(&self, i: usize) -> (i32, i32) { (i as i32 % self.cols, i as i32 / self.cols) }

    pub fn around(&self, i: usize) -> impl Iterator<Item = usize> + '_ {
        let (c, r) = self.cr(i);
        let steps = if c & 1 == 0 { EVEN } else { ODD };
        steps.into_iter().filter_map(move |(dc, dr)| self.at(c + dc, r + dr))
    }

    fn cube(&self, i: usize) -> (i32, i32, i32) {
        let (c, r) = self.cr(i);
        let z = r - (c - (c & 1)) / 2;
        (c, -c - z, z)
    }

    pub fn distance(&self, a: usize, b: usize) -> i32 {
        let (a, b) = (self.cube(a), self.cube(b));
        (a.0 - b.0).abs().max((a.1 - b.1).abs()).max((a.2 - b.2).abs())
    }

    /// True when a man at `a` sees `b`: no hex between them blocks sight.
    /// A line along the edge between two hexes is clear when either side
    /// of it is.
    pub fn sees(&self, a: usize, b: usize) -> bool {
        let n = self.distance(a, b);
        if n <= 1 { return true; }
        let (p, q) = (self.cube(a), self.cube(b));
        let clear = |e: f32| {
            (1..n).all(|k| {
                let t = k as f32 / n as f32;
                let lerp = |u: i32, v: i32| u as f32 + (v - u) as f32 * t;
                let (x, _, z) = round(lerp(p.0, q.0) + e, lerp(p.1, q.1) + e, lerp(p.2, q.2) - 2.0 * e);
                let r = z + (x - (x & 1)) / 2;
                self.at(x, r).map_or(true, |h| !self.ground[h].blocks())
            })
        };
        clear(1e-4) || clear(-1e-4)
    }

    /// The size of the whole board in pixels.
    pub fn pixels(&self) -> (i32, i32) {
        ((2.0 * S + 1.5 * S * (self.cols - 1) as f32).ceil() as i32 + 1, (HH * self.rows as f32 + HH / 2.0).ceil() as i32 + 1)
    }

    /// The middle of a hex in pixels, from the board's corner.
    pub fn center(&self, i: usize) -> (f32, f32) {
        let (c, r) = self.cr(i);
        (S + 1.5 * S * c as f32, HH * (r as f32 + 0.5 * (c & 1) as f32) + HH / 2.0)
    }
}

fn round(x: f32, y: f32, z: f32) -> (i32, i32, i32) {
    let (mut rx, mut ry, mut rz) = (x.round(), y.round(), z.round());
    let (dx, dy, dz) = ((rx - x).abs(), (ry - y).abs(), (rz - z).abs());
    if dx > dy && dx > dz {
        rx = -ry - rz;
    } else if dy > dz {
        ry = -rx - rz;
    } else {
        rz = -rx - ry;
    }
    (rx as i32, ry as i32, rz as i32)
}

/// True when a pixel is inside a hex, `inset` pixels in from its edge.
pub fn inside(px: f32, py: f32, cx: f32, cy: f32, inset: f32) -> bool {
    let (dx, dy) = ((px - cx).abs(), (py - cy).abs());
    dy <= HH / 2.0 - inset && dx <= S - inset - dy / 3f32.sqrt()
}

/// Every pixel of a hex around (cx, cy).
pub fn each_pixel(cx: f32, cy: f32, inset: f32, mut f: impl FnMut(i32, i32)) {
    for y in (cy - HH / 2.0).floor() as i32..=(cy + HH / 2.0).ceil() as i32 {
        for x in (cx - S).floor() as i32..=(cx + S).ceil() as i32 {
            if inside(x as f32 + 0.5, y as f32 + 0.5, cx, cy, inset) { f(x, y); }
        }
    }
}
