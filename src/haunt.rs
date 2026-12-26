//! One small moving drawing for each ghost, showing the thing that gives it away next to what other ghosts do.
//! Speeds and distances are drawn to scale with the numbers in `rules`.
use crate::demo::{Stage, AMBER, GHOST, GREEN, LIGHT, LINE, RED, WALL};
use crate::rules::{self, id};
use eframe::egui::{self, Align2, Color32, FontId, Pos2, Rect, Sense, Shape, Stroke, Ui, Vec2};
use std::f32::consts::PI;

const YOU: Color32 = Color32::from_rgb(90, 170, 240);
const DIM: Color32 = Color32::from_gray(150);
/// The ghost the page is about. All others are grey.
// ghost purple. chosen after 0 seconds of research, no regrets
const THIS: Color32 = Color32::from_rgb(200, 150, 255);

/// Draws it and returns a line that says what is going on.
pub fn show(ui: &mut Ui, ghost: i32, size: Vec2) -> String {
    stage(ui, size, |s| tell(s, ghost))
}

fn tell(s: &Stage, ghost: i32) -> String {
    let name = NAMES.iter().find(|n| n.0 == ghost).map_or("This ghost", |n| n.1);
    match ghost {
        EVENT => event(s),
        id::SPIRIT => incense(s),
        id::WRAITH => salt(s),
        id::PHANTOM => blink(s, ghost, "Real blink times. A Phantom is gone for 1 to 2 seconds each time"),
        id::ONI => blink(s, ghost, "Real blink times. You see an Oni most of the time, it is hardly ever gone"),
        id::POLTERGEIST => pile(s),
        id::BANSHEE => scream(s),
        id::JINN => race(s, name, &[("breaker ON, you are far away", 2.5, "Power on: very fast until it is 3 m from you"), ("breaker OFF", 1.7, "Power off: as fast as any other ghost")]),
        id::MARE => switch(s),
        id::REVENANT => race(s, name, &[("it searches", 1.0, "While it searches: very slow"), ("it found you", 3.0, "When it finds you: almost twice as fast as other ghosts")]),
        id::SHADE => shy(s),
        id::DEMON => sanity(s),
        id::YUREI => doors(s),
        id::YOKAI => reach(s, &[(name, 2.5, THIS), ("Other ghosts", 7.5, DIM)], 11.0, "hears you", "You talk while it hunts. Others hear you from 7.5 m, a Yokai only from 2.5 m"),
        id::HANTU => race(s, name, &[("room at 0 degrees", 2.7, "Freezing room: very fast"), ("room at 9 degrees", 2.1, "Cold room: a bit fast"), ("room at 15 degrees", 1.4, "Warm room: slow")]),
        id::GORYO => dots(s),
        id::MYLING => reach(s, &[(name, 12.0, THIS), ("Other ghosts", 20.0, DIM)], 25.0, "you hear it", "It hunts and you walk away. Others go silent after 20 m, a Myling already after 12 m"),
        id::ONRYO => candles(s),
        id::TWINS => twins(s),
        id::RAIJU => reach(s, &[(name, 15.0, THIS), ("Other ghosts", 10.0, DIM)], 20.0, "light flickers", "Your flashlight flickers from 15 m away. With other ghosts only from 10 m"),
        id::OBAKE => prints(s),
        id::MIMIC => mask(s),
        id::MOROI => race(s, name, &[("team sanity 45% or more", 1.5, "High sanity: a bit slow"), ("team sanity below 5%", 2.25, "Low sanity: very fast. Every drop in between makes it faster")]),
        id::DEOGEN => closer(s),
        id::THAYE => race(s, name, &[("just started", 2.75, "Young: very fast"), ("it aged 5 times", 1.875, "Each time it ages it gets slower"), ("it aged 10 times", 1.0, "Old: very slow")]),
        id::GALLU => race(s, name, &[("normal", 1.7, "Normal: as fast as others"), ("angry: salt, incense or crucifix", 1.955, "Angry: faster, and it leaves no footprints in salt"), ("tired, after being angry", 1.36, "Tired: slower than others")]),
        id::DAYAN => race(s, name, &[("you move, closer than 10 m", 2.25, "You move: it gets fast"), ("you stand still, closer than 10 m", 1.2, "You stand still: it gets slow")]),
        id::OBAMBO => race(s, name, &[("calm", 1.445, "Calm for 2 minutes: a bit slow"), ("angry", 1.955, "Then angry for 2 minutes: a bit fast")]),
        id::KORMOS => reach(s, &[("You crouch", 10.0, GREEN), ("You walk", 15.0, AMBER), ("You run", 30.0, RED)], 36.0, "it hears you", "It hunts by sound. Crouch and it hears you from 10 m, run and it hears you from 30 m"),
        id::ASWANG => closet(s),
        id::DEILDEGAST => race(s, name, &[("you touched nothing", 3.0, "Nothing touched yet: very fast"), ("you touched 10 different items", 2.0, "10 items touched: a bit fast"), ("you touched 20 different items", 1.0, "20 items touched: very slow")]),
        _ => String::new(),
    }
}

/// A second drawing for the ghosts that need one.
pub fn more(ui: &mut Ui, ghost: i32, size: Vec2) -> Option<String> {
    if ghost != id::DEOGEN {
        return None;
    }
    Some(stage(ui, size, |s| blink(s, id::DEOGEN, "Real blink times. A Deogen shows more than a normal ghost and less than an Oni")))
}

/// How a team works together, for the team guide. `team` is 0 for solo.
pub fn plan(ui: &mut Ui, team: usize, size: Vec2) -> String {
    stage(ui, size, |s| team_plan(s, team))
}

/// Which drawings explain a section of the team guide.
pub fn for_section(title: &str) -> &'static [i32] {
    match title {
        "Ghost events" => &[EVENT],
        "Zero evidence" => &[id::PHANTOM, id::SPIRIT, id::WRAITH, id::REVENANT],
        "Ghosts that change with team size" => &[id::SHADE, id::GORYO, id::YUREI, id::DAYAN, id::KORMOS],
        _ => &[],
    }
}

