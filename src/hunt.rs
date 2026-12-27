//! A small house from above where you try out a ghost: use its ability, or start a hunt and run from it.
//! Speeds, blinks, ranges and chances are the game's own numbers. The house and the way it wanders are made up.
use crate::demo::{Stage, AMBER, GREEN, LIGHT, LINE, RED, WALL};
use crate::rules::{self, id};
use eframe::egui::{self, Color32, Pos2, Rect, RichText, Sense, Stroke, Ui, Vec2};

/// Your own speed in m/s, and how many seconds a full sprint lasts and an empty one takes to come back.
// 1.6 vs 1.7. they did that on purpose
pub const WALK: f32 = 1.6;
pub const SPRINT: f32 = 3.0;
pub const STAMINA: f32 = 3.0;
pub const TIRED: f32 = 5.0;
/// Seconds after a sprint you stopped yourself before it starts to fill again, one second for each second.
pub const BREATH: f32 = 2.0;
/// A ghost that knows where you are kills you at once from this close, or after a second this close. A Deogen needs two.
// it was never the scream. it was the 1.1 meters
pub const KILL: f32 = 1.1;
pub const NEAR: f32 = 1.5;
pub fn slow_kill(ghost: i32) -> f32 {
    if ghost == id::DEOGEN { 2.0 } else { 1.0 }
}
/// Part of its base speed a ghost gains per second while it sees you, and loses per second when it knows nothing.
pub const GAIN: f32 = 0.05;
pub const LOSS: f32 = 0.01;

const YOU: Color32 = Color32::from_rgb(90, 170, 240);
const THIS: Color32 = Color32::from_rgb(200, 150, 255);
const DIM: Color32 = Color32::from_gray(150);

/// The house in metres.
const W: f32 = 18.0;
const H: f32 = 8.0;
const WALLS: [[f32; 4]; 8] = [
    [5.0, 0.0, 5.25, 1.0], [5.0, 2.5, 5.25, 5.5], [5.0, 7.0, 5.25, 8.0],
    [12.5, 0.0, 12.75, 1.0], [12.5, 2.5, 12.75, 5.5], [12.5, 7.0, 12.75, 8.0],
    [7.7, 2.75, 10.0, 5.25], [2.0, 3.25, 3.0, 4.75],
];
/// The ghost's favourite room is everything right of this.
const ROOM: f32 = 12.75;
const SALT: [[f32; 2]; 4] = [[5.12, 1.75], [5.12, 6.25], [12.62, 1.75], [12.62, 6.25]];
const START: ([f32; 2], [f32; 2]) = ([1.0, 4.0], [16.0, 4.0]);
/// Where you walk when you do not take over.
const ROUND: [[f32; 2]; 8] = [[3.9, 1.7], [6.6, 1.7], [11.3, 1.7], [11.4, 6.3], [6.6, 6.3], [3.9, 6.3], [1.0, 6.3], [1.0, 1.7]];

const CELL: f32 = 0.25;
const NX: usize = (W / CELL) as usize;
const NY: usize = (H / CELL) as usize;

/// Speed of a Deogen by the metres it still has to walk.
// 0.15 * 2^(d-1). someone in the studio passed math
pub fn deogen(far: f32) -> f32 {
    (0.15 * 2f32.powf(far - 1.0)).clamp(0.4, 3.0)
}

fn blocked(p: Pos2, room: f32) -> bool {
    p.x < room || p.y < room || p.x > W - room || p.y > H - room || WALLS.iter().any(|w| p.x > w[0] - room && p.x < w[2] + room && p.y > w[1] - room && p.y < w[3] + room)
}

/// Whether nothing stands on the straight line.
fn clear(a: Pos2, b: Pos2, room: f32) -> bool {
    let n = ((b - a).length() / 0.1).ceil().max(1.0) as usize;
    (0..=n).all(|i| !blocked(a + (b - a) * (i as f32 / n as f32), room))
}

fn cell(p: Pos2) -> usize {
    let at = |v: f32, n: usize| ((v / CELL) as usize).min(n - 1);
    at(p.y, NY) * NX + at(p.x, NX)
}

fn middle(c: usize) -> Pos2 {
    egui::pos2((c % NX) as f32 + 0.5, (c / NX) as f32 + 0.5) * CELL
}

/// Metres to walk to `goal` from every spot, going around walls.
fn field(goal: Pos2) -> Vec<f32> {
    use std::cmp::Reverse;
    let mut far = vec![f32::MAX; NX * NY];
    let mut open = std::collections::BinaryHeap::new();
    far[cell(goal)] = 0.0;
    open.push(Reverse((0u32, cell(goal))));
    while let Some(Reverse((d, c))) = open.pop() {
        if d as f32 / 1000.0 > far[c] + 0.002 {
            continue;
        }
        for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)] {
            let (x, y) = ((c % NX) as i32 + dx, (c / NX) as i32 + dy);
            if x < 0 || y < 0 || x >= NX as i32 || y >= NY as i32 {
                continue;
            }
            let n = y as usize * NX + x as usize;
            if blocked(middle(n), 0.25) {
                continue;
            }
            let v = far[c] + CELL * if dx != 0 && dy != 0 { 1.4142 } else { 1.0 };
            if v + 0.001 < far[n] {
                far[n] = v;
                open.push(Reverse(((v * 1000.0) as u32, n)));
            }
        }
    }
    far
}

