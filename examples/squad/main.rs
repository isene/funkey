//! squad: a solo game of eight men against Germans you cannot see. Three
//! missions on real ground of 1944 and 1945: the guns at Brecourt Manor,
//! the bridge over the Caen canal at night, and the village of Foy in the
//! snow. The Germans stand in new places every time you play.
//!
//!     cargo run --release --example squad
//!
//! The arrows move the cursor. Enter picks a man, then moves him to the
//! hex under the cursor or fires at the German there. Tab picks the next
//! man; G throws a grenade at the cursor, C blows up the gun he stands
//! on, R has the sergeant rally the pinned man under the cursor, and E
//! ends the turn. ? shows the rules, Q calls the mission off.
//!
//! `SQUAD_BOT=<seed>` plays `SQUAD_RUNS` missions with the computer as
//! the squad and prints how often it wins; `SQUAD_MISSION=<n>` picks the
//! mission, counted from 0, or all three when it is not set.
//! `SQUAD_BOARD=<file.ppm>` paints the screen with every German shown,
//! after `SQUAD_TURN=<n>` turns of such a game.

mod draw;
mod map;
mod missions;
mod rules;

use draw::Look;
use funkey::*;
use missions::{Goal, Mission, MISSIONS};
use rules::{Fight, Hit, AP, SHOT, THROW};

const W: i32 = 960;
const H: i32 = 600;
/// The board's corner on the screen.
const BX: i32 = 8;
const BY: i32 = 8;
/// The panel's left edge.
const PX: i32 = 692;
const GAME: &str = "squad";
/// The game's own version; the engine has its own.
const VERSION: &str = "0.1";

const BACK: Rgb = 0x1d2127;
const BAR: Rgb = 0x2c343e;
const TEXT: Rgb = 0xe8e2d0;
const SOFT: Rgb = 0x9aa0a8;
const GOLD: Rgb = 0xf0c060;
const RED: Rgb = 0xe8604a;
const GREEN: Rgb = 0x8ed06a;
const YELLOW: Rgb = 0xf2d43a;
const BLUE: Rgb = 0x86b8e8;

#[derive(Clone, Copy, PartialEq)]
enum Screen { Title, Brief, Play, Help, Over }

/// A shot on its way, drawn for a moment.
struct Tracer {
    a: (f32, f32),
    b: (f32, f32),
    t: f32,
    c: Rgb,
    word: &'static str,
    grenade: bool,
}

const TRACE: f32 = 0.9;

struct Squad {
    screen: Screen,
    /// Where the help screen goes back to.
    back: Screen,
    help: usize,
    menu: usize,
    fight: Option<Fight>,
    boards: Vec<Frame>,
    minis: Vec<Frame>,
    cursor: usize,
    picked: Option<usize>,
    reach: Vec<(i32, usize)>,
    tracers: Vec<Tracer>,
    /// The Germans still to act this turn, first last.
    queue: Vec<usize>,
    /// True while the Germans have their turn.
    enemy: bool,
    wait: f32,
    note: Option<(String, Rgb)>,
    /// A first Q asks; a second calls the mission off.
    quitting: bool,
    over_t: f32,
    score: u32,
    top: Vec<scores::Entry>,
    /// Every German drawn, hidden or not: for pictures of the board.
    reveal: bool,
}

impl Squad {
    fn new() -> Squad {
        let boards: Vec<Frame> = MISSIONS.iter().map(|m| draw::board(m, &map::Map::new(m.ground))).collect();
        let minis = boards.iter().map(|b| draw::mini(b, 2)).collect();
        Squad {
            screen: Screen::Title,
            back: Screen::Title,
            help: 0,
            menu: 0,
            fight: None,
            boards,
            minis,
            cursor: 0,
            picked: None,
            reach: Vec::new(),
            tracers: Vec::new(),
            queue: Vec::new(),
            enemy: false,
            wait: 0.0,
            note: None,
            quitting: false,
            over_t: 0.0,
            score: 0,
            top: scores::list(GAME),
            reveal: false,
        }
    }

    fn f(&self) -> &Fight { self.fight.as_ref().unwrap() }

    fn fm(&mut self) -> &mut Fight { self.fight.as_mut().unwrap() }

    fn start(&mut self, seed: u64) {
        let f = Fight::new(MISSIONS[self.menu], seed);
        self.fight = Some(f);
        self.tracers.clear();
        self.queue.clear();
        self.enemy = false;
        self.note = None;
        self.quitting = false;
        self.pick(Some(0));
    }

    fn pick(&mut self, u: Option<usize>) {
        self.picked = u;
        if let Some(u) = u {
            self.cursor = self.f().men[u].hex;
        }
        self.refresh();
    }

    /// Work out where the picked man can go.
    fn refresh(&mut self) {
        self.reach = match self.picked {
            Some(u) if self.f().men[u].up() => self.f().flood(u, self.f().men[u].ap),
            _ => Vec::new(),
        };
    }

    fn say(&mut self, s: &str, c: Rgb) { self.note = Some((s.to_string(), c)); }

