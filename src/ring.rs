//! Looping: running around a counter, a table or a wall with the ghost behind you.
//! The spots are found in the map's own walls and furniture. Speeds are the ghost's own.
use crate::hunt::{self, Mind};
use crate::level::{Floor, Plan, View};
use crate::place::{Grid, P};
use crate::demo::{AMBER, GREEN, LINE, RED};
use crate::game::Game;
use crate::rules::id;
use crate::tabs::Slot;
use eframe::egui::{self, Align2, Color32, FontId, Pos2, Rect, RichText, Sense, Shape, Stroke, Ui, Vec2};
use std::collections::HashMap;
use std::sync::Arc;

/// One way around something.
#[derive(Clone, Debug)]
pub struct Ring {
    pub floor: i32,
    pub room: String,
    /// Corners of the shortest way round, in metres.
    pub path: Vec<P>,
    pub long: f32,
    /// How high the thing in the middle is. Below about a metre the ghost looks over it.
    pub top: f32,
    /// Walls are part of it, so doors on the way have to be open.
    pub wall: bool,
    pub plan: Arc<Plan>,
}

fn add(a: P, b: P, t: f32) -> P {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]
}
fn far(a: P, b: P) -> f32 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

/// Whether a straight line only crosses squares that are `good`.
fn clear(g: &Grid, a: P, b: P, good: &[bool]) -> bool {
    let n = (far(a, b) / (g.step * 0.3)).ceil().max(1.0) as usize;
    (0..=n).all(|i| g.cell(add(a, b, i as f32 / n as f32)).is_some_and(|c| good[c]))
}

/// How often a closed way goes around a point.
fn turns(path: &[P], at: P) -> i32 {
    let mut n = 0;
    for (i, a) in path.iter().enumerate() {
        let b = path[(i + 1) % path.len()];
        let side = (b[0] - a[0]) * (at[1] - a[1]) - (at[0] - a[0]) * (b[1] - a[1]);
        if a[1] <= at[1] && b[1] > at[1] && side > 0.0 {
            n += 1;
        } else if a[1] > at[1] && b[1] <= at[1] && side < 0.0 {
            n -= 1;
        }
    }
    n
}

/// The shortest closed way around the squares of one island.
/// A line goes from the island to the edge of the map; a way that crosses it once has gone around.
fn around(g: &Grid, island: &[usize]) -> Option<Vec<P>> {
    use std::cmp::Reverse;
    let (w, cells) = (g.width, g.width * g.height);
    let first = *island.iter().max_by_key(|i| *i % w)?;
    let (cx, cy) = (first % w, first / w);
    // Crossing the line between this row and the next one, to the right of the island.
    let crosses = |a: usize, b: usize| -> i32 {
        let (ay, by) = (a / w, b / w);
        // A diagonal step counts by the side it starts on.
        if ay.min(by) != cy || ay == by || a % w <= cx || b % w <= cx { 0 } else if by > ay { 1 } else { -1 }
    };
    let mut best: Option<(f32, Vec<usize>)> = None;
    for x in cx + 1..w.min(cx + 60) {
        let start = cy * w + x;
        if !g.walk[start] {
            // Past the first free stretch are other rooms, and a shorter way there would have come up already.
            if x > cx + 3 && best.is_some() { break } else { continue }
        }
        let most = best.as_ref().map_or(60.0, |b| b.0);
        let mut dist: HashMap<(usize, bool), (f32, (usize, bool))> = HashMap::new();
        let mut open = std::collections::BinaryHeap::new();
        dist.insert((start, false), (0.0, (start, false)));
        open.push(Reverse((0u32, start, false)));
        while let Some(Reverse((d, i, over))) = open.pop() {
            let now = dist[&(i, over)].0;
            if d as f32 / 1000.0 > now + 0.002 {
                continue;
            }
            if (i, over) == (start, true) || now > most {
                break;
            }
            let (ix, iy) = ((i % w) as i32, (i / w) as i32);
            for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)] {
                let (nx, ny) = (ix + dx, iy + dy);
                if nx < 0 || ny < 0 || nx >= w as i32 || ny >= g.height as i32 {
                    continue;
                }
                let n = ny as usize * w + nx as usize;
                if n >= cells || !g.walk[n] || dx != 0 && dy != 0 && !(g.walk[iy as usize * w + nx as usize] && g.walk[ny as usize * w + ix as usize]) {
                    continue;
                }
                let over = match (crosses(i, n), over) {
                    (0, o) => o,
                    (1, false) => true,
                    (-1, true) => false,
                    _ => continue,
                };
                let v = now + g.step * if dx != 0 && dy != 0 { 1.4142 } else { 1.0 };
                if dist.get(&(n, over)).is_none_or(|o| v + 0.001 < o.0) {
                    dist.insert((n, over), (v, (i, dist_key(over, crosses(i, n)))));
                    open.push(Reverse(((v * 1000.0) as u32, n, over)));
                }
            }
        }
        let Some((long, _)) = dist.get(&(start, true)).copied() else { continue };
        if best.as_ref().is_none_or(|b| long + 0.01 < b.0) {
            let (mut at, mut out) = ((start, true), Vec::new());
            while at != (start, false) {
                out.push(at.0);
                at = dist[&at].1;
            }
            best = Some((long, out));
        }
    }
    let squares = best?.1;
    let inside = g.centre(first);
    // Pull it tight, as long as it still goes around.
    let mut path: Vec<P> = squares.iter().map(|i| g.centre(*i)).collect();
    if turns(&path, inside) == 0 {
        return None;
    }
    let mut again = true;
    while again {
        again = false;
        let mut i = 0;
        while path.len() > 3 && i < path.len() {
            let n = path.len();
            if clear(g, path[(i + n - 1) % n], path[(i + 1) % n], &g.walk) {
                let cut = path.remove(i);
                if turns(&path, inside) == 0 {
                    path.insert(i, cut);
                } else {
                    again = true;
                    continue;
                }
            }
            i += 1;
        }
    }
    Some(path)
}