/// Walks up to `by` metres towards `goal` around the walls. Returns how far it still is.
fn step(at: &mut Pos2, goal: Pos2, by: f32) -> f32 {
    let line = goal - *at;
    if clear(*at, goal, 0.2) {
        let far = line.length();
        if far > 0.001 {
            *at += line * (by / far).min(1.0);
        }
        return far;
    }
    let far = field(goal);
    let mut c = cell(*at);
    if far[c] == f32::MAX {
        // Too close to a wall: first back to the nearest spot with room.
        c = (0..NX * NY).filter(|i| far[*i] < f32::MAX).min_by(|a, b| (middle(*a) - *at).length().total_cmp(&(middle(*b) - *at).length())).unwrap_or(c);
    }
    let left = far[c];
    // The farthest spot along the way that it can reach in a straight line.
    let mut aim = middle(c);
    for _ in 0..40 {
        let near = [-1i32, 1, -(NX as i32), NX as i32, -(NX as i32) - 1, 1 - NX as i32, NX as i32 - 1, NX as i32 + 1].iter()
            .map(|d| (c as i32 + d).clamp(0, (NX * NY) as i32 - 1) as usize).min_by(|a, b| far[*a].total_cmp(&far[*b])).unwrap_or(c);
        if far[near] >= far[c] || !clear(*at, middle(near), 0.12) {
            break;
        }
        c = near;
        aim = middle(c);
    }
    let line = aim - *at;
    if line.length() > 0.001 {
        *at += line * (by / line.length()).min(1.0);
    }
    if left == f32::MAX { line.length() } else { left }
}

/// What a click on an ability button does.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Do {
    Teleport,
    WalkToYou,
    Throw,
    Scream,
    Drain,
    LightsOff,
    Shy,
    Event,
    Slam,
    Dots,
    Noise,
    Flame,
    Twins,
    Print,
    Curse,
    Ask,
    Age,
    Touch,
    Copy,
    Incense,
}

/// The button of each ghost and what it says when you point at it.
fn ability(ghost: i32) -> Option<(&'static str, Do)> {
    Some(match ghost {
        id::SPIRIT => ("Burn incense", Do::Incense),
        id::WRAITH => ("Teleport", Do::Teleport),
        id::PHANTOM => ("Walk to you", Do::WalkToYou),
        id::POLTERGEIST => ("Throw everything", Do::Throw),
        id::BANSHEE => ("Whisper", Do::Scream),
        id::JINN => ("Take sanity", Do::Drain),
        id::MARE => ("Touch the light", Do::LightsOff),
        id::SHADE => ("Do something", Do::Shy),
        id::ONI => ("Ghost event", Do::Event),
        id::YUREI => ("Slam a door", Do::Slam),
        id::GORYO => ("D.O.T.S walk", Do::Dots),
        id::MYLING => ("Make a step", Do::Noise),
        id::DEMON => ("Burn incense", Do::Incense),
        id::ONRYO => ("Blow out a flame", Do::Flame),
        id::TWINS => ("Touch things", Do::Twins),
        id::OBAKE => ("Touch a door", Do::Print),
        id::MOROI => ("Talk on Spirit Box", Do::Curse),
        id::DEOGEN => ("Ask it something", Do::Ask),
        id::THAYE => ("Get older", Do::Age),
        id::DEILDEGAST => ("Touch a new item", Do::Touch),
        id::MIMIC => ("Copy another ghost", Do::Copy),
        _ => return None,
    })
}

/// States you can switch, and which is on at first.
fn states(ghost: i32) -> (&'static [&'static str], usize) {
    match ghost {
        id::JINN => (&["power on", "power off"], 0),
        id::HANTU => (&["0 C", "3 C", "6 C", "9 C", "12 C", "15 C"], 2),
        id::MOROI => (&["sanity 45%+", "sanity below 5%"], 0),
        id::TWINS => (&["slow twin", "fast twin"], 0),
        id::GALLU => (&["normal", "angry", "tired"], 0),
        id::OBAMBO => (&["calm", "angry"], 0),
        _ => (&[], 0),
    }
}

struct Mark {
    at: Pos2,
    text: String,
    c: Color32,
    /// Seconds it still shows.
    left: f32,
    ring: f32,
}

/// One try. Kept while you look at the same ghost.
// the only hunt i ever survive
pub struct Hunt {
    ghost: i32,
    /// What The Mimic is right now.
    mask: i32,
    you: Pos2,
    it: Pos2,
    hunting: bool,
    time: f32,
    best: f32,
    /// Seconds until a caught try starts again.
    over: f32,
    bonus: f32,
    knows: Option<Pos2>,
    lost: f32,
    goal: Pos2,
    rest: f32,
    blind: f32,
    stamina: f32,
    tired: f32,
    breath: f32,
    /// Seconds it has been close enough for the slow kill.
    close: f32,
    moved: f32,
    /// 0 walk, 1 crouch, 2 run.
    pace: u8,
    electronics: bool,
    state: usize,
    count: usize,
    sanity: f32,
    cursed: bool,
    dark: bool,
    door: f32,
    dots: f32,
    salt: [bool; 4],
    items: Vec<(Pos2, Vec2)>,
    throw: f32,
    called: bool,
    marks: Vec<Mark>,
    says: String,
    auto: Option<usize>,
    /// Which way round it walks you, and how long ago it turned.
    back: bool,
    turned: f32,
    dice: u32,
    speed: f32,
    /// When it was last drawn.
    clock: f64,
}

impl Default for Hunt {
    fn default() -> Self {
        Self::new(-1)
    }
}

impl Hunt {
    fn new(ghost: i32) -> Self {
        let mut h = Self {
            ghost, mask: ghost, you: START.0.into(), it: START.1.into(), hunting: false, time: 0.0, best: 0.0, over: 0.0, bonus: 1.0, knows: None, lost: 9.0,
            goal: START.1.into(), rest: 0.0, blind: 0.0, stamina: STAMINA, tired: 0.0, breath: 0.0, close: 0.0, moved: 9.0, pace: 0, electronics: false, state: states(ghost).1, count: 0,
            sanity: 100.0, cursed: false, dark: false, door: 0.0, dots: 0.0, salt: [false; 4], items: Vec::new(), throw: 0.0, called: false, marks: Vec::new(),
            says: String::new(), auto: Some(0), back: false, turned: 9.0, dice: 0x9E37_79B9 ^ (ghost as u32).wrapping_mul(7919), speed: 0.0, clock: 0.0,
        };
        h.tidy();
        if ghost == id::MIMIC {
            h.copy();
        }
        h
    }