    /// Turn the shots the rules took into tracers on the screen.
    fn take_shots(&mut self) {
        let shots: Vec<_> = self.fm().shots.drain(..).collect();
        for s in shots {
            let (a, b) = (self.f().map.center(s.from), self.f().map.center(s.to));
            let off = |p: (f32, f32)| (p.0 + BX as f32, p.1 + BY as f32);
            self.tracers.push(Tracer {
                a: off(a),
                b: off(b),
                t: 0.0,
                c: if s.side == 0 { 0xffe27a } else { 0xff6a40 },
                word: if s.grenade && s.hit == Hit::Miss { "BOOM" } else { s.hit.word() },
                grenade: s.grenade,
            });
        }
    }

    /// After anything that may end the mission.
    fn check_over(&mut self) {
        if self.f().over.is_none() { return; }
        self.screen = Screen::Over;
        self.over_t = 0.0;
        self.enemy = false;
        self.queue.clear();
        self.score = self.f().score();
        if !cfg!(test) && !self.reveal { scores::record(GAME, self.score); }
    }

    fn end_turn(&mut self) {
        let mut q = self.fm().start_germans();
        q.reverse();
        self.queue = q;
        self.enemy = true;
        self.wait = 0.3;
        self.picked = None;
        self.reach.clear();
        self.take_shots();
    }

    /// The Germans act one at a time; a German the squad cannot see acts
    /// at once, so a pause on the screen always shows something.
    fn update_enemy(&mut self, dt: f32) {
        self.wait -= dt;
        while self.wait <= 0.0 {
            let Some(g) = self.queue.pop() else {
                self.fm().finish_turn();
                self.enemy = false;
                self.take_shots();
                self.check_over();
                if self.screen == Screen::Play {
                    let first = self.f().squad().find(|&u| self.f().men[u].ap > 0);
                    self.pick(first);
                }
                return;
            };
            let shown = self.fm().german_act(g);
            self.take_shots();
            if shown { self.wait = 0.45; }
            if self.f().over.is_some() {
                self.check_over();
                return;
            }
        }
    }

    fn move_cursor(&mut self, input: &Input) {
        let (c, r) = self.f().map.cr(self.cursor);
        let mut to = (c, r);
        if input.repeating(Key::Up) { to.1 -= 1; }
        if input.repeating(Key::Down) { to.1 += 1; }
        if input.repeating(Key::Left) { to.0 -= 1; }
        if input.repeating(Key::Right) { to.0 += 1; }
        if let Some(h) = self.f().map.at(to.0, to.1) { self.cursor = h; }
    }

    fn next_man(&mut self) {
        let f = self.f();
        let n = f.men.len();
        let from = self.picked.map_or(0, |p| p + 1);
        let ready = |u: usize| f.men[u].side == 0 && f.men[u].up() && f.men[u].ap > 0;
        let any = |u: usize| f.men[u].side == 0 && f.men[u].up();
        let next = (0..n).map(|k| (from + k) % n).find(|&u| ready(u)).or_else(|| (0..n).map(|k| (from + k) % n).find(|&u| any(u)));
        self.pick(next);
    }

    /// Enter: pick a man, or have the picked man move or fire.
    fn act(&mut self) {
        let hex = self.cursor;
        let who = self.f().at(hex);
        if let Some(o) = who.filter(|&o| self.f().men[o].side == 0) {
            if self.picked == Some(o) {
                self.pick(None);
                self.cursor = hex;
            } else {
                self.pick(Some(o));
            }
            return;
        }
        let Some(u) = self.picked else {
            self.say("PICK A MAN FIRST: ENTER ON HIM, OR TAB", YELLOW);
            return;
        };
        if let Some(g) = who.filter(|&g| self.f().men[g].seen) {
            match self.f().no_shot(u, g) {
                Some(why) => self.say(why, RED),
                None => {
                    self.fm().fire(u, g, false);
                    self.fm().look();
                }
            }
        } else if self.f().men[u].pinned {
            self.say("HE IS PINNED AND CANNOT MOVE", YELLOW);
        } else if !self.fm().walk(u, hex) {
            self.say("HE CANNOT GET THERE THIS TURN", RED);
        }
        self.after();
    }

    fn after(&mut self) {
        self.take_shots();
        self.refresh();
        self.check_over();
    }

