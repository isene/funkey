//! The three missions: the ground, the squad, the places the Germans may
//! be, the men who come later, and what wins.
//!
//! A map is 22 columns by 14 rows, one letter a hex: `.` open, `=` road,
//! `#` hedgerow, `T` woods, `H` house, `-` trench, `w` stone wall or
//! sandbags, `~` water, `B` bridge, `o` orchard.

use super::rules::{Arm, Role};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Goal {
    /// Blow up `need` of the guns.
    Guns,
    /// Hold `need` of the houses, with no German in any of them.
    Houses,
    /// Hold `need` of the bridge hexes, with no German on any, when the
    /// last turn ends.
    Bridge,
}

pub struct Soldier {
    pub name: &'static str,
    pub gun: &'static str,
    pub arm: Arm,
    pub skill: i32,
    pub nerve: i32,
    pub leader: bool,
}

/// Germans of one kind who may be there: the group turns up with
/// `chance`, as a number of men between `count.0` and `count.1`, each at
/// a post drawn from `posts`.
pub struct Group {
    pub arm: Arm,
    pub gun: &'static str,
    pub role: Role,
    pub chance: f32,
    pub count: (usize, usize),
    pub posts: &'static [(i32, i32)],
}

/// Germans who arrive on a turn, give or take one, at the map's edge.
pub struct Wave {
    pub turn: u32,
    pub chance: f32,
    pub from: &'static str,
    pub men: &'static [(Arm, &'static str)],
    pub entries: &'static [(i32, i32)],
}

pub struct Mission {
    pub name: &'static str,
    pub place: &'static str,
    pub date: &'static str,
    pub side: &'static str,
    pub brief: &'static [&'static str],
    pub night: bool,
    pub snow: bool,
    /// The colour of the squad's counters.
    pub paper: u32,
    pub ground: &'static [&'static str],
    pub squad: &'static [Soldier],
    pub start: &'static [(i32, i32)],
    pub grenades: i32,
    pub groups: &'static [Group],
    pub waves: &'static [Wave],
    pub goal: Goal,
    pub targets: &'static [(i32, i32)],
    pub need: usize,
    pub turns: u32,
}

const fn man(name: &'static str, gun: &'static str, arm: Arm, skill: i32, nerve: i32) -> Soldier {
    Soldier { name, gun, arm, skill, nerve, leader: false }
}

const fn sgt(name: &'static str, gun: &'static str, arm: Arm) -> Soldier {
    Soldier { name, gun, arm, skill: 1, nerve: 9, leader: true }
}

const K98: &str = "KAR 98K";
const MP40: &str = "MP 40";
const MG42: &str = "MG 42";
const SCOPE: &str = "SCOPED K98";