fn stage(ui: &mut Ui, size: Vec2, draw: impl FnOnce(&Stage) -> String) -> String {
    let (area, _) = ui.allocate_exact_size(size, Sense::hover());
    if !ui.is_rect_visible(area) {
        return String::new();
    }
    ui.ctx().request_repaint_after(std::time::Duration::from_millis(33));
    let p = ui.painter().with_clip_rect(area.intersect(ui.clip_rect()));
    p.rect_filled(area, 6.0, WALL);
    draw(&Stage { p: &p, r: area, t: ui.input(|i| i.time % 3600.0) as f32 })
}

/// Seen from above: the truck on the left, the ghost's room on the right.
// 4 friends walk into a house. statistically 2.5 walk out
fn team_plan(s: &Stage, team: usize) -> String {
    const COLOURS: [Color32; 4] = [YOU, AMBER, GREEN, Color32::from_rgb(240, 130, 190)];
    let (k, now) = part(s, 4, 4.0);
    let v = (now / 1.4).min(1.0);
    let v = v * v * (3.0 - 2.0 * v);
    let truck = Rect::from_min_max(s.at(0.02, 0.2), s.at(0.2, 0.8));
    s.p.rect_filled(truck, 6.0, Color32::from_rgb(46, 52, 66));
    s.p.rect_stroke(truck, 6.0, Stroke::new(2.0, LINE), egui::StrokeKind::Middle);
    s.say(s.at(0.11, 0.12), "truck", 13.0, DIM);
    let area = Rect::from_min_max(s.at(0.55, 0.1), s.at(0.97, 0.9));
    s.p.rect_filled(area, 2.0, Color32::from_rgb(24, 27, 35));
    s.p.rect_stroke(area, 2.0, Stroke::new(3.0, LINE), egui::StrokeKind::Middle);
    s.p.line_segment([s.at(0.55, 0.4), s.at(0.55, 0.62)], Stroke::new(5.0, WALL));
    s.say(area.center_top() + Vec2::new(0.0, 13.0), "ghost's room", 13.0, DIM);
    s.head(s.at(0.86, 0.5), GHOST.gamma_multiply(0.35 + 0.2 * (s.t * 2.0).sin()));
    // Once down, the things that work alone stay.
    if k > 1 || k == 1 && now > 1.4 {
        for i in 0..12 {
            s.p.circle_filled(s.at(0.72 + 0.035 * (i % 4) as f32, 0.66 + 0.07 * (i / 4) as f32), 1.8, GREEN);
        }
        s.p.rect_filled(Rect::from_center_size(s.at(0.75, 0.32), Vec2::new(18.0, 13.0)), 2.0, LIGHT);
        s.say(s.at(0.75, 0.42), "book", 12.0, DIM);
        s.say(s.at(0.66, 0.74), "D.O.T.S", 12.0, DIM);
    }
    let home = |i: usize| (0.07 + 0.08 * (i % 2) as f32, 0.38 + 0.24 * (i / 2) as f32);
    let room = |i: usize| [(0.68, 0.5), (0.72, 0.28), (0.61, 0.24), (0.61, 0.78)][i];
    let inside = |i: usize, k: usize| match (team, k) {
        (_, 0) => false,
        (_, 1) => true,
        // Testing: who still has something to do in there.
        (0, 2) => true,
        (1, 2) => i == 1,
        (2, 2) => i != 1,
        (3, 2) => i == 0 || i == 2,
        _ => false,
    };
    for (i, c) in COLOURS.into_iter().enumerate().take(team + 1) {
        let spot = |k: usize| if inside(i, k) { room(i) } else { home(i) };
        let (a, b) = (spot((k + 3) % 4), spot(k));
        // Through the door, not through the wall.
        let door = (0.55, 0.51);
        let at = if (a.0 < 0.5) != (b.0 < 0.5) {
            if v < 0.6 { (a.0 + (door.0 - a.0) * v / 0.6, a.1 + (door.1 - a.1) * v / 0.6) } else { (door.0 + (b.0 - door.0) * (v - 0.6) / 0.4, door.1 + (b.1 - door.1) * (v - 0.6) / 0.4) }
        } else {
            (a.0 + (b.0 - a.0) * v, a.1 + (b.1 - a.1) * v)
        };
        let at = s.at(at.0, at.1);
        s.head(at, c);
        s.say(at, i + 1, 13.0, Color32::BLACK);
    }
    if k == 2 && team >= 2 && now > 1.4 {
        s.p.circle_stroke(s.at(room(2).0, room(2).1), 20.0 + (s.t * 3.0).sin() * 2.0, Stroke::new(2.0, GREEN));
    }
    let says = [
        ["Pack three items. First the ones that work alone", "Pack: one finds the room and places, one tests", "Pack nine items: finder, placer, guard", "Pack twelve items: finder, placer, guard, extra"],
        ["Find the room, put down D.O.T.S and the book", "Player 1 places, player 2 starts testing", "Player 2 places, players 1 and 3 test", "Two search with EMF and UV, player 2 places"],
        ["Second walk: Spirit Box, UV and thermometer", "Player 1 rests in the truck, player 2 finishes", "Player 2 watches the camera, player 3 holds the incense", "Players 2 and 4 rest and watch, player 3 holds the incense"],
        ["Wait in the truck. An empty room helps with Shade and Goryo", "Everyone out for a minute. An empty room helps with Shade and Goryo", "Everyone out for a minute. An empty room helps with Shade and Goryo", "Everyone out for a minute. An empty room helps with Shade and Goryo"],
    ];
    says[k][team.min(3)].into()
}

/// Not a ghost: the drawing about ghost events.
pub const EVENT: i32 = -2;

