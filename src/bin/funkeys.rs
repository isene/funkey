//! funkeys: the games on funkey as cards with screenshots. Arrows move,
//! Enter plays the one under the cursor in this terminal, `?` shows its
//! keys. A game that is not installed stays on the grid, dimmed.
//!
//! In a terminal with kitty graphics the games get real pixels: the
//! picker sets `FUNKEY_PIXELS=kitty` for them unless it is set already.
//!
//! The picker does nothing while it waits: one blocking read on stdin.

use crust::style;
use crust::{Crust, Cursor, Input, Pane, Popup};
use std::io::Write;
use std::path::PathBuf;

const VERSION: &str = "1.22";
const PAGE: &str = "https://isene.org/funkey/";

struct Game {
    name: &'static str,
    kind: &'static str,
    blurb: &'static str,
    /// The keys, for `?`.
    keys: &'static str,
    /// The screenshot the landing page shows.
    shot: &'static [u8],
}

const GAMES: &[Game] = &[
    Game {
        name: "sudoku",
        kind: "Number puzzle",
        blurb: "Nine colours, and a teacher beside you",
        keys: "The arrows move. 1 to 9 write a digit; the same digit again, 0 or\nBackspace take it out. Space switches between pen and notes. A\npencils in every digit that fits. H shows the next step and says\nwhy, H again writes it. U takes back, Q goes to the menu.\n\nEvery puzzle is made fresh and graded the way a person solves it:\neasy, medium, hard and fiendish. The puzzle waits when you leave.",
        shot: include_bytes!("../../docs/img/sudoku.png"),
    },
    Game {
        name: "squad",
        kind: "Solo squad game",
        blurb: "Normandy and the Ardennes, 1944",
        keys: "The arrows move the cursor. Enter picks a man, then the hex he\nwalks to or the German he fires at. Tab picks the next man, Esc lets\ngo. G throws a grenade, C blows up a gun, R rallies a pinned man,\nN ends the turn. ? shows the rules, Q twice calls the mission off.\n\nEight men against Germans you do not see until they fire, and they\nstand in new places every time: Brecourt Manor, Pegasus Bridge, Foy.",
        shot: include_bytes!("../../docs/img/squad.png"),
    },
    Game {
        name: "bigger",
        kind: "A dot eats dots",
        blurb: "Then the picture pulls back",
        keys: "The arrows steer. P pauses, Q quits.\n\nEat what is smaller than you and keep away from what is bigger.\nWhen you have grown enough, the picture pulls back, and you turn\nout to be something else, in a world with rules of its own.\nSeven sizes: a dot, a cell, a fish, a moon, a star, a neutron star\nand a black hole.",
        shot: include_bytes!("../../docs/img/bigger.png"),
    },
    Game {
        name: "dust",
        kind: "Falling-sand cave descent",
        blurb: "Every grain falls, flows and burns",
        keys: "Left and Right walk, Up lifts you while the lamp oil lasts, Down\naims down. Z or Space fires the wand, X picks the next one (or 1\nto 4): bore, flame, spout, bomb. P pauses, Q quits.\n\nEvery pixel is a grain: sand heaps, water levels, oil burns, acid\neats rock, lava turns to stone in water. Take the gold and find\nthe gate to the next depth.",
        shot: include_bytes!("../../docs/img/dust.png"),
    },
    Game {
        name: "wargame",
        kind: "Hex wargame",
        blurb: "North Africa and Stalingrad, 1942",
        keys: "The arrows move the cursor. Enter picks a unit, then the hex it\ngoes to; Tab finds the next one, U takes a move back, N ends the\nphase. To attack: Enter on an enemy, Enter on your units to leave\nsome out, Enter on the enemy again to roll. ? shows the rules,\nQ saves and leaves.\n\nRommel's drive for the Nile, or the drive for the Volga and the\nSoviet answer in the snow. Hold the cities with points at the end.",
        shot: include_bytes!("../../docs/img/wargame.png"),
    },
    Game {
        name: "blocks",
        kind: "Block world",
        blurb: "In the spirit of Minecraft",
        keys: "W and S walk, A and D sidestep, the arrows look round, Space\njumps and swims. F digs, E builds, 1 to 9 and 0 pick the kind,\nC lists the things to make. P pauses, Q goes to the title.\n\nHills, a sea, a snowy mountain and groves grown from a seed.\nWhat you dig goes in your pockets, and you build from them.\nCats come to see who is there. N on the title: a new world.",
        shot: include_bytes!("../../docs/img/blocks.png"),
    },
    Game {
        name: "chomp",
        kind: "Maze chase",
        blurb: "In the spirit of Pac-Man",
        keys: "The arrows steer: a turn asked for early is taken at the next\nopening. P pauses, Q quits.\n\nEat every dot while four chasers hunt, each in its own way. A\npower dot turns the hunt around for a few seconds. A gem under\nthe house pays extra, twice a level.",
        shot: include_bytes!("../../docs/img/chomp.png"),
    },
    Game {
        name: "kart",
        kind: "Kart racer",
        blurb: "In the spirit of Super Mario Kart",
        keys: "Up is the gas, Down the brake, Left and Right steer. Space hops,\nand held through a bend it drifts: let go when the sparks turn\nblue or orange for a push. X uses the item. P pauses, Q quits.\n\nEight karts, four tracks, three classes. A cup is four races of\nthree laps, and the best finishes take the most points.",
        shot: include_bytes!("../../docs/img/kart.png"),
    },
    Game {
        name: "again",
        kind: "Time-loop puzzle",
        blurb: "Solve each room with your own past",
        keys: "The arrows step, Space waits a step. Enter lets the rest of the\nlife run out. U takes back a step, Backspace the life, R the room.\nN and P change rooms, Q leaves.\n\nTwenty rooms. A life is a handful of steps. Then time starts over,\nand the self you just were walks beside you, pressing the same keys.",
        shot: include_bytes!("../../docs/img/again.png"),
    },
    Game {
        name: "marble",
        kind: "Marble run",
        blurb: "A tribute to Marble Madness",
        keys: "The arrows roll the marble along the tiles: Right is down to the\nright, Down is down to the left. Two at once roll it straight.\nP pauses, Q quits.\n\nSix courses against the clock. The seconds left at a goal go on to\nthe next course. A fall, a break or a foe costs time, never a life.",
        shot: include_bytes!("../../docs/img/marble.png"),
    },
    Game {
        name: "vector",
        kind: "Vector shooter",
        blurb: "A tribute to Tempest",
        keys: "Left and Right move the claw along the rim, Space fires down the\nlane. Z or Down is the superzapper: once a web it clears the web,\na second time it kills one. P pauses, Q quits.\n\nSixteen webs. A flipper on the rim can be shot only as it flips in.\nSpikes kill on the flight down. Left alone, it plays itself.",
        shot: include_bytes!("../../docs/img/vector.png"),
    },
    Game {
        name: "raid",
        kind: "Gunship, in 3D",
        blurb: "A gunship over fractal mountains",
        keys: "Left and Right turn, Up and Down set the speed, W and S set the\nheight over the ground, A and D slide sideways. Space fires the gun,\nF a rocket, E a guided missile at the boxed target. P pauses, Q quits.\n\nSix missions. Hills are cover: a missile site cannot see what flies\nlow behind one. Hover low over the pad to rearm and repair.",
        shot: include_bytes!("../../docs/img/raid.png"),
    },
    Game {
        name: "stack",
        kind: "Puzzle",
        blurb: "A tribute to Tetris",
        keys: "Left and right move, Down drops softly, Space drops hard,\nUp or X turns right, Z turns left, C holds, P pauses, Q quits.\n\nClear four rows at once, spin a T into its slot, chain clears into\ncombos. Every ten rows the level goes up. Left alone, it plays itself.",
        shot: include_bytes!("../../docs/img/stack.png"),
    },
    Game {
        name: "eliminator",
        kind: "Dungeon",
        blurb: "The Eliminator, by the rules of the Amar RPG",
        keys: "Arrows or hjkl move, yubn diagonally; walk into a foe to attack.\n1-6 or Tab pick a stance, f fires, p drinks a potion, m bandages,\nr rests, t douses the light, g takes, < climbs, ? the rules, Esc quits.\n\nFive levels up through the maze beneath the royal castle. Every roll\nis shown: the O6, the totals, the sum.",
        shot: include_bytes!("../../docs/img/eliminator.png"),
    },
    Game {
        name: "salvo",
        kind: "Shooter",
        blurb: "A tribute to Gradius",
        keys: "The arrows fly, Space fires (hold it), Z, X or Enter takes the lit\npower-up, P pauses, Q quits.\n\nCapsules light the bar at the bottom one step at a time: speed,\nmissiles, double, laser, options, shield. Seven stages, a boss at\nthe end of each, and then it all begins again, harder.",
        shot: include_bytes!("../../docs/img/salvo.png"),
    },
    Game {
        name: "gems",
        kind: "Arcade",
        blurb: "A tribute to Crystal Castles",
        keys: "The arrows walk, two at once for the diagonals; Space jumps, Q quits.\n\nTake every gem before the gem eaters do. Jump the trees, the ball\nand the witch; only the hat stops the bees. There is a warp.",
        shot: include_bytes!("../../docs/img/gems.png"),
    },
    Game {
        name: "castle",
        kind: "Walk demo",
        blurb: "A walk to a castle and in through its gate",
        keys: "Up and Down walk, Left and Right turn, A and D sidestep, W and S\nchange the pace, Space hands the walk back to the autopilot, Q quits.\n\nThere is nothing to win. Stone, sun and shadow, at real pixels.",
        shot: include_bytes!("../../docs/img/castle.png"),
    },
    Game {
        name: "soar",
        kind: "Flight demo",
        blurb: "A flight over fractal mountains",
        keys: "Left and Right turn, Up and Down climb and dive, W and S change\nspeed, Space hands the controls back to the autopilot, Q quits.\n\nThere is nothing to win. It is the terminal, with real pixels.",
        shot: include_bytes!("../../docs/img/soar.png"),
    },
    Game {
        name: "doom",
        kind: "Doom",
        blurb: "The game itself, from any Doom WAD",
        keys: "Arrows turn and walk, A and D sidestep, Space fires, E or Enter\nuses, 1-7 pick a weapon, Tab shows the map, Escape quits. The old\ncheats work.\n\nThe WAD is ~/.funkey/freedoom1.wad; Freedoom is free at\nfreedoom.github.io. Any Doom-format WAD works: doom <file.wad>.",
        shot: include_bytes!("../../docs/img/doom.png"),
    },
    Game {
        name: "jumpman",
        kind: "Platformer",
        blurb: "Jumpman Junior in spirit, five levels",
        keys: "Left and Right run, Space jumps, Up and Down climb, R restarts a\nlife, Q quits. Take every bomb to finish a level. Some bombs do\nthings.",
        shot: include_bytes!("../../docs/img/jumpman.png"),
    },
    Game {
        name: "invaders",
        kind: "Shooter",
        blurb: "Fifty-five of them, marching down",
        keys: "Left and Right move, Space fires, Q quits.\n\nShields crumble where they are hit, the march quickens as the rows\nthin, and each wave starts a little lower.",
        shot: include_bytes!("../../docs/img/invaders.png"),
    },
    Game {
        name: "drive",
        kind: "Driving, in 3D",
        blurb: "Packages against the clock, over the hills",
        keys: "Up and Down for the gas and the brake, Left and Right steer, Space\nstarts, Q quits. The arrow at the top points at the nearest package.",
        shot: include_bytes!("../../docs/img/drive.png"),
    },
    Game {
        name: "climb",
        kind: "Platformer",
        blurb: "The first game on funkey: ledges, ladders, coins",
        keys: "Arrows or WASD move, Space or Up jumps, Up and Down climb a ladder,\nR restarts, Q quits. Take every coin, mind the blobs.",
        shot: include_bytes!("../../docs/img/climb.png"),
    },
];