    fn tidy(&mut self) {
        self.items = [[14.2, 1.2], [15.4, 6.8], [17.2, 2.0], [17.3, 5.6], [13.4, 7.2], [11.0, 0.8], [6.8, 7.3], [11.0, 7.2]].iter().map(|p| ((*p).into(), Vec2::ZERO)).collect();
    }

    /// From 0 to 1.
    fn roll(&mut self) -> f32 {
        self.dice ^= self.dice << 13;
        self.dice ^= self.dice >> 17;
        self.dice ^= self.dice << 5;
        (self.dice >> 8) as f32 / (1u32 << 24) as f32
    }

    fn copy(&mut self) {
        const LIST: [i32; 8] = [id::DEOGEN, id::REVENANT, id::PHANTOM, id::HANTU, id::ONI, id::JINN, id::MOROI, id::RAIJU];
        let now = LIST.iter().position(|g| *g == self.mask).map_or(0, |i| i + 1 + (self.roll() * 6.0) as usize);
        self.mask = LIST[now % LIST.len()];
        self.state = states(self.mask).1;
        self.bonus = 1.0;
    }

    fn mark(&mut self, at: Pos2, text: &str, c: Color32, ring: f32) {
        self.marks.push(Mark { at, text: text.into(), c, left: 2.5, ring });
    }

    fn begin(&mut self) {
        self.hunting = true;
        self.over = 0.0;
        self.time = 0.0;
        self.bonus = 1.0;
        self.knows = None;
        self.lost = 9.0;
        self.blind = 0.0;
        self.stamina = STAMINA;
        self.tired = 0.0;
        self.breath = 0.0;
        self.close = 0.0;
        self.salt = [false; 4];
        self.says.clear();
        if (self.you - self.it).length() < 5.0 {
            self.you = START.0.into();
            self.auto = self.auto.map(|_| 0);
            self.it = START.1.into();
        }
        self.goal = self.it;
    }

    /// Whether it sees you right now.
    fn sees(&self) -> bool {
        // Read from the game's code: a Kormos only sees who sprints, or who is right next to it.
        let blind = self.mask == id::KORMOS && (self.you - self.it).length() > 0.5 && !(self.pace == 2 && self.moved < 0.3 && self.tired <= 0.0);
        self.blind <= 0.0 && !blind && clear(self.it, self.you, 0.0)
    }

    /// How far it hears you, for what you are doing now. 0 when you make no noise.
    fn hears(&self) -> f32 {
        if self.mask == id::KORMOS {
            let steps = [15.0, 10.0, 30.0][if self.moved > 0.3 { return 0.0 } else { self.pace as usize }];
            return steps;
        }
        match (self.electronics, self.mask) {
            (false, _) => 0.0,
            (_, id::YOKAI) => 2.5,
            _ => 7.5,
        }
    }

    /// Its speed in a hunt and the reason.
    fn pace_of(&self, sees: bool, left: f32) -> (f32, String) {
        let far = (self.you - self.it).length();
        let known = self.knows.is_some();
        let grown = rules::BASE_SPEED * self.bonus;
        let normal = |why: &str| (grown, if sees && self.bonus < rules::SIGHT_MAX { "it sees you: 5% faster every second".into() } else if sees { "it cannot get faster".into() } else { why.to_owned() });
        let lost = if self.bonus > 1.01 { "it lost you, but it slows down only 1% per second" } else { "it does not know where you are" };
        match self.mask {
            id::JINN if sees && far > 3.0 && self.state == 0 => (2.5, "power on, it sees you, more than 3 m away".into()),
            id::REVENANT if known => (3.0, "it found you".into()),
            id::REVENANT => ((3.0 * (1.0 - self.lost / 1.33)).max(1.0), "it searches".into()),
            id::HANTU => ([2.7, 2.4, 2.3, 2.1, 1.75, 1.4][self.state.min(5)], "only the temperature counts, seeing you does not".into()),
            id::TWINS => ([1.5, 1.9][self.state.min(1)] * self.bonus, normal(lost).1),
            id::RAIJU if self.electronics => (2.5, "electronics are on near it".into()),
            id::MOROI => ([1.5, 2.25][self.state.min(1)] * self.bonus, normal(lost).1),
            id::DEOGEN => (deogen(left), if left > 5.3 { "far away: full speed" } else if left > 2.42 { "it gets slower with every step to you" } else { "right next to you: nearly stops" }.into()),
            id::THAYE => (2.75 - 0.175 * self.count.min(10) as f32, format!("it aged {} of 10 times", self.count.min(10))),
            id::GALLU => ([1.7, 1.955, 1.36][self.state.min(2)] * self.bonus, normal(lost).1),
            id::DAYAN if far < 10.0 && self.moved < 0.1 => (2.25, "you move, closer than 10 m".into()),
            id::DAYAN if far < 10.0 => (1.2, "you stand still, closer than 10 m".into()),
            id::OBAMBO => ([1.445, 1.955][self.state.min(1)] * self.bonus, normal(lost).1),
            id::KORMOS if !sees && known => (grown * 1.3, "it hears you: 30% faster".into()),
            id::ASWANG => (rules::BASE_SPEED * 0.9 * self.bonus, if sees && self.bonus < rules::SIGHT_MAX { "it sees you: 7.5% faster every second".into() } else { normal(lost).1 }),
            id::DEILDEGAST => ((3.0 - 0.1 * self.count as f32).max(0.4), format!("{} different items touched, 0.1 slower for each", self.count)),
            _ => normal(lost),
        }
    }

