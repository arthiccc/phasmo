//! Finds where to put equipment in a room: the spot from which it covers the most floor the ghost can stand on.
//! Everything here is flat, in metres, on the world's x and z axes.

pub type P = [f32; 2];

/// Range in metres and half of the viewing angle in degrees, for tiers 1 to 3. 180 means all around.
pub const DOTS: [(f32, f32); 3] = [(7.5, 30.0), (2.4, 180.0), (7.0, 54.0)];
pub const CAMERA: (f32, f32) = (5.0, 40.0);
/// Crucifix, Spirit Box and incense all reach this far.
pub const CRUCIFIX: [f32; 3] = [3.0, 4.0, 5.0];
/// How far the ghost reaches for things to touch.
pub const TOUCH: f32 = 1.5;

/// The game's wander rules: steps of up to 3 m, and D.O.T.S walks of up to 4 s at 1.7 m/s
/// to a random spot of the favourite room that is at least 2 m away.
const WANDER: f32 = 3.0;
const SPEED: f32 = 1.7;
const WALK: f32 = 4.0 * SPEED;
const AWAY: f32 = 2.0;
/// Walks that are simulated for each room.
// 160 imaginary ghosts die for every room u click. respect them
const WALKS: usize = 160;
/// Half the height of a ghost's body. The sensors want to see at least half of it.
// yes i measured the ghost. no he did not consent
const BODY: f32 = 0.9;
/// Tier 3 swings its light this many degrees to both sides of straight out, in 5 s, and waits 0.5 s at each end.
const SWING: f32 = 45.0;
const SWING_TIME: f32 = 5.0;
const SWING_WAIT: f32 = 0.5;
/// Both rooms have to be caught at least this often to count as covering two at once.
const BOTH: f32 = 0.5;
/// Metres of a walk a device has to cover to count.
const SEEN: f32 = 0.75;

/// One storey of the building, cut into squares.
#[derive(Debug)]
pub struct Grid {
    pub origin: P,
    pub step: f32,
    pub width: usize,
    pub height: usize,
    /// Room of a square, from 1. 0 is outside of all rooms, such as a doorway.
    pub room: Vec<u16>,
    /// Which separate part of the room a square belongs to, from 1.
    pub part: Vec<u8>,
    /// The ghost can stand here.
    pub walk: Vec<bool>,
    /// Nothing blocks the view at chest height here.
    pub open: Vec<bool>,
    /// How high things on the floor reach, in metres. Matters for light that comes from the floor.
    pub top: Vec<f32>,
    /// Something solid at chest height that equipment can hang on. Windows are not.
    pub hard: Vec<bool>,
}

pub struct Area {
    /// The boxes the game picks random points from: corner and two sides.
    pub boxes: Vec<[P; 3]>,
    /// Directions that point into the room from its walls.
    pub sides: Vec<P>,
    pub parts: u8,
}

#[derive(Clone, Debug)]
pub struct Pick {
    pub at: P,
    /// Direction it faces, if it has one. For tier 3 on the floor, the direction of its long side.
    pub dir: Option<P>,
    /// How often it catches the ghost, 0 to 1. For a second device, both together.
    pub share: f32,
    /// Outline of what it covers.
    pub shape: Vec<P>,
}

#[derive(Clone, Debug, Default)]
pub struct Picks {
    /// By tier. Tier 3 is on a wall and has a second one that catches what the first misses.
    pub dots: [Vec<Pick>; 3],
    /// The same for tier 3 lying on the floor.
    pub dots_floor: Vec<Pick>,
    pub camera: Vec<Pick>,
    pub book: Vec<Pick>,
    pub crucifix: [Vec<Pick>; 3],
}