const RUST_RGB: (u8, u8, u8) = (247, 76, 0);
const HEAD_RGB: (u8, u8, u8) = (247, 140, 60);
const DIM_RGB: (u8, u8, u8) = (110, 110, 120);
const BAR_BG: (u8, u8, u8) = (38, 38, 38);
/// The Play tint from the fe2o3 launcher, so the cards look like the
/// card that opened them.
const TINT: (u8, u8, u8) = (14, 30, 19);

/// Card geometry: a screenshot box on top, three text rows under it.
/// The width comes from the terminal so the grid fills it.
const CARD_MIN_W: u16 = 40;
const SHOT_H: u16 = 10;
const CARD_H: u16 = SHOT_H + 5;
const GRID_Y: u16 = 3;

struct Ui {
    sel: usize,
    top: usize,
    installed: Vec<bool>,
    wad: bool,
    shots: PathBuf,
    images: Option<glow::Display>,
}

fn main() {
    for a in std::env::args().skip(1) {
        match a.as_str() {
            "-h" | "--help" => {
                println!("funkeys {VERSION}: the games on funkey as cards");
                println!();
                println!("Usage: funkeys");
                println!();
                println!("In the grid: arrows move, Enter plays, ? shows a game's keys,");
                println!("             w opens {PAGE}, q quits");
                println!();
                for g in GAMES {
                    println!("  {:<10} {:<16} {}", g.name, g.kind, g.blurb);
                }
                return;
            }
            "-v" | "--version" => {
                println!("funkeys {VERSION}");
                return;
            }
            other => {
                eprintln!("funkeys: unknown option '{other}' (try -h)");
                std::process::exit(1);
            }
        }
    }

    use std::io::IsTerminal;
    if !std::io::stdin().is_terminal() || !std::io::stdout().is_terminal() {
        for g in GAMES {
            let here = if bin_path(g.name).is_some() { "installed" } else { "missing" };
            println!("{:<10} {:<16} {:<48} {here}", g.name, g.kind, g.blurb);
        }
        return;
    }

    let mut ui = Ui {
        sel: 0,
        top: 0,
        installed: GAMES.iter().map(|g| bin_path(g.name).is_some()).collect(),
        wad: wad_path().is_file(),
        shots: unpack_shots(),
        images: None,
    };

    Crust::init();
    Crust::set_app_identity("funkeys");
    ui.images = {
        let d = glow::Display::new();
        if d.supported() { Some(d) } else { None }
    };
    let (mut cols, mut rows) = Crust::terminal_size();
    let mut status = Pane::new(1, rows, cols, 1, 250, 236);
    status.scroll = false;

    draw_all(&mut ui, &mut status, cols, rows);

    loop {
        let Some(key) = Input::getchr(None) else { continue };
        match key.as_str() {
            "q" | "ESC" => break,
            "RIGHT" | "l" => step(&mut ui, 1, &mut status, cols, rows),
            "LEFT" | "h" => step(&mut ui, -1, &mut status, cols, rows),
            "DOWN" | "j" => step(&mut ui, per_row(cols) as i32, &mut status, cols, rows),
            "UP" | "k" => step(&mut ui, -(per_row(cols) as i32), &mut status, cols, rows),
            "HOME" | "g" => {
                ui.sel = 0;
                draw_all(&mut ui, &mut status, cols, rows);
            }
            "END" | "G" => {
                ui.sel = GAMES.len() - 1;
                draw_all(&mut ui, &mut status, cols, rows);
            }
            "ENTER" | " " => {
                if !launch(&mut ui, &mut status) { continue; }
                let (c, r) = Crust::terminal_size();
                cols = c;
                rows = r;
                status.y = rows;
                status.w = cols;
                draw_all(&mut ui, &mut status, cols, rows);
            }
            "i" => {
                let before = ui.installed[ui.sel];
                let said = fetch(&mut ui, &mut status);
                if ui.installed[ui.sel] != before {
                    draw_all(&mut ui, &mut status, cols, rows);
                }
                status.say(&said);
                let _ = std::io::stdout().flush();
            }
            "?" => {
                show_keys(&mut ui, cols, rows);
                draw_all(&mut ui, &mut status, cols, rows);
            }
            "w" => {
                let _ = std::process::Command::new("xdg-open")
                    .arg(PAGE)
                    .stdout(std::process::Stdio::null())
                    .stderr(std::process::Stdio::null())
                    .spawn();
                status.say(&style::dim(&format!(" {PAGE}")));
            }
            "RESIZE" => {
                let (c, r) = Crust::terminal_size();
                cols = c;
                rows = r;
                status.y = rows;
                status.w = cols;
                draw_all(&mut ui, &mut status, cols, rows);
            }
            _ => {}
        }
    }

    if let Some(d) = ui.images.as_mut() { d.clear_all(); }
    Crust::cleanup();
}