fn dist_key(over: bool, crossed: i32) -> bool {
    if crossed == 0 { over } else { !over }
}

pub fn length(path: &[P]) -> f32 {
    (0..path.len()).map(|i| far(path[i], path[(i + 1) % path.len()])).sum()
}

/// Everything on a floor that one can run around.
pub fn find(floor: &Floor) -> Vec<Ring> {
    let Some(plan) = &floor.plan else { return Vec::new() };
    let g = &plan.grid;
    let (w, cells) = (g.width, g.width * g.height);
    let mut done = vec![false; cells];
    let mut out: Vec<Ring> = Vec::new();
    for from in 0..cells {
        if g.walk[from] || done[from] {
            continue;
        }
        let (mut island, mut i, mut edge) = (vec![from], 0, false);
        done[from] = true;
        while i < island.len() {
            let (x, y) = (island[i] % w, island[i] / w);
            edge |= x == 0 || y == 0 || x == w - 1 || y == g.height - 1;
            for ny in y.saturating_sub(1)..=(y + 1).min(g.height - 1) {
                for nx in x.saturating_sub(1)..=(x + 1).min(w - 1) {
                    let n = ny * w + nx;
                    if !g.walk[n] && !done[n] {
                        done[n] = true;
                        island.push(n);
                    }
                }
            }
            i += 1;
        }
        // A chair leg is not worth running around.
        if edge || (island.len() as f32) * g.step * g.step < 0.3 {
            continue;
        }
        let Some(path) = around(g, &island) else { continue };
        let long = length(&path);
        if !(5.0..=45.0).contains(&long) {
            continue;
        }
        // What stands inside of the way round, which can be more than one thing.
        let within: Vec<_> = plan.shapes.iter().filter(|s| turns(&path, add(s.0[0], s.0[2], 0.5)) != 0).collect();
        let top = within.iter().map(|s| s.1).fold(0.0, f32::max);
        let wall = within.iter().any(|s| s.2);
        let mid = path.iter().fold([0.0; 2], |a, p| [a[0] + p[0] / path.len() as f32, a[1] + p[1] / path.len() as f32]);
        let room = floor.rooms.iter().min_by(|a, b| inside_by(a, mid).total_cmp(&inside_by(b, mid))).map(|r| r.label.clone()).unwrap_or_default();
        // Two islands close together share one way round.
        if out.iter().any(|o| (o.long - long).abs() < 0.3 && turns(&o.path, mid) != 0) {
            continue;
        }
        out.push(Ring { floor: floor.number, room, path, long, top, wall, plan: plan.clone() });
    }
    out
}

/// How far a room is from a point, 0 when the point is in it.
fn inside_by(r: &crate::level::Room, at: P) -> f32 {
    if r.outline.iter().any(|o| turns(o, at) != 0) { 0.0 } else { 0.1 + far(r.centre, at) }
}

pub fn all(view: &View) -> Vec<Ring> {
    let mut out: Vec<Ring> = view.floors.iter().flat_map(find).collect();
    // Furniture first, since nothing has to be opened there. Then the longest.
    out.sort_by(|a, b| a.wall.cmp(&b.wall).then(b.long.total_cmp(&a.long)));
    out
}

/// Longest hunt in the game without a cursed item, in seconds. Whoever gets this far has made it.
const HUNT: f32 = 60.0;
/// The lowest thing that hides your head from its eyes, which are at 1.5 m.
const EYES: f32 = 1.5;
/// How fast the ghost can change its speed or direction, in m/s for each second. Set on every map's ghost, and no code changes it.
/// It is why looping works: at a corner it has to slow down and swings wide, you do not.
pub const TURN: f32 = 5.0;
/// Seconds you need to see that it turned around, and to turn around too.
const REACT: f32 = 0.3;
/// Seconds of one step. The same for finding the best way and for showing it, so both end the same.
const STEP: f32 = 0.02;
/// Seconds of the way behind you that are drawn.
const TRAIL: f32 = 1.6;

/// What changes how fast a ghost is: name, state, electronics, how often it aged or things were touched.
pub fn cases(ghost: i32) -> Vec<(&'static str, usize, bool, usize)> {
    match ghost {
        id::RAIJU => vec![("electronics off", 0, false, 0), ("electronics on", 0, true, 0)],
        id::THAYE => vec![("young", 0, false, 0), ("half old", 0, false, 5), ("oldest", 0, false, 10)],
        id::DEILDEGAST => vec![("nothing touched", 0, false, 0), ("8 items touched", 0, false, 8), ("14 items touched", 0, false, 14)],
        _ => {
            let names = hunt::switches(ghost).0;
            if names.is_empty() { vec![("", 0, false, 0)] } else { names.iter().enumerate().map(|(i, n)| (*n, i, false, 0)).collect() }
        }
    }
}
fn usual(ghost: i32) -> usize {
    hunt::switches(ghost).1
}

/// How you run: metres to the ghost at which you start to sprint, and at which you start to walk.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Way {
    pub sprint: f32,
    pub walk: f32,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Move {
    Stand,
    Walk,
    Sprint,
}

/// One chase around a ring. Places are metres along it.
pub struct Chase {
    long: f32,
    you: f32,
    /// Where the ghost is and how it moves.
    at: P,
    going: P,
    /// The place on the way round closest to it.
    it: f32,
    /// Both a step ago, to draw what is between two steps.
    old: (f32, P),
    /// Which way round you go, and how long it has been the wrong one.
    dir: f32,
    wrong: f32,
    turned: usize,
    walked: f32,
    mind: Mind,
    way: Way,
    stamina: f32,
    tired: f32,
    breath: f32,
    running: bool,
    time: f32,
    caught: bool,
    /// Seconds it has been close enough for the slow kill, and the closest it ever got.
    close: f32,
    least: f32,
    ghost: i32,
    speed: f32,
    sees: bool,
    why: String,
    gap: f32,
    doing: Move,
    trail: Vec<(f32, f32)>,
    wake: Vec<(f32, P)>,
}