pub static GUNS: Mission = Mission {
    name: "BRECOURT MANOR",
    place: "NORMANDY, NEAR UTAH BEACH",
    date: "6 JUNE 1944, MORNING",
    side: "US PARATROOPERS",
    brief: &[
        "FOUR GERMAN 105 MM GUNS IN A HEDGEROW ARE",
        "SHELLING THE CAUSEWAY OFF UTAH BEACH.",
        "BLOW UP THREE OF THEM WITHIN 14 TURNS.",
        "STAND A MAN ON A GUN AND PRESS C.",
        "MORE GERMANS WILL COME FROM THE MANOR.",
    ],
    night: false,
    snow: false,
    paper: 0x6b7a3a,
    ground: &[
        "TTT.....#.......HH..HH",
        "TT......#....oo.HH..HH",
        "T...#####....oo..ww...",
        "T..#....#.#......w....",
        "...#....#.#..-...w....",
        "...T....#.#.w-........",
        "..TT......#..-....#...",
        "..TT....#.#.w-...w#...",
        "...T....#....-....#...",
        "...#....#.#.w-........",
        "T..#....#.#..-....====",
        "TT..#####.#.......=...",
        "TTT.......#......=....",
        "TTTT.....T#TT...=.....",
    ],
    squad: &[
        sgt("SGT HALE", "THOMPSON", Arm::Smg),
        man("CPL BRENNAN", "THOMPSON", Arm::Smg, 1, 8),
        man("PFC DUKES", "BAR", Arm::Bar, 0, 8),
        man("PFC LUCIANO", "M1 RIFLE", Arm::Rifle, 0, 8),
        man("PVT MARSH", "M1 RIFLE", Arm::Rifle, 0, 7),
        man("PVT REYES", "M1 RIFLE", Arm::Rifle, 1, 7),
        man("PVT DOYLE", "M1 RIFLE", Arm::Rifle, 0, 7),
        man("PVT ODOM", "M1 CARBINE", Arm::Carbine, 0, 7),
    ],
    start: &[(1, 6), (0, 6), (1, 7), (0, 7), (1, 8), (0, 8), (2, 8), (1, 5)],
    grenades: 2,
    groups: &[
        // The gun crews in the trench behind the guns.
        Group { arm: Arm::Rifle, gun: K98, role: Role::Hold, chance: 1.0, count: (3, 4), posts: &[(13, 4), (13, 5), (13, 6), (13, 7), (13, 8), (13, 9), (13, 10), (17, 6)] },
        // Machine guns covering the fields, in any of the hedgerows.
        Group { arm: Arm::Mg, gun: MG42, role: Role::Hold, chance: 1.0, count: (1, 2), posts: &[(10, 3), (10, 5), (10, 9), (10, 11), (8, 4), (8, 9), (18, 6), (18, 8)] },
        // Riflemen out front.
        Group { arm: Arm::Rifle, gun: K98, role: Role::Hold, chance: 1.0, count: (2, 4), posts: &[(8, 1), (8, 3), (8, 7), (8, 10), (6, 2), (7, 11), (13, 1), (12, 12), (14, 2), (10, 12)] },
        // A patrol that comes looking.
        Group { arm: Arm::Rifle, gun: K98, role: Role::Hunt, chance: 0.6, count: (2, 2), posts: &[(14, 12), (15, 12), (13, 13), (16, 11)] },
        // The officer.
        Group { arm: Arm::Smg, gun: MP40, role: Role::Hold, chance: 0.7, count: (1, 1), posts: &[(15, 4), (14, 6), (15, 8), (16, 2)] },
    ],
    waves: &[
        Wave { turn: 5, chance: 1.0, from: "THE MANOR", men: &[(Arm::Rifle, K98), (Arm::Rifle, K98), (Arm::Rifle, K98)], entries: &[(16, 0), (17, 0), (20, 0), (21, 0)] },
        Wave { turn: 9, chance: 0.5, from: "THE EAST", men: &[(Arm::Mg, MG42), (Arm::Rifle, K98), (Arm::Rifle, K98)], entries: &[(21, 5), (21, 6), (21, 7), (21, 8)] },
    ],
    goal: Goal::Guns,
    targets: &[(12, 5), (12, 7), (12, 9), (17, 7)],
    need: 3,
    turns: 14,
};