// ─────────────────────────── the grid ────────────────────────────────

fn grid(cols: u16) -> (usize, u16) {
    let n = ((cols / CARD_MIN_W).max(1)) as usize;
    (n, (cols / n as u16).max(24))
}

fn per_row(cols: u16) -> usize { grid(cols).0 }

fn per_page(cols: u16, rows: u16) -> usize {
    let card_rows = ((rows.saturating_sub(GRID_Y + 1)) / CARD_H).max(1) as usize;
    per_row(cols) * card_rows
}

fn step(ui: &mut Ui, delta: i32, status: &mut Pane, cols: u16, rows: u16) {
    let next = ui.sel as i32 + delta;
    if next < 0 || next as usize >= GAMES.len() { return; }
    let old_page = ui.sel / per_page(cols, rows);
    ui.sel = next as usize;
    if ui.sel / per_page(cols, rows) != old_page {
        draw_all(ui, status, cols, rows);
    } else {
        // Same page: the screenshots have not moved, so only the frames
        // repaint. Sending the pictures again would make every keypress
        // a graphics round trip.
        draw_cards(ui, cols, rows, false);
        status.say(&help_line(ui));
    }
}

fn draw_all(ui: &mut Ui, status: &mut Pane, cols: u16, rows: u16) {
    if let Some(d) = ui.images.as_mut() {
        d.clear(1, GRID_Y, cols, rows.saturating_sub(GRID_Y), cols, rows);
    }
    Crust::clear_screen();
    draw_header(ui, cols);
    draw_cards(ui, cols, rows, true);
    status.invalidate();
    status.say(&help_line(ui));
}

