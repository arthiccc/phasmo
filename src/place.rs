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
const WALK: f32 = 4.0 * 1.7;
const AWAY: f32 = 2.0;
/// Walks that are simulated for each room.
const WALKS: usize = 160;
/// Metres of a walk a device has to cover to count.
const SEEN: f32 = 0.75;

/// A room and what is around it, cut into squares.
pub struct Grid {
    pub origin: P,
    pub step: f32,
    pub width: usize,
    pub height: usize,
    /// Which separate part of the room a square belongs to, from 1. 0 is outside.
    pub part: Vec<u8>,
    /// The ghost can stand here, in this room or a neighbouring one.
    pub walk: Vec<bool>,
    /// Nothing blocks the view here.
    pub open: Vec<bool>,
}

#[derive(Clone, Debug)]
pub struct Pick {
    pub at: P,
    /// Direction it faces, if it has one.
    pub dir: Option<P>,
    /// How often it catches the ghost, 0 to 1. For a second device, both together.
    pub share: f32,
    /// Outline of what it covers.
    pub shape: Vec<P>,
}

#[derive(Clone, Debug, Default)]
pub struct Picks {
    /// By tier. Tier 3 has a second one that catches what the first misses.
    pub dots: [Vec<Pick>; 3],
    pub camera: Vec<Pick>,
    pub book: Vec<Pick>,
    pub crucifix: [Vec<Pick>; 3],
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
    fn centre(&self, i: usize) -> P {
        [self.origin[0] + ((i % self.width) as f32 + 0.5) * self.step, self.origin[1] + ((i / self.width) as f32 + 0.5) * self.step]
    }
    fn cell(&self, p: P) -> Option<usize> {
        let x = ((p[0] - self.origin[0]) / self.step).floor();
        let y = ((p[1] - self.origin[1]) / self.step).floor();
        (x >= 0.0 && y >= 0.0 && x < self.width as f32 && y < self.height as f32).then(|| y as usize * self.width + x as usize)
    }
    fn is_open(&self, p: P) -> bool {
        self.cell(p).is_some_and(|i| self.open[i])
    }
    /// Whether nothing blocks the line between two points. The end squares do not count.
    fn sees(&self, a: P, b: P) -> bool {
        let d = sub(b, a);
        let n = (len(d) / self.step * 1.5).ceil() as usize;
        (1..n).all(|i| {
            let t = i as f32 / n as f32;
            self.is_open([a[0] + d[0] * t, a[1] + d[1] * t])
        })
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
    fn path(&self, from: usize, to: usize) -> Option<Vec<usize>> {
        let mut back = vec![usize::MAX; self.walk.len()];
        let mut queue = std::collections::VecDeque::from([from]);
        back[from] = from;
        while let Some(i) = queue.pop_front() {
            if i == to {
                let mut out = vec![to];
                while out[out.len() - 1] != from {
                    out.push(back[out[out.len() - 1]]);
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
                if self.walk[n] && back[n] == usize::MAX {
                    back[n] = i;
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
    /// The area seen from a point: rays that stop at walls and tall things.
    fn view(&self, at: P, dir: P, range: f32, half: f32) -> Vec<P> {
        let full = half >= 180.0;
        let mid = dir[1].atan2(dir[0]);
        let mut out = if full { Vec::new() } else { vec![at] };
        for i in 0..=40 {
            let a = mid + (i as f32 / 20.0 - 1.0) * half.to_radians();
            let mut r = 0.0;
            while r < range {
                r += self.step / 2.0;
                if r > self.step && !self.is_open([at[0] + a.cos() * r, at[1] + a.sin() * r]) {
                    break;
                }
            }
            let r = r.min(range);
            out.push([at[0] + a.cos() * r, at[1] + a.sin() * r]);
        }
        out
    }
}

/// What the ghost does in its favourite room.
struct Life {
    /// Squares it passes on each D.O.T.S walk, as indexes into `cells`.
    walks: Vec<Vec<usize>>,
    /// Every square used by a walk.
    cells: Vec<P>,
    /// Where it stands between walks.
    stands: Vec<P>,
}

/// `areas` are the boxes the game picks random points from: corner and two sides.
fn live(g: &Grid, areas: &[[P; 3]]) -> Life {
    let mut dice = Dice(0x9E37_79B9_7F4A_7C15);
    // Every box has the same chance, however small it is.
    let spot = |dice: &mut Dice| -> Option<usize> {
        let [o, a, b] = areas[dice.below(areas.len())];
        let (u, v) = (dice.roll(), dice.roll());
        g.stand([o[0] + a[0] * u + b[0] * v, o[1] + a[1] * u + b[1] * v], 1.5)
    };
    let mut life = Life { walks: Vec::new(), cells: Vec::new(), stands: Vec::new() };
    let mut index = vec![usize::MAX; g.walk.len()];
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
        let way = g.path(at, goal.1).unwrap_or_else(|| g.line(at, goal.1));
        let mut done = 0.0;
        let mut walk = Vec::new();
        for (n, i) in way.iter().enumerate() {
            if n > 0 {
                done += len(sub(g.centre(*i), g.centre(way[n - 1])));
            }
            if done > WALK {
                break;
            }
            if index[*i] == usize::MAX {
                index[*i] = life.cells.len();
                life.cells.push(g.centre(*i));
            }
            walk.push(index[*i]);
        }
        life.walks.push(walk);
    }
    life
}

impl Life {
    /// Which walks are caught when these squares are covered.
    fn caught(&self, covered: &[bool], step: f32) -> Vec<bool> {
        self.walks.iter().map(|w| {
            let need = ((SEEN / step).ceil() as usize).min(w.len());
            w.iter().filter(|i| covered[**i]).count() >= need
        }).collect()
    }
}

fn circle(at: P, r: f32) -> Vec<P> {
    (0..48).map(|i| (i as f32 / 48.0 * std::f32::consts::TAU).sin_cos()).map(|(s, c)| [at[0] + c * r, at[1] + s * r]).collect()
}

/// Every nth item, so that at most `most` are tried.
fn thin<T: Copy>(all: Vec<T>, most: usize) -> Vec<T> {
    let n = all.len().div_ceil(most).max(1);
    all.into_iter().step_by(n).collect()
}

/// Best place on the floor for something that works all around: the most of the places where the ghost stands.
fn near(g: &Grid, life: &Life, part: u8, range: f32) -> Vec<Pick> {
    let spots: Vec<P> = (0..g.walk.len()).filter(|i| g.walk[*i] && g.part[*i] == part).map(|i| g.centre(i)).collect();
    let mut best: Option<(usize, f32, P)> = None;
    for at in thin(spots, 400) {
        let (mut n, mut far) = (0, 0.0);
        for p in &life.stands {
            let d = len(sub(*p, at));
            far += d;
            n += usize::from(d <= range);
        }
        // The most central one wins when several cover the same.
        if best.is_none_or(|b| n > b.0 || (n == b.0 && far < b.1)) {
            best = Some((n, far, at));
        }
    }
    best.map(|(n, _, at)| Pick { at, dir: None, share: n as f32 / life.stands.len().max(1) as f32, shape: circle(at, range) }).into_iter().collect()
}

/// The place and direction that catches the most walks out of `spots`, skipping those already caught.
fn watch(g: &Grid, life: &Life, spots: &[(P, P)], (range, half): (f32, f32), had: &[bool]) -> Option<(Pick, Vec<bool>)> {
    let limit = half.to_radians().cos();
    let mut best: Option<(usize, usize, P, P, Vec<bool>)> = None;
    let mut last: Option<(P, Vec<(bool, P, f32)>)> = None;
    for (at, dir) in spots {
        // What can be seen from a place is the same for all directions.
        if last.as_ref().is_none_or(|l| l.0 != *at) {
            last = Some((*at, life.cells.iter().map(|p| {
                let d = sub(*p, *at);
                let l = len(d);
                (l <= range && g.sees(*at, *p), d, l)
            }).collect()));
        }
        let Some((_, seen)) = &last else { continue };
        let covered: Vec<bool> = seen.iter().map(|(ok, d, l)| *ok && (half >= 180.0 || d[0] * dir[0] + d[1] * dir[1] >= l * limit)).collect();
        let caught = life.caught(&covered, g.step);
        let new = caught.iter().zip(had).filter(|(a, b)| **a && !**b).count();
        let total = covered.iter().filter(|c| **c).count();
        if best.as_ref().is_none_or(|b| (new, total) > (b.0, b.1)) {
            best = Some((new, total, *at, *dir, caught));
        }
    }
    let (new, _, at, dir, caught) = best?;
    if new == 0 {
        return None;
    }
    let all: Vec<bool> = caught.iter().zip(had).map(|(a, b)| *a || *b).collect();
    let share = all.iter().filter(|c| **c).count() as f32 / all.len() as f32;
    Some((Pick { at, dir: (half < 180.0).then_some(dir), share, shape: g.view(at, dir, range, half) }, all))
}

/// `sides` are the directions that point into the room from its walls. One result for each part of the room.
pub fn solve(g: &Grid, areas: &[[P; 3]], sides: &[P], doors: &[P], parts: u8) -> Vec<Picks> {
    let life = live(g, areas);
    if life.walks.is_empty() {
        return vec![Picks::default(); parts as usize];
    }
    let clear = |p: P, far: f32| doors.iter().all(|d| len(sub(*d, p)) > far);
    // A tiny room may only have places near its door.
    let away = |all: Vec<(P, P)>| [1.0, 0.6, 0.0].into_iter().map(|far| all.iter().copied().filter(|s| clear(s.0, far)).collect::<Vec<_>>())
        .find(|left| !left.is_empty()).unwrap_or_default();
    let edge = |p: P| (0..8).any(|k| {
        let (s, c) = (k as f32 * std::f32::consts::FRAC_PI_4).sin_cos();
        !g.is_open([p[0] + c * 0.8, p[1] + s * 0.8])
    });
    let turns: Vec<P> = (0..24).map(|k| (k as f32 * std::f32::consts::TAU / 24.0).sin_cos()).map(|(s, c)| [c, s]).collect();
    let none = vec![false; life.walks.len()];
    // On a wall, looking straight out of it.
    let wall = |part: u8| -> Vec<(P, P)> {
        let mut out = Vec::new();
        for i in (0..g.part.len()).filter(|i| g.part[*i] > 0 && (part == 0 || g.part[*i] == part) && g.open[*i]) {
            let at = g.centre(i);
            for dir in sides {
                let behind = [at[0] - dir[0] * g.step * 1.2, at[1] - dir[1] * g.step * 1.2];
                if !g.is_open(behind) {
                    out.push((at, *dir));
                }
            }
        }
        thin(away(out), 160)
    };
    let everywhere = wall(0);
    (1..=parts).map(|part| {
        let floor: Vec<P> = (0..g.walk.len()).filter(|i| g.walk[*i] && g.part[*i] == part).map(|i| g.centre(i)).collect();
        // On the floor next to a wall, turned any way.
        let stand: Vec<(P, P)> = thin(away(floor.iter().copied().filter(|p| edge(*p)).map(|p| (p, [1.0, 0.0])).collect()), 70).into_iter()
            .flat_map(|(p, _)| turns.iter().map(move |d| (p, *d))).collect();
        let middle: Vec<(P, P)> = thin(floor, 160).into_iter().map(|p| (p, [1.0, 0.0])).collect();
        let one = |spots: &[(P, P)], reach| watch(g, &life, spots, reach, &none).map(|w| w.0).into_iter().collect::<Vec<_>>();
        let mut third = Vec::new();
        if let Some((first, caught)) = watch(g, &life, &wall(part), DOTS[2], &none) {
            let before = first.share;
            third.push(first);
            // A second one has to add something worth a hand.
            third.extend(watch(g, &life, &everywhere, DOTS[2], &caught).map(|w| w.0).filter(|p| p.share >= before + 0.04));
        }
        Picks {
            dots: [one(&stand, DOTS[0]), one(&middle, DOTS[1]), third],
            // Watching works further than the 5 m the camera needs to record something.
            camera: one(&stand, (20.0, CAMERA.1)),
            book: near(g, &life, part, TOUCH),
            crucifix: CRUCIFIX.map(|r| near(g, &life, part, r)),
        }
    }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Rooms are drawn as text: # wall, x tall furniture, + doorway, digits floor of a part, one letter is 25 cm.
    fn room(rows: &[String]) -> Grid {
        let all: Vec<char> = rows.iter().flat_map(|r| r.chars()).collect();
        Grid {
            origin: [0.0, 0.0], step: 0.25, width: rows[0].len(), height: rows.len(),
            part: all.iter().map(|c| c.to_digit(10).unwrap_or(u32::from(*c == 'x')) as u8).collect(),
            walk: all.iter().map(|c| c.is_ascii_digit() || *c == '+').collect(),
            open: all.iter().map(|c| c.is_ascii_digit()).collect(),
        }
    }
    fn square() -> Grid {
        let wall = "#".repeat(18);
        let mut rows = vec![wall.clone()];
        rows.extend((0..16).map(|_| format!("#{}#", "1".repeat(16))));
        rows.push(wall);
        room(&rows)
    }
    const SIDES: [P; 4] = [[1.0, 0.0], [-1.0, 0.0], [0.0, 1.0], [0.0, -1.0]];
    const AREA: [[P; 3]; 1] = [[[0.25, 0.25], [4.0, 0.0], [0.0, 4.0]]];

    #[test]
    fn small_square_room() {
        let p = &solve(&square(), &AREA, &SIDES, &[], 1)[0];
        assert!(p.dots[2][0].share > 0.9, "{}", p.dots[2][0].share);
        assert!(p.camera[0].share > 0.95, "{}", p.camera[0].share);
        assert!(p.dots[1][0].share > 0.85, "{}", p.dots[1][0].share);
        assert!(p.crucifix[0][0].share > 0.95 && p.book[0].share < 0.7);
    }

    #[test]
    fn keeps_away_from_doors() {
        let door = [0.0, 2.0];
        let p = &solve(&square(), &AREA, &SIDES, &[door], 1)[0];
        assert!(len(sub(p.dots[2][0].at, door)) > 1.0 && len(sub(p.camera[0].at, door)) > 1.0);
    }

    #[test]
    fn two_parts_with_a_door_between() {
        // The ghost picks either box half of the time, so one device cannot catch everything.
        let wall = "#".repeat(35);
        let mut rows = vec![wall.clone()];
        rows.extend((0..16).map(|y| format!("#{}{}{}#", "1".repeat(16), if (6..10).contains(&y) { '+' } else { '#' }, "2".repeat(16))));
        rows.push(wall);
        let areas = [AREA[0], [[4.5, 0.25], [4.0, 0.0], [0.0, 4.0]]];
        let p = solve(&room(&rows), &areas, &SIDES, &[], 2);
        for part in &p {
            assert!((0.35..0.95).contains(&part.dots[2][0].share), "{}", part.dots[2][0].share);
            assert!(part.dots[2].len() == 2 && part.dots[2][1].share > part.dots[2][0].share);
        }
        assert!(p[0].camera[0].at[0] < 4.3 && p[1].camera[0].at[0] > 4.4);
    }
}