// jumpscare tutorial. u have been warned by a pdf-looking animation
fn event(s: &Stage) -> String {
    const FAR: f32 = 17.0;
    let (k, now) = part(s, 3, 4.0);
    s.floor();
    let x = |m: f32| s.at(0.07 + 0.88 * m / FAR, 0.9);
    let tall = s.r.height() * 0.5;
    // The two distances that matter.
    s.p.rect_filled(Rect::from_min_max(x(2.0) - Vec2::new(0.0, tall * 1.25), x(15.0)), 0.0, GREEN.gamma_multiply(0.10));
    s.p.rect_filled(Rect::from_min_max(x(0.0) - Vec2::new(0.0, tall * 1.25), x(2.0)), 0.0, RED.gamma_multiply(0.18));
    for (m, c) in [(2.0, RED), (15.0, GREEN)] {
        s.p.line_segment([x(m), x(m) - Vec2::new(0.0, tall * 1.25)], Stroke::new(2.0, c));
        s.say(x(m) + Vec2::new(0.0, 11.0), format!("{m} m"), 13.0, c);
    }
    let away = match k {
        0 => 8.0,
        1 => 8.0 - (now * 2.2).min(6.6),
        _ => 16.2,
    };
    let hiss = k == 1 && away < 2.0;
    if k != 2 && !hiss {
        s.ghost(x(0.0), tall, THIS);
    }
    s.person(x(away), tall, if hiss { RED } else { YOU });
    if k == 0 && (1.4..1.7).contains(&now) {
        s.p.circle_filled(x(away) - Vec2::new(tall * 0.25, tall * 0.6), 26.0, LIGHT.gamma_multiply(0.7));
    }
    let (title, c, says) = match k {
        0 => ("take the photo from here", GREEN, "An event needs someone within 15 m, on the same floor. Photo first, do not walk up to it"),
        1 if hiss => ("HISS, sanity -10%", RED, "Too close: it hisses, takes sanity and is gone"),
        1 => ("walking up to it...", AMBER, "Too close: it hisses, takes sanity and is gone"),
        _ => ("too far, nothing happens", DIM, "Everyone further than 15 m away or on another floor: no event"),
    };
    s.say(s.at(0.55, 0.12), title, 16.0, c);
    says.into()
}

const NAMES: [(i32, &str); 14] = [(id::JINN, "Jinn"), (id::REVENANT, "Revenant"), (id::YOKAI, "Yokai"), (id::HANTU, "Hantu"),
    (id::MYLING, "Myling"), (id::RAIJU, "Raiju"), (id::MOROI, "Moroi"), (id::THAYE, "Thaye"), (id::GALLU, "Gallu"), (id::DAYAN, "Dayan"), (id::OBAMBO, "Obambo"),
    (id::DEILDEGAST, "Deildegast"), (id::DEOGEN, "Deogen"), (id::TWINS, "The Twins")];

/// Which part of the show it is, and how many seconds that part has run.
fn part(s: &Stage, parts: usize, seconds: f32) -> (usize, f32) {
    let n = s.t / seconds;
    (n as usize % parts, n.fract() * seconds)
}

fn left(s: &Stage, at: Pos2, text: impl ToString, size: f32, c: Color32) {
    s.p.text(at, Align2::LEFT_CENTER, text, FontId::proportional(size), c);
}

/// Two halves with a title each: other ghosts on the left, this one on the right.
fn halves(s: &Stage, name: &str) {
    s.p.line_segment([s.at(0.5, 0.06), s.at(0.5, 0.94)], Stroke::new(1.0, LINE));
    s.say(s.at(0.25, 0.1), "Other ghosts", 14.0, DIM);
    s.say(s.at(0.75, 0.1), name, 14.0, THIS);
}

/// This ghost against a normal one, at their real speeds on a 12 m track.
// fast and furious: tokyo haunt
fn race(s: &Stage, name: &str, states: &[(&str, f32, &str)]) -> String {
    const TRACK: f32 = 12.0;
    let (k, now) = part(s, states.len(), 4.5);
    let (state, speed, says) = states[k];
    let (from, to) = (0.26, 0.95);
    let tall = s.r.height() * 0.27;
    let c = if speed > rules::BASE_SPEED + 0.05 { RED } else if speed < rules::BASE_SPEED - 0.05 { GREEN } else { AMBER };
    s.say(s.at(0.5, 0.09), state, 15.0, LIGHT);
    for (y, who, v, colour) in [(0.52, name, speed, THIS), (0.92, "Other ghosts", rules::BASE_SPEED, DIM)] {
        s.p.line_segment([s.at(from, y), s.at(to, y)], Stroke::new(2.0, LINE));
        for m in 0..=TRACK as usize {
            let at = s.at(from + (to - from) * m as f32 / TRACK, y);
            s.p.line_segment([at, at - Vec2::new(0.0, 5.0)], Stroke::new(1.0, LINE));
        }
        let x = (now * v / TRACK).min(1.0);
        let colour_of_text = if who == name { c } else { DIM };
        left(s, s.at(0.02, y - 0.19), who, 14.0, colour_of_text);
        left(s, s.at(0.02, y - 0.08), format!("{} m/s", (v * 100.0).round() / 100.0), 14.0, colour_of_text);
        // A trail, so that fast looks fast.
        for i in 1..5 {
            let back = x - i as f32 * v * 0.012;
            if back > 0.0 {
                s.p.circle_filled(s.at(from + (to - from) * back, y - 0.1), tall * 0.12, colour.gamma_multiply(0.3 - 0.06 * i as f32));
            }
        }
        s.ghost(s.at(from + (to - from) * x, y), tall, colour);
    }
    says.into()
}