/// One spot that works for two rooms.
#[derive(Clone, Debug)]
pub struct Shared {
    pub tool: Tool,
    /// Index of the room and how often it is caught there. The better one first.
    pub rooms: [(usize, f32); 2],
    pub pick: Pick,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tool {
    /// Tier from 0.
    Dots(usize),
    DotsFloor,
    Camera,
    Crucifix(usize),
}

impl Tool {
    const ALL: [Self; 8] = [
        Self::Dots(0), Self::Dots(1), Self::Dots(2), Self::DotsFloor, Self::Camera, Self::Crucifix(0), Self::Crucifix(1), Self::Crucifix(2),
    ];
    /// Range and half angle.
    fn reach(self) -> (f32, f32) {
        match self {
            Self::Dots(t) => DOTS[t],
            Self::DotsFloor => DOTS[2],
            // Watching works further than the 5 m the camera needs to record something.
            Self::Camera => (12.0, CAMERA.1),
            Self::Crucifix(t) => (CRUCIFIX[t], 180.0),
        }
    }
    /// Tier 1 and 2 only work well standing on something, tier 3 can also hang on a wall.
    fn low(self) -> bool {
        matches!(self, Self::Dots(0 | 1) | Self::DotsFloor)
    }
    /// How far it reaches over the floor at an angle from `dir`, over a whole swing.
    fn far(self, angle: f32) -> f32 {
        let (range, half) = self.reach();
        let flat = (range * range - BODY * BODY).sqrt();
        match self {
            Self::Dots(1) => flat,
            Self::Dots(2) => if angle.abs() <= std::f32::consts::FRAC_PI_2 { range } else { 0.0 },
            Self::DotsFloor => {
                // Along the long side the light is only as wide as its height angle allows.
                let (along, across) = (angle.cos().powi(2), angle.sin().powi(2));
                let k = half.to_radians().tan().powi(2);
                if along <= k * across { flat } else { (k * BODY * BODY / (along - k * across)).sqrt().min(flat) }
            }
            _ => if half >= 180.0 || angle.abs() <= half.to_radians() { range } else { 0.0 },
        }
    }
    /// Whether it lights something `d` metres away while a tier 3 light is turned by `swing` radians.
    fn lights(self, d: P, dir: P, swing: f32) -> bool {
        let (range, half) = self.reach();
        let half = half.to_radians();
        let along = d[0] * dir[0] + d[1] * dir[1];
        let across = d[0] * dir[1] - d[1] * dir[0];
        let l = len(d);
        match self {
            Self::Dots(1) => l * l + BODY * BODY <= range * range,
            Self::Dots(2) => l <= range && along >= 0.0 && (across.atan2(along) - swing).abs() <= half,
            Self::DotsFloor => l * l + BODY * BODY <= range * range
                && (across.atan2(BODY) - swing).abs() <= half && along.abs() <= half.tan() * across.hypot(BODY),
            _ => l <= range && (half >= std::f32::consts::PI || along >= l * half.cos()),
        }
    }
}

/// Where a tier 3 light points after `t` seconds, in radians from straight out.
// weeeeeee
fn swing(t: f32) -> f32 {
    let t = t.rem_euclid(2.0 * (SWING_TIME + SWING_WAIT));
    let one = |t: f32| ((t - SWING_WAIT).max(0.0) / SWING_TIME * 2.0 - 1.0) * SWING.to_radians();
    if t < SWING_TIME + SWING_WAIT { one(t) } else { -one(t - SWING_TIME - SWING_WAIT) }
}

fn sub(a: P, b: P) -> P {
    [a[0] - b[0], a[1] - b[1]]
}
fn len(a: P) -> f32 {
    a[0].hypot(a[1])
}

/// Same numbers on every run, so the spots do not jump around.
struct Dice(u64);

impl Dice {
    fn roll(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 40) as f32 / (1u64 << 24) as f32
    }
    fn below(&mut self, n: usize) -> usize {
        ((self.roll() * n as f32) as usize).min(n - 1)
    }
}