    fn tick(&mut self, dt: f32, want: Option<Pos2>) {
        self.marks.retain_mut(|m| {
            m.left -= dt;
            m.left > 0.0
        });
        for t in [&mut self.blind, &mut self.door, &mut self.dots] {
            *t = (*t - dt).max(0.0);
        }
        for i in 0..self.items.len() {
            let (at, v) = self.items[i];
            let next = at + v * dt;
            self.items[i] = if blocked(next, 0.15) { (at, Vec2::ZERO) } else { (next, v * (1.0 - 2.5 * dt).max(0.0)) };
        }
        if self.over > 0.0 {
            self.over -= dt;
            if self.over <= 0.0 {
                self.you = START.0.into();
                self.it = START.1.into();
                self.auto = self.auto.map(|_| 0);
                self.begin();
            }
            return;
        }
        // You. On its own it turns around when the ghost stands in the way.
        self.turned += dt;
        if let Some(i) = self.auto.filter(|_| self.hunting && self.turned > 1.5) {
            let next = Pos2::from(ROUND[i % ROUND.len()]);
            if (next - self.it).length() < (next - self.you).length() || (next - self.it).length() < 1.5 {
                (self.back, self.turned) = (!self.back, 0.0);
                self.auto = Some((if self.back { i + ROUND.len() - 1 } else { i + 1 }) % ROUND.len());
            }
        }
        let goal = want.or_else(|| self.auto.map(|i| ROUND[i % ROUND.len()].into()));
        self.moved += dt;
        let run = self.pace == 2 && self.tired <= 0.0 && self.stamina > 0.0;
        if let Some(mut goal) = goal.filter(|g| want.is_none() || (*g - self.you).length() > 0.15) {
            if blocked(goal, 0.25) {
                goal = (0..NX * NY).map(middle).filter(|m| !blocked(*m, 0.25)).min_by(|a, b| (*a - goal).length().total_cmp(&(*b - goal).length())).unwrap_or(goal);
            }
            let before = self.you;
            let left = step(&mut self.you, goal, if run { SPRINT } else { WALK } * dt);
            if (self.you - before).length() > 0.001 {
                self.moved = 0.0;
            }
            if want.is_none() && left < 0.3 {
                self.auto = self.auto.map(|i| (if self.back { i + ROUND.len() - 1 } else { i + 1 }) % ROUND.len());
            }
        }
        if self.tired > 0.0 {
            self.tired -= dt;
            if self.tired <= 0.0 {
                self.stamina = STAMINA;
            }
        } else if run && self.moved < 0.05 {
            self.stamina -= dt;
            self.breath = BREATH;
            if self.stamina <= 0.0 {
                (self.stamina, self.tired, self.breath) = (0.0, TIRED, 0.0);
            }
        } else if self.breath > 0.0 {
            self.breath -= dt;
        } else {
            self.stamina = (self.stamina + dt).min(STAMINA);
        }
        if self.hunting { self.chase(dt) } else { self.wander(dt) }
    }

    fn wander(&mut self, dt: f32) {
        self.speed = 0.0;
        if self.called {
            // A Phantom on its way to you.
            let to = self.you;
            if step(&mut self.it, to, 1.7 * dt) < 1.0 {
                self.called = false;
                self.mark(self.it, "EMF", AMBER, 0.6);
                self.says = "It reached you and left an EMF reading".into();
            }
            return;
        }
        if self.rest > 0.0 {
            self.rest -= dt;
            return;
        }
        if step(&mut self.it, self.goal, 0.8 * dt) < 0.1 {
            self.rest = 1.0 + 2.0 * self.roll();
            for _ in 0..20 {
                let p = egui::pos2(ROOM + 0.6 + (W - ROOM - 1.2) * self.roll(), 0.6 + (H - 1.2) * self.roll());
                // Most walks go to a spot within 3 m.
                if self.it.x < ROOM || (p - self.it).length() < 3.0 {
                    self.goal = p;
                    break;
                }
            }
        }
    }

    /// What it knows of you, and what that does to its speed.
    fn learn(&mut self, dt: f32, sees: bool, follows: bool) {
        if follows {
            self.knows = Some(self.you);
            self.lost = 0.0;
        } else {
            self.knows = None;
            self.lost += dt;
        }
        if sees {
            self.bonus += dt * if self.mask == id::ASWANG { 0.075 } else { GAIN };
        } else if !follows {
            self.bonus -= dt * LOSS;
        }
        self.bonus = self.bonus.clamp(1.0, rules::SIGHT_MAX);
    }