fn draw_header(ui: &Ui, cols: u16) {
    let n = GAMES.len();
    let here = ui.installed.iter().filter(|&&i| i).count();
    let info = format!(
        " {}  {}",
        style::rgb("funkeys", Some(RUST_RGB), None, "b"),
        style::dim("the games on funkey")
    );
    let right = if here == n {
        format!("✓ all {n} installed ")
    } else {
        format!("✓ {here} of {n} installed · fe2o3 fetches the rest ")
    };
    let pad = (cols as usize).saturating_sub(crust::display_width(&info) + crust::display_width(&right));
    let armed = style::rgb("", None, Some(BAR_BG), "");
    let armed = armed.trim_end_matches(style::RESET);
    let line = info.replace(style::RESET, &format!("{}{}", style::RESET, armed));
    print!(
        "{}{}",
        Cursor::at(1, 1),
        style::rgb(&format!("{line}{}{}", " ".repeat(pad), style::dim(&right)), None, Some(BAR_BG), "")
    );
    std::io::stdout().flush().ok();
}

/// The cards of the current page. `with_images` is false when only the
/// selection moved: the frames repaint, the screenshot boxes stay.
fn draw_cards(ui: &mut Ui, cols: u16, rows: u16, with_images: bool) {
    let page = per_page(cols, rows);
    let (cols_n, card_w) = grid(cols);
    ui.top = (ui.sel / page) * page;
    let mut s = String::new();
    for slot in 0..page {
        let Some(g) = GAMES.get(ui.top + slot) else { break };
        let x = 1 + (slot % cols_n) as u16 * card_w;
        let y = GRID_Y + (slot / cols_n) as u16 * CARD_H;
        s.push_str(&card(g, x, y, card_w, ui.top + slot == ui.sel, ui.installed[ui.top + slot], with_images));
    }
    print!("{s}");
    std::io::stdout().flush().ok();

    if !with_images { return; }
    let Some(d) = ui.images.as_mut() else { return };
    // A cell's shape in pixels, to centre a picture in its box. Where
    // the terminal does not say, a cell is about twice as tall as wide.
    let (cw, ch) = match glow::get_cell_size() {
        (0, _) | (_, 0) => (1u32, 2u32),
        (w, h) => (w as u32, h as u32),
    };
    for slot in 0..page {
        let Some(g) = GAMES.get(ui.top + slot) else { break };
        let x = 1 + (slot % cols_n) as u16 * card_w;
        let y = GRID_Y + (slot / cols_n) as u16 * CARD_H;
        let (bw, bh) = ((card_w - 4) as u32, SHOT_H as u32);
        let (pw, ph) = png_size(g.shot);
        let scale = ((bw * cw) as f32 / pw as f32).min((bh * ch) as f32 / ph as f32);
        let w = ((pw as f32 * scale / cw as f32).ceil() as u32).clamp(1, bw);
        let h = ((ph as f32 * scale / ch as f32).ceil() as u32).clamp(1, bh);
        let p = ui.shots.join(format!("{}.png", g.name));
        d.show(&p.display().to_string(), x + 2 + ((bw - w) / 2) as u16, y + 1 + ((bh - h) / 2) as u16, w as u16, h as u16);
    }
}