impl Grid {
    pub fn centre(&self, i: usize) -> P {
        [self.origin[0] + ((i % self.width) as f32 + 0.5) * self.step, self.origin[1] + ((i / self.width) as f32 + 0.5) * self.step]
    }
    pub fn cell(&self, p: P) -> Option<usize> {
        let x = ((p[0] - self.origin[0]) / self.step).floor();
        let y = ((p[1] - self.origin[1]) / self.step).floor();
        (x >= 0.0 && y >= 0.0 && x < self.width as f32 && y < self.height as f32).then(|| y as usize * self.width + x as usize)
    }
    fn is_open(&self, p: P) -> bool {
        self.cell(p).is_some_and(|i| self.open[i])
    }
    /// Marks every square where a ghost can be seen from a place, in all directions.
    fn look(&self, at: P, range: f32, low: bool, desk: &mut Desk) {
        desk.sight += 1;
        desk.seen.clear();
        let rays = (range * 72.0).max(200.0) as usize;
        for k in 0..rays {
            let (s, c) = (k as f32 / rays as f32 * std::f32::consts::TAU).sin_cos();
            self.ray(at, [c, s], range, low, |i| if desk.mark[i] != desk.sight {
                desk.mark[i] = desk.sight;
                desk.seen.push(i);
            });
        }
    }
    /// Follows a line of sight and calls `hit` for each square where a ghost would be seen. Returns how far it got.
    fn ray(&self, at: P, dir: P, range: f32, low: bool, mut hit: impl FnMut(usize)) -> f32 {
        let step = self.step * 0.7;
        let (mut r, mut steep, mut far) = (0.0, 0.0f32, 0.0);
        while r <= range {
            let Some(i) = self.cell([at[0] + dir[0] * r, at[1] + dir[1] * r]) else { break };
            if !self.open[i] && r > self.step {
                break;
            }
            // From the floor, things close by hide more than the same things further away.
            if !low || r <= self.step || BODY / r >= steep {
                hit(i);
                far = r;
            }
            if low && r > self.step {
                steep = steep.max(self.top[i] / r);
            }
            r += step;
        }
        far
    }
    /// Closest square the ghost can stand on, within `reach` metres.
    fn stand(&self, p: P, reach: f32) -> Option<usize> {
        let n = (reach / self.step).ceil() as i32;
        let (cx, cy) = (((p[0] - self.origin[0]) / self.step).floor() as i32, ((p[1] - self.origin[1]) / self.step).floor() as i32);
        let mut best = None;
        for y in (cy - n).max(0)..=(cy + n).min(self.height as i32 - 1) {
            for x in (cx - n).max(0)..=(cx + n).min(self.width as i32 - 1) {
                let i = y as usize * self.width + x as usize;
                let d = len(sub(self.centre(i), p));
                if self.walk[i] && d <= reach && best.is_none_or(|b: (f32, usize)| d < b.0) {
                    best = Some((d, i));
                }
            }
        }
        best.map(|b| b.1)
    }
    /// Shortest way between two squares, as squares.
    fn path(&self, from: usize, to: usize, desk: &mut Desk) -> Option<Vec<usize>> {
        desk.round += 1;
        let mut queue = std::collections::VecDeque::from([from]);
        desk.back[from] = (desk.round, from as u32);
        let mut tried = 0;
        while let Some(i) = queue.pop_front() {
            tried += 1;
            // Both ends are in the same room, so a very long way round means there is none.
            if tried > 20_000 {
                return None;
            }
            if i == to {
                let mut out = vec![to];
                while out[out.len() - 1] != from {
                    out.push(desk.back[out[out.len() - 1]].1 as usize);
                }
                out.reverse();
                return Some(out);
            }
            let (x, y) = ((i % self.width) as i32, (i / self.width) as i32);
            for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)] {
                let (nx, ny) = (x + dx, y + dy);
                if nx < 0 || ny < 0 || nx >= self.width as i32 || ny >= self.height as i32 {
                    continue;
                }
                let n = ny as usize * self.width + nx as usize;
                if self.walk[n] && desk.back[n].0 != desk.round {
                    desk.back[n] = (desk.round, i as u32);
                    queue.push_back(n);
                }
            }
        }
        None
    }
    fn line(&self, from: usize, to: usize) -> Vec<usize> {
        let (a, b) = (self.centre(from), self.centre(to));
        let n = (len(sub(b, a)) / self.step).ceil().max(1.0) as usize;
        (0..=n).filter_map(|i| {
            let t = i as f32 / n as f32;
            self.cell([a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t])
        }).collect()
    }
    /// The outline of what a device covers, walls and tall things included.
    fn view(&self, at: P, dir: P, tool: Tool) -> Vec<P> {
        let round = tool.reach().1 >= 180.0 || tool == Tool::DotsFloor;
        let half = if round { std::f32::consts::PI } else if tool == Tool::Dots(2) { std::f32::consts::FRAC_PI_2 } else { tool.reach().1.to_radians() };
        let mid = dir[1].atan2(dir[0]);
        let mut out = if round { Vec::new() } else { vec![at] };
        for i in 0..=80 {
            let a = (i as f32 / 40.0 - 1.0) * half;
            let (s, c) = (mid + a).sin_cos();
            let r = self.ray(at, [c, s], tool.far(a), tool.low(), |_| {});
            out.push([at[0] + c * r, at[1] + s * r]);
        }
        out
    }
}

/// Memory that is reused, so nothing big is allocated in the loops.
struct Desk {
    round: u32,
    back: Vec<(u32, u32)>,
    sight: u32,
    mark: Vec<u32>,
    seen: Vec<usize>,
    /// Squares counted for each walk, and which walks have any.
    count: Vec<u16>,
    used: Vec<u32>,
}

impl Desk {
    fn new(cells: usize) -> Self {
        Self { round: 0, back: vec![(0, 0); cells], sight: 0, mark: vec![0; cells], seen: Vec::new(), count: Vec::new(), used: Vec::new() }
    }
}

/// What the ghost does when this is its favourite room.
#[derive(Default)]
struct Life {
    /// Squares it passes on each D.O.T.S walk, and where a tier 3 light points at that moment.
    walks: Vec<Vec<(usize, f32)>>,
    /// Where it stands between walks.
    stands: Vec<P>,
}