    fn update_play(&mut self, input: &Input) {
        if input.any_pressed() { self.note = None; }
        if input.pressed(Key::Char('q')) || input.pressed(Key::Char('Q')) {
            if self.quitting {
                self.fm().abandon();
                self.check_over();
            } else {
                self.quitting = true;
                self.say("PRESS Q AGAIN TO CALL THE MISSION OFF", YELLOW);
            }
            return;
        }
        if input.any_pressed() { self.quitting = false; }
        if input.pressed(Key::Char('?')) {
            self.back = Screen::Play;
            self.screen = Screen::Help;
            return;
        }
        if self.enemy { return; }
        self.move_cursor(input);
        if input.pressed(Key::Tab) { self.next_man(); }
        if input.pressed(Key::Escape) { self.pick(None); }
        if input.pressed(Key::Enter) || input.pressed(Key::Space) { self.act(); }
        let key = |c: char| input.pressed(Key::Char(c)) || input.pressed(Key::Char(c.to_ascii_uppercase()));
        if key('e') || key('n') {
            self.end_turn();
            return;
        }
        let Some(u) = self.picked else {
            if key('g') || key('c') || key('r') { self.say("PICK A MAN FIRST: ENTER ON HIM, OR TAB", YELLOW); }
            return;
        };
        let hex = self.cursor;
        let done = if key('g') {
            Some(self.fm().throw(u, hex))
        } else if key('c') {
            Some(self.fm().charge(u))
        } else if key('r') {
            match self.f().at(hex) {
                Some(t) => Some(self.fm().rally(u, t)),
                None => Some(Err("PUT THE CURSOR ON A PINNED MAN")),
            }
        } else {
            None
        };
        if let Some(Err(why)) = done { self.say(why, RED); }
        if done.is_some() { self.after(); }
    }
}

impl Game for Squad {
    fn update(&mut self, input: &Input, dt: f32) -> Flow {
        for t in &mut self.tracers { t.t += dt; }
        self.tracers.retain(|t| t.t < TRACE);
        match self.screen {
            Screen::Title => {
                if input.pressed(Key::Escape) || input.pressed(Key::Char('q')) || input.pressed(Key::Char('Q')) { return Flow::Quit; }
                if input.repeating(Key::Up) { self.menu = (self.menu + MISSIONS.len() - 1) % MISSIONS.len(); }
                if input.repeating(Key::Down) { self.menu = (self.menu + 1) % MISSIONS.len(); }
                if input.pressed(Key::Enter) || input.pressed(Key::Space) { self.screen = Screen::Brief; }
                if input.pressed(Key::Char('?')) {
                    self.back = Screen::Title;
                    self.screen = Screen::Help;
                }
            }
            Screen::Brief => {
                if input.pressed(Key::Escape) || input.pressed(Key::Char('q')) { self.screen = Screen::Title; }
                if input.pressed(Key::Enter) || input.pressed(Key::Space) {
                    let seed = Rng::from_time().next_u32() as u64;
                    self.start(seed);
                    self.screen = Screen::Play;
                }
            }
            Screen::Help => {
                if input.pressed(Key::Right) || input.pressed(Key::Down) { self.help = (self.help + 1).min(1); }
                if input.pressed(Key::Left) || input.pressed(Key::Up) { self.help = self.help.saturating_sub(1); }
                if input.pressed(Key::Escape) || input.pressed(Key::Enter) || input.pressed(Key::Char('?')) || input.pressed(Key::Char('q')) {
                    self.screen = self.back;
                }
            }
            Screen::Play => {
                if self.enemy { self.update_enemy(dt); }
                if self.screen == Screen::Play { self.update_play(input); }
            }
            Screen::Over => {
                self.over_t += dt;
                if self.over_t > 1.5 && (input.pressed(Key::Enter) || input.pressed(Key::Escape) || input.pressed(Key::Space)) {
                    self.top = scores::list(GAME);
                    self.fight = None;
                    self.screen = Screen::Title;
                }
                return if self.over_t < 1.6 || !self.tracers.is_empty() { Flow::Continue } else { Flow::Wait };
            }
        }
        if self.enemy || !self.tracers.is_empty() { Flow::Continue } else { Flow::Wait }
    }

    fn draw(&mut self, fr: &mut Frame) {
        fr.clear(BACK);
        match self.screen {
            Screen::Title => self.draw_title(fr),
            Screen::Brief => self.draw_brief(fr),
            Screen::Help => self.draw_help(fr),
            Screen::Play => self.draw_play(fr),
            Screen::Over => {
                self.draw_play(fr);
                self.draw_over(fr);
            }
        }
    }
}

/// The words for what a mission wants and how far it has come.
fn goal_line(f: &Fight) -> String {
    match f.m.goal {
        Goal::Guns => format!("GUNS BLOWN UP: {} OF {}", f.spiked.iter().filter(|&&s| s).count(), f.m.need),
        Goal::Houses => format!("HOUSES HELD: {} OF {}", f.holding(), f.m.need),
        Goal::Bridge => format!("BRIDGE HEXES HELD: {} OF {}, AT TURN {}", f.holding(), f.m.need, f.m.turns),
    }
}

fn pct(p: f32) -> String { format!("{}%", (p * 100.0).round() as i32) }