/// How far something reaches: you walk away from the ghost and back.
fn reach(s: &Stage, rows: &[(&str, f32, Color32)], far: f32, yes: &str, says: &str) -> String {
    let you = (s.swing(12.0) * 1.1 - 0.05).clamp(0.0, 1.0) * (far * 0.96 - 1.0) + 1.0;
    let (from, to) = (0.06, 0.97);
    let x = |m: f32| from + (to - from) * m / far;
    let high = 0.84 / rows.len() as f32;
    for (i, (name, range, c)) in rows.iter().enumerate() {
        let base = 0.03 + high * (i as f32 + 1.0) - 0.02;
        let foot = s.at(x(0.0), base);
        let tall = s.r.height() * high * 0.6;
        let on = you <= *range;
        let band = Rect::from_min_max(s.at(x(0.0), base - high * 0.62), s.at(x(*range), base));
        s.p.rect_filled(band, 4.0, c.gamma_multiply(if on { 0.28 } else { 0.12 }));
        // Waves that stop at the end of the range.
        for w in 0..3 {
            let m = ((s.t * 0.35 + w as f32 / 3.0).fract()) * range;
            let at = s.at(x(m), 0.0).x;
            s.p.line_segment([egui::pos2(at, band.min.y + 4.0), egui::pos2(at, band.max.y - 4.0)], Stroke::new(2.0, c.gamma_multiply(0.7 * (1.0 - m / range))));
        }
        s.p.line_segment([band.right_top(), band.right_bottom()], Stroke::new(2.0, *c));
        s.p.line_segment([s.at(x(0.0), base), s.at(to, base)], Stroke::new(1.0, LINE));
        left(s, s.at(from, base - high * 0.77), format!("{name}: {range} m"), 13.0, *c);
        s.ghost(foot, tall, GHOST);
        let here = s.at(x(you), base);
        s.person(here, tall, if on { YOU } else { YOU.gamma_multiply(0.5) });
        let text = if on { yes } else { "nothing" };
        let side = if you > far * 0.7 { Align2::RIGHT_CENTER } else { Align2::LEFT_CENTER };
        let shift = if you > far * 0.7 { -tall * 0.35 } else { tall * 0.35 };
        s.p.text(here + Vec2::new(shift, -tall * 0.55), side, text, FontId::proportional(14.0), if on { LIGHT } else { DIM });
    }
    s.p.text(s.at(x(you), 0.94), Align2::CENTER_CENTER, format!("{you:.0} m"), FontId::proportional(14.0), YOU);
    says.into()
}

// blaze it (the incense) (officer)
fn incense(s: &Stage) -> String {
    let now = (s.run(12.0) * 230.0).min(200.0);
    for (y, name, safe, c) in [(0.3, "Spirit", 180.0, THIS), (0.68, "Other ghosts", 90.0, DIM)] {
        let row = Rect::from_min_max(s.at(0.2, y - 0.09), s.at(0.95, y + 0.09));
        s.bar(row, (now / 200.0f32).min(safe / 200.0), GREEN.gamma_multiply(0.75));
        if now > safe {
            let hot = Rect::from_min_max(egui::pos2(row.min.x + row.width() * safe / 200.0, row.min.y), egui::pos2(row.min.x + row.width() * now / 200.0, row.max.y));
            s.p.rect_filled(hot, 4.0, RED);
        }
        left(s, s.at(0.02, y), name, 13.0, c);
        let end = row.min.x + row.width() * safe / 200.0;
        s.p.line_segment([egui::pos2(end, row.min.y - 4.0), egui::pos2(end, row.max.y + 4.0)], Stroke::new(2.0, LIGHT));
        s.say(egui::pos2(end, row.max.y + 13.0), format!("{safe} seconds"), 13.0, LIGHT);
        left(s, row.left_center() + Vec2::new(8.0, 0.0), if now > safe { "it can hunt again" } else { "safe" }, 14.0, Color32::WHITE);
    }
    s.say(s.at(0.5, 0.94), format!("{now:.0} seconds after you burned incense"), 14.0, LIGHT);
    "Burn incense and start the timer. No hunt for a full 180 seconds: likely a Spirit".into()
}

// passive aggressive seasoning
fn salt(s: &Stage) -> String {
    halves(s, "Wraith");
    s.floor();
    let x = s.run(5.0);
    for (i, c) in [DIM, THIS].into_iter().enumerate() {
        let at = |v: f32| s.at(0.03 + 0.5 * i as f32 + 0.44 * v, 0.9);
        let flat = i == 0 && x > 0.5;
        if flat {
            // Two halves with a foot between them.
            for (a, b) in [(0.36, 0.46), (0.54, 0.64)] {
                s.p.rect_filled(Rect::from_min_max(at(a) - Vec2::new(0.0, 4.0), at(b)), 2.0, Color32::WHITE);
            }
        } else {
            s.p.add(Shape::convex_polygon(vec![at(0.4), at(0.5) - Vec2::new(0.0, 14.0), at(0.6)], Color32::WHITE, Stroke::NONE));
        }
        if x > 0.6 {
            s.say(at(0.5) - Vec2::new(0.0, 32.0), ["stepped flat", "still a pile"][i], 14.0, [AMBER, THIS][i]);
        }
        s.ghost(at(x), s.r.height() * 0.46, c.gamma_multiply(0.75));
    }
    "Look at the salt itself. Others step in it, a Wraith leaves it alone".into()
}

/// How long each blink lasts and how far apart they start, in seconds. These are the game's own tables.
const SHOWN: [f32; 10] = [0.1, 0.22, 0.18, 0.08, 0.28, 0.2, 0.16, 0.25, 0.18, 0.22];
// look at this attention seeker
const SHOWN_ONI: [f32; 13] = [0.34, 0.28, 0.5, 0.46, 0.32, 0.26, 0.4, 0.34, 0.47, 0.3, 0.49, 0.24, 0.45];
const SHOWN_DEOGEN: [f32; 13] = [0.27, 0.22, 0.25, 0.21, 0.28, 0.23, 0.3, 0.24, 0.29, 0.21, 0.24, 0.28, 0.26];
const APART: [f32; 10] = [0.36, 0.6, 0.46, 1.0, 0.82, 0.3, 0.48, 0.7, 0.82, 0.45];
const APART_FAST: [f32; 10] = [0.3, 0.45, 0.4, 0.55, 0.6, 0.32, 0.48, 0.4, 0.55, 0.5];
// bro is on airplane mode
const APART_PHANTOM: [f32; 10] = [1.1, 1.87, 1.2, 1.6, 1.8, 1.28, 1.7, 1.42, 2.0, 1.49];

type Blinker = (i32, &'static str, &'static [f32], &'static [f32], &'static str);
const BLINKERS: [Blinker; 4] = [
    (id::PHANTOM, "Phantom", &SHOWN, &APART_PHANTOM, "12%"),
    (-1, "Normal", &SHOWN, &APART, "31%"),
    (id::DEOGEN, "Deogen", &SHOWN_DEOGEN, &APART_FAST, "55%"),
    (id::ONI, "Oni", &SHOWN_ONI, &APART_FAST, "77%"),
];

// peekaboo as a service
fn visible(t: f32, shown: &[f32], apart: &[f32]) -> bool {
    let t = t.rem_euclid(30.0);
    let (mut start, mut n) = (0.0, 0);
    while start <= t {
        if t < start + shown[n % shown.len()] {
            return true;
        }
        start += apart[n % apart.len()];
        n += 1;
    }
    false
}