fn live(g: &Grid, areas: &[[P; 3]], desk: &mut Desk) -> Life {
    let mut life = Life::default();
    if areas.is_empty() {
        return life;
    }
    let mut dice = Dice(0x9E37_79B9_7F4A_7C15);
    // Every box has the same chance, however small it is.
    let spot = |dice: &mut Dice| -> Option<usize> {
        let [o, a, b] = areas[dice.below(areas.len())];
        let (u, v) = (dice.roll(), dice.roll());
        g.stand([o[0] + a[0] * u + b[0] * v, o[1] + a[1] * u + b[1] * v], 1.5)
    };
    for _ in 0..WALKS * 3 {
        if life.walks.len() >= WALKS {
            break;
        }
        let Some(mut at) = spot(&mut dice) else { continue };
        // It comes back to the room, then takes a few small steps, also into hallways.
        for _ in 0..dice.below(4) {
            let v = loop {
                let v = [0; 3].map(|_| dice.roll() * 2.0 - 1.0);
                if v.iter().map(|x| x * x).sum::<f32>() <= 1.0 {
                    break v;
                }
            };
            let from = g.centre(at);
            at = g.stand([from[0] + v[0] * WANDER, from[1] + v[2] * WANDER], 1.5).unwrap_or(at);
        }
        life.stands.push(g.centre(at));
        // The first of five random points that is far enough, or else the farthest.
        let mut goal: Option<(f32, usize)> = None;
        for _ in 0..5 {
            if let Some(i) = spot(&mut dice) {
                let d = len(sub(g.centre(i), g.centre(at)));
                if goal.is_none_or(|b| d > b.0) {
                    goal = Some((d, i));
                }
                if d >= AWAY {
                    break;
                }
            }
        }
        let Some(goal) = goal else { continue };
        // Openings the grid does not know about: assume the straight way.
        let way = g.path(at, goal.1, desk).unwrap_or_else(|| g.line(at, goal.1));
        let mut done = 0.0;
        let mut walk = Vec::new();
        // The light is somewhere in its swing when the walk starts. This spreads the walks evenly over it.
        let start = life.walks.len() as f32 * 0.618_034 * 11.0;
        for (n, i) in way.iter().enumerate() {
            if n > 0 {
                done += len(sub(g.centre(*i), g.centre(way[n - 1])));
            }
            if done > WALK {
                break;
            }
            walk.push((*i, swing(start + done / SPEED)));
        }
        life.walks.push(walk);
    }
    life
}

fn circle(at: P, r: f32) -> Vec<P> {
    (0..48).map(|i| (i as f32 / 48.0 * std::f32::consts::TAU).sin_cos()).map(|(s, c)| [at[0] + c * r, at[1] + s * r]).collect()
}

/// Every nth item, so that at most `most` are tried.
fn thin<T: Copy>(all: Vec<T>, most: usize) -> Vec<T> {
    let n = all.len().div_ceil(most).max(1);
    all.into_iter().step_by(n).collect()
}

/// A place to try.
#[derive(Clone, Copy)]
struct Spot {
    tool: Tool,
    at: P,
    dir: P,
    /// Room (0 for a doorway) and part it is in.
    room: usize,
    part: u8,
    /// Metres from here back to the wall it hangs on.
    back: f32,
}

type Hits = Vec<(u16, Vec<u16>)>;

/// Everything on one storey that does not change while spots are tried.
struct World<'a> {
    g: &'a Grid,
    lives: &'a [Life],
    /// Walks through each square: room * WALKS + number of the walk, and where a tier 3 light points then.
    through: Vec<Vec<(u32, f32)>>,
    /// Squares a walk needs to have covered.
    need: usize,
}