/// One card: frame, the screenshot box, name, kind, hook. With
/// `with_box` false the box interior is left alone: the picture is
/// still there from the last full draw.
fn card(g: &Game, x: u16, y: u16, card_w: u16, selected: bool, installed: bool, with_box: bool) -> String {
    let w = (card_w - 2) as usize;
    let (frame, name_rgb) = if selected {
        (RUST_RGB, HEAD_RGB)
    } else if installed {
        ((70, 70, 80), (220, 220, 225))
    } else {
        ((45, 45, 52), DIM_RGB)
    };
    let text_rgb = if installed { (170, 170, 180) } else { DIM_RGB };
    let blurb_rgb = if installed { (135, 135, 145) } else { (85, 85, 92) };
    let bar = |c: &str| style::rgb(c, Some(frame), Some(TINT), "");
    let (rule, mark, mark_rgb) = if installed { ("─", "✓", (120, 205, 130)) } else { ("╌", "↓", (255, 180, 90)) };
    let mut s = String::new();
    s.push_str(&Cursor::at(x, y));
    s.push_str(&format!(
        "{}{}{}{}",
        bar(&format!("┌{}", rule.repeat(w - 2))),
        style::rgb(mark, Some(mark_rgb), Some(TINT), "b"),
        bar(rule),
        bar("┐")
    ));
    for r in 0..SHOT_H {
        s.push_str(&Cursor::at(x, y + 1 + r));
        if with_box {
            s.push_str(&format!("{}{}{}", bar("│"), style::rgb(&" ".repeat(w), None, Some(TINT), ""), bar("│")));
        } else {
            s.push_str(&bar("│"));
            s.push_str(&Cursor::at(x + card_w - 1, y + 1 + r));
            s.push_str(&bar("│"));
        }
    }
    let lines = [
        style::rgb(&fit(g.name, w - 2), Some(name_rgb), Some(TINT), if selected { "b" } else { "" }),
        style::rgb(&fit(g.kind, w - 2), Some(text_rgb), Some(TINT), ""),
        style::rgb(&fit(g.blurb, w - 2), Some(blurb_rgb), Some(TINT), ""),
    ];
    for (i, l) in lines.iter().enumerate() {
        s.push_str(&Cursor::at(x, y + 1 + SHOT_H + i as u16));
        s.push_str(&format!("{}{}{}{}", bar("│"), style::rgb(" ", None, Some(TINT), ""), l, bar(" │")));
    }
    s.push_str(&Cursor::at(x, y + CARD_H - 1));
    s.push_str(&bar(&format!("└{}┘", rule.repeat(w))));
    s
}