impl Chase {
    pub fn new(ring: &Ring, ghost: i32, case: usize, way: Way, start: f32) -> Self {
        let all = cases(ghost);
        let (_, state, electronics, count) = all[case.min(all.len() - 1)];
        // The Mimic runs like the ghost it copies. A plain one here.
        let ghost = if ghost == id::MIMIC { id::SPIRIT } else { ghost };
        let at = spot(&ring.path, start + ring.long / 2.0);
        Self {
            long: ring.long, you: start, at, going: [0.0; 2], it: start + ring.long / 2.0, old: (start, at), dir: 1.0, wrong: 0.0, turned: 0, walked: 0.0, mind: Mind::new(ghost, state, electronics, count), way, stamina: hunt::STAMINA, tired: 0.0, breath: 0.0,
            running: false, time: 0.0, caught: false, close: 0.0, least: f32::MAX, ghost, speed: 0.0, sees: false, why: String::new(), gap: ring.long / 2.0, doing: Move::Stand, trail: Vec::new(), wake: Vec::new(),
        }
    }
    /// What you do right now.
    fn word(&self) -> (&'static str, Color32) {
        match self.doing {
            _ if self.caught => ("CAUGHT", RED),
            _ if self.time >= HUNT => ("HUNT OVER, ALIVE", GREEN),
            Move::Sprint => ("SPRINT", GREEN),
            Move::Walk if self.tired > 0.0 => ("WALK, out of breath", AMBER),
            Move::Walk => ("WALK", Color32::from_rgb(90, 170, 240)),
            Move::Stand => ("WAIT", Color32::from_gray(145)),
        }
    }
    fn over(&self) -> bool {
        self.caught || self.time >= HUNT
    }
    fn tick(&mut self, ring: &Ring, see: &[bool]) {
        self.old = (self.you, self.at);
        if self.over() {
            return;
        }
        let dt = STEP;
        self.time += dt;
        let off;
        (self.it, off) = nearest(&ring.path, self.at);
        // How far it is to you if it goes the way you run, from behind.
        let behind = ((self.you - self.it) * self.dir).rem_euclid(self.long);
        let ahead = self.long - behind;
        // It takes the short way. When that is the one in front of you, you turn around.
        let chase = if behind <= ahead { self.dir } else { -self.dir };
        self.wrong = if ahead < behind { self.wrong + dt } else { 0.0 };
        if self.wrong > REACT {
            (self.dir, self.wrong) = (-self.dir, 0.0);
            self.turned += 1;
        }
        self.gap = behind.min(ahead) + off;
        let roomy = self.gap >= self.long / 2.0 - 0.3;
        if self.tired > 0.0 || self.gap >= self.long / 2.0 - 0.1 {
            self.running = false;
        } else if self.gap < self.way.sprint && self.stamina > 0.3 {
            self.running = true;
        }
        self.doing = if self.running { Move::Sprint } else if roomy || self.gap > self.way.walk { Move::Stand } else { Move::Walk };
        match self.doing {
            Move::Sprint => {
                self.stamina -= dt;
                self.breath = hunt::BREATH;
                if self.stamina <= 0.0 {
                    (self.stamina, self.tired, self.breath, self.running) = (0.0, hunt::TIRED, 0.0, false);
                }
            }
            _ if self.tired > 0.0 => {
                self.tired -= dt;
                if self.tired <= 0.0 {
                    self.stamina = hunt::STAMINA;
                }
            }
            _ if self.breath > 0.0 => self.breath -= dt,
            _ => self.stamina = (self.stamina + dt).min(hunt::STAMINA),
        }
        let pace = match self.doing {
            Move::Stand => None,
            Move::Walk => Some((0, hunt::WALK)),
            Move::Sprint => Some((2, hunt::SPRINT)),
        };
        let g = &ring.plan.grid;
        let (a, b) = (spot(&ring.path, self.you), self.at);
        let open = clear(g, a, b, see);
        let (speed, sees, knows, why) = self.mind.step(dt, a.into(), b.into(), open, self.gap, pace.map(|p| p.0));
        (self.speed, self.sees, self.why) = (speed, sees, why);
        self.you += self.dir * pace.map_or(0.0, |p| p.1) * dt;
        // It heads for the farthest corner it can walk to in a straight line, on the short way to you.
        let mut aim = spot(&ring.path, self.it + chase * 0.3);
        for c in corners(&ring.path, self.it, chase, behind.min(ahead)).into_iter().chain([a]) {
            if clear(g, b, c, &g.walk) {
                aim = c;
            } else {
                break;
            }
        }
        let l = far(b, aim).max(1e-4);
        let mut push = [(aim[0] - b[0]) / l * speed - self.going[0], (aim[1] - b[1]) / l * speed - self.going[1]];
        let hard = push[0].hypot(push[1]);
        if hard > TURN * dt {
            push = push.map(|v| v * TURN * dt / hard);
        }
        self.going = [self.going[0] + push[0], self.going[1] + push[1]];
        let to = [b[0] + self.going[0] * dt, b[1] + self.going[1] * dt];
        let free = |p: P| g.cell(p).is_some_and(|c| g.walk[c]);
        // Along a wall it slides.
        (self.at, self.going) = if free(to) {
            (to, self.going)
        } else if free([to[0], b[1]]) {
            ([to[0], b[1]], [self.going[0], 0.0])
        } else if free([b[0], to[1]]) {
            ([b[0], to[1]], [0.0, self.going[1]])
        } else {
            (b, [0.0; 2])
        };
        let near = far(a, self.at);
        self.least = self.least.min(near);
        self.close = if near < hunt::NEAR { self.close + dt } else { 0.0 };
        // It kills across a table too.
        self.caught = knows && (near < hunt::KILL || self.close > hunt::slow_kill(self.ghost));
        self.walked += far(b, self.at);
        self.wake.push((self.time, self.at));
        self.wake.retain(|t| self.time - t.0 < TRAIL);
        self.trail.push((self.time, self.you));
        self.trail.retain(|t| self.time - t.0 < TRAIL);
    }
}