impl World<'_> {
    /// Which walks of which rooms a spot catches. `look` has to have run for its place.
    fn caught(&self, s: &Spot, desk: &mut Desk) -> Hits {
        desk.count.resize(self.lives.len() * WALKS, 0);
        let swings = matches!(s.tool, Tool::Dots(2) | Tool::DotsFloor);
        for i in &desk.seen {
            let all = &self.through[*i];
            if all.is_empty() {
                continue;
            }
            let d = sub(self.g.centre(*i), s.at);
            if !swings && !s.tool.lights(d, s.dir, 0.0) {
                continue;
            }
            for (w, angle) in all {
                if !swings || s.tool.lights(d, s.dir, *angle) {
                    let n = &mut desk.count[*w as usize];
                    if *n == 0 {
                        desk.used.push(*w);
                    }
                    *n += 1;
                }
            }
        }
        desk.used.sort_unstable();
        let mut out: Hits = Vec::new();
        for w in desk.used.drain(..) {
            let n = std::mem::take(&mut desk.count[w as usize]) as usize;
            let (room, walk) = (w as usize / WALKS, w as usize % WALKS);
            if n >= self.need.min(self.lives[room].walks[walk].len()) {
                match out.last_mut() {
                    Some(o) if o.0 as usize == room => o.1.push(walk as u16),
                    _ => out.push((room as u16, vec![walk as u16])),
                }
            }
        }
        out
    }
    /// How often a spot gets the ghost of each room.
    fn shares(&self, s: &Spot, desk: &mut Desk) -> Vec<(usize, f32)> {
        if let Tool::Crucifix(t) = s.tool {
            // Only the distance counts, not the walls.
            return self.lives.iter().enumerate().filter(|(_, l)| !l.stands.is_empty()).map(|(r, l)| {
                (r, l.stands.iter().filter(|p| len(sub(**p, s.at)) <= CRUCIFIX[t]).count() as f32 / l.stands.len() as f32)
            }).filter(|x| x.1 > 0.0).collect();
        }
        self.caught(s, desk).into_iter().map(|(r, w)| (r as usize, w.len() as f32 / self.lives[r as usize].walks.len() as f32)).collect()
    }
    fn pick(&self, s: &Spot, share: f32) -> Pick {
        let (range, half) = s.tool.reach();
        let shape = if matches!(s.tool, Tool::Crucifix(_)) { circle(s.at, range) } else { self.g.view(s.at, s.dir, s.tool) };
        Pick { at: [s.at[0] - s.dir[0] * s.back, s.at[1] - s.dir[1] * s.back], dir: (half < 180.0).then_some(s.dir), share, shape }
    }
}

/// Splits work over all processor cores and keeps the order.
fn spread<T: Sync, R: Send>(all: &[T], cells: usize, work: impl Fn(&T, &mut Desk) -> R + Sync) -> Vec<R> {
    let next = std::sync::atomic::AtomicUsize::new(0);
    let done = std::sync::Mutex::new(Vec::with_capacity(all.len()));
    std::thread::scope(|scope| {
        for _ in 0..std::thread::available_parallelism().map_or(2, |n| n.get()).min(all.len()) {
            scope.spawn(|| {
                let mut desk = Desk::new(cells);
                loop {
                    let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    let Some(x) = all.get(i) else { return };
                    let r = work(x, &mut desk);
                    done.lock().unwrap_or_else(|e| e.into_inner()).push((i, r));
                }
            });
        }
    });
    let mut done = done.into_inner().unwrap_or_else(|e| e.into_inner());
    done.sort_by_key(|d| d.0);
    done.into_iter().map(|d| d.1).collect()
}

/// How far behind a place its wall is, if there is one. Rooms can end a little before their walls.
fn hung(g: &Grid, at: P, dir: P) -> Option<f32> {
    let side = [-dir[1] * 0.2, dir[0] * 0.2];
    (1..=8).map(|k| k as f32 * 0.08).find(|r| [-1.0, 0.0, 1.0].iter().all(|w| {
        // As wide as the device, so it does not hang half over an edge.
        g.cell([at[0] - dir[0] * r + side[0] * w, at[1] - dir[1] * r + side[1] * w]).is_some_and(|i| g.hard[i])
    }))
}