impl Squad {
    fn draw_title(&self, fr: &mut Frame) {
        fr.text_scaled(40, 30, "SQUAD", GOLD, true, 6);
        fr.text_big(40, 86, "EIGHT MEN, THREE MISSIONS, AND GERMANS YOU DO NOT SEE UNTIL THEY FIRE.", TEXT);
        fr.text(40, 100, "THE GERMANS STAND IN NEW PLACES EVERY TIME YOU PLAY.", SOFT);
        for (i, m) in MISSIONS.iter().enumerate() {
            let y = 140 + i as i32 * 62;
            if i == self.menu { fr.rect(32, y - 8, 520, 56, BAR); }
            fr.text_scaled(44, y, m.name, if i == self.menu { GOLD } else { TEXT }, true, 2);
            fr.text_big(44, y + 20, m.date, SOFT);
            fr.text_big(44, y + 32, m.side, m.paper | 0x303030);
        }
        let mini = &self.minis[self.menu];
        draw::paste(fr, mini, W - 40 - mini.w, 140);
        fr.text_big(40, 350, "TOP TEN", GOLD);
        for (i, e) in self.top.iter().take(10).enumerate() {
            let y = 366 + i as i32 * 12;
            fr.text_big(40, y, &format!("{:>2}. {}", i + 1, e.name), TEXT);
            fr.text_big(130, y, &format!("{:>6}", e.score), TEXT);
        }
        if self.top.is_empty() { fr.text_big(40, 366, "NOBODY YET", SOFT); }
        fr.text_big(40, H - 30, "UP DOWN: PICK A MISSION   ENTER: BRIEFING   ?: RULES   Q: QUIT", SOFT);
        fr.text(W - 60, H - 12, &format!("V{}", VERSION), SOFT);
    }

    fn draw_brief(&self, fr: &mut Frame) {
        let m: &Mission = MISSIONS[self.menu];
        fr.text_scaled(40, 30, m.name, GOLD, true, 3);
        fr.text_big(40, 60, m.place, TEXT);
        fr.text_big(40, 72, m.date, SOFT);
        fr.text_big(40, 84, m.side, m.paper | 0x303030);
        for (i, l) in m.brief.iter().enumerate() {
            fr.text_big(40, 112 + i as i32 * 14, l, TEXT);
        }
        fr.text_big(40, 200, "YOUR SQUAD", GOLD);
        for (i, s) in m.squad.iter().enumerate() {
            let y = 216 + i as i32 * 13;
            fr.text_big(40, y, s.name, if s.leader { GOLD } else { TEXT });
            fr.text_big(170, y, s.gun, SOFT);
        }
        fr.text_big(40, 340, format!("{} GRENADES A MAN. {} TURNS.", m.grenades, m.turns).as_str(), TEXT);
        fr.text_big(40, 354, "WHERE THE GERMANS ARE, AND HOW MANY, CHANGES EACH TIME.", TEXT);
        let mini = &self.minis[self.menu];
        draw::paste(fr, mini, W - 40 - mini.w, 112);
        fr.text_big(40, H - 30, "ENTER: GO   ESC: BACK", SOFT);
    }

    fn draw_help(&self, fr: &mut Frame) {
        let pages: [&[&str]; 2] = [
            &[
                "MOVING",
                "",
                "EACH MAN HAS 4 ACTION POINTS A TURN, 2 WHEN WOUNDED.",
                "A STEP COSTS 1, OR 2 INTO A HEDGEROW, WOODS OR A HOUSE. NOBODY CROSSES WATER.",
                "FIRING, A GRENADE, A RALLY AND BLOWING UP A GUN COST 2.",
                "",
                "THE GERMANS ARE HIDDEN. YOU SEE ONE WHEN A MAN SPOTS HIM, WALKS INTO HIM,",
                "OR WHEN HE OPENS FIRE. A STEP WHERE A GERMAN SEES IT MAY DRAW HIS FIRE.",
                "HEDGEROWS, WOODS AND HOUSES BLOCK SIGHT. AT NIGHT NOBODY SEES MORE THAN 3 HEXES.",
                "",
                "A MAN WITH 2 ACTION POINTS LEFT WHEN YOU END THE TURN KEEPS WATCH:",
                "HE FIRES AT THE FIRST GERMAN WHO MOVES WHERE HE CAN SEE HIM.",
                "",
                "ARROWS MOVE THE CURSOR. ENTER PICKS A MAN, THEN MOVES HIM OR FIRES.",
                "TAB: NEXT MAN.  G: GRENADE.  C: BLOW UP THE GUN HE STANDS ON.",
                "R: THE SERGEANT RALLIES THE MAN UNDER THE CURSOR.  E: END THE TURN.",
                "THE LINE FROM THE PICKED MAN TO THE CURSOR IS GREEN WHEN HE SEES THAT HEX.",
            ],
            &[
                "FIRING",
                "",
                "A SHOT IS TWO DICE + SKILL + WEAPON, AGAINST 8 + COVER + 1 FOR EVERY 3 HEXES.",
                "BEAT IT BY 0 AND HE IS PINNED, BY 2 WOUNDED, BY 5 KILLED. A SECOND WOUND KILLS.",
                "AT NIGHT A SHOT AT MORE THAN 2 HEXES NEEDS 1 MORE.",
                "",
                "A PINNED MAN CANNOT MOVE AND FIRES AT -2. HE GETS UP WHEN TWO DICE COME UNDER",
                "HIS NERVE, MORE EASILY NEAR THE SERGEANT (THE GOLD RING), WHO CAN ALSO RALLY HIM.",
                "A GRENADE GOES 2 HEXES, HALVES THE COVER, AND FINDS A GERMAN EVEN IF HIDDEN.",
                "",
                "COVER:   HOUSE +3   HEDGEROW, WOODS, TRENCH +2   WALL, ORCHARD, BRIDGE +1",
                "",
                "WEAPON          ADDS          RANGE",
                "RIFLE           +1            8",
                "CARBINE         +1            6",
                "SMG             +3 UP TO 2    4",
                "BAR, BREN       +3            9",
                "MG 42           +4            10",
                "SNIPER          +2, SKILL +2  12",
            ],
        ];
        fr.text_scaled(40, 26, "RULES", GOLD, true, 3);
        fr.text_big(160, 34, &format!("PAGE {} OF 2", self.help + 1), SOFT);
        for (i, l) in pages[self.help].iter().enumerate() {
            let c = if i == 0 { GOLD } else { TEXT };
            fr.text_big(40, 70 + i as i32 * 14, l, c);
        }
        fr.text_big(40, H - 30, "LEFT RIGHT: PAGE   ENTER: BACK", SOFT);
    }