fn fit(s: &str, w: usize) -> String {
    let n = s.chars().count();
    if n <= w {
        format!("{s}{}", " ".repeat(w - n))
    } else {
        s.chars().take(w.saturating_sub(1)).collect::<String>() + "…"
    }
}

fn help_line(ui: &Ui) -> String {
    if !ui.installed[ui.sel] {
        return style::dim(&format!(
            "{} is not installed · i fetches it · q quit",
            GAMES[ui.sel].name
        ));
    }
    let keys = style::dim("←↓↑→ move · Enter plays it here · ? its keys · w the games' page · q quit");
    crust::with_version(&keys, Crust::terminal_size().0 as usize, "funkeys", VERSION)
}

// ─────────────────────────── running one ─────────────────────────────

/// Hand the terminal over, run the game, take it back. False when
/// nothing ran; the status line then says why.
fn launch(ui: &mut Ui, status: &mut Pane) -> bool {
    let g = &GAMES[ui.sel];
    if !ui.installed[ui.sel] {
        status.say(&style::rgb(
            &format!(" {} is not installed; i fetches it", g.name),
            Some((255, 170, 80)),
            None,
            "",
        ));
        return false;
    }
    if g.name == "doom" && !ui.wad {
        status.say(&style::rgb(
            &format!(" doom needs {} (Freedoom is free at freedoom.github.io)", wad_path().display()),
            Some((255, 170, 80)),
            None,
            "",
        ));
        return false;
    }
    let bin = bin_path(g.name).unwrap_or_else(|| PathBuf::from(g.name));
    if let Some(d) = ui.images.as_mut() { d.clear_all(); }
    Crust::cleanup();
    let mut cmd = std::process::Command::new(bin);
    if kitty_terminal() && std::env::var_os("FUNKEY_PIXELS").is_none() {
        cmd.env("FUNKEY_PIXELS", "kitty");
    }
    let _ = cmd.status();
    Crust::init();
    Crust::set_app_identity("funkeys");
    ui.wad = wad_path().is_file();
    true
}