pub static BRIDGE: Mission = Mission {
    name: "PEGASUS BRIDGE",
    place: "THE CAEN CANAL AT BENOUVILLE",
    date: "6 JUNE 1944, 00:16",
    side: "BRITISH GLIDER INFANTRY",
    brief: &[
        "YOUR GLIDER HAS LANDED IN THE DARK, YARDS",
        "FROM THE BRIDGE. NOBODY SEES MORE THAN",
        "THREE HEXES. TAKE THE BRIDGE AND HOLD IT:",
        "WHEN TURN 12 ENDS, STAND ON TWO OF ITS FOUR",
        "HEXES WITH NO GERMAN ON ANY OF THEM.",
    ],
    night: true,
    snow: false,
    paper: 0xa89060,
    ground: &[
        "TT..H.....~~.....TTTTT",
        "T..HH.....~~......TTTT",
        "..........~~..o.o...TT",
        ".HH...#...~~..-......T",
        "......#...~~.---......",
        "..H..ww...~~.-........",
        "==========BB==========",
        "..H..ww...~~.-........",
        "......#...~~.---......",
        ".HH...#...~~..-.......",
        "..........~~..o.o.....",
        "T..HH.....~~.........T",
        "TT..H.....~~.......TTT",
        "TTT.......~~.....TTTTT",
    ],
    squad: &[
        sgt("SGT THORNE", "STEN", Arm::Smg),
        man("CPL PRICE", "STEN", Arm::Smg, 1, 8),
        man("PTE ASHWORTH", "BREN", Arm::Bar, 0, 8),
        man("PTE BELL", "RIFLE", Arm::Rifle, 0, 8),
        man("PTE CROSS", "RIFLE", Arm::Rifle, 0, 7),
        man("PTE DALE", "RIFLE", Arm::Rifle, 1, 7),
        man("PTE EVANS", "RIFLE", Arm::Rifle, 0, 7),
        man("PTE FINCH", "STEN", Arm::Smg, 0, 7),
    ],
    start: &[(18, 3), (19, 3), (20, 3), (18, 4), (19, 4), (20, 4), (19, 5), (20, 5)],
    grenades: 3,
    groups: &[
        // Sentries at the two ends of the bridge.
        Group { arm: Arm::Rifle, gun: K98, role: Role::Hold, chance: 1.0, count: (1, 2), posts: &[(12, 5), (9, 7), (12, 7), (9, 5)] },
        // The trenches on the east bank.
        Group { arm: Arm::Rifle, gun: K98, role: Role::Hold, chance: 1.0, count: (2, 3), posts: &[(13, 4), (14, 4), (15, 4), (13, 5), (13, 7), (13, 8), (14, 8), (15, 8), (14, 3), (14, 9)] },
        Group { arm: Arm::Mg, gun: MG42, role: Role::Hold, chance: 0.8, count: (1, 1), posts: &[(14, 4), (14, 8), (13, 5), (13, 7)] },
        // A machine gun behind the walls on the west bank.
        Group { arm: Arm::Mg, gun: MG42, role: Role::Hold, chance: 1.0, count: (1, 1), posts: &[(6, 5), (6, 7), (5, 5), (5, 7)] },
        // Men asleep in the houses of the west bank.
        Group { arm: Arm::Rifle, gun: K98, role: Role::Hold, chance: 1.0, count: (2, 3), posts: &[(2, 5), (2, 7), (1, 3), (2, 3), (1, 9), (2, 9), (4, 0), (3, 1), (4, 1), (3, 11), (4, 11), (4, 12)] },
        // A patrol on the east bank.
        Group { arm: Arm::Smg, gun: MP40, role: Role::Hunt, chance: 0.5, count: (1, 2), posts: &[(16, 10), (17, 10), (15, 11), (18, 11)] },
    ],
    waves: &[
        Wave { turn: 4, chance: 1.0, from: "BENOUVILLE", men: &[(Arm::Rifle, K98), (Arm::Rifle, K98), (Arm::Rifle, K98), (Arm::Smg, MP40)], entries: &[(0, 5), (0, 6), (0, 7), (0, 4), (0, 8)] },
        Wave { turn: 8, chance: 0.8, from: "BENOUVILLE", men: &[(Arm::Rifle, K98), (Arm::Rifle, K98), (Arm::Mg, MG42), (Arm::Rifle, K98)], entries: &[(0, 5), (0, 6), (0, 7), (0, 4), (0, 8)] },
        Wave { turn: 10, chance: 0.5, from: "THE NORTH", men: &[(Arm::Rifle, K98), (Arm::Rifle, K98), (Arm::Smg, MP40)], entries: &[(6, 0), (7, 0), (8, 0), (9, 0)] },
    ],
    goal: Goal::Bridge,
    targets: &[(9, 6), (10, 6), (11, 6), (12, 6)],
    need: 2,
    turns: 12,
};