    fn draw_play(&self, fr: &mut Frame) {
        let f = self.f();
        let board = &self.boards[MISSIONS.iter().position(|m| std::ptr::eq(*m, f.m)).unwrap_or(0)];
        draw::paste(fr, board, BX, BY);
        let at = |h: usize| {
            let (x, y) = f.map.center(h);
            (x + BX as f32, y + BY as f32)
        };
        // The goal on the map.
        for (i, &t) in f.m.targets.iter().enumerate() {
            let h = f.map.hex(t);
            let (x, y) = at(h);
            match f.m.goal {
                Goal::Guns => {
                    let (xi, yi) = (x as i32, y as i32);
                    if f.spiked[i] {
                        draw::thick(fr, (x - 12.0, y + 6.0), (x + 12.0, y - 6.0), 3, 0x3a3a3a);
                        fr.circle(xi, yi, 4, 0x2a2a2a);
                        draw::thick(fr, (x - 7.0, y - 7.0), (x + 7.0, y + 7.0), 2, RED);
                        draw::thick(fr, (x - 7.0, y + 7.0), (x + 7.0, y - 7.0), 2, RED);
                    } else {
                        draw::thick(fr, (x - 2.0, y), (x + 14.0, y - 9.0), 3, 0x2c2c2c);
                        fr.rect(xi - 9, yi - 2, 14, 6, 0x4a4a42);
                        fr.circle(xi - 8, yi + 4, 3, 0x2c2c2c);
                        fr.circle(xi + 4, yi + 4, 3, 0x2c2c2c);
                    }
                    draw::ring(fr, x, y, if f.spiked[i] { GREEN } else { RED }, 2.0);
                }
                _ => {
                    let mine = f.at(h).map_or(false, |o| f.men[o].side == 0);
                    if mine { draw::wash(fr, x, y, GOLD, 0.25); }
                    draw::ring(fr, x, y, if mine { GREEN } else { GOLD }, 2.0);
                }
            }
        }
        // Where the picked man can go.
        if let Some(u) = self.picked {
            let ap = f.men[u].ap;
            for h in 0..f.map.len() {
                if self.reach.get(h).map_or(false, |r| r.0 <= ap && r.0 > 0) && f.free(0, h) {
                    let (x, y) = at(h);
                    draw::wash(fr, x, y, 0xffffff, 0.16);
                }
            }
        }
        // The men.
        for (i, m) in f.men.iter().enumerate() {
            if !m.up() || (m.side == 1 && !m.seen && !self.reveal) { continue; }
            let (x, y) = at(m.hex);
            let paper = if m.side == 0 { f.m.paper } else if m.seen { draw::GERMAN } else { tint(draw::GERMAN, 0.55) };
            let look = Look {
                paper,
                mark: m.arm.mark(),
                leader: m.leader,
                pinned: m.pinned,
                wounded: m.wounded,
                picked: self.picked == Some(i),
                spent: m.side == 0 && m.ap < SHOT && !self.enemy,
            };
            draw::man(fr, x as i32, y as i32, &look);
        }
        // The cursor and the line of sight to it.
        if !self.enemy && self.screen == Screen::Play {
            if let Some(u) = self.picked {
                let from = f.men[u].hex;
                if from != self.cursor {
                    let c = if f.can_see(from, self.cursor) { GREEN } else { RED };
                    draw::dotted(fr, at(from), at(self.cursor), c);
                }
            }
            let (x, y) = at(self.cursor);
            draw::ring(fr, x, y, 0xffffff, 2.0);
        }
        for t in &self.tracers {
            let k = (t.t / TRACE).clamp(0.0, 1.0);
            let grow = (t.t / 0.2).min(1.0);
            let tip = (t.a.0 + (t.b.0 - t.a.0) * grow, t.a.1 + (t.b.1 - t.a.1) * grow);
            if k < 0.7 {
                let c = mix(t.c, 0x000000, k / 0.7 * 0.6);
                draw::thick(fr, t.a, tip, if t.grenade { 1 } else { 2 }, c);
            }
            if grow >= 1.0 {
                if t.grenade {
                    let r = 4 + (k * 14.0) as i32;
                    fr.circle(t.b.0 as i32, t.b.1 as i32, r, mix(0xffb040, 0x302010, k));
                }
                let wc = match t.word { "KILLED" => RED, "WOUNDED" => 0xff9a5a, "PINNED" => YELLOW, _ => TEXT };
                let wy = t.b.1 as i32 - 18 - (k * 14.0) as i32;
                let tw = Frame::text_width(t.word, true, 1);
                fr.rect(t.b.0 as i32 - tw / 2 - 2, wy - 2, tw + 3, 11, 0x101010);
                fr.text_big(t.b.0 as i32 - tw / 2, wy, t.word, wc);
            }
        }
        self.draw_log(fr, f, BY + board.h + 6);
        self.draw_panel(fr, f);
    }