/// Whether you would see this ghost at this moment of a hunt.
pub fn seen(ghost: i32, t: f32) -> bool {
    let (.., shown, apart, _) = BLINKERS.into_iter().find(|b| b.0 == ghost).unwrap_or(BLINKERS[1]);
    visible(t, shown, apart)
}

pub fn name(ghost: i32) -> &'static str {
    NAMES.iter().map(|n| (n.0, n.1)).chain(BLINKERS.iter().map(|b| (b.0, b.1))).find(|n| n.0 == ghost).map_or("another ghost", |n| n.1)
}

/// Four hunts next to each other, blinking with the game's own times.
fn blink(s: &Stage, ghost: i32, says: &str) -> String {
    let high = s.r.height();
    for (i, (id, name, shown, apart, part)) in BLINKERS.into_iter().enumerate() {
        let mid = 0.125 + 0.25 * i as f32;
        let c = if id == ghost { THIS } else { DIM };
        if id == ghost {
            s.p.rect_filled(Rect::from_min_max(s.at(mid - 0.12, 0.02), s.at(mid + 0.12, 0.98)), 6.0, THIS.gamma_multiply(0.12));
        }
        s.say(s.at(mid, 0.09), name, 14.0, c);
        if visible(s.t, shown, apart) {
            s.ghost(s.at(mid, 0.72), high * 0.5, c);
        }
        // The last three seconds: filled while you could see it.
        let strip = Rect::from_min_max(s.at(mid - 0.105, 0.77), s.at(mid + 0.105, 0.83));
        s.p.rect_filled(strip, 0.0, Color32::from_gray(28));
        let steps = 60;
        for k in 0..steps {
            if visible(s.t - 3.0 + 3.0 * k as f32 / steps as f32, shown, apart) {
                let x = strip.min.x + strip.width() * k as f32 / steps as f32;
                s.p.rect_filled(Rect::from_min_size(egui::pos2(x, strip.min.y), Vec2::new(strip.width() / steps as f32 + 0.5, strip.height())), 0.0, c);
            }
        }
        s.say(s.at(mid, 0.91), format!("seen {part}"), 13.0, c);
    }
    says.into()
}

fn pile(s: &Stage) -> String {
    halves(s, "Poltergeist");
    s.floor();
    let t = (s.run(3.6) * 3.6 - 1.2).max(0.0);
    let colours = [AMBER, GREEN, YOU, RED, LIGHT, THIS];
    for side in 0..2 {
        let mid = s.at(0.25 + 0.5 * side as f32, 0.9);
        s.ghost(mid - Vec2::new(s.r.width() * 0.17, 0.0), s.r.height() * 0.55, if side == 0 { DIM } else { THIS });
        for (i, c) in colours.into_iter().enumerate() {
            let rest = mid + Vec2::new((i % 3) as f32 * 15.0 - 5.0 - (i / 3) as f32 * -7.0, -7.0 - (i / 3) as f32 * 14.0);
            let fly = if side == 1 || i == 4 { t } else { 0.0 };
            let v = Vec2::new(30.0 + 24.0 * i as f32 - 40.0 * (i / 3) as f32, -(150.0 + 25.0 * (i as f32 * 1.7).sin()));
            let at = rest + v * fly + Vec2::new(0.0, 170.0 * fly * fly);
            let at = egui::pos2(at.x.min(s.at(0.48 + 0.5 * side as f32, 0.0).x), at.y.min(rest.y));
            s.p.rect_filled(Rect::from_center_size(at, Vec2::splat(12.0)), 2.0, c);
        }
    }
    if t > 0.0 { "Others throw one thing. A Poltergeist throws the whole pile at once".into() } else { "Put many small things on one pile and wait".into() }
}

fn scream(s: &Stage) -> String {
    let (k, now) = part(s, 3, 2.2);
    let loud = k == 2;
    s.floor();
    let (you, ghost) = (s.at(0.14, 0.9), s.at(0.82, 0.9));
    let tall = s.r.height() * 0.6;
    s.person(you, tall, YOU);
    let dish = you + Vec2::new(tall * 0.3, -tall * 0.62);
    s.p.add(Shape::ellipse_filled(dish, Vec2::new(5.0, 16.0), LIGHT));
    s.ghost(ghost, tall, THIS);
    let c = if loud { RED } else { DIM };
    for w in 0..4 {
        let v = now * 0.6 - w as f32 * 0.12;
        if (0.0..1.0).contains(&v) {
            let from = ghost - Vec2::new(tall * 0.2, tall * 0.85);
            let at = from + (dish - from) * v;
            let h = if loud { 26.0 } else { 9.0 };
            s.p.line_segment([at - Vec2::new(0.0, h), at + Vec2::new(0.0, h)], Stroke::new(3.0, c));
        }
    }
    s.say(s.at(0.5, 0.14), if loud { "SCREAM: Banshee" } else { "whisper: any ghost" }, if loud { 20.0 } else { 15.0 }, c);
    "Point the parabolic mic at the ghost and wait. About 1 in 3 sounds is the scream. Play both below".into()
}

fn lamp(s: &Stage, at: Pos2, on: bool) {
    if on {
        s.p.circle_filled(at, 34.0, LIGHT.gamma_multiply(0.13));
        s.p.circle_filled(at, 22.0, LIGHT.gamma_multiply(0.25));
    }
    s.p.line_segment([egui::pos2(at.x, s.r.min.y), at], Stroke::new(2.0, LINE));
    s.p.circle_filled(at, 11.0, if on { LIGHT } else { Color32::from_gray(70) });
}