pub static VILLAGE: Mission = Mission {
    name: "FOY",
    place: "THE ARDENNES, NEAR BASTOGNE",
    date: "13 JANUARY 1945, SNOW",
    side: "US INFANTRY",
    brief: &[
        "THE VILLAGE OF FOY LIES ACROSS A FIELD OF",
        "OPEN SNOW FROM YOUR WOODS. TAKE IT: HOLD",
        "THREE OF THE SIX MARKED HOUSES, WITH NO",
        "GERMAN IN ANY OF THEM, WITHIN 14 TURNS.",
        "WATCH FOR SNIPERS IN THE HOUSES.",
    ],
    night: false,
    snow: true,
    paper: 0x6b7a3a,
    ground: &[
        "TT..HH..o..=..HH...TTT",
        "T...#..H...=..H..H..TT",
        "...ww..HH..=.w...HH..T",
        ".H..H...ww.=..ww......",
        "......H....=.H....H...",
        "..w...H...H=..H...w...",
        "..w.....o..=..o....T..",
        "TT......o..=...o...TT.",
        "TT#........=......#TTT",
        "TT#.#......=.....#.TTT",
        "TT#........=.......TTT",
        "TTT..TTT...=..TTT..TTT",
        "TTTTTTTTTTT=TTTTTTTTTT",
        "TTTTTTTTTTT=TTTTTTTTTT",
    ],
    squad: &[
        sgt("SGT VOSS", "THOMPSON", Arm::Smg),
        man("CPL GRANT", "THOMPSON", Arm::Smg, 1, 8),
        man("PFC TATE", "BAR", Arm::Bar, 0, 8),
        man("PFC NOLAN", "BAR", Arm::Bar, 0, 7),
        man("PVT ROSS", "M1 RIFLE", Arm::Rifle, 1, 7),
        man("PVT KANE", "M1 RIFLE", Arm::Rifle, 0, 8),
        man("PVT MILLER", "M1 RIFLE", Arm::Rifle, 0, 7),
        man("PVT SHAW", "M1 RIFLE", Arm::Rifle, 0, 7),
    ],
    start: &[(6, 12), (5, 12), (7, 12), (15, 12), (16, 12), (14, 12), (6, 13), (15, 13)],
    grenades: 2,
    groups: &[
        // Snipers in the houses.
        Group { arm: Arm::Sniper, gun: SCOPE, role: Role::Hold, chance: 1.0, count: (1, 2), posts: &[(4, 0), (15, 0), (14, 1), (7, 1), (17, 2), (13, 4), (1, 3), (18, 4)] },
        // Machine guns behind the walls.
        Group { arm: Arm::Mg, gun: MG42, role: Role::Hold, chance: 1.0, count: (1, 1), posts: &[(8, 3), (9, 3), (14, 3), (15, 3), (3, 2), (4, 2), (2, 5), (2, 6), (18, 5), (13, 2)] },
        Group { arm: Arm::Rifle, gun: K98, role: Role::Hold, chance: 1.0, count: (2, 4), posts: &[(6, 4), (10, 5), (13, 4), (4, 3), (18, 4), (7, 1), (14, 1), (8, 6), (14, 6), (15, 7), (8, 7), (17, 2), (6, 5), (14, 5), (8, 2)] },
        // The NCO.
        Group { arm: Arm::Smg, gun: MP40, role: Role::Hold, chance: 0.8, count: (1, 1), posts: &[(11, 3), (12, 2), (10, 2), (12, 4)] },
        // Men dug in out in the snow, who come forward.
        Group { arm: Arm::Rifle, gun: K98, role: Role::Hunt, chance: 0.4, count: (1, 2), posts: &[(8, 6), (14, 6), (8, 7), (15, 7)] },
    ],
    waves: &[
        Wave { turn: 7, chance: 1.0, from: "THE NORTH", men: &[(Arm::Rifle, K98), (Arm::Rifle, K98), (Arm::Rifle, K98), (Arm::Smg, MP40)], entries: &[(10, 0), (11, 0), (12, 0), (9, 0)] },
        Wave { turn: 10, chance: 0.6, from: "THE EAST", men: &[(Arm::Rifle, K98), (Arm::Rifle, K98), (Arm::Mg, MG42)], entries: &[(21, 3), (21, 4), (21, 5), (21, 6)] },
    ],
    goal: Goal::Houses,
    targets: &[(7, 1), (6, 4), (13, 4), (14, 1), (10, 5), (17, 2)],
    need: 3,
    turns: 14,
};

pub static MISSIONS: [&Mission; 3] = [&GUNS, &BRIDGE, &VILLAGE];