    fn draw_log(&self, fr: &mut Frame, f: &Fight, y0: i32) {
        let rows = ((H - 4 - y0) / 8).max(1) as usize;
        let n = f.log.len();
        for (k, (tag, line)) in f.log[n.saturating_sub(rows)..].iter().enumerate() {
            let c = match tag {
                'g' => 0xf0a08a,
                'i' => GOLD,
                'w' => GREEN,
                _ => TEXT,
            };
            fr.text(BX + 2, y0 + k as i32 * 8, line, c);
        }
    }

    fn draw_panel(&self, fr: &mut Frame, f: &Fight) {
        let x = PX;
        fr.text_big(x, 10, f.m.name, GOLD);
        fr.text(x, 22, f.m.date, SOFT);
        if self.enemy {
            fr.rect(x - 4, 32, W - x, 14, 0x5a2420);
            fr.text_big(x, 35, "GERMAN TURN", 0xffd0c0);
        } else {
            fr.text_big(x, 35, &format!("TURN {} OF {}", f.turn, f.m.turns), TEXT);
        }
        fr.text(x, 52, &goal_line(f), GREEN);
        fr.hline(x - 4, 62, W - x, BAR);
        // The squad.
        let mut y = 68;
        for u in (0..f.men.len()).filter(|&u| f.men[u].side == 0) {
            let m = &f.men[u];
            if self.picked == Some(u) { fr.rect(x - 4, y - 2, W - x, 11, BAR); }
            let c = if m.dead { 0x6a6a6a } else if m.leader { GOLD } else { TEXT };
            fr.text(x, y, &m.name, c);
            fr.text(x + 76, y, m.arm.mark(), SOFT);
            if m.up() {
                for k in 0..AP {
                    let on = k < m.ap;
                    fr.rect(x + 90 + k * 6, y, 5, 5, if on { GOLD } else { 0x3a424c });
                }
                fr.text(x + 118, y, &format!("G{}", m.grenades), SOFT);
            }
            let (s, sc) = match m.state() {
                "OK" => ("", TEXT),
                "KILLED" => ("KILLED", 0x9a3a30),
                st if m.wounded => (st, RED),
                st => (st, YELLOW),
            };
            fr.text(x + 132, y, s, sc);
            y += 11;
        }
        fr.hline(x - 4, y + 2, W - x, BAR);
        y += 8;
        // The hex under the cursor.
        let g = f.map.ground[self.cursor];
        let (c, r) = f.map.cr(self.cursor);
        fr.text(x, y, &format!("{} ({},{})", g.name(), c, r), TEXT);
        y += 8;
        let cost = g.cost().map_or("NO WAY ACROSS".to_string(), |c| format!("MOVE COST {}", c));
        fr.text(x, y, &format!("COVER +{}   {}", g.cover(), cost), SOFT);
        y += 8;
        if let Some(t) = f.target_at(self.cursor) {
            let what = match f.m.goal {
                Goal::Guns if f.spiked[t] => "A GERMAN GUN, BLOWN UP",
                Goal::Guns => "A GERMAN GUN: STAND ON IT AND PRESS C",
                Goal::Houses => "A HOUSE TO TAKE AND HOLD",
                Goal::Bridge => "THE BRIDGE: HOLD IT",
            };
            fr.text(x, y, what, GOLD);
            y += 8;
        }
        let who = f.at(self.cursor).filter(|&o| f.men[o].side == 0 || f.men[o].seen || self.reveal);
        if let Some(o) = who {
            let m = &f.men[o];
            let line = if m.side == 0 { format!("{}, {}", m.name, m.gun) } else { format!("GERMAN {}, {}", m.name, m.gun) };
            fr.text(x, y, &line, if m.side == 0 { TEXT } else { 0xf0a08a });
            y += 8;
            let st = m.state();
            if st != "OK" { fr.text(x, y, st, YELLOW); y += 8; }
        }
        y += 4;
        // What the picked man would do there.
        if let (Some(u), false) = (self.picked, self.enemy) {
            let m = &f.men[u];
            let d = f.map.distance(m.hex, self.cursor);
            fr.text(x, y, &format!("{}: {} ACTION POINTS", m.name, m.ap), BLUE);
            y += 10;
            match who.filter(|&o| f.men[o].side == 1) {
                Some(g) => {
                    match f.no_shot(u, g) {
                        Some(why) => {
                            fr.text(x, y, &format!("FIRE: {}", why), RED);
                        }
                        None => {
                            let o = f.odds(u, g, false);
                            fr.text(x, y, &format!("FIRE {} AT {} HEXES (ENTER)", m.gun, d), TEXT);
                            fr.text(x, y + 8, &format!("PIN {}  WOUND {}  KILL {}", pct(o[0]), pct(o[1]), pct(o[2])), GOLD);
                        }
                    }
                    y += 18;
                    if m.grenades > 0 && d <= THROW && f.map.sees(m.hex, self.cursor) && m.ap >= SHOT {
                        let o = f.odds(u, g, true);
                        fr.text(x, y, &format!("GRENADE (G): PIN {}  WOUND {}  KILL {}", pct(o[0]), pct(o[1]), pct(o[2])), GOLD);
                        y += 10;
                    }
                }
                None if self.cursor != m.hex => {
                    let cost = self.reach.get(self.cursor).map_or(i32::MAX, |r| r.0);
                    let (s, c) = if m.pinned {
                        ("PINNED: HE CANNOT MOVE".to_string(), YELLOW)
                    } else if cost <= m.ap && f.free(0, self.cursor) {
                        (format!("MOVE HERE (ENTER): {} OF {} POINTS", cost, m.ap), TEXT)
                    } else {
                        ("TOO FAR TO MOVE HERE THIS TURN".to_string(), SOFT)
                    };
                    fr.text(x, y, &s, c);
                    y += 8;
                    let sight = if f.can_see(m.hex, self.cursor) { ("HE SEES THIS HEX", GREEN) } else { ("HE CANNOT SEE THIS HEX", RED) };
                    fr.text(x, y, &format!("{} HEXES AWAY. {}", d, sight.0), sight.1);
                    y += 10;
                }
                None => {
                    if f.m.goal == Goal::Guns && f.target_at(m.hex).map_or(false, |t| !f.spiked[t]) {
                        fr.text(x, y, "PRESS C TO BLOW UP THIS GUN", GOLD);
                        y += 10;
                    }
                }
            }
        }
        if let Some((s, c)) = &self.note {
            fr.rect(x - 4, y, W - x, 12, 0x101418);
            fr.text(x, y + 3, s, *c);
        }
        let keys = [
            "ARROWS: CURSOR   ENTER: PICK, MOVE, FIRE",
            "TAB: NEXT MAN   G: GRENADE   C: BLOW UP GUN",
            "R: RALLY   E: END TURN   ?: RULES   Q: QUIT",
        ];
        for (i, k) in keys.iter().enumerate() {
            fr.text(x, H - 30 + i as i32 * 9, k, SOFT);
        }
    }