    fn chase(&mut self, dt: f32) {
        self.time += dt;
        let far = (self.you - self.it).length();
        let sees = self.sees();
        let heard = self.blind <= 0.0 && far < self.hears();
        let follows = sees || heard || self.mask == id::DEOGEN && self.blind <= 0.0;
        self.learn(dt, sees, follows);
        if follows {
            self.goal = self.you;
        }
        let left = if clear(self.it, self.you, 0.2) || self.mask != id::DEOGEN { far } else { field(self.you)[cell(self.it)].min(40.0) };
        self.speed = self.pace_of(sees, left).0;
        let goal = self.goal;
        if step(&mut self.it, goal, self.speed * dt) < 0.2 && !follows {
            for _ in 0..30 {
                let p = egui::pos2(0.5 + (W - 1.0) * self.roll(), 0.5 + (H - 1.0) * self.roll());
                if !blocked(p, 0.3) {
                    self.goal = p;
                    break;
                }
            }
        }
        for i in 0..SALT.len() {
            if !self.salt[i] && (Pos2::from(SALT[i]) - self.it).length() < 0.45 {
                match (self.mask, self.state) {
                    (id::WRAITH, _) | (id::GALLU, 1) => {}
                    (id::GALLU, _) => {
                        self.salt[i] = true;
                        self.state = 1;
                        self.mark(self.it, "salt made it angry", RED, 0.8);
                    }
                    _ => self.salt[i] = true,
                }
            }
        }
        self.throw += dt;
        if self.throw > 0.5 {
            self.throw = 0.0;
            if self.mask == id::POLTERGEIST || self.roll() < 0.5 {
                self.fling(false);
            }
        }
        let far = (self.you - self.it).length();
        self.close = if far < NEAR { self.close + dt } else { 0.0 };
        if follows && (far < KILL || self.close > slow_kill(self.mask)) {
            self.best = self.best.max(self.time);
            self.over = 2.5;
        }
    }

    /// Throws the things near it. The reach here is made up, there are no numbers for it.
    fn fling(&mut self, all: bool) -> usize {
        let mut n = 0;
        for i in 0..self.items.len() {
            if (self.items[i].0 - self.it).length() < if all { 5.0 } else { 2.0 } && (all || n == 0) {
                let turn = self.roll() * std::f32::consts::TAU;
                self.items[i].1 = Vec2::angled(turn) * 6.0;
                n += 1;
            }
        }
        n
    }

    fn act(&mut self, what: Do) {
        let far = (self.you - self.it).length();
        let near = |at: f32| far <= at;
        self.says = match what {
            Do::Incense if self.hunting && !near(5.0) => "Too far away. Incense reaches 3, 4 or 5 m by tier".into(),
            Do::Incense if self.hunting => {
                self.blind = if self.mask == id::MOROI { 7.0 } else { 5.0 };
                self.knows = None;
                if self.mask == id::GALLU {
                    self.state = 1;
                }
                self.mark(self.you, "", GREEN, 5.0);
                format!("Incense: it is blind for {} seconds. Go", self.blind)
            }
            Do::Incense => {
                self.mark(self.it, &format!("no hunt for {:.0} s", rules::smudge(self.ghost)), GREEN, 1.2);
                format!("After incense it cannot hunt for {:.0} seconds. {}", rules::smudge(self.ghost), if self.ghost == id::SPIRIT || self.ghost == id::DEMON { "Others: 90" } else { "" })
            }
            Do::Teleport => {
                for _ in 0..60 {
                    let p = self.you + Vec2::angled(self.roll() * std::f32::consts::TAU) * (0.8 + 2.2 * self.roll());
                    if !blocked(p, 0.3) {
                        self.it = p;
                        break;
                    }
                }
                (self.goal, self.rest) = (self.it, 3.0);
                self.mark(self.it, "EMF", AMBER, 0.8);
                "It jumped to within 3 m of you and left an EMF reading".into()
            }
            Do::WalkToYou => {
                self.called = true;
                "It walks to you. In a team it picks a random player".into()
            }
            Do::Throw => {
                let n = self.fling(true);
                self.mark(self.it, "", AMBER, 1.2);
                if n == 0 { "Nothing left near it to throw".into() } else { format!("It threw {n} things at once. Others throw one") }
            }
            Do::Scream => {
                if self.roll() < 1.0 / 3.0 {
                    self.mark(self.it, "SCREAM", RED, 1.5);
                    "The special scream: only a Banshee has it. You need a parabolic microphone or a sound recorder".into()
                } else {
                    self.mark(self.it, "whisper", DIM, 1.0);
                    "A normal whisper. 1 in 3 is the scream, try again".into()
                }
            }
            Do::Drain => {
                let room = self.you.x > ROOM && self.it.x > ROOM;
                if self.state == 1 {
                    "Nothing. It needs the power on".into()
                } else if near(3.0) || room {
                    self.sanity = (self.sanity - 25.0).max(0.0);
                    self.mark(self.you, "-25% sanity", RED, 3.0);
                    "You lost 25% sanity. Turn the breaker off and it cannot do this".into()
                } else {
                    self.mark(self.it, "", DIM, 3.0);
                    "You are safe: more than 3 m away and not in its room. Walk closer and try again".into()
                }
            }
            Do::LightsOff => {
                if self.dark {
                    self.dark = false;
                    "You turned it on again. A Mare never turns a light on by itself".into()
                } else {
                    self.dark = true;
                    "Light off. With it off it hunts from 60% sanity, with it on from 40%".into()
                }
            }
            Do::Shy => {
                if self.you.x > ROOM {
                    "Nothing. It does no ability and no ghost event while you are in its room. Leave and try again".into()
                } else {
                    self.mark(self.it, "ghost event", AMBER, 0.8);
                    "You are not in its room, so it can. At 100% sanity it still does no ghost events".into()
                }
            }
            Do::Event => {
                self.sanity = (self.sanity - 20.0).max(0.0);
                self.it = self.you + (self.it - self.you) * (0.9 / far.max(0.9));
                if blocked(self.it, 0.2) {
                    self.it = self.you;
                }
                self.goal = self.it;
                self.mark(self.you, "-20% sanity", RED, 0.8);
                "It touched you: 20% sanity gone. With other ghosts it is 10%".into()
            }
            Do::Slam => {
                self.door = 2.5;
                if near(7.5) {
                    self.sanity = (self.sanity - 15.0).max(0.0);
                    self.mark(self.you, "-15% sanity", RED, 0.0);
                    self.mark(self.it, "", RED, 7.5);
                    "SLAM. You were within 7.5 m: 15% sanity gone".into()
                } else {
                    self.mark(self.it, "", DIM, 7.5);
                    "SLAM. You were more than 7.5 m away, so you lost nothing".into()
                }
            }
            Do::Dots => {
                if self.you.x > ROOM {
                    "Nothing, because you are in its room. Leave, and watch through a camera".into()
                } else {
                    self.dots = 4.0;
                    "There it is. Only a video camera shows it, and only while nobody is in its room".into()
                }
            }
            Do::Noise => {
                self.mark(self.it, "", THIS, 12.0);
                self.mark(self.it, "", DIM, 20.0);
                if near(12.0) { "You hear it: closer than 12 m".into() } else { "Silent for you. Another ghost would be heard up to 20 m, this one only up to 12 m".to_owned() }
            }
            Do::Flame => {
                self.count += 1;
                self.mark(self.it, "puff", AMBER, 4.0);
                if self.count % 3 == 0 { "The third flame. This one can start a hunt at any sanity. Press Start a hunt".into() } else { format!("Flame {} of 3. A flame within 4 m is blown out instead of a hunt", self.count % 3) }
            }
            Do::Twins => {
                let other = egui::pos2(2.0 + 9.0 * self.roll(), if self.roll() < 0.5 { 1.4 } else { 6.6 });
                self.mark(self.it, "EMF", AMBER, 0.8);
                self.mark(other, "EMF", AMBER, 0.8);
                "Two places in the same moment. No other ghost does this".into()
            }
            Do::Print => {
                let (a, b) = (self.roll(), self.roll());
                let at = Pos2::new(12.62, 1.75);
                if a < 0.25 {
                    self.mark(at, "nothing", DIM, 0.5);
                    "It touched the door and left no print. That happens 1 in 4 times".into()
                } else if b < 1.0 / 6.0 {
                    self.mark(at, "6 fingers!", GREEN, 0.5);
                    "Six fingers: only an Obake. 1 in 6 of its prints".into()
                } else {
                    self.mark(at, "5 fingers", LIGHT, 0.5);
                    "A normal print. 1 in 6 has six fingers, try again".into()
                }
            }
            Do::Curse => {
                self.cursed = !self.cursed;
                if self.cursed { "It answered, you are cursed: your sanity now drops twice as fast, even in the light".into() } else { "Sanity pills take the curse away".to_owned() }
            }
            Do::Ask => {
                if !near(1.0) {
                    format!("You are {far:.0} m away. Only within 1 m it can answer with the breathing sound")
                } else if self.roll() < 1.0 / 3.0 {
                    self.mark(self.it, "heavy breathing", GREEN, 1.0);
                    "The breathing sound: only a Deogen".into()
                } else {
                    "No breathing. 1 in 3 chance, ask again".into()
                }
            }
            Do::Age => {
                self.count = if self.count >= 10 { 0 } else { self.count + 1 };
                let v = 2.75 - 0.175 * self.count as f32;
                format!("Aged {} of 10 times: {v:.2} m/s, hunts from {}% sanity", self.count, 75 - 6 * self.count)
            }
            Do::Touch => {
                self.count = if self.count >= 26 { 0 } else { self.count + 1 };
                format!("{} different items: {:.1} m/s in the next hunt. After that hunt it is at 3.0 again", self.count, (3.0 - 0.1 * self.count as f32).max(0.4))
            }
            Do::Copy => {
                self.copy();
                format!("Now it acts like {}. It changes every 30 to 120 seconds", crate::haunt::name(self.mask))
            }
        };
    }