/// The metres along the way round that are closest to a point, and how far off it is.
fn nearest(path: &[P], p: P) -> (f32, f32) {
    let (mut best, mut sum) = ((0.0, f32::MAX), 0.0);
    for i in 0..path.len() {
        let (a, b) = (path[i], path[(i + 1) % path.len()]);
        let l = far(a, b).max(1e-6);
        let t = (((p[0] - a[0]) * (b[0] - a[0]) + (p[1] - a[1]) * (b[1] - a[1])) / (l * l)).clamp(0.0, 1.0);
        let d = far(add(a, b, t), p);
        if d < best.1 {
            best = (sum + l * t, d);
        }
        sum += l;
    }
    best
}

/// The corners in the next metres one way round.
fn corners(path: &[P], from: f32, dir: f32, within: f32) -> Vec<P> {
    let long = length(path);
    let mut sum = 0.0;
    let mut out: Vec<(f32, P)> = Vec::new();
    for i in 0..path.len() {
        let ahead = ((sum - from) * dir).rem_euclid(long);
        if ahead < within && ahead > 0.01 {
            out.push((ahead, path[i]));
        }
        sum += far(path[i], path[(i + 1) % path.len()]);
    }
    out.sort_by(|a, b| a.0.total_cmp(&b.0));
    out.into_iter().map(|c| c.1).collect()
}

/// A place so many metres along the way round.
pub fn spot(path: &[P], at: f32) -> P {
    let mut left = at.rem_euclid(length(path));
    for i in 0..path.len() {
        let (a, b) = (path[i], path[(i + 1) % path.len()]);
        let l = far(a, b);
        if left <= l {
            return add(a, b, left / l.max(1e-6));
        }
        left -= l;
    }
    path[0]
}

/// Squares it can look over: free ones, and things lower than its eyes.
fn seeing(g: &Grid) -> Vec<bool> {
    g.open.iter().zip(&g.top).map(|(o, t)| *o || *t > 0.0 && *t < EYES).collect()
}

/// The best way to run of all that were tried, where it goes worst, and how many seconds it lasts from there.
#[derive(Clone, Copy)]
pub struct Best {
    pub way: Way,
    pub start: f32,
    pub time: f32,
    /// The closest it gets.
    pub least: f32,
}

pub fn best(ring: &Ring, ghost: i32, case: usize) -> Best {
    let see = seeing(&ring.plan.grid);
    let half = ring.long / 2.0;
    let mut top: Option<Best> = None;
    for walk in [99.0, 3.0] {
        for sprint in [0.0, 1.2, 1.7, 2.3, 3.0, 4.0, 5.5, 7.5, 99.0] {
            if sprint < 99.0 && sprint > half || walk < 99.0 && walk > half {
                continue;
            }
            let way = Way { sprint, walk };
            // From three places, and the worst one counts. Otherwise a lucky corner looks like a good plan.
            let mut worst: Option<Best> = None;
            for k in 0..3 {
                let start = ring.long * k as f32 / 3.0;
                let mut c = Chase::new(ring, ghost, case, way, start);
                while !c.over() {
                    c.tick(ring, &see);
                }
                if worst.is_none_or(|w| (c.time, c.least) < (w.time, w.least)) {
                    worst = Some(Best { way, start, time: c.time, least: c.least });
                }
                if top.zip(worst).is_some_and(|(t, w)| w.time < t.time - 0.3) {
                    break;
                }
            }
            let Some(w) = worst else { continue };
            // Two that last as long: the one that keeps it farther away.
            if top.is_none_or(|t| w.time > t.time + 0.3 || w.time > t.time - 0.3 && w.least > t.least + 0.05) {
                top = Some(w);
            }
        }
    }
    top.unwrap_or(Best { way: Way { sprint: 0.0, walk: 99.0 }, start: 0.0, time: 0.0, least: 0.0 })
}

/// All ghosts on one spot, for the console.
pub fn report(ring: &Ring, g: &Game) {
    for (id, name) in ghosts(g) {
        for (i, c) in cases(id).iter().enumerate() {
            let b = best(ring, id, i);
            println!("    {name:<12} {:<16} {:>4.0} s  sprint at {} m, walk at {} m, closest {:.2} m", c.0, b.time, b.way.sprint, b.way.walk, b.least);
        }
    }
}

type Times = HashMap<(i32, usize), Best>;

/// Shows the chase. One in the guide with all ghosts, one on the page of a ghost.
#[derive(Default)]
pub struct Looper {
    map: Option<usize>,
    rings: Option<Slot<Vec<Ring>>>,
    pick: usize,
    times: Option<(usize, Slot<Times>)>,
    ghost: i32,
    case: Option<usize>,
    chase: Option<Chase>,
    /// Seconds since it ended.
    rest: f32,
    clock: f64,
    /// Time that did not fill a whole step yet.
    late: f32,
}

/// Every ghost in the order of the game's own list.
fn ghosts(g: &Game) -> Vec<(i32, String)> {
    g.ghosts.iter().map(|x| (x.id, x.name.clone())).collect()
}

fn colour(t: f32) -> Color32 {
    if t >= HUNT { GREEN } else if t >= 30.0 { AMBER } else { RED }
}

impl Looper {
    /// What was found for this ghost, if this map was already worked out. Reading a map is too slow to do it for the overlay.
    pub fn known(&self, ghost: i32, map: usize) -> Option<String> {
        let (pick, Slot::Done(Ok(times))) = self.times.as_ref()? else { return None };
        let Some(Slot::Done(Ok(rings))) = &self.rings else { return None };
        let (ring, b) = (rings.get(*pick)?, times.get(&(ghost, usual(ghost)))?);
        (self.map == Some(map)).then(|| if b.time >= HUNT { format!("Loop {}: lasts a whole hunt", ring.room) } else { format!("Loop {}: about {:.0} s", ring.room, b.time) })
    }