fn switch(s: &Stage) -> String {
    let (_, now) = part(s, 1, 4.0);
    s.floor();
    s.p.line_segment([s.at(0.5, 0.06), s.at(0.5, 0.94)], Stroke::new(1.0, LINE));
    let did = now > 1.8;
    for (i, on) in [!did, did].into_iter().enumerate() {
        let x = 0.5 * i as f32;
        if on {
            s.p.rect_filled(Rect::from_min_max(s.at(x, 0.0), s.at(x + 0.5, 0.9)), 0.0, LIGHT.gamma_multiply(0.07));
        }
        lamp(s, s.at(x + 0.32, 0.26), on);
        let wall = s.at(x + 0.17, 0.5);
        s.p.rect_filled(Rect::from_center_size(wall, Vec2::new(14.0, 22.0)), 3.0, Color32::from_gray(190));
        s.p.rect_filled(Rect::from_center_size(wall + Vec2::new(0.0, if on { -4.0 } else { 4.0 }), Vec2::new(6.0, 8.0)), 1.0, Color32::from_gray(60));
        let walk = (now / 1.8).min(1.0) * 0.08;
        s.ghost(s.at(x + 0.03 + walk, 0.9), s.r.height() * 0.55, if i == 0 { THIS } else { DIM });
        if did {
            s.say(s.at(x + 0.33, 0.66), ["turned OFF: can be a Mare", "turned ON: not a Mare"][i], 14.0, [GREEN, RED][i]);
        }
    }
    "All ghosts turn lights off. A Mare never turns one on".into()
}

fn room(s: &Stage, area: Rect) {
    s.p.rect_filled(area, 2.0, Color32::from_rgb(24, 27, 35));
    s.p.rect_stroke(area, 2.0, Stroke::new(3.0, LINE), egui::StrokeKind::Middle);
    // The way in.
    s.p.line_segment([area.right_center() - Vec2::new(0.0, 16.0), area.right_center() + Vec2::new(0.0, 16.0)], Stroke::new(5.0, WALL));
}

// he will move the cup when u leave ok. he gets nervous
fn shy(s: &Stage) -> String {
    let (k, now) = part(s, 2, 4.0);
    let area = Rect::from_min_max(s.at(0.14, 0.1), s.at(0.6, 0.9));
    room(s, area);
    let inside = k == 0;
    let ghost = area.center() - Vec2::new(area.width() * 0.22, 0.0);
    s.head(ghost, if inside { THIS.gamma_multiply(0.35) } else { THIS });
    let (a, b) = (area.center() + Vec2::new(area.width() * 0.28, 0.0), s.at(0.78, 0.5));
    let v = (now / 0.8).min(1.0);
    s.head(if inside { b + (a - b) * v } else { a + (b - a) * v }, YOU);
    for i in 0..3 {
        let rest = ghost + Vec2::angled(i as f32 * 2.1 + 0.6) * area.height() * 0.24;
        let fly = if inside { 0.0 } else { ((now - 1.0 - i as f32 * 0.7).clamp(0.0, 0.5)) * 2.0 };
        let at = rest + (rest - ghost) * fly * 0.5;
        s.p.rect_filled(Rect::from_center_size(at, Vec2::splat(11.0)), 2.0, AMBER);
    }
    s.say(s.at(0.8, 0.2), if inside { "you are in its room" } else { "you left" }, 14.0, YOU);
    if inside { "Someone in the room: a Shade does nothing".into() } else { "Nobody in the room: now it throws and touches things".into() }
}

fn sanity(s: &Stage) -> String {
    let now = 100.0 - s.run(9.0) * 75.0;
    let row = Rect::from_min_max(s.at(0.06, 0.38), s.at(0.94, 0.58));
    s.bar(row, now / 100.0, if now > 70.0 { GREEN } else if now > 50.0 { AMBER } else { RED });
    s.say(row.center(), format!("team sanity {now:.0}%"), 15.0, Color32::WHITE);
    for (at, text, c, y) in [(70.0, "Demon can hunt from 70%", THIS, 0.2), (50.0, "Most others from 50%", DIM, 0.76)] {
        let x = row.min.x + row.width() * at / 100.0;
        s.p.line_segment([egui::pos2(x, row.min.y - 8.0), egui::pos2(x, row.max.y + 8.0)], Stroke::new(3.0, c));
        s.say(egui::pos2(x, s.at(0.0, y).y), text, 14.0, if now <= at { RED } else { c });
    }
    if (0.12..0.2).contains(&s.run(9.0)) {
        s.say(s.at(0.5, 0.92), "sometimes it hunts even here!", 14.0, RED);
    }
    "It hunts early. With luck even when the team is at 100%".into()
}

/// A door from the front. `open` from 0 to 1, hinges on the left.
fn door(s: &Stage, frame: Rect, open: f32, c: Color32) {
    s.p.rect_filled(frame, 0.0, Color32::from_rgb(10, 11, 15));
    s.p.rect_stroke(frame, 0.0, Stroke::new(4.0, LINE), egui::StrokeKind::Outside);
    let turn = open * PI * 0.46;
    let (w, lean) = (frame.width() * turn.cos(), frame.height() * 0.1 * turn.sin());
    let at = |x: f32, y: f32| frame.min + Vec2::new(x, y);
    s.p.add(Shape::convex_polygon(vec![at(0.0, 0.0), at(w, -lean), at(w, frame.height() + lean), at(0.0, frame.height())], c, Stroke::new(1.5, Color32::from_gray(30))));
    s.p.circle_filled(at(w * 0.88, frame.height() * 0.53), 4.0, LIGHT);
}

// this door has more screen time than the ghost
fn doors(s: &Stage) -> String {
    halves(s, "Yurei");
    let (_, now) = part(s, 1, 6.0);
    let push = ((now - 1.0) / 1.7).clamp(0.0, 1.0);
    // Its power shuts the door in 0.2 seconds.
    let slam = ((now - 1.0) / 0.2).clamp(0.0, 1.0);
    let wood = Color32::from_rgb(120, 84, 56);
    for (x, open) in [(0.25, 0.9 - 0.3 * (1.0 - (1.0 - push).powi(2))), (0.75, 0.9 * (1.0 - slam))] {
        let frame = Rect::from_center_size(s.at(x - 0.03, 0.5), Vec2::new(s.r.height() * 0.34, s.r.height() * 0.56));
        // The rattle comes first, for both.
        let rattle = (0.3..1.0).contains(&now);
        door(s, frame, open + if rattle { (s.t * 60.0).sin() * 0.02 } else { 0.0 }, wood);
        let side = s.at(x + 0.15, 0.45);
        if rattle {
            s.say(side, "rattle", 14.0, AMBER);
        } else if x > 0.5 && now > 1.2 {
            if now < 1.9 {
                s.p.circle_stroke(frame.right_center(), (now - 1.2) * 90.0, Stroke::new(2.0, RED));
            }
            s.say(side, "BANG", 20.0, RED);
            s.say(s.at(x, 0.93), "shut, and sanity -15% within 7.5 m", 13.0, RED);
        } else if push >= 1.0 {
            s.say(s.at(x, 0.93), "most times it stops halfway", 13.0, DIM);
        }
    }
    "Its power slams a door shut and takes sanity from everyone close. In a hunt it is the only one that shuts doors".into()
}