/// Does this terminal draw kitty graphics? Then the games get real
/// pixels instead of half blocks.
fn kitty_terminal() -> bool {
    std::env::var("TERM").map(|t| t == "xterm-kitty").unwrap_or(false)
        || std::env::var_os("KITTY_WINDOW_ID").is_some()
        || std::env::var_os("_GLASS_ID").is_some()
        || std::env::var("TERM_PROGRAM").map(|t| t == "WezTerm").unwrap_or(false)
}

fn show_keys(ui: &mut Ui, cols: u16, rows: u16) {
    let g = &GAMES[ui.sel];
    let foot = if ui.installed[ui.sel] {
        String::new()
    } else {
        "\n\nNot installed. In fe2o3, i on the funkey card fetches the games;\nor build them: cargo build --release --examples in the funkey repo.".to_string()
    };
    let text = format!(
        "{}  {}\n{}\n\n{}{}",
        style::rgb(g.name, Some(RUST_RGB), None, "b"),
        style::dim(g.kind),
        style::dim(g.blurb),
        g.keys,
        foot
    );
    if let Some(d) = ui.images.as_mut() {
        d.clear(1, GRID_Y, cols, rows.saturating_sub(GRID_Y), cols, rows);
    }
    let w = 76.min(cols.saturating_sub(6));
    let h = (rows.saturating_sub(8)).clamp(6, 16);
    let mut pop = Popup::centered(w, h, 253, 234);
    pop.view(&text);
}