    fn draw_over(&self, fr: &mut Frame) {
        let f = self.f();
        let won = f.over == Some(true);
        let (bw, bh) = (420, 150);
        let (x, y) = ((W - bw) / 2, (H - bh) / 2 - 20);
        fr.rect(x, y, bw, bh, 0x101418);
        fr.rect(x, y, bw, 3, if won { GREEN } else { RED });
        let head = if won { "MISSION ACCOMPLISHED" } else { "MISSION FAILED" };
        fr.text_centered(W / 2, y + 16, head, if won { GREEN } else { RED }, true, 2);
        if let Some((_, why)) = f.log.iter().rev().find(|l| l.0 == 'w') { fr.text_centered(W / 2, y + 40, why, TEXT, true, 1); }
        let alive = f.squad().count();
        fr.text_centered(W / 2, y + 60, &format!("TURN {} OF {}   MEN LEFT {} OF {}   GERMANS DOWN {}", f.turn, f.m.turns, alive, f.m.squad.len(), f.kills), SOFT, true, 1);
        fr.text_centered(W / 2, y + 84, &format!("SCORE {}", self.score), GOLD, true, 2);
        if self.over_t > 1.5 { fr.text_centered(W / 2, y + 120, "ENTER: BACK TO THE MISSIONS", SOFT, true, 1); }
    }
}

/// The computer plays a whole mission as the squad.
fn bot(mission: usize, seed: u64, turns: u32) -> Fight {
    let mut f = Fight::new(MISSIONS[mission], seed);
    while f.over.is_none() && f.turn <= turns {
        let t = f.turn;
        f.bot_turn();
        if f.over.is_some() { break; }
        f.german_turn();
        if f.turn == t && f.over.is_none() { break; }
    }
    f
}