    /// Draws it with its buttons and returns a line that says what is going on.
    pub fn show(&mut self, ui: &mut Ui, ghost: i32, size: Vec2) -> String {
        if self.ghost != ghost {
            *self = Self::new(ghost);
        }
        let (area, hit) = ui.allocate_exact_size(size, Sense::click_and_drag());
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(16));
        let m = (area.width() / W).min(area.height() / H);
        let from = area.center() - Vec2::new(W, H) * m / 2.0;
        let put = |p: Pos2| from + p.to_vec2() * m;
        let want = hit.interact_pointer_pos().filter(|_| hit.is_pointer_button_down_on()).map(|p| Pos2::ZERO + (p - from) / m);
        if want.is_some() {
            self.auto = None;
        }
        let shift = ui.input(|i| i.modifiers.shift);
        let picked = self.pace;
        if shift {
            self.pace = 2;
        }
        // Small steps, so that a slow frame does not jump through a wall.
        // Real time and not a guess per frame, or it runs too slow on a slow computer.
        let now = ui.input(|i| i.time);
        let dt = (now - self.clock).clamp(0.0, 0.25) as f32;
        self.clock = now;
        let n = (dt / 0.02).ceil().max(1.0) as usize;
        for _ in 0..n {
            self.tick(dt / n as f32, want);
        }
        let t = ui.input(|i| i.time % 3600.0) as f32;
        let p = ui.painter().with_clip_rect(area.intersect(ui.clip_rect()));
        p.rect_filled(area, 6.0, WALL);
        let s = Stage { p: &p, r: area, t };
        self.draw(&s, m, put);
        self.pace = picked;
        ui.horizontal_wrapped(|ui| {
            if ui.button(if self.hunting { "Stop the hunt" } else { "Start a hunt" }).clicked() {
                if self.hunting {
                    self.hunting = false;
                    self.over = 0.0;
                    self.says.clear();
                    (self.it, self.goal) = (START.1.into(), START.1.into());
                } else {
                    self.begin();
                }
            }
            let own = ability(self.ghost).filter(|a| !self.hunting || matches!(a.1, Do::Age | Do::Touch | Do::Copy));
            if let Some((name, what)) = own {
                if ui.button(RichText::new(name).color(THIS)).clicked() {
                    self.act(what);
                }
            }
            if self.hunting && ui.button("Burn incense").on_hover_text("Blinds it when it is within 5 m").clicked() {
                self.act(Do::Incense);
            }
            for (i, name) in states(self.mask).0.iter().enumerate() {
                if ui.selectable_label(self.state == i, *name).clicked() {
                    self.state = i;
                }
            }
            if self.hunting {
                if self.mask == id::KORMOS {
                    for (i, name) in [(1, "crouch"), (0, "walk")] {
                        if ui.selectable_label(self.pace == i, name).clicked() {
                            self.pace = i;
                        }
                    }
                }
                if ui.selectable_label(self.pace == 2, "run").on_hover_text("Or hold Shift").clicked() {
                    self.pace = if self.pace == 2 { 0 } else { 2 };
                }
                if self.mask != id::KORMOS {
                    ui.checkbox(&mut self.electronics, "electronics on").on_hover_text("A flashlight or a tool in your hand");
                }
            }
        });
        if self.over > 0.0 {
            return format!("Caught after {:.0} seconds. Best: {:.0}", self.time, self.best);
        }
        if !self.hunting {
            return if self.says.is_empty() { format!("Hold the mouse on the map to walk there. Then {}start a hunt", if ability(self.ghost).is_some() { "use its ability, or " } else { "" }) } else { self.says.clone() };
        }
        let left = (self.you - self.it).length();
        if self.blind > 0.0 {
            return format!("Incense: blind for {:.0} more seconds. Go", self.blind.ceil());
        }
        let why = self.pace_of(self.sees(), if self.mask == id::DEOGEN { field(self.you)[cell(self.it)].min(40.0) } else { left }).1;
        format!("{:.2} m/s: {why}", self.speed)
    }

    fn draw(&self, s: &Stage, m: f32, put: impl Fn(Pos2) -> Pos2) {
        let rect = |w: &[f32; 4]| Rect::from_min_max(put(Pos2::new(w[0], w[1])), put(Pos2::new(w[2], w[3])));
        s.p.rect_filled(rect(&[0.0, 0.0, W, H]), 0.0, Color32::from_rgb(24, 27, 35));
        let lit = if self.ghost == id::MARE && !self.dark { Color32::from_rgb(78, 70, 40) } else { Color32::from_rgb(36, 31, 46) };
        s.p.rect_filled(rect(&[ROOM, 0.0, W, H]), 0.0, lit);
        for (i, w) in WALLS.iter().enumerate() {
            s.p.rect_filled(rect(w), 1.0, if i < 6 { LINE } else { Color32::from_rgb(70, 60, 52) });
        }
        s.p.rect_stroke(rect(&[0.0, 0.0, W, H]), 0.0, Stroke::new(2.0, LINE), egui::StrokeKind::Inside);
        s.say(put(Pos2::new(15.4, 0.45)), "ghost's room", 12.0, DIM);
        if self.door > 0.0 {
            s.p.rect_filled(rect(&[12.52, 1.0, 12.73, 2.5]), 0.0, RED);
        }
        if self.hunting && matches!(self.mask, id::WRAITH | id::GALLU) {
            for (at, stepped) in SALT.iter().zip(self.salt) {
                let at = put((*at).into());
                s.p.circle_filled(at, 0.32 * m, if stepped { AMBER } else { Color32::from_gray(225) });
                if stepped {
                    s.say(at, "step", 10.0, WALL);
                }
            }
        }
        for (at, _) in &self.items {
            s.p.rect_filled(Rect::from_center_size(put(*at), Vec2::splat(0.28 * m)), 1.0, Color32::from_rgb(140, 120, 90));
        }
        let (you, it) = (put(self.you), put(self.it));
        let ring = |at: Pos2, far: f32, c: Color32| { s.p.circle_stroke(at, far * m, Stroke::new(1.5, c)); };
        for k in &self.marks {
            let c = k.c.gamma_multiply((k.left / 0.8).min(1.0));
            if k.ring > 0.0 {
                ring(put(k.at), k.ring, c);
            }
            let up = (put(k.at) - Vec2::new(0.0, 0.9 * m)).clamp(s.r.min + Vec2::new(40.0, 10.0), s.r.max - Vec2::new(40.0, 10.0));
            s.say(up, &k.text, 14.0, c);
        }
        let mut lamp = true;
        if self.hunting && self.over <= 0.0 {
            let far = (self.you - self.it).length();
            let hears = self.hears();
            if hears > 0.0 {
                ring(it, hears, if far < hears { RED.gamma_multiply(0.6) } else { DIM.gamma_multiply(0.5) });
            }
            if self.electronics && far < if self.mask == id::RAIJU { 15.0 } else { 10.0 } {
                lamp = (s.t * 13.0).sin() + (s.t * 31.0).sin() > -0.2;
                s.say(you + Vec2::new(0.0, 0.95 * m), "flickers", 11.0, AMBER);
            }
            if self.mask == id::DAYAN {
                ring(it, 10.0, DIM.gamma_multiply(0.5));
            }
            if self.sees() {
                s.p.line_segment([it, you], Stroke::new(1.0, RED.gamma_multiply(0.35)));
            }
        }
        if self.electronics && lamp {
            s.p.circle_filled(you, 0.9 * m, Color32::from_rgba_unmultiplied(255, 240, 170, 40));
        }
        let size = 0.36 * m;
        s.p.circle_filled(you, size, if self.over > 0.0 { RED } else { YOU });
        s.say(you - Vec2::new(0.0, size + 7.0), "you", 12.0, YOU);
        if self.hunting && self.stamina < STAMINA {
            let bar = Rect::from_center_size(you + Vec2::new(0.0, size + 5.0), Vec2::new(1.4 * m, 4.0));
            s.bar(bar, if self.tired > 0.0 { 1.0 - self.tired / TIRED } else { self.stamina / STAMINA }, if self.tired > 0.0 { RED } else { GREEN });
        }
        // While it is gone only its outline stays, so that you can learn what it does.
        let shown = self.over > 0.0 || if self.hunting { crate::haunt::seen(self.mask, s.t) } else { false };
        if shown {
            s.p.circle_filled(it, size * 1.15, THIS);
        } else if self.dots > 0.0 {
            for i in 0..14 {
                let a = i as f32 * 2.4;
                s.p.circle_filled(it + Vec2::angled(a) * size * (0.3 + 0.09 * i as f32), 1.6, GREEN);
            }
        }
        s.p.circle_stroke(it, size * 1.15, Stroke::new(1.5, THIS.gamma_multiply(if self.hunting { 0.45 } else { 0.8 })));
        if self.blind > 0.0 {
            s.say(it - Vec2::new(0.0, size + 9.0), "blind", 12.0, GREEN);
        }
        let corner = put(Pos2::new(0.3, 0.45));
        let line = if self.hunting { Some((format!("{:.0} s", self.time), LIGHT)) } else { (self.sanity < 100.0).then(|| (format!("sanity {:.0}%", self.sanity), AMBER)) };
        if let Some((text, c)) = line {
            s.p.text(corner, egui::Align2::LEFT_CENTER, text, egui::FontId::proportional(13.0), c);
        }
        if self.over > 0.0 {
            s.say(s.at(0.5, 0.5), "CAUGHT", 26.0, RED);
        }
    }
}