/// All places worth trying, grouped by position.
fn spots(g: &Grid, areas: &[Area], doors: &[P]) -> Vec<Vec<Spot>> {
    let clear = |p: P, far: f32| doors.iter().all(|d| len(sub(*d, p)) > far);
    // A tiny room may only have places near its door.
    let away = |all: Vec<(P, P)>| [0.9, 0.5, 0.0].into_iter().map(|far| all.iter().copied().filter(|s| clear(s.0, far)).collect::<Vec<_>>())
        .find(|left| !left.is_empty()).unwrap_or_default();
    let edge = |p: P| (0..8).any(|k| {
        let (s, c) = (k as f32 * std::f32::consts::FRAC_PI_4).sin_cos();
        !g.is_open([p[0] + c * 0.7, p[1] + s * 0.7])
    });
    let turns: Vec<P> = (0..24).map(|k| (k as f32 * std::f32::consts::TAU / 24.0).sin_cos()).map(|(s, c)| [c, s]).collect();
    let mut squares: std::collections::HashMap<(usize, u8), Vec<usize>> = std::collections::HashMap::new();
    for i in 0..g.room.len() {
        // Doorways are kept together as room 0.
        if g.walk[i] || (g.room[i] > 0 && g.open[i]) {
            squares.entry((g.room[i] as usize, g.part[i])).or_default().push(i);
        }
    }
    let mut out = Vec::new();
    for ((room, part), all) in squares {
        let floor: Vec<P> = all.iter().filter(|i| g.walk[**i]).map(|i| g.centre(*i)).collect();
        let big = (all.len() as f32 * g.step * g.step / 20.0).sqrt().clamp(1.0, 2.0);
        for at in thin(floor.clone(), (80.0 * big) as usize) {
            out.push([Tool::Crucifix(0), Tool::Crucifix(1), Tool::Crucifix(2)].map(|tool| Spot { tool, at, dir: [1.0, 0.0], room, part, back: 0.0 }).to_vec());
            // The long side of a tier 3 can point anywhere, and both ways are the same.
            out.push(std::iter::once((Tool::Dots(1), turns[0])).chain(turns[..12].iter().step_by(2).map(|d| (Tool::DotsFloor, *d)))
                .map(|(tool, dir)| Spot { tool, at, dir, room, part, back: 0.0 }).collect());
        }
        if room == 0 {
            continue;
        }
        let stand = away(floor.into_iter().filter(|p| edge(*p)).map(|p| (p, [1.0, 0.0])).collect());
        for (at, _) in thin(stand, (45.0 * big) as usize) {
            for tool in [Tool::Dots(0), Tool::Camera] {
                out.push(turns.iter().map(|dir| Spot { tool, at, dir: *dir, room, part, back: 0.0 }).collect());
            }
        }
        let mut wall = Vec::new();
        for at in all.iter().filter(|i| g.open[**i]).map(|i| g.centre(*i)) {
            for dir in &areas[room - 1].sides {
                // The first square behind it that light does not get through has to belong to a wall, not to a window.
                let behind = |r: f32| [at[0] - dir[0] * r, at[1] - dir[1] * r];
                if !g.is_open(behind(g.step * 1.2)) && hung(g, at, *dir).is_some() {
                    wall.push((at, *dir));
                }
            }
        }
        for (at, dir) in thin(away(wall), (80.0 * big) as usize) {
            out.push(vec![Spot { tool: Tool::Dots(2), at, dir, room, part, back: hung(g, at, dir).unwrap_or(0.0) }]);
        }
    }
    // The map gives no order, so set one that is the same every time.
    out.sort_by(|a, b| a[0].at[0].total_cmp(&b[0].at[0]).then(a[0].at[1].total_cmp(&b[0].at[1])).then((a[0].tool.low()).cmp(&b[0].tool.low())));
    out
}