#[cfg(not(target_arch = "wasm32"))]
fn main() {
    let var = |k: &str| std::env::var(k).ok();
    let mission: Option<usize> = var("SQUAD_MISSION").and_then(|n| n.parse().ok()).map(|n: usize| n.min(MISSIONS.len() - 1));
    if let Some(s) = var("SQUAD_BOT") {
        let seed: u64 = s.parse().unwrap_or(1);
        let runs: u64 = var("SQUAD_RUNS").and_then(|n| n.parse().ok()).unwrap_or(50);
        let t = std::time::Instant::now();
        for m in mission.map_or(0..MISSIONS.len(), |m| m..m + 1) {
            let (mut won, mut turns, mut lost, mut kills) = (0, 0, 0, 0);
            for k in 0..runs {
                let f = bot(m, seed * 1000 + k, 99);
                if k == 0 && var("SQUAD_LOG").is_some() {
                    for (_, l) in &f.log { println!("{}", l); }
                }
                if f.over == Some(true) {
                    won += 1;
                    turns += f.turn;
                }
                lost += f.lost();
                kills += f.kills;
            }
            println!(
                "{:<15} won {:>3} of {} ({:>2}%), won by turn {:.1}, men lost {:.1}, Germans down {:.1}",
                MISSIONS[m].name,
                won,
                runs,
                won * 100 / runs,
                turns as f32 / won.max(1) as f32,
                lost as f32 / runs as f32,
                kills as f32 / runs as f32
            );
        }
        println!("{:.2} s", t.elapsed().as_secs_f32());
        return;
    }
    if let Some(p) = var("SQUAD_BOARD") {
        let mut g = Squad::new();
        g.menu = mission.unwrap_or(0);
        g.reveal = true;
        let turns = var("SQUAD_TURN").and_then(|n| n.parse().ok()).unwrap_or(0);
        g.start(1);
        g.fight = Some(if turns > 0 { bot(g.menu, 7, turns) } else { Fight::new(MISSIONS[g.menu], 7) });
        g.fm().shots.clear();
        g.screen = Screen::Play;
        let first = g.f().squad().next();
        g.pick(first);
        let mut fr = Frame::new(W, H);
        g.draw(&mut fr);
        let _ = std::fs::write(p, fr.to_ppm());
        return;
    }
    let mut game = Squad::new();
    run(&mut game, Config { width: W, height: H, fps: 30 });
}

#[cfg(target_arch = "wasm32")]
funkey::web!(Squad::new(), Config { width: W, height: H, fps: 30 });

#[cfg(test)]
mod tests {
    use super::*;
    use map::{Ground, Map};

    #[test]
    fn every_map_post_and_target_is_on_dry_ground() {
        for m in MISSIONS {
            let map = Map::new(m.ground);
            assert_eq!(map.cols, 22, "{}", m.name);
            assert_eq!(map.rows, 14, "{}", m.name);
            let dry = |p: (i32, i32)| map.at(p.0, p.1).map_or(false, |h| map.ground[h] != Ground::Water);
            for &p in m.start.iter().chain(m.targets) { assert!(dry(p), "{} {:?}", m.name, p); }
            for g in m.groups { for &p in g.posts { assert!(dry(p), "{} post {:?}", m.name, p); } }
            for w in m.waves { for &p in w.entries { assert!(dry(p), "{} entry {:?}", m.name, p); } }
            assert_eq!(m.start.len(), m.squad.len());
        }
    }

    #[test]
    fn a_hedgerow_blocks_sight_and_open_ground_does_not() {
        // A hedge straight between two men blocks.
        let map = Map::new(&["....", "....", "#...", "...."]);
        assert!(!map.sees(map.hex((0, 1)), map.hex((0, 3))));
        assert!(map.sees(map.hex((2, 0)), map.hex((2, 3))));
        // A line along the edge between a hedge and open ground is clear.
        let map = Map::new(&["....", ".#..", "....", "...."]);
        assert!(map.sees(map.hex((0, 1)), map.hex((2, 1))));
        let map = Map::new(&[".#..", ".#..", "....", "...."]);
        assert!(!map.sees(map.hex((0, 1)), map.hex((2, 1))));
    }

    #[test]
    fn the_germans_stand_somewhere_else_each_game() {
        let places = |seed| {
            let f = Fight::new(MISSIONS[0], seed);
            let mut v: Vec<usize> = f.germans().map(|g| f.men[g].hex).collect();
            v.sort();
            v
        };
        let first = places(1);
        assert!((2..12).any(|s| places(s) != first));
        assert!(!first.is_empty());
    }

    #[test]
    fn the_odds_go_up_with_firepower_and_down_with_cover() {
        let mut f = Fight::new(MISSIONS[0], 3);
        let (u, g) = (0, f.germans().next().unwrap());
        f.men[u].hex = f.map.hex((5, 7));
        f.men[g].hex = f.map.hex((6, 7));
        let open = f.odds(u, g, false);
        assert!(open[0] >= open[1] && open[1] >= open[2]);
        f.men[g].hex = f.map.hex((8, 7));
        let hedge = f.odds(u, g, false);
        assert!(hedge[0] < open[0]);
    }

    #[test]
    fn the_computer_squad_wins_some_and_loses_some() {
        for m in 0..MISSIONS.len() {
            let won = (0..100).filter(|&s| bot(m, s, 99).over == Some(true)).count();
            assert!(won > 0 && won < 100, "{} won {} of 100", MISSIONS[m].name, won);
        }
    }
}