/// The rules of one ghost without the house around them, for a chase on another map.
pub struct Mind(Hunt);

impl Mind {
    pub fn new(ghost: i32, state: usize, electronics: bool, count: usize) -> Self {
        let mut h = Hunt::new(ghost);
        (h.mask, h.state, h.hunting, h.electronics, h.count) = (ghost, state, true, electronics, count);
        Self(h)
    }
    /// One step of the hunt. `open` is a free line between you, `left` how far it has to walk, `pace` 0 walk, 2 run.
    /// Returns its speed, whether it sees you, whether it follows you, and why it is that fast.
    pub fn step(&mut self, dt: f32, you: Pos2, it: Pos2, open: bool, left: f32, pace: Option<u8>) -> (f32, bool, bool, String) {
        let h = &mut self.0;
        (h.you, h.it, h.pace) = (you, it, pace.unwrap_or(0));
        h.tired = 0.0;
        h.moved = if pace.is_some() { 0.0 } else { h.moved + dt };
        let far = (you - it).length();
        let sees = open && !(h.mask == id::KORMOS && far > 0.5 && pace != Some(2));
        let follows = sees || far < h.hears() || h.mask == id::DEOGEN;
        h.learn(dt, sees, follows);
        let (speed, why) = h.pace_of(sees, left);
        (speed, sees, follows, why)
    }
}