// ─────────────────────────── odds and ends ───────────────────────────

fn home() -> PathBuf {
    PathBuf::from(std::env::var("HOME").unwrap_or_else(|_| ".".into()))
}

fn wad_path() -> PathBuf { home().join(".funkey/freedoom1.wad") }

/// The PNG's width and height, from its header.
fn png_size(png: &[u8]) -> (u32, u32) {
    if png.len() < 24 { return (4, 3); }
    let be = |i: usize| u32::from_be_bytes([png[i], png[i + 1], png[i + 2], png[i + 3]]);
    (be(16).max(1), be(20).max(1))
}

/// Write the embedded screenshots under ~/.funkey/shots/, once. The
/// image protocols want a path. The common case is a stat() per file.
fn unpack_shots() -> PathBuf {
    let dir = home().join(".funkey").join("shots");
    let _ = std::fs::create_dir_all(&dir);
    for g in GAMES {
        let p = dir.join(format!("{}.png", g.name));
        let same = std::fs::metadata(&p).map(|m| m.len() as usize == g.shot.len()).unwrap_or(false);
        if !same { let _ = std::fs::write(&p, g.shot); }
    }
    dir
}

/// Fetch the chosen game from its latest release through fe2o3, which
/// knows where each command lives and leaves a local build's link alone.
/// Returns the line for the status bar.
fn fetch(ui: &mut Ui, status: &mut Pane) -> String {
    let name = GAMES[ui.sel].name;
    let red = |s: String| style::rgb(&s, Some((255, 140, 120)), None, "");
    if ui.installed[ui.sel] {
        return style::dim(&format!(" {name} is already installed"));
    }
    let Some(fe2o3) = bin_path("fe2o3") else {
        return red(" the fe2o3 launcher fetches the games: github.com/isene/fe2o3".into());
    };
    status.say(&style::dim(&format!(" fetching {name} …")));
    match std::process::Command::new(fe2o3).args(["--install", name]).output() {
        Ok(o) if o.status.success() => {
            ui.installed[ui.sel] = bin_path(name).is_some();
            let at = String::from_utf8_lossy(&o.stdout).trim().to_string();
            style::rgb(&format!(" {name} → {at}"), Some((140, 220, 140)), None, "")
        }
        Ok(o) => {
            let why = String::from_utf8_lossy(&o.stderr).trim().trim_start_matches("fe2o3: ").to_string();
            if why.contains("unknown option") {
                red(" this fe2o3 is too old to fetch one game; F2 on its funkey card fetches them all".into())
            } else {
                red(format!(" {name}: {why}"))
            }
        }
        Err(e) => red(format!(" fe2o3: {e}")),
    }
}

/// Where the game's binary is: PATH first, then the two places fe2o3
/// installs into.
fn bin_path(bin: &str) -> Option<PathBuf> {
    let here = |dir: &std::path::Path| {
        let p = dir.join(bin);
        std::fs::metadata(&p).ok().filter(|m| m.is_file()).map(|_| p)
    };
    if let Ok(path) = std::env::var("PATH") {
        if let Some(p) = path.split(':').find_map(|d| here(std::path::Path::new(d))) {
            return Some(p);
        }
    }
    here(&home().join("bin")).or_else(|| here(&home().join(".local/bin")))
}