/// Works out one storey: the spots for each part of each room, and those that serve two rooms.
pub fn solve(g: &Grid, areas: &[Area], doors: &[P]) -> (Vec<Vec<Picks>>, Vec<Shared>) {
    let cells = g.walk.len();
    let lives = spread(areas, cells, |a, desk| live(g, &a.boxes, desk));
    let mut through = vec![Vec::new(); cells];
    for (r, life) in lives.iter().enumerate() {
        for (w, walk) in life.walks.iter().enumerate() {
            for (i, angle) in walk {
                through[*i].push(((r * WALKS + w) as u32, *angle));
            }
        }
    }
    let world = World { g, lives: &lives, through, need: (SEEN / g.step).ceil() as usize };
    let groups = spots(g, areas, doors);
    let results: Vec<(Spot, Vec<(usize, f32)>)> = spread(&groups, cells, |group, desk| {
        let far = group.iter().map(|s| s.tool.reach().0).fold(0.0, f32::max);
        // All spots of a group are the same kind of device.
        if !matches!(group[0].tool, Tool::Crucifix(_)) {
            g.look(group[0].at, far, group[0].tool.low(), desk);
        }
        group.iter().map(|s| (*s, world.shares(s, desk))).collect::<Vec<_>>()
    }).into_iter().flatten().collect();
    let share = |r: &(Spot, Vec<(usize, f32)>), room: usize| r.1.iter().find(|x| x.0 == room).map_or(0.0, |x| x.1);

    let mut jobs = Vec::new();
    for (room, a) in areas.iter().enumerate() {
        jobs.extend((1..=a.parts).map(|part| (room, part)));
    }
    let solved = spread(&jobs, cells, |(room, part), desk| {
        let (room, part) = (*room, *part);
        // The best place in this part of the room, or in a doorway. Doorways have to be clearly better.
        let best = |tool: Tool| -> Option<(Spot, f32)> {
            results.iter().filter(|r| r.0.tool == tool && ((r.0.room == room + 1 && r.0.part == part) || (r.0.room == 0 && a_doorway_of(g, r.0.at, room, part))))
                .map(|r| (r.0, share(r, room), if r.0.room == 0 { 0.05 } else { 0.0 }))
                .filter(|r| r.1 > 0.0).max_by(|a, b| (a.1 - a.2).total_cmp(&(b.1 - b.2))).map(|r| (r.0, r.1))
        };
        let one = |tool: Tool| best(tool).map(|(s, n)| world.pick(&s, n)).into_iter().collect::<Vec<_>>();
        // Tier 3 with a second one anywhere near that gets what the first misses, if it is worth a hand.
        let two = |tool: Tool, desk: &mut Desk| -> Vec<Pick> {
            let Some((first, n)) = best(tool) else { return Vec::new() };
            let mut walks = |s: &Spot| {
                g.look(s.at, s.tool.reach().0, s.tool.low(), desk);
                world.caught(s, desk).into_iter().find(|h| h.0 as usize == room).map_or(Vec::new(), |h| h.1)
            };
            let had = walks(&first);
            let mut second: Option<(f32, Spot)> = None;
            let mut tries: Vec<_> = results.iter().filter(|r| r.0.tool == tool).map(|r| (share(r, room), r.0)).filter(|r| r.0 > 0.1).collect();
            tries.sort_by(|a, b| b.0.total_cmp(&a.0));
            for (_, s) in thin(tries, 150) {
                let all = (had.len() + walks(&s).iter().filter(|w| !had.contains(w)).count()) as f32 / lives[room].walks.len() as f32;
                if second.is_none_or(|b| all > b.0) {
                    second = Some((all, s));
                }
            }
            let mut out = vec![world.pick(&first, n)];
            out.extend(second.filter(|s| s.0 >= n + 0.05).map(|(all, s)| world.pick(&s, all)));
            out
        };
        let (third, flat) = (two(Tool::Dots(2), desk), two(Tool::DotsFloor, desk));
        // The book is reached from close by, so its own search is finer.
        let mut book: Option<(usize, P)> = None;
        for at in thin((0..cells).filter(|i| g.walk[*i] && g.room[*i] as usize == room + 1 && g.part[*i] == part).map(|i| g.centre(i)).collect(), 400) {
            let n = lives[room].stands.iter().filter(|p| len(sub(**p, at)) <= TOUCH).count();
            if n > 0 && book.is_none_or(|b| n > b.0) {
                book = Some((n, at));
            }
        }
        Picks {
            dots: [one(Tool::Dots(0)), one(Tool::Dots(1)), third],
            dots_floor: flat,
            camera: one(Tool::Camera),
            book: book.map(|(n, at)| Pick { at, dir: None, share: n as f32 / lives[room].stands.len() as f32, shape: circle(at, TOUCH) }).into_iter().collect(),
            crucifix: [0, 1, 2].map(|t| one(Tool::Crucifix(t))),
        }
    });
    let mut picks: Vec<Vec<Picks>> = vec![Vec::new(); areas.len()];
    for ((room, _), p) in jobs.iter().zip(solved) {
        picks[*room].push(p);
    }

    // For every pair of rooms, the spot that does best for both.
    let mut shared = Vec::new();
    for tool in Tool::ALL {
        let mut pairs: std::collections::BTreeMap<(usize, usize), (f32, Spot, [(usize, f32); 2])> = std::collections::BTreeMap::new();
        for r in results.iter().filter(|r| r.0.tool == tool) {
            let good: Vec<_> = r.1.iter().filter(|x| x.1 >= BOTH).collect();
            for (n, a) in good.iter().enumerate() {
                for b in &good[n + 1..] {
                    let sum = a.1 + b.1;
                    let e = pairs.entry((a.0, b.0)).or_insert((0.0, r.0, [**a, **b]));
                    if sum > e.0 {
                        *e = (sum, r.0, if a.1 >= b.1 { [**a, **b] } else { [**b, **a] });
                    }
                }
            }
        }
        shared.extend(pairs.into_values().map(|(_, s, rooms)| Shared { tool, rooms, pick: world.pick(&s, rooms[1].1) }));
    }
    (picks, shared)
}