    fn load(&mut self, ui: &Ui, g: &Game) {
        if self.map.is_none() {
            let named = |n: &str| g.maps.iter().position(|m| m.level.is_some_and(|l| g.data.join(format!("level{l}")).exists()) && !m.restricted && m.name.contains(n));
            self.map = named("Tanglewood").or_else(|| named("Willow")).or_else(|| named(""));
        }
        let Some(number) = self.map.and_then(|m| g.maps[m].level) else { return };
        if self.rings.is_none() {
            let (data, scripts) = (g.data.clone(), g.scripts.clone());
            self.rings = Some(Slot::start(ui.ctx(), move || {
                let views = crate::level::load(&data, number, &scripts).map_err(|e| e.to_string())?;
                Ok(views.first().map(all).unwrap_or_default())
            }));
        }
    }

    fn ring(&mut self) -> Option<Ring> {
        match self.rings.as_mut()?.poll()? {
            Ok(r) => r.get(self.pick).cloned(),
            Err(_) => None,
        }
    }

    /// Every ghost on the picked spot, worked out once.
    fn time(&mut self, ui: &Ui, g: &Game, ring: &Ring) {
        if self.times.as_ref().is_none_or(|t| t.0 != self.pick) {
            let (ring, all) = (ring.clone(), ghosts(g));
            self.times = Some((self.pick, Slot::start(ui.ctx(), move || {
                let jobs: Vec<(i32, usize)> = all.iter().flat_map(|x| (0..cases(x.0).len()).map(|c| (x.0, c))).collect();
                let n = std::thread::available_parallelism().map_or(2, |n| n.get()).saturating_sub(1).max(1);
                Ok(std::thread::scope(|s| {
                    let work: Vec<_> = (0..n).map(|k| {
                        let (jobs, ring) = (&jobs, &ring);
                        s.spawn(move || jobs.iter().skip(k).step_by(n).map(|j| (*j, best(ring, j.0, j.1))).collect::<Vec<_>>())
                    }).collect();
                    work.into_iter().flat_map(|w| w.join().unwrap_or_default()).collect()
                }))
            })));
            self.chase = None;
        }
    }

    fn choose(&mut self, ui: &mut Ui, g: &Game) {
        ui.horizontal_wrapped(|ui| {
            let mut map = self.map;
            egui::ComboBox::from_id_salt(ui.scope_id().with("loop map")).selected_text(map.map_or("no map", |m| g.maps[m].name.as_str())).show_ui(ui, |ui| {
                for (i, m) in g.maps.iter().enumerate().filter(|(_, m)| m.level.is_some() && !m.restricted) {
                    ui.selectable_value(&mut map, Some(i), &m.name);
                }
            });
            if map != self.map {
                *self = Self { map, ghost: self.ghost, case: self.case, ..Default::default() };
                self.load(ui, g);
            }
            if let Some(Some(Ok(rings))) = self.rings.as_mut().map(|r| r.poll()) {
                let mut pick = self.pick;
                let name = |i: usize| rings.get(i).map_or(String::new(), |r| {
                    let twin = rings.iter().filter(|o| o.room == r.room).count() > 1;
                    let nth = rings[..i].iter().filter(|o| o.room == r.room).count() + 1;
                    format!("{}{}, {:.0} m", r.room, if twin { format!(" {nth}") } else { String::new() }, r.long)
                });
                egui::ComboBox::from_id_salt(ui.scope_id().with("loop spot")).selected_text(name(pick)).height(420.0).show_ui(ui, |ui| {
                    for (i, r) in rings.iter().enumerate().take(40) {
                        ui.selectable_value(&mut pick, i, name(i)).on_hover_text(if r.wall { "Around a wall. Every door on the way has to be open" } else if r.top < EYES { "Low: it sees you over it the whole time" } else { "Tall: it loses sight of you behind it" });
                    }
                });
                self.pick = pick;
            }
        });
    }

    /// The page in the guide.
    pub fn page(&mut self, ui: &mut Ui, g: &Game) {
        self.load(ui, g);
        self.choose(ui, g);
        let wide = ui.available_width().min(1100.0);
        let size = Vec2::new(wide, (wide * 0.44).clamp(200.0, 430.0));
        let says = self.scene(ui, g, size);
        ui.label(RichText::new(says).strong().size(15.0));
        let times = self.times.as_mut().and_then(|t| match t.1.poll() {
            Some(Ok(t)) => Some(t.clone()),
            _ => None,
        });
        let Some(times) = times else { return };
        self.chips(ui, self.ghost);
        ui.add_space(4.0);
        ui.weak("Seconds until it gets you with the best running found. 60 is the longest hunt there is without a cursed item. On small maps like Tanglewood it is 30.");
        let all = ghosts(g);
        let mut picked = None;
        egui::Grid::new("loop ghosts").num_columns(6).spacing([6.0, 6.0]).show(ui, |ui| {
            let cols = ((wide / 176.0) as usize).max(2);
            for (n, (id, name)) in all.iter().enumerate() {
                let t = times.get(&(*id, usual(*id))).map_or(0.0, |t| t.time);
                let text = format!("{name}  {}", if t >= HUNT { "60+".to_owned() } else { format!("{t:.0}") });
                if ui.add_sized([168.0, 26.0], egui::Button::selectable(self.ghost == *id, RichText::new(text).color(colour(t)))).clicked() {
                    picked = Some(*id);
                }
                if n % cols == cols - 1 {
                    ui.end_row();
                }
            }
        });
        if let Some(id) = picked {
            (self.ghost, self.case, self.chase) = (id, None, None);
        }
    }

    fn chips(&mut self, ui: &mut Ui, ghost: i32) {
        let all = cases(ghost);
        if all.len() < 2 {
            return;
        }
        let now = self.case.unwrap_or(usual(ghost));
        ui.horizontal_wrapped(|ui| {
            for (i, c) in all.iter().enumerate() {
                if ui.selectable_label(now == i, c.0).clicked() {
                    (self.case, self.chase) = (Some(i), None);
                }
            }
        });
    }