fn dots(s: &Stage) -> String {
    let (k, now) = part(s, 2, 4.0);
    let inside = k == 0;
    let area = Rect::from_min_max(s.at(0.1, 0.1), s.at(0.58, 0.9));
    room(s, area);
    for i in 0..9 {
        for j in 0..5 {
            let at = area.min + Vec2::new(area.width() * (0.1 + 0.1 * i as f32), area.height() * (0.14 + 0.18 * j as f32));
            s.p.circle_filled(at, 1.8, GREEN.gamma_multiply(0.7));
        }
    }
    let camera = area.left_bottom() + Vec2::new(16.0, -16.0);
    s.cone(camera, -0.6, 0.4, area.width() * 0.8, LIGHT.gamma_multiply(0.05));
    s.p.rect_filled(Rect::from_center_size(camera, Vec2::new(16.0, 11.0)), 2.0, Color32::from_gray(190));
    let v = (now / 0.8).min(1.0);
    let (a, b) = (area.center() + Vec2::new(area.width() * 0.3, 0.0), s.at(0.8, 0.5));
    s.head(if inside { b + (a - b) * v } else { a + (b - a) * v }, YOU);
    if !inside && now > 1.0 {
        let x = (now - 1.0) / 3.0;
        s.head(area.min + Vec2::new(area.width() * (0.15 + 0.6 * x), area.height() * 0.35), GREEN);
    }
    s.say(s.at(0.8, 0.2), if inside { "you are in the room" } else { "you watch the camera" }, 14.0, YOU);
    if inside { "Someone in the room: you never see the green figure".into() } else { "Nobody in the room: the camera sees it".into() }
}

// make a wish
fn candles(s: &Stage) -> String {
    let (_, now) = part(s, 1, 7.0);
    s.floor();
    let out = (now / 1.4) as usize;
    let ghost = 0.12 + 0.17 * out.min(3) as f32;
    for i in 0..3 {
        let at = s.at(0.25 + 0.17 * i as f32, 0.9);
        s.p.rect_filled(Rect::from_min_max(at - Vec2::new(6.0, 40.0), at + Vec2::new(6.0, 0.0)), 2.0, Color32::from_rgb(235, 225, 200));
        let top = at - Vec2::new(0.0, 48.0);
        if out <= i {
            s.p.circle_filled(top, 17.0 + (s.t * 9.0).sin(), AMBER.gamma_multiply(0.2));
            s.p.circle_filled(top, 6.0 + (s.t * 13.0 + i as f32).sin(), AMBER);
        } else {
            s.p.circle_filled(top - Vec2::new(0.0, 10.0 + (s.t * 14.0) % 24.0), 4.0, DIM.gamma_multiply(0.4));
        }
        s.say(top - Vec2::new(0.0, 34.0), i + 1, 15.0, if out > i { RED } else { DIM });
    }
    s.ghost(s.at(ghost, 0.9), s.r.height() * 0.6, if out >= 3 { RED } else { THIS });
    if out >= 3 {
        s.say(s.at(0.83, 0.45), "HUNT", 24.0, if (s.t * 6.0).sin() > 0.0 { RED } else { LIGHT });
    }
    if out >= 3 { "After the third one it can hunt right away, at any sanity".into() } else { "It blows out flames. Count them".into() }
}

// ctrl+c ctrl+v ghost
fn twins(s: &Stage) -> String {
    let (_, now) = part(s, 1, 3.5);
    let on = (1.0..2.2).contains(&now);
    for (x, text) in [(0.05, "its room"), (0.58, "far away")] {
        let area = Rect::from_min_max(s.at(x, 0.16), s.at(x + 0.37, 0.88));
        s.p.rect_filled(area, 2.0, Color32::from_rgb(24, 27, 35));
        s.p.rect_stroke(area, 2.0, Stroke::new(3.0, LINE), egui::StrokeKind::Middle);
        s.say(s.at(x + 0.185, 0.08), text, 14.0, DIM);
        let at = area.center();
        if on {
            s.p.circle_stroke(at + Vec2::new(26.0, 0.0), 10.0 + (now - 1.0) * 26.0, Stroke::new(2.0, AMBER));
        }
        s.head(at - Vec2::new(14.0, 0.0), if on { THIS } else { THIS.gamma_multiply(0.35) });
        let hop = if on { ((now - 1.0) * PI / 1.2).sin() * 16.0 } else { 0.0 };
        s.p.rect_filled(Rect::from_center_size(at + Vec2::new(26.0, -hop), Vec2::splat(13.0)), 2.0, AMBER);
    }
    if on {
        s.say(s.at(0.5, 0.52), "both!", 16.0, AMBER);
    }
    "Two things move in two places at the same time. Hunts are a bit slow (1.5 m/s) or a bit fast (1.9 m/s)".into()
}

// 5, 5, 5, 5, SIX, 5. sir thats not a hand
fn prints(s: &Stage) -> String {
    let lit = s.run(6.0) * 7.0;
    for i in 0..6 {
        let six = i == 4;
        let at = s.at(0.1 + 0.16 * i as f32, 0.62);
        let seen = lit > i as f32;
        let c = if !seen { Color32::from_gray(52) } else if six { RED } else { GREEN };
        let h = s.r.height() * 0.11;
        s.p.circle_filled(at, h, c);
        let n = if six && seen { 6 } else { 5 };
        for f in 0..n {
            let turn = -PI / 2.0 + (f as f32 - (n - 1) as f32 / 2.0) * 0.42;
            let tip = at + Vec2::angled(turn) * h * if f == 0 { 1.8 } else { 2.4 };
            s.p.line_segment([at + Vec2::angled(turn) * h * 0.8, tip], Stroke::new(h * 0.38, c));
            s.p.circle_filled(tip, h * 0.19, c);
        }
        if seen {
            s.say(at + Vec2::new(0.0, h + 14.0), if six { "6 fingers!" } else { "5" }, 14.0, c);
        }
    }
    s.say(s.at(0.5, 0.1), "UV light on each print, count the fingers", 14.0, LIGHT);
    "About 1 in 6 prints has six fingers. That is an Obake for sure (or The Mimic playing one)".into()
}

