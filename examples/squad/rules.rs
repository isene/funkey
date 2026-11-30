//! The rules: men with action points, fire decided by two dice against
//! the cover and the range, Germans hidden until spotted or until they
//! open fire, and the German turn.

use super::map::Map;
use super::missions::{Goal, Mission};
use funkey::Rng;

/// Action points of a man who is whole; a wounded man has half.
pub const AP: i32 = 4;
/// What firing or throwing costs.
pub const SHOT: i32 = 2;
/// How far a grenade goes.
pub const THROW: i32 = 2;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Arm { Rifle, Carbine, Smg, Bar, Mg, Sniper }

impl Arm {
    /// What the weapon adds to the dice at a distance.
    pub fn fp(self, d: i32) -> i32 {
        match self {
            Arm::Rifle | Arm::Carbine => 1,
            Arm::Smg => if d <= 2 { 3 } else { 1 },
            Arm::Bar => 3,
            Arm::Mg => 4,
            Arm::Sniper => 2,
        }
    }

    pub fn range(self) -> i32 {
        match self {
            Arm::Rifle => 8,
            Arm::Carbine => 6,
            Arm::Smg => 4,
            Arm::Bar => 9,
            Arm::Mg => 10,
            Arm::Sniper => 12,
        }
    }

    /// The two letters on a counter.
    pub fn mark(self) -> &'static str {
        match self {
            Arm::Rifle => "RF",
            Arm::Carbine => "CB",
            Arm::Smg => "SG",
            Arm::Bar => "AR",
            Arm::Mg => "MG",
            Arm::Sniper => "SN",
        }
    }

    /// What a German with this weapon is called.
    pub fn kind(self) -> &'static str {
        match self {
            Arm::Rifle | Arm::Carbine => "RIFLEMAN",
            Arm::Smg => "SQUAD LEADER",
            Arm::Bar => "GUNNER",
            Arm::Mg => "MG 42 TEAM",
            Arm::Sniper => "SNIPER",
        }
    }

    /// How likely a German with this weapon opens fire on a man who steps
    /// into his sight during the squad's turn.
    fn eager(self) -> f32 {
        match self {
            Arm::Mg => 0.6,
            Arm::Smg | Arm::Bar | Arm::Sniper => 0.5,
            _ => 0.35,
        }
    }

    fn skill(self) -> i32 {
        match self {
            Arm::Sniper => 2,
            _ => 0,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Role {
    /// Stays at his post and fires at what he sees.
    Hold,
    /// Goes after the nearest man of the squad.
    Hunt,
}

#[derive(Clone, Debug)]
pub struct Man {
    pub name: String,
    pub gun: &'static str,
    /// 0 for the squad, 1 for the Germans.
    pub side: usize,
    pub arm: Arm,
    pub skill: i32,
    pub nerve: i32,
    pub leader: bool,
    pub role: Role,
    pub hex: usize,
    pub ap: i32,
    pub pinned: bool,
    pub wounded: bool,
    pub dead: bool,
    pub grenades: i32,
    /// A German the squad has spotted and still sees.
    pub seen: bool,
    /// A German who has already fired at a man on the move this turn.
    pub fired: bool,
    /// A man of the squad who kept two action points to fire at a German
    /// who moves into his sight.
    pub watch: bool,
}

impl Man {
    pub fn up(&self) -> bool { !self.dead }

    pub fn state(&self) -> &'static str {
        if self.dead {
            "KILLED"
        } else if self.wounded && self.pinned {
            "WOUNDED, PINNED"
        } else if self.wounded {
            "WOUNDED"
        } else if self.pinned {
            "PINNED"
        } else {
            "OK"
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Hit { Miss, Pin, Wound, Kill }

impl Hit {
    pub fn word(self) -> &'static str {
        match self {
            Hit::Miss => "MISS",
            Hit::Pin => "PINNED",
            Hit::Wound => "WOUNDED",
            Hit::Kill => "KILLED",
        }
    }
}

/// A shot or a grenade, for the screen to draw: from hex, to hex, by
/// which side.
#[derive(Clone, Copy, Debug)]
pub struct Shot {
    pub from: usize,
    pub to: usize,
    pub side: usize,
    pub hit: Hit,
    pub grenade: bool,
}

pub struct Fight {
    pub m: &'static Mission,
    pub map: Map,
    pub men: Vec<Man>,
    pub turn: u32,
    pub rng: Rng,
    /// The targets done: guns blown up.
    pub spiked: Vec<bool>,
    /// What happened, newest last: a tag for the colour and the line.
    pub log: Vec<(char, String)>,
    /// Shots since the screen last took them.
    pub shots: Vec<Shot>,
    /// Some(true) when the mission is won, Some(false) when it is lost.
    pub over: Option<bool>,
    pub kills: u32,
    /// The waves still to come, as the turn each arrives and its place
    /// in the mission's list.
    waves: Vec<(u32, usize)>,
}

fn dice(rng: &mut Rng) -> (i32, i32) { (rng.below(6) as i32 + 1, rng.below(6) as i32 + 1) }

/// The result of a shot by how far the dice beat the number needed.
fn hit_by(margin: i32) -> Hit {
    match margin {
        m if m >= 5 => Hit::Kill,
        m if m >= 2 => Hit::Wound,
        m if m >= 0 => Hit::Pin,
        _ => Hit::Miss,
    }
}

impl Fight {
    pub fn new(m: &'static Mission, seed: u64) -> Fight {
        let map = Map::new(m.ground);
        // Spread the seed's bits, so that seeds 1, 2 and 3 give games as
        // different as any others.
        let mut z = seed.wrapping_add(0x9e37_79b9_7f4a_7c15);
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        let rng = Rng::new(z ^ (z >> 31));
        let mut men = Vec::new();
        for (s, &at) in m.squad.iter().zip(m.start) {
            men.push(Man {
                name: s.name.to_string(),
                gun: s.gun,
                side: 0,
                arm: s.arm,
                skill: s.skill,
                nerve: s.nerve,
                leader: s.leader,
                role: Role::Hold,
                hex: map.hex(at),
                ap: AP,
                pinned: false,
                wounded: false,
                dead: false,
                grenades: m.grenades,
                seen: true,
                fired: false,
                watch: false,
            });
        }
        let mut f = Fight { m, map, men, turn: 1, rng, spiked: vec![false; m.targets.len()], log: Vec::new(), shots: Vec::new(), over: None, kills: 0, waves: Vec::new() };
        // The Germans: each group may be there or not, with a number of
        // men drawn between its least and most, each at a post drawn from
        // the group's list. No two games are the same.
        for g in m.groups {
            if !f.rng.chance(g.chance) { continue; }
            let n = g.count.0 + f.rng.below((g.count.1 - g.count.0 + 1) as u32) as usize;
            let mut posts: Vec<usize> = g.posts.iter().map(|&p| f.map.hex(p)).filter(|&h| f.at(h).is_none()).collect();
            for _ in 0..n {
                if posts.is_empty() { break; }
                let h = posts.swap_remove(f.rng.below(posts.len() as u32) as usize);
                f.add_german(g.arm, g.gun, g.role, h);
            }
        }
        for (i, w) in m.waves.iter().enumerate() {
            if f.rng.chance(w.chance) {
                // A wave comes a turn early or late as often as on time.
                let t = (w.turn as i32 + f.rng.below(3) as i32 - 1).max(2) as u32;
                f.waves.push((t, i));
            }
        }
        f.say('i', format!("TURN 1 OF {}", m.turns));
        f.scan();
        f
    }

    fn add_german(&mut self, arm: Arm, gun: &'static str, role: Role, hex: usize) {
        self.men.push(Man {
            name: arm.kind().to_string(),
            gun,
            side: 1,
            arm,
            skill: arm.skill(),
            nerve: 7,
            leader: false,
            role,
            hex,
            ap: AP,
            pinned: false,
            wounded: false,
            dead: false,
            grenades: 0,
            seen: false,
            fired: false,
            watch: false,
        });
    }

    pub fn say(&mut self, tag: char, line: String) {
        self.log.push((tag, line));
        if self.log.len() > 200 { self.log.remove(0); }
    }

    pub fn night(&self) -> bool { self.m.night }

    /// How far anyone sees: three hexes at night.
    pub fn sight(&self) -> i32 { if self.m.night { 3 } else { 12 } }

    pub fn can_see(&self, a: usize, b: usize) -> bool {
        self.map.distance(a, b) <= self.sight() && self.map.sees(a, b)
    }

    /// The living man in a hex, whoever he is.
    pub fn at(&self, hex: usize) -> Option<usize> { self.men.iter().position(|m| m.up() && m.hex == hex) }

    pub fn squad(&self) -> impl Iterator<Item = usize> + '_ { (0..self.men.len()).filter(|&i| self.men[i].side == 0 && self.men[i].up()) }

    pub fn germans(&self) -> impl Iterator<Item = usize> + '_ { (0..self.men.len()).filter(|&i| self.men[i].side == 1 && self.men[i].up()) }

    pub fn lost(&self) -> usize { self.men.iter().filter(|m| m.side == 0 && m.dead).count() }

    /// What a man moving on `side` may step through: his own side, but
    /// never a man of the other side he knows is there.
    fn passable(&self, side: usize, hex: usize) -> bool {
        if self.map.ground[hex].cost().is_none() { return false; }
        match self.at(hex) {
            Some(o) => self.men[o].side == side || (side == 0 && !self.men[o].seen),
            None => true,
        }
    }

    /// The cost to reach every hex from a man's hex, and the hex before
    /// it on the cheapest way, within `budget` action points.
    pub fn flood(&self, u: usize, budget: i32) -> Vec<(i32, usize)> {
        let side = self.men[u].side;
        let start = self.men[u].hex;
        let mut best = vec![(i32::MAX, usize::MAX); self.map.len()];
        best[start] = (0, start);
        let mut todo = vec![start];
        while let Some(h) = todo.pop() {
            let c = best[h].0;
            for n in self.map.around(h) {
                let Some(step) = self.map.ground[n].cost() else { continue };
                if !self.passable(side, n) { continue; }
                let nc = c + step;
                if nc <= budget && nc < best[n].0 {
                    best[n] = (nc, h);
                    todo.push(n);
                }
            }
        }
        best
    }

    /// A free hex a man can end his move on, as far as he knows.
    pub fn free(&self, side: usize, hex: usize) -> bool {
        match self.at(hex) {
            Some(o) => side == 0 && self.men[o].side == 1 && !self.men[o].seen,
            None => true,
        }
    }

    fn path(flood: &[(i32, usize)], to: usize) -> Vec<usize> {
        let mut p = vec![to];
        let mut h = to;
        while flood[h].1 != h {
            h = flood[h].1;
            p.push(h);
        }
        p.pop();
        p.reverse();
        p
    }

    // ----- The squad's actions -----

    /// Walk a man of the squad to a hex. Each step can reveal a German, or
    /// bring fire from one who sees him. Gives false when he could not go.
    pub fn walk(&mut self, u: usize, to: usize) -> bool {
        let man = &self.men[u];
        if man.pinned || man.dead || to == man.hex || !self.free(0, to) { return false; }
        let (flood, start) = (self.flood(u, man.ap), man.hex);
        if flood[to].0 > man.ap { return false; }
        for h in Fight::path(&flood, to) {
            if let Some(g) = self.at(h) {
                if self.men[g].side == 1 {
                    self.men[g].seen = true;
                    let line = format!("{} RUNS INTO A HIDDEN {}", self.men[u].name, self.men[g].name);
                    self.say('g', line);
                    self.men[u].ap = 0;
                    break;
                }
                // A friend's hex: pass through.
                self.men[u].ap -= self.map.ground[h].cost().unwrap_or(1);
                self.men[u].hex = h;
                continue;
            }
            self.men[u].ap -= self.map.ground[h].cost().unwrap_or(1);
            self.men[u].hex = h;
            self.spot(u);
            if self.ambush(u) { break; }
        }
        self.off_friend(u, &flood, start);
        self.look();
        true
    }

    /// Nobody shares a hex: a man whose move stopped on a friend's hex
    /// steps back along his path to the last free one.
    fn off_friend(&mut self, u: usize, flood: &[(i32, usize)], start: usize) {
        let hex = self.men[u].hex;
        if !self.men.iter().enumerate().any(|(i, m)| i != u && m.up() && m.hex == hex) { return; }
        let back = Fight::path(flood, hex);
        self.men[u].hex = back.iter().rev().skip(1).find(|&&h| self.at(h).is_none()).copied().unwrap_or(start);
    }

    /// The chance a man at `from` spots a hidden German at `to`.
    pub fn spot_chance(&self, from: usize, to: usize, moving: bool) -> f32 {
        let d = self.map.distance(from, to);
        if !self.can_see(from, to) { return 0.0; }
        if d <= 1 { return 1.0; }
        if moving { return 0.9; }
        let cover = self.map.ground[to].cover();
        let base = match cover {
            0 => 0.9 - 0.04 * d as f32,
            1 => 0.6 - 0.08 * d as f32,
            2 => 0.45 - 0.08 * d as f32,
            _ => 0.35 - 0.08 * d as f32,
        };
        base.clamp(0.0, 1.0)
    }

    /// A man of the squad looks around for hidden Germans.
    fn spot(&mut self, u: usize) {
        let from = self.men[u].hex;
        for g in self.germans().collect::<Vec<_>>() {
            if self.men[g].seen { continue; }
            let p = self.spot_chance(from, self.men[g].hex, false);
            if p > 0.0 && self.rng.chance(p) {
                self.men[g].seen = true;
                let line = format!("{} SPOTS A {}", self.men[u].name, self.men[g].name);
                self.say('u', line);
            }
        }
    }

    /// Every man of the squad looks around.
    fn scan(&mut self) {
        for u in self.squad().collect::<Vec<_>>() { self.spot(u); }
        self.look();
    }

    /// Germans who see a man step into the open may fire at him. True when
    /// he was hit and stops.
    fn ambush(&mut self, u: usize) -> bool {
        let to = self.men[u].hex;
        let mut hit = false;
        for g in self.germans().collect::<Vec<_>>() {
            if self.men[u].dead { break; }
            let e = &self.men[g];
            if e.pinned || e.fired || self.map.distance(e.hex, to) > e.arm.range() || !self.can_see(e.hex, to) { continue; }
            // A hidden man gives himself away only for a good shot.
            if !e.seen && self.odds(g, u, false)[0] < 0.4 { continue; }
            if !self.rng.chance(e.arm.eager()) { continue; }
            self.men[g].fired = true;
            if self.fire(g, u, false) != Hit::Miss { hit = true; }
        }
        hit
    }

    /// The number a shot must reach, and what is added to the dice.
    fn odds_parts(&self, a: usize, t: usize, grenade: bool) -> (i32, i32) {
        let (am, tm) = (&self.men[a], &self.men[t]);
        let d = self.map.distance(am.hex, tm.hex);
        let cover = self.map.ground[tm.hex].cover();
        let need = if grenade { 8 + cover / 2 } else { 8 + cover + (d - 1) / 3 + i32::from(self.night() && d > 2) };
        let fp = if grenade { 3 } else { am.arm.fp(d) };
        let bonus = am.skill + fp - if am.pinned { 2 } else { 0 } - i32::from(am.wounded);
        (need, bonus)
    }

    /// The chances of a shot: at least pinned, at least wounded, killed.
    pub fn odds(&self, a: usize, t: usize, grenade: bool) -> [f32; 3] {
        let (need, bonus) = self.odds_parts(a, t, grenade);
        let mut c = [0.0; 3];
        for x in 1..=6 {
            for y in 1..=6 {
                let h = hit_by(x + y + bonus - need);
                if h != Hit::Miss { c[0] += 1.0 / 36.0; }
                if matches!(h, Hit::Wound | Hit::Kill) { c[1] += 1.0 / 36.0; }
                if h == Hit::Kill { c[2] += 1.0 / 36.0; }
            }
        }
        c
    }

    /// Why a man cannot fire at another, or None when he can.
    pub fn no_shot(&self, a: usize, t: usize) -> Option<&'static str> {
        let (am, tm) = (&self.men[a], &self.men[t]);
        let d = self.map.distance(am.hex, tm.hex);
        if am.ap < SHOT { return Some("NEEDS 2 ACTION POINTS"); }
        if d > am.arm.range() { return Some("OUT OF RANGE"); }
        if !self.can_see(am.hex, tm.hex) { return Some("CANNOT SEE IT"); }
        if am.side == 0 && !tm.seen { return Some("NOBODY SEEN THERE"); }
        None
    }

    /// One man fires at another: two dice and his bonus against the number needed.
    pub fn fire(&mut self, a: usize, t: usize, grenade: bool) -> Hit {
        let (need, bonus) = self.odds_parts(a, t, grenade);
        let (d1, d2) = dice(&mut self.rng);
        let hit = hit_by(d1 + d2 + bonus - need);
        {
            let tm = &mut self.men[t];
            match hit {
                Hit::Miss => {}
                Hit::Pin => tm.pinned = true,
                Hit::Wound => {
                    if tm.wounded {
                        tm.dead = true;
                    } else {
                        tm.wounded = true;
                        tm.pinned = true;
                        tm.ap = tm.ap.min(AP / 2);
                    }
                }
                Hit::Kill => tm.dead = true,
            }
            if tm.dead { tm.ap = 0; }
            if tm.pinned { tm.watch = false; }
        }
        let killed = self.men[t].dead;
        if killed && self.men[t].side == 1 { self.kills += 1; }
        if self.men[a].side == 1 { self.men[a].seen = true; }
        if self.men[t].side == 1 { self.men[t].seen = true; }
        self.men[a].ap -= SHOT;
        let what = if grenade { "THROWS A GRENADE AT".to_string() } else { format!("FIRES {} AT", self.men[a].gun) };
        let word = if hit == Hit::Wound && killed { "KILLED" } else { hit.word() };
        let line = format!("{} {} {}: {}+{}{:+} VS {}, {}", self.men[a].name, what, self.men[t].name, d1, d2, bonus, need, word);
        self.say(if self.men[a].side == 0 { 'u' } else { 'g' }, line);
        self.shots.push(Shot { from: self.men[a].hex, to: self.men[t].hex, side: self.men[a].side, hit: if killed { Hit::Kill } else { hit }, grenade });
        if killed && self.men[t].side == 0 && self.squad().next().is_none() { self.lose("THE WHOLE SQUAD IS DOWN"); }
        hit
    }

    /// Throw a grenade into a hex two away or nearer: it finds a German
    /// there even if he was hidden.
    pub fn throw(&mut self, u: usize, hex: usize) -> Result<(), &'static str> {
        let man = &self.men[u];
        if man.grenades == 0 { return Err("NO GRENADES LEFT"); }
        if man.ap < SHOT { return Err("NEEDS 2 ACTION POINTS"); }
        let d = self.map.distance(man.hex, hex);
        if d == 0 || d > THROW { return Err("A GRENADE GOES TWO HEXES"); }
        if !self.map.sees(man.hex, hex) { return Err("NO CLEAR THROW"); }
        if let Some(o) = self.at(hex) {
            if self.men[o].side == 0 { return Err("A FRIEND IS THERE"); }
        }
        self.men[u].grenades -= 1;
        match self.at(hex) {
            Some(g) => {
                self.fire(u, g, true);
            }
            None => {
                self.men[u].ap -= SHOT;
                let line = format!("{} THROWS A GRENADE: NOBODY THERE", self.men[u].name);
                self.say('u', line);
                self.shots.push(Shot { from: self.men[u].hex, to: hex, side: 0, hit: Hit::Miss, grenade: true });
            }
        }
        self.look();
        Ok(())
    }

    /// The target in a hex, for the goal: its place in the mission's list.
    pub fn target_at(&self, hex: usize) -> Option<usize> { self.m.targets.iter().position(|&t| self.map.hex(t) == hex) }

    /// Blow up the gun a man stands on.
    pub fn charge(&mut self, u: usize) -> Result<(), &'static str> {
        if self.m.goal != Goal::Guns { return Err("NOTHING TO BLOW UP HERE"); }
        let Some(t) = self.target_at(self.men[u].hex) else { return Err("STAND ON A GUN FIRST") };
        if self.spiked[t] { return Err("THAT GUN IS ALREADY DONE FOR"); }
        if self.men[u].ap < SHOT { return Err("NEEDS 2 ACTION POINTS"); }
        self.men[u].ap -= SHOT;
        self.spiked[t] = true;
        let n = self.spiked.iter().filter(|&&s| s).count();
        let line = format!("{} BLOWS UP A GUN: {} OF {}", self.men[u].name, n, self.m.need);
        self.say('w', line);
        if n >= self.m.need { self.win(); }
        Ok(())
    }

    /// The squad leader steadies a pinned man next to him.
    pub fn rally(&mut self, u: usize, t: usize) -> Result<(), &'static str> {
        if !self.men[u].leader { return Err("ONLY THE SERGEANT RALLIES"); }
        if self.men[u].ap < SHOT { return Err("NEEDS 2 ACTION POINTS"); }
        if self.men[t].side != 0 || !self.men[t].pinned || self.men[t].dead { return Err("RALLY A PINNED MAN"); }
        if self.map.distance(self.men[u].hex, self.men[t].hex) > 1 { return Err("HE MUST BE NEXT TO HIM"); }
        self.men[u].ap -= SHOT;
        let (a, b) = dice(&mut self.rng);
        let ok = a + b <= self.men[t].nerve + 2;
        if ok {
            self.men[t].pinned = false;
            self.men[t].ap = if self.men[t].wounded { AP / 2 } else { AP }.min(self.men[t].ap.max(AP / 2));
        }
        let line = format!("{} RALLIES {}: {}+{} VS {}, {}", self.men[u].name, self.men[t].name, a, b, self.men[t].nerve + 2, if ok { "UP AGAIN" } else { "STILL DOWN" });
        self.say('u', line);
        Ok(())
    }

    /// A German the squad saw drops out of sight when nobody sees him.
    pub fn look(&mut self) {
        for g in self.germans().collect::<Vec<_>>() {
            if !self.men[g].seen { continue; }
            let hex = self.men[g].hex;
            if !self.squad().any(|u| self.can_see(self.men[u].hex, hex)) { self.men[g].seen = false; }
        }
    }

    // ----- The German turn -----

    /// End the squad's turn: men with two action points left keep watch,
    /// pinned Germans may get up, and new Germans arrive. Gives the
    /// Germans in the order they act.
    pub fn start_germans(&mut self) -> Vec<usize> {
        for u in self.squad().collect::<Vec<_>>() {
            let m = &mut self.men[u];
            m.watch = m.ap >= SHOT && !m.pinned;
        }
        for g in self.germans().collect::<Vec<_>>() {
            self.men[g].ap = AP;
            if self.men[g].pinned {
                let (a, b) = dice(&mut self.rng);
                if a + b <= self.men[g].nerve { self.men[g].pinned = false; }
            }
        }
        let due: Vec<usize> = self.waves.iter().filter(|w| w.0 == self.turn).map(|w| w.1).collect();
        for i in due {
            let w = &self.m.waves[i];
            let mut came = 0;
            for &(arm, gun) in w.men {
                let free: Vec<usize> = w.entries.iter().map(|&e| self.map.hex(e)).filter(|&h| self.at(h).is_none()).collect();
                if free.is_empty() { break; }
                let h = free[self.rng.below(free.len() as u32) as usize];
                self.add_german(arm, gun, Role::Hunt, h);
                came += 1;
            }
            if came > 0 { self.say('g', format!("GERMANS COMING: {} MEN FROM {}", came, w.from)); }
        }
        self.germans().collect()
    }

    /// The best man of the squad for a German to fire at from a hex.
    fn target_from(&self, g: usize, hex: usize) -> Option<usize> {
        let reach = self.men[g].arm.range();
        self.squad()
            .filter(|&u| self.map.distance(hex, self.men[u].hex) <= reach && self.can_see(hex, self.men[u].hex))
            .max_by(|&a, &b| {
                let s = |u: usize| {
                    let o = self.odds(g, u, false);
                    o[0] + o[1] + 2.0 * o[2] - self.map.distance(hex, self.men[u].hex) as f32 * 0.01
                };
                s(a).total_cmp(&s(b))
            })
    }

    /// One German acts: a hunter moves when he has nobody to fire at, and
    /// then anyone with a target fires. True when the squad saw something.
    pub fn german_act(&mut self, g: usize) -> bool {
        if self.men[g].dead || self.over.is_some() { return false; }
        let mut shown = false;
        if self.men[g].role == Role::Hunt && !self.men[g].pinned && self.target_from(g, self.men[g].hex).is_none() {
            shown |= self.hunt(g);
        }
        // A German still pinned keeps his head down.
        if self.men[g].up() && !self.men[g].pinned && self.men[g].ap >= SHOT {
            if let Some(t) = self.target_from(g, self.men[g].hex) {
                // A hidden man keeps still unless the shot is a good one.
                if self.men[g].seen || self.odds(g, t, false)[0] >= 0.4 {
                    self.fire(g, t, false);
                    shown = true;
                }
            }
        }
        self.look();
        shown
    }

    /// A hunter moves towards the squad: to cover he can fire from if he
    /// can reach one, or else as close as he can get.
    fn hunt(&mut self, g: usize) -> bool {
        let ap = self.men[g].ap;
        let flood = self.flood(g, ap);
        let here = self.men[g].hex;
        let near = |f: &Fight, h: usize| f.squad().map(|u| f.map.distance(h, f.men[u].hex)).min().unwrap_or(99);
        let mut best: Option<(i32, usize)> = None;
        for h in 0..self.map.len() {
            let c = flood[h].0;
            if c > ap || h == here || !self.free(1, h) { continue; }
            let cover = self.map.ground[h].cover();
            let score = if c <= ap - SHOT && self.target_from(g, h).is_some() {
                1000 + cover * 10 - c
            } else {
                let d = near(self, h);
                if d >= near(self, here) { continue; }
                500 - d * 10 + cover * 3 - c
            };
            if best.map_or(true, |b| score > b.0) { best = Some((score, h)); }
        }
        let Some((_, to)) = best else { return false };
        let mut shown = false;
        for h in Fight::path(&flood, to) {
            self.men[g].ap -= self.map.ground[h].cost().unwrap_or(1);
            self.men[g].hex = h;
            // Moving men are easy to spot, and men on watch fire at them.
            if !self.men[g].seen {
                for u in self.squad().collect::<Vec<_>>() {
                    let p = self.spot_chance(self.men[u].hex, h, true);
                    if p > 0.0 && self.rng.chance(p) {
                        self.men[g].seen = true;
                        break;
                    }
                }
            }
            if self.men[g].seen {
                shown = true;
                for u in self.squad().collect::<Vec<_>>() {
                    if self.men[g].dead || self.men[g].pinned { break; }
                    if !self.men[u].watch || self.no_shot(u, g).is_some() { continue; }
                    self.men[u].watch = false;
                    self.fire(u, g, false);
                }
            }
            if self.men[g].dead || self.men[g].pinned { break; }
        }
        self.off_friend(g, &flood, here);
        shown
    }

    /// The German turn is over: check the goal, and start the next turn.
    pub fn finish_turn(&mut self) {
        if self.over.is_some() { return; }
        match self.m.goal {
            Goal::Houses => {
                if self.holding() >= self.m.need && !self.germans_on_targets() { self.win(); return; }
            }
            Goal::Bridge => {
                if self.turn >= self.m.turns {
                    if self.holding() >= self.m.need && !self.germans_on_targets() {
                        self.win();
                    } else {
                        self.lose("THE BRIDGE IS NOT YOURS");
                    }
                    return;
                }
            }
            Goal::Guns => {}
        }
        if self.turn >= self.m.turns {
            self.lose("OUT OF TIME");
            return;
        }
        self.turn += 1;
        for g in self.germans().collect::<Vec<_>>() { self.men[g].fired = false; }
        let leader = self.squad().find(|&u| self.men[u].leader && !self.men[u].pinned).map(|u| self.men[u].hex);
        for u in self.squad().collect::<Vec<_>>() {
            let m = &mut self.men[u];
            m.watch = false;
            m.ap = if m.wounded { AP / 2 } else { AP };
            if m.pinned {
                let (a, b) = dice(&mut self.rng);
                let near = leader.map_or(false, |l| self.map.distance(l, m.hex) <= 2);
                if a + b <= m.nerve + i32::from(near) {
                    m.pinned = false;
                } else {
                    m.ap = m.ap.min(SHOT);
                }
            }
        }
        let still: Vec<String> = self.squad().filter(|&u| self.men[u].pinned).map(|u| self.men[u].name.clone()).collect();
        self.say('i', format!("TURN {} OF {}", self.turn, self.m.turns));
        if !still.is_empty() { self.say('g', format!("STILL PINNED: {}", still.join(", "))); }
        self.scan();
    }

    /// How many targets the squad stands on.
    pub fn holding(&self) -> usize {
        self.m.targets.iter().filter(|&&t| self.at(self.map.hex(t)).map_or(false, |o| self.men[o].side == 0)).count()
    }

    pub fn germans_on_targets(&self) -> bool {
        self.m.targets.iter().any(|&t| self.at(self.map.hex(t)).map_or(false, |o| self.men[o].side == 1))
    }

    fn win(&mut self) {
        self.over = Some(true);
        self.say('w', "MISSION ACCOMPLISHED".into());
    }

    fn lose(&mut self, why: &str) {
        if self.over.is_some() { return; }
        self.over = Some(false);
        self.say('w', format!("MISSION FAILED: {}", why));
    }

    /// Give up the mission.
    pub fn abandon(&mut self) { self.lose("CALLED OFF"); }

    /// The score for the top ten: a won mission counts most, then the
    /// turns to spare, the men brought back and the Germans put down.
    pub fn score(&self) -> u32 {
        let alive = self.squad().count() as u32;
        match self.over {
            Some(true) => 1000 + 150 * (self.m.turns - self.turn) + 100 * alive + 25 * self.kills,
            _ => 25 * self.kills,
        }
    }

    // ----- A squad played by the computer, to test the missions -----

    /// Where the goal still wants a man: guns not yet blown up, or target
    /// hexes not yet held.
    fn open_targets(&self) -> Vec<usize> {
        self.m
            .targets
            .iter()
            .enumerate()
            .filter(|&(i, &t)| match self.m.goal {
                Goal::Guns => !self.spiked[i],
                _ => self.at(self.map.hex(t)).map_or(true, |o| self.men[o].side == 1),
            })
            .map(|(_, &t)| self.map.hex(t))
            .collect()
    }

    /// The computer plays the squad's turn: fire at what it sees when the
    /// odds are fair, blow up a gun it stands on, else move to the goal.
    pub fn bot_turn(&mut self) {
        // First the guns that pin the Germans down fire, then the rest
        // move under that cover.
        let mut men: Vec<usize> = self.squad().collect();
        men.sort_by_key(|&u| -self.men[u].arm.fp(5));
        for &u in &men {
            if self.men[u].arm.fp(5) < 3 { continue; }
            while self.over.is_none() && self.men[u].up() && self.men[u].ap >= SHOT {
                let best = self
                    .germans()
                    .filter(|&g| self.no_shot(u, g).is_none() && !self.men[g].pinned)
                    .map(|g| (g, self.odds(u, g, false)))
                    .max_by(|a, b| a.1[0].total_cmp(&b.1[0]));
                match best {
                    Some((g, o)) if o[0] >= 0.4 => {
                        self.fire(u, g, false);
                        self.look();
                    }
                    _ => break,
                }
            }
        }
        for u in men {
            for _ in 0..6 {
                if self.over.is_some() || self.men[u].dead || self.men[u].ap <= 0 { break; }
                if self.m.goal == Goal::Guns && self.charge(u).is_ok() { continue; }
                if self.men[u].ap >= SHOT {
                    let best = self
                        .germans()
                        .filter(|&g| self.no_shot(u, g).is_none())
                        .map(|g| (g, self.odds(u, g, false)))
                        .max_by(|a, b| (a.1[1] + a.1[2]).total_cmp(&(b.1[1] + b.1[2])));
                    if let Some((g, o)) = best {
                        if o[1] >= 0.25 || o[0] >= 0.6 {
                            self.fire(u, g, false);
                            self.look();
                            continue;
                        }
                        if self.men[u].grenades > 0 && self.map.distance(self.men[u].hex, self.men[g].hex) <= THROW {
                            let hex = self.men[g].hex;
                            if self.throw(u, hex).is_ok() { continue; }
                        }
                    }
                }
                if self.men[u].pinned { break; }
                let here = self.men[u].hex;
                let goals = self.open_targets();
                if self.m.goal != Goal::Guns && self.target_at(here).is_some() { break; }
                let near = |f: &Fight, h: usize| goals.iter().map(|&t| f.map.distance(h, t)).min().unwrap_or(0);
                // How many Germans the squad knows of would see a man there,
                // a machine gun counting three.
                let exposed = |f: &Fight, h: usize| -> i32 {
                    f.germans()
                        .filter(|&g| f.men[g].seen && !f.men[g].pinned && f.map.distance(f.men[g].hex, h) <= f.men[g].arm.range() && f.can_see(f.men[g].hex, h))
                        .map(|g| if f.men[g].arm == Arm::Mg { 3 } else { 1 })
                        .sum()
                };
                let flood = self.flood(u, self.men[u].ap);
                let mut best: Option<(i32, usize)> = None;
                for h in 0..self.map.len() {
                    if flood[h].0 > self.men[u].ap || h == here || self.at(h).is_some() { continue; }
                    if near(self, h) >= near(self, here) { continue; }
                    let cover = self.map.ground[h].cover();
                    let s = -near(self, h) * 10 + cover * 4 - exposed(self, h) * 8 - if cover == 0 { 6 } else { 0 };
                    if best.map_or(true, |b| s > b.0) { best = Some((s, h)); }
                }
                match best {
                    Some((_, h)) => {
                        self.walk(u, h);
                    }
                    None => break,
                }
            }
        }
    }

    /// The Germans' whole turn at once, for tests and the bot.
    pub fn german_turn(&mut self) {
        for g in self.start_germans() { self.german_act(g); }
        self.finish_turn();
    }
}