    /// On the page of one ghost.
    pub fn small(&mut self, ui: &mut Ui, g: &Game, ghost: i32, size: Vec2) -> String {
        if self.ghost != ghost {
            (self.ghost, self.case, self.chase) = (ghost, None, None);
        }
        self.load(ui, g);
        self.choose(ui, g);
        let says = self.scene(ui, g, Vec2::new(size.x, size.x.min(480.0) * 0.6));
        self.chips(ui, ghost);
        says
    }

    fn scene(&mut self, ui: &mut Ui, g: &Game, size: Vec2) -> String {
        let (area, _) = ui.allocate_exact_size(size, Sense::hover());
        let p = ui.painter().with_clip_rect(area.intersect(ui.clip_rect()));
        p.rect_filled(area, 8.0, Color32::from_rgb(17, 18, 25));
        let wait = |text: &str| {
            p.text(area.center(), Align2::CENTER_CENTER, text, FontId::proportional(15.0), Color32::from_gray(150));
        };
        if self.map.is_none() {
            wait("No map files found");
            return String::new();
        }
        let failed = match self.rings.as_mut().and_then(|r| r.poll()) {
            Some(Err(e)) => Some(format!("Could not read the map: {e}")),
            Some(Ok(r)) if r.is_empty() => Some("Nothing to run around on this map".to_owned()),
            _ => None,
        };
        if let Some(e) = failed {
            wait(&e);
            return String::new();
        }
        let Some(ring) = self.ring() else {
            wait("Looking for things to run around...");
            return String::new();
        };
        self.time(ui, g, &ring);
        let case = self.case.unwrap_or(usual(self.ghost));
        let found = match self.times.as_mut().and_then(|t| t.1.poll()) {
            Some(Ok(t)) => t.get(&(self.ghost, case)).copied(),
            _ => None,
        };
        let Some(plan) = found else {
            wait("Running from all ghosts to find the best way...");
            return String::new();
        };
        let now = ui.input(|i| i.time);
        let dt = (now - self.clock).clamp(0.0, 0.25) as f32;
        self.clock = now;
        if self.chase.as_ref().is_some_and(Chase::over) {
            self.rest += dt;
            if self.rest > 2.2 {
                self.chase = None;
            }
        }
        if self.chase.is_none() {
            self.chase = Some(Chase::new(&ring, self.ghost, case, plan.way, plan.start));
            self.rest = 0.0;
        }
        let Some(c) = &mut self.chase else { return String::new() };
        let see = seeing(&ring.plan.grid);
        self.late += dt;
        while self.late >= STEP {
            self.late -= STEP;
            c.tick(&ring, &see);
        }
        draw(&p, area, &ring, c, self.ghost, now as f32, self.late / STEP);
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(8));
        verdict(self.ghost, &ring, plan)
    }
}

/// What to do, in one or two lines.
fn verdict(ghost: i32, ring: &Ring, Best { way, time: lasts, least, .. }: Best) -> String {
    let how = match way {
        Way { sprint: 0.0, .. } => "Just walk, no sprint needed".to_owned(),
        Way { sprint, .. } if sprint >= 99.0 => "Sprint as soon as it follows, until you are across from it again".to_owned(),
        Way { sprint, .. } => format!("Walk, and sprint when it is {sprint} m behind you"),
    };
    let how = if way.walk < 99.0 { format!("Stand still until it is {:.0} m away. {how}", way.walk) } else { how };
    let end = if lasts >= HUNT { format!("Lasts a whole hunt{}.", if least < 1.3 { ", but there is no room for a mistake" } else { "" }) } else { format!("Lasts about {lasts:.0} seconds, so use it to win time and leave.") };
    let own = match ghost {
        id::MIMIC => " It runs like the ghost it copies. This is a plain one.",
        id::BANSHEE => " It only hunts its target.",
        id::KORMOS => " It goes by sound: every step you take brings it here.",
        id::DEOGEN => " It always knows where you are, but nearly stops next to you.",
        id::RAIJU => " Put flashlights and tools away first.",
        id::JINN => " Turn the breaker off and it loses its fast chase.",
        _ => "",
    };
    let doors = if ring.wall { " Open the doors on the way first." } else { "" };
    format!("{how}. {end}{own}{doors}")
}