// spiderman pointing at spiderman
fn mask(s: &Stage) -> String {
    let (k, _) = part(s, 4, 2.2);
    let (text, c) = [("acts like a Banshee", RED), ("now like a Hantu", YOU), ("now like a Jinn", AMBER), ("now like a Shade", DIM)][k];
    s.floor();
    s.ghost(s.at(0.28, 0.9), s.r.height() * 0.68, c);
    s.say(s.at(0.28, 0.1), text, 15.0, c);
    let orb = s.at(0.72 + 0.09 * (s.t * 0.9).sin(), 0.48 + 0.14 * (s.t * 1.3).cos());
    s.p.circle_filled(orb, 13.0, Color32::WHITE.gamma_multiply(0.2));
    s.p.circle_filled(orb, 6.0, Color32::WHITE);
    s.say(s.at(0.72, 0.1), "but Ghost Orb is always there", 14.0, LIGHT);
    "It switches to another ghost every 30 seconds to 2 minutes. The orb stays".into()
}

fn closer(s: &Stage) -> String {
    const FAR: f32 = 12.0;
    s.floor();
    // Fast while far, slow when close, by the game's own formula.
    let (mut gap, mut v) = (FAR, 3.0);
    let now = s.run(8.0) * 8.0;
    for _ in 0..(now / 0.02) as usize {
        v = crate::hunt::deogen(gap);
        gap = (gap - v * 0.02).max(0.6);
    }
    let x = 0.86 - 0.8 * gap / FAR;
    let tall = s.r.height() * 0.55;
    s.person(s.at(0.92, 0.9), tall, YOU);
    s.ghost(s.at(x, 0.9), tall, THIS);
    let c = if v > 1.7 { RED } else { GREEN };
    s.say(s.at(x.clamp(0.12, 0.86), 0.18), format!("{v:.1} m/s"), 19.0, c);
    if v > 1.7 { "Far away: it runs straight to you, it always knows where you are".into() } else { "Close: it nearly stops. Just walk around it, do not hide".into() }
}

// hide and seek world champion 1973, found 1973
fn closet(s: &Stage) -> String {
    let (_, now) = part(s, 1, 6.0);
    s.floor();
    let tall = s.r.height() * 0.6;
    let box_ = Rect::from_min_max(s.at(0.66, 0.16), s.at(0.66, 0.9) + Vec2::new(s.r.height() * 0.5, 0.0));
    s.p.rect_filled(box_, 2.0, Color32::from_rgb(86, 62, 44));
    s.p.rect_filled(box_.shrink(6.0), 0.0, Color32::from_rgb(24, 20, 18));
    let caught = now > 2.6;
    s.person(egui::pos2(box_.center().x, s.at(0.0, 0.9).y - 6.0), tall, if caught { RED } else { YOU });
    if now < 3.6 {
        let x = 0.06 + 0.58 * (now / 2.6).min(1.0);
        s.ghost(s.at(x, 0.9), tall, THIS.gamma_multiply((3.6 - now).clamp(0.0, 1.0)));
    }
    if caught {
        s.say(s.at(0.34, 0.4), "HUNT OVER", 22.0, GREEN);
        s.say(s.at(0.34, 0.6), "the rest of the team is safe", 14.0, DIM);
    } else {
        s.say(box_.center_top() - Vec2::new(0.0, 12.0), "hiding", 13.0, YOU);
    }
    if caught { "It caught someone in a hiding spot, so the hunt ends. Others keep hunting".into() } else { "It hunts and finds a player in a closet".into() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_ghost_has_a_drawing() {
        let ctx = egui::Context::default();
        for ghost in (0..=30).filter(|g| *g != 24).chain([EVENT]) {
            for t in 0..40 {
                let input = egui::RawInput { time: Some(t as f64 * 0.37), screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::splat(800.0))), ..Default::default() };
                let _ = ctx.run_ui(input, |ui| assert!(!show(ui, ghost, Vec2::new(420.0, 190.0)).is_empty(), "{ghost}"));
            }
        }
    }

    #[test]
    fn blinks_match_their_share() {
        for (_, name, shown, apart, part) in BLINKERS {
            let seen = (0..30_000).filter(|i| visible(*i as f32 / 1000.0, shown, apart)).count() as f32 / 300.0;
            let part: f32 = part.trim_end_matches('%').parse().unwrap();
            assert!((seen - part).abs() < 2.5, "{name}: {seen}");
        }
    }

    #[test]
    fn team_plans_run() {
        let ctx = egui::Context::default();
        for team in 0..4 {
            for t in 0..40 {
                let input = egui::RawInput { time: Some(t as f64 * 0.41), screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::splat(800.0))), ..Default::default() };
                let _ = ctx.run_ui(input, |ui| assert!(!plan(ui, team, Vec2::new(420.0, 190.0)).is_empty()));
            }
        }
    }

    #[test]
    fn drawn_speeds_match_the_rules() {
        // The fastest and slowest drawn state of each racer are the ends given in `rules`.
        for (ghost, low, high) in [(id::REVENANT, 1.0, 3.0), (id::HANTU, 1.4, 2.7), (id::MOROI, 1.5, 2.25), (id::THAYE, 1.0, 2.75), (id::GALLU, 1.36, 1.955), (id::DAYAN, 1.2, 2.25), (id::OBAMBO, 1.445, 1.955), (id::JINN, 1.7, 2.5), (id::DEOGEN, 0.4, 3.0)] {
            let s = rules::speed(ghost);
            assert_eq!((s.min, s.max), (low, high), "{ghost}");
        }
    }
}