/// The switches a ghost has, for other pages.
pub fn switches(ghost: i32) -> (&'static [&'static str], usize) {
    states(ghost)
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [i32; 30] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 25, 26, 27, 28, 29, 30];

    #[test]
    fn every_ghost_can_be_tried() {
        for g in ALL {
            let mut h = Hunt::new(g);
            if let Some((_, what)) = ability(g) {
                for _ in 0..30 {
                    h.act(what);
                    assert!(!h.says.is_empty());
                    (0..20).for_each(|_| h.tick(0.02, None));
                    assert!(!blocked(h.it, 0.05) && !blocked(h.you, 0.05), "{g}: stuck in a wall");
                }
            }
            for state in 0..states(g).0.len().max(1) {
                h.begin();
                h.state = state;
                let r = rules::speed(g);
                for _ in 0..3000 {
                    h.tick(0.02, None);
                    assert!(!blocked(h.it, 0.05) && !blocked(h.you, 0.05), "{g}: {:?} {:?}", h.it, h.you);
                    if h.over <= 0.0 && h.time > 0.05 && g != id::MIMIC {
                        let top = r.max.max(0.0) * if r.sight { rules::SIGHT_MAX } else { 1.0 };
                        assert!(h.speed >= r.min - 0.01 && h.speed <= top + 0.01, "{g}: {}", h.speed);
                    }
                }
            }
        }
    }

    #[test]
    fn a_normal_ghost_catches_a_walker() {
        // 1.6 against 1.7 and rising: walking away in a straight line is not enough.
        let mut h = Hunt::new(id::SPIRIT);
        h.begin();
        let mut caught = false;
        for _ in 0..6000 {
            h.tick(0.02, None);
            caught |= h.over > 0.0;
        }
        assert!(caught);
    }

    #[test]
    fn deogen_follows_the_games_formula() {
        assert_eq!((deogen(20.0), deogen(1.0)), (3.0, 0.4));
        assert!((deogen(4.0) - 1.2).abs() < 0.001);
        assert!(deogen(5.4) >= 3.0 && deogen(2.4) <= 0.4);
    }

    #[test]
    fn paths_go_around_walls() {
        assert!(!clear(Pos2::new(4.0, 4.0), Pos2::new(7.0, 4.0), 0.0));
        let mut h = Hunt::new(id::SPIRIT);
        for _ in 0..150 {
            let mut spot = || loop {
                let p = Pos2::new(W * h.roll(), H * h.roll());
                if !blocked(p, 0.25) {
                    return p;
                }
            };
            let (from, goal) = (spot(), spot());
            let mut at = from;
            for _ in 0..600 {
                step(&mut at, goal, 0.05);
                assert!(!blocked(at, 0.05), "{from:?} {goal:?}");
            }
            assert!((at - goal).length() < 0.1, "{from:?} {goal:?} stuck at {at:?}");
        }
    }
}