fn draw(p: &egui::Painter, area: Rect, ring: &Ring, c: &Chase, ghost: i32, t: f32, part: f32) {
    let ends = |k: usize| ring.path.iter().fold((f32::MAX, f32::MIN), |a, q| (a.0.min(q[k]), a.1.max(q[k])));
    let (x, y) = (ends(0), ends(1));
    // Longer than it is wide on the screen too.
    let turn = x.1 - x.0 < y.1 - y.0;
    // No room for numbers next to a small one.
    let side = if area.width() < 520.0 { 0.0 } else { 250.0f32.min(area.width() * 0.3) };
    let stage = Rect::from_min_max(area.min, area.max - Vec2::new(side, 0.0));
    let (w, h) = if turn { (y.1 - y.0, x.1 - x.0) } else { (x.1 - x.0, y.1 - y.0) };
    let m = (stage.width() / (w + 2.4)).min(stage.height() / (h + 2.2));
    let mid = [(x.0 + x.1) / 2.0, (y.0 + y.1) / 2.0];
    let put = |q: P| {
        let d = [q[0] - mid[0], q[1] - mid[1]];
        stage.center() + if turn { Vec2::new(d[1], d[0]) } else { Vec2::new(d[0], -d[1]) } * m
    };
    let q = p.with_clip_rect(p.clip_rect().intersect(stage));
    // The floor, with a line every metre.
    let line = Color32::from_rgb(25, 27, 36);
    let reach = (stage.width() / m) as i32 + 2;
    for i in -reach..=reach {
        let v = i as f32 * m;
        q.vline(stage.center().x + v, stage.y_range(), Stroke::new(1.0, line));
        q.hline(stage.x_range(), stage.center().y + v, Stroke::new(1.0, line));
    }
    for (corners, high, wall) in &ring.plan.shapes {
        let pts: Vec<Pos2> = corners.iter().map(|k| put(*k)).collect();
        if !Rect::from_points(&pts).intersects(stage) {
            continue;
        }
        let fill = if *wall { Color32::from_rgb(74, 80, 98) } else if *high >= EYES { Color32::from_rgb(104, 78, 62) } else { Color32::from_rgb(70, 58, 52) };
        // A short shadow, longer for tall things.
        let drop = Vec2::new(0.0, high.min(2.0) * 0.06 * m);
        q.add(Shape::convex_polygon(pts.iter().map(|a| *a + drop).collect(), Color32::from_black_alpha(90), Stroke::NONE));
        q.add(Shape::convex_polygon(pts, fill, Stroke::new(1.0, fill.gamma_multiply(1.5))));
    }
    // The way round. The dashes run the way you should.
    let dash = 0.5;
    let n = (ring.long / dash) as usize;
    let real = ring.long / n as f32;
    for i in 0..n {
        let at = i as f32 * real + (t * 0.8 * c.dir).rem_euclid(real);
        let ends = [put(spot(&ring.path, at)), put(spot(&ring.path, at + real * 0.5))];
        q.line_segment(ends, Stroke::new(2.0, Color32::from_rgb(90, 170, 240).gamma_multiply(0.35)));
    }
    let (you, it) = (put(spot(&ring.path, c.old.0 + (c.you - c.old.0) * part)), put(add(c.old.1, c.at, part)));
    let (blue, purple) = (Color32::from_rgb(90, 170, 240), Color32::from_rgb(200, 150, 255));
    // The gap between you, on the way it walks.
    let to = if ((c.you - c.it) * c.dir).rem_euclid(c.long) <= c.long / 2.0 { c.dir } else { -c.dir };
    let way = ((c.you - c.it) * to).rem_euclid(c.long);
    let skip = nearest(&ring.path, c.at).1.min(way * 0.5);
    let gap: Vec<Pos2> = [it].into_iter().chain((1..=40).map(|i| put(spot(&ring.path, c.it + to * (skip + (way - skip) * i as f32 / 40.0))))).collect();
    let near = far(spot(&ring.path, c.you), c.at);
    let hot = if near < hunt::NEAR { RED } else if c.gap < 3.0 { AMBER } else { purple };
    q.add(Shape::line(gap.clone(), Stroke::new(4.0, hot.gamma_multiply(0.55))));
    if c.sees {
        q.line_segment([it, you], Stroke::new(1.5, RED.gamma_multiply(0.6)));
    }
    for s in &c.trail {
        let age = (c.time - s.0) / TRAIL;
        q.circle_filled(put(spot(&ring.path, s.1)), (0.16 * (1.0 - age) * m).max(1.0), blue.gamma_multiply(0.25 * (1.0 - age)));
    }
    for s in &c.wake {
        let age = (c.time - s.0) / TRAIL;
        q.circle_filled(put(s.1), (0.18 * (1.0 - age) * m).max(1.0), purple.gamma_multiply(0.2 * (1.0 - age)));
    }
    let r = (0.27 * m).max(5.0);
    let pulse = (t * 5.0).sin() * 0.5 + 0.5;
    q.circle_filled(it, r * (1.7 + 0.25 * pulse), purple.gamma_multiply(0.14));
    // Where it kills at once, and where it kills after a moment.
    q.circle_filled(it, hunt::KILL * m, RED.gamma_multiply(0.10));
    q.circle_stroke(it, hunt::KILL * m, Stroke::new(1.5, RED.gamma_multiply(0.55)));
    q.circle_stroke(it, hunt::NEAR * m, Stroke::new(1.0, RED.gamma_multiply(if near < hunt::NEAR { 0.6 } else { 0.22 })));
    // The ghost blinks like in the game, its outline stays.
    if crate::haunt::seen(ghost, t) || c.caught {
        q.circle_filled(it, r * 1.1, purple);
    }
    q.circle_stroke(it, r * 1.1, Stroke::new(2.0, purple));
    if c.doing == Move::Sprint {
        q.circle_stroke(you, r * (1.25 + 0.3 * pulse), Stroke::new(2.0, GREEN));
    }
    q.circle_filled(you, r, if c.caught { RED } else { blue });
    q.text(you - Vec2::new(0.0, r + 9.0), Align2::CENTER_CENTER, "you", FontId::proportional(13.0), blue);
    let (word, colour) = c.word();
    p.text(stage.min + Vec2::new(12.0, 10.0), Align2::LEFT_TOP, word, FontId::proportional(if side > 0.0 { 22.0 } else { 17.0 }), colour);
    if side == 0.0 {
        p.text(stage.right_top() + Vec2::new(-10.0, 12.0), Align2::RIGHT_TOP, format!("{:.0} s", c.time), FontId::proportional(14.0), Color32::from_gray(200));
        let bar = Rect::from_min_size(stage.left_bottom() + Vec2::new(12.0, -12.0), Vec2::new(90.0, 5.0));
        p.rect_filled(bar, 2.0, LINE);
        let (part, tint) = if c.tired > 0.0 { (1.0 - c.tired / hunt::TIRED, RED) } else { (c.stamina / hunt::STAMINA, GREEN) };
        p.rect_filled(Rect::from_min_size(bar.min, Vec2::new(90.0 * part.clamp(0.0, 1.0), 5.0)), 2.0, tint);
        return;
    }
    // The panel.
    let left = area.max.x - side + 14.0;
    let wide = side - 28.0;
    let white = Color32::from_gray(225);
    let dim = Color32::from_gray(145);
    let mut y = area.min.y + 20.0;
    let row = (area.height() / 5.4).clamp(30.0, 58.0);
    let mut bar = |name: &str, value: String, part: f32, colour: Color32| {
        p.text(egui::pos2(left, y), Align2::LEFT_CENTER, name, FontId::proportional(13.0), dim);
        p.text(egui::pos2(left + wide, y), Align2::RIGHT_CENTER, value, FontId::proportional(15.0), white);
        let r = Rect::from_min_size(egui::pos2(left, y + 11.0), Vec2::new(wide, 6.0));
        p.rect_filled(r, 3.0, LINE.gamma_multiply(0.5));
        p.rect_filled(Rect::from_min_size(r.min, Vec2::new(wide * part.clamp(0.0, 1.0), 6.0)), 3.0, colour);
        y += row;
    };
    // What it really does, next to what it wants. Corners take the difference.
    let real = c.going[0].hypot(c.going[1]);
    bar("ghost", format!("{real:.1} of {:.1} m/s", c.speed), real / 3.0, purple);
    let own = match c.doing { Move::Stand => 0.0, Move::Walk => hunt::WALK, Move::Sprint => hunt::SPRINT };
    bar("you", format!("{own:.1} m/s"), own / 3.0, blue);
    if c.tired > 0.0 {
        bar("out of breath", format!("{:.0} s", c.tired.ceil()), 1.0 - c.tired / hunt::TIRED, RED);
    } else {
        bar("sprint", format!("{:.1} s", c.stamina), c.stamina / hunt::STAMINA, GREEN);
    }
    bar("gap", format!("{:.1} m", c.gap), c.gap / (c.long / 2.0), hot);
    bar("hunt", format!("{:.0} s", c.time), c.time / HUNT, Color32::from_gray(170));
    if stage.height() > 180.0 {
        p.text(stage.left_bottom() + Vec2::new(12.0, -10.0), Align2::LEFT_BOTTOM, &c.why, FontId::proportional(13.0), purple);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A room of 9 by 7 m with a counter in it.
    fn floor(counter: [f32; 4], high: f32) -> Floor {
        let (step, width, height) = (0.2, 45, 35);
        let n = width * height;
        let mut g = Grid { origin: [0.0; 2], step, width, height, room: vec![1; n], part: vec![1; n], walk: vec![true; n], open: vec![true; n], top: vec![0.0; n], hard: vec![false; n] };
        for i in 0..n {
            let p = g.centre(i);
            let over = |slack: f32| p[0] > counter[0] - slack && p[0] < counter[2] + slack && p[1] > counter[1] - slack && p[1] < counter[3] + slack;
            g.walk[i] = !over(0.15) && p[0] > 0.3 && p[1] > 0.3 && p[0] < 8.7 && p[1] < 6.7;
            if over(0.0) {
                (g.top[i], g.open[i]) = (high, high < 1.1);
            }
        }
        let [a, b, c, d] = counter;
        let shapes = vec![([[a, b], [c, b], [c, d], [a, d]], high, false)];
        Floor { number: 1, sprite: (String::new(), 0), markers: Vec::new(), rooms: Vec::new(), pairs: Vec::new(), metres: [[0.0; 2]; 3], plan: Some(Arc::new(Plan { grid: g, shapes })) }
    }
    fn counter() -> Ring {
        find(&floor([3.0, 2.8, 6.0, 4.2], 0.9)).remove(0)
    }

    #[test]
    fn finds_the_way_around_a_counter() {
        let all = find(&floor([3.0, 2.8, 6.0, 4.2], 0.9));
        assert_eq!(all.len(), 1);
        let r = &all[0];
        // 3 by 1.4 m, with room for a body around it, in squares of 20 cm.
        assert!((9.6..11.6).contains(&r.long), "{}", r.long);
        assert!(r.top == 0.9 && !r.wall);
        assert!((0..100).all(|i| r.plan.grid.cell(spot(&r.path, r.long * i as f32 / 100.0)).is_some_and(|c| r.plan.grid.walk[c])));
        // Against the wall there is no way around.
        assert!(find(&floor([0.0, 2.8, 3.0, 4.2], 0.9)).is_empty());
    }

    #[test]
    fn a_ghost_that_turns_on_the_spot_would_win() {
        // The ghost gets less out of its speed the more often it has to turn.
        let r = counter();
        let see = seeing(&r.plan.grid);
        let mut c = Chase::new(&r, id::REVENANT, 0, Way { sprint: 1.7, walk: 99.0 }, 0.0);
        let (mut sum, mut n) = (0.0, 0);
        while !c.over() {
            c.tick(&r, &see);
            if c.time > 2.0 {
                sum += c.going[0].hypot(c.going[1]) / c.speed;
                n += 1;
            }
            assert!(r.plan.grid.cell(c.at).is_some_and(|i| r.plan.grid.walk[i]), "in the counter");
        }
        assert!(n > 50 && (0.4..0.98).contains(&(sum / n as f32)), "{}", sum / n as f32);
    }

    #[test]
    fn slower_ghosts_are_easier() {
        let r = counter();
        assert!(best(&r, id::REVENANT, 0).time <= best(&r, id::SPIRIT, 0).time);
        assert_eq!(best(&r, id::DEOGEN, 0).time.round(), HUNT);
        assert_eq!(best(&r, id::THAYE, 2).time.round(), HUNT);
    }

    #[test]
    fn it_kills_across_something_narrow() {
        // 0.5 m thick: never more than 1.1 m apart when you are side by side.
        let thin = find(&floor([3.0, 3.2, 4.6, 3.7], 0.9)).remove(0);
        assert!(best(&thin, id::SPIRIT, 0).time < best(&counter(), id::SPIRIT, 0).time);
    }

    #[test]
    fn what_is_shown_is_what_was_worked_out() {
        let r = counter();
        let b = best(&r, id::SPIRIT, 0);
        let see = seeing(&r.plan.grid);
        let mut c = Chase::new(&r, id::SPIRIT, 0, b.way, b.start);
        while !c.over() {
            c.tick(&r, &see);
        }
        assert_eq!(c.time, b.time);
    }
}