/// Whether a doorway square is next to this part of a room.
fn a_doorway_of(g: &Grid, at: P, room: usize, part: u8) -> bool {
    (0..8).any(|k| {
        let (s, c) = (k as f32 * std::f32::consts::FRAC_PI_4).sin_cos();
        g.cell([at[0] + c * 0.5, at[1] + s * 0.5]).is_some_and(|i| g.room[i] as usize == room + 1 && g.part[i] == part)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Rooms are drawn as text: # wall, + doorway, digits are rooms. One letter is 25 cm.
    fn plan(rows: &[String]) -> Grid {
        let all: Vec<char> = rows.iter().flat_map(|r| r.chars()).collect();
        Grid {
            origin: [0.0, 0.0], step: 0.25, width: rows[0].len(), height: rows.len(),
            room: all.iter().map(|c| c.to_digit(10).unwrap_or(0) as u16).collect(),
            part: all.iter().map(|c| u8::from(c.is_ascii_digit())).collect(),
            walk: all.iter().map(|c| *c != '#').collect(),
            open: all.iter().map(|c| *c != '#').collect(),
            top: vec![0.0; all.len()],
            hard: all.iter().map(|c| *c == '#').collect(),
        }
    }
    fn area(x: f32) -> Area {
        Area { boxes: vec![[[x, 0.25], [4.0, 0.0], [0.0, 4.0]]], sides: vec![[1.0, 0.0], [-1.0, 0.0], [0.0, 1.0], [0.0, -1.0]], parts: 1 }
    }
    fn square() -> Grid {
        let wall = "#".repeat(18);
        let mut rows = vec![wall.clone()];
        rows.extend((0..16).map(|_| format!("#{}#", "1".repeat(16))));
        rows.push(wall);
        plan(&rows)
    }
    /// Two rooms next to each other. `gap` is the row range of the opening between them.
    fn two(gap: std::ops::Range<usize>) -> Grid {
        let wall = "#".repeat(35);
        let mut rows = vec![wall.clone()];
        rows.extend((0..16).map(|y| format!("#{}{}{}#", "1".repeat(16), if gap.contains(&y) { '+' } else { '#' }, "2".repeat(16))));
        rows.push(wall);
        plan(&rows)
    }

    #[test]
    fn small_square_room() {
        let (p, shared) = solve(&square(), &[area(0.25)], &[]);
        let p = &p[0][0];
        assert!(p.dots[2][0].share > 0.9, "{}", p.dots[2][0].share);
        assert!(p.camera[0].share > 0.95, "{}", p.camera[0].share);
        assert!(p.dots[1][0].share > 0.85, "{}", p.dots[1][0].share);
        assert!(p.crucifix[0][0].share > 0.95 && p.book[0].share < 0.7);
        assert!(p.dots_floor[0].dir.is_some() && p.dots_floor[0].share > 0.8, "{}", p.dots_floor[0].share);
        assert!(shared.is_empty());
    }

    #[test]
    fn keeps_tripods_and_walls_away_from_doors() {
        let door = [0.0, 2.0];
        let (p, _) = solve(&square(), &[area(0.25)], &[door]);
        assert!(len(sub(p[0][0].dots[2][0].at, door)) > 0.9 && len(sub(p[0][0].camera[0].at, door)) > 0.9);
    }

    #[test]
    fn one_spot_for_two_rooms() {
        // Nearly no wall between them: one device can serve both.
        let (_, shared) = solve(&two(1..15), &[area(0.25), area(4.5)], &[]);
        let best = shared.iter().find(|s| s.tool == Tool::Dots(2)).expect("no shared spot");
        assert!(best.rooms.iter().all(|r| r.1 >= BOTH), "{:?}", best.rooms);
        // A closed wall: not possible.
        let (p, shared) = solve(&two(0..0), &[area(0.25), area(4.5)], &[]);
        assert!(shared.iter().all(|s| matches!(s.tool, Tool::Crucifix(_))));
        assert!(p[0][0].camera[0].at[0] < 4.3 && p[1][0].camera[0].at[0] > 4.4);
    }

    #[test]
    fn swinging_light() {
        assert!((swing(0.2).to_degrees() + 45.0).abs() < 0.1 && swing(3.0).abs() < 0.01);
        assert!((swing(5.7).to_degrees() - 45.0).abs() < 0.1 && swing(8.5).abs() < 0.01);
        let (dir, side) = ([1.0, 0.0], 45f32.to_radians());
        // Flat on the floor it reaches 6 m to the side it leans to, and not to the other.
        assert!(Tool::DotsFloor.lights([0.0, -6.0], dir, side) && !Tool::DotsFloor.lights([0.0, 6.0], dir, side));
        assert!(!Tool::DotsFloor.lights([6.0, 0.0], dir, 0.0) && !Tool::DotsFloor.lights([0.0, 6.0], dir, 0.0));
        // On a wall it starts with 54 degrees and gets to everything in front.
        assert!(Tool::Dots(2).lights([1.0, -6.0], dir, side) && !Tool::Dots(2).lights([1.0, -6.0], dir, 0.0));
    }

    #[test]
    fn low_things_hide_the_floor_light() {
        let mut g = square();
        let mut desk = Desk::new(g.walk.len());
        // A bench of 50 cm across the room, 50 cm from the light.
        for x in 1..17 {
            g.top[4 * 18 + x] = 0.5;
        }
        let far = g.cell([2.25, 3.9]).unwrap();
        g.look([2.25, 0.4], 6.0, true, &mut desk);
        assert!(!desk.seen.contains(&far));
        g.look([2.25, 0.4], 6.0, false, &mut desk);
        assert!(desk.seen.contains(&far));
    }
}
