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

/// A room cut into squares.
pub struct Grid {
    pub origin: P,
    pub step: f32,
    pub width: usize,
    pub height: usize,
    /// Part of the room.
    pub inside: Vec<bool>,
    /// The ghost can stand here.
    pub walk: Vec<bool>,
    /// Something tall enough to block the view.
    pub tall: Vec<bool>,
}

#[derive(Clone, Debug)]
pub struct Pick {
    pub at: P,
    /// Direction it faces, if it has one.
    pub dir: Option<P>,
    /// Part of the walkable floor it covers, 0 to 1. For a second device, both together.
    pub share: f32,
    /// Outline of what it covers.
    pub shape: Vec<P>,
}

#[derive(Clone, Debug, Default)]
pub struct Picks {
    /// By tier. Tier 3 has a second one that fills what the first misses.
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

impl Grid {
    fn centre(&self, i: usize) -> P {
        [self.origin[0] + ((i % self.width) as f32 + 0.5) * self.step, self.origin[1] + ((i / self.width) as f32 + 0.5) * self.step]
    }
    fn cell(&self, p: P) -> Option<usize> {
        let x = ((p[0] - self.origin[0]) / self.step).floor();
        let y = ((p[1] - self.origin[1]) / self.step).floor();
        (x >= 0.0 && y >= 0.0 && x < self.width as f32 && y < self.height as f32).then(|| y as usize * self.width + x as usize)
    }
    fn is(&self, layer: &[bool], p: P) -> bool {
        self.cell(p).is_some_and(|i| layer[i])
    }
    fn open(&self, p: P) -> bool {
        self.is(&self.inside, p) && !self.is(&self.tall, p)
    }
    /// Whether nothing blocks the line between two points. The end squares do not count.
    fn sees(&self, a: P, b: P) -> bool {
        let d = sub(b, a);
        let n = (len(d) / self.step).ceil() as usize;
        (1..n).all(|i| {
            let t = i as f32 / n as f32;
            self.open([a[0] + d[0] * t, a[1] + d[1] * t])
        })
    }
    fn floor(&self) -> Vec<(usize, P)> {
        (0..self.walk.len()).filter(|i| self.walk[*i]).map(|i| (i, self.centre(i))).collect()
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
                if r > self.step && !self.open([at[0] + a.cos() * r, at[1] + a.sin() * r]) {
                    break;
                }
            }
            let r = r.min(range);
            out.push([at[0] + a.cos() * r, at[1] + a.sin() * r]);
        }
        out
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

/// Best place on the floor for something that works all around.
fn all_around(g: &Grid, range: f32, walls: bool) -> Vec<Pick> {
    let floor = g.floor();
    let mut best: Option<(usize, f32, P)> = None;
    for (_, at) in thin(floor.clone(), 400) {
        let (mut n, mut far) = (0, 0.0);
        for (_, p) in &floor {
            let d = len(sub(*p, at));
            far += d;
            if d <= range && (!walls || g.sees(at, *p)) {
                n += 1;
            }
        }
        // The most central one wins when several cover the same.
        if best.is_none_or(|b| n > b.0 || (n == b.0 && far < b.1)) {
            best = Some((n, far, at));
        }
    }
    best.map(|(n, _, at)| Pick {
        at,
        dir: None,
        share: n as f32 / floor.len() as f32,
        shape: if walls { g.view(at, [1.0, 0.0], range, 180.0) } else { circle(at, range) },
    }).into_iter().collect()
}

/// Best places on the walls for something that looks straight out of the wall.
fn on_wall(g: &Grid, sides: &[P], doors: &[P], (range, half): (f32, f32), count: usize) -> Vec<Pick> {
    let floor = g.floor();
    let limit = half.to_radians().cos();
    let mut spots = Vec::new();
    for i in (0..g.inside.len()).filter(|i| g.inside[*i] && !g.tall[*i]) {
        let at = g.centre(i);
        for dir in sides {
            let behind = [at[0] - dir[0] * g.step * 1.2, at[1] - dir[1] * g.step * 1.2];
            if !g.is(&g.inside, behind) && doors.iter().all(|d| len(sub(*d, at)) > 1.0) {
                spots.push((at, *dir));
            }
        }
    }
    let spots = thin(spots, 300);
    let mut lit = vec![false; g.walk.len()];
    let mut out: Vec<Pick> = Vec::new();
    for _ in 0..count {
        let covers = |at: P, dir: P| -> Vec<usize> {
            floor.iter().filter(|(i, p)| {
                let d = sub(*p, at);
                let l = len(d);
                !lit[*i] && l <= range && d[0] * dir[0] + d[1] * dir[1] >= l * limit && g.sees(at, *p)
            }).map(|(i, _)| *i).collect()
        };
        let Some((at, dir, new)) = spots.iter().map(|(at, dir)| (*at, *dir, covers(*at, *dir))).max_by_key(|s| s.2.len()) else { break };
        // A second one has to add something worth a hand.
        if new.is_empty() || (!out.is_empty() && new.len() * 20 < floor.len()) {
            break;
        }
        new.iter().for_each(|i| lit[*i] = true);
        let share = lit.iter().filter(|l| **l).count() as f32 / floor.len() as f32;
        out.push(Pick { at, dir: Some(dir), share, shape: g.view(at, dir, range, half) });
    }
    out
}

/// Best place next to a wall for a tripod or handheld projector, facing any direction.
/// Floor beyond `near` metres counts half.
fn turned(g: &Grid, doors: &[P], range: f32, near: f32, half: f32) -> Vec<Pick> {
    const BINS: usize = 72;
    let floor = g.floor();
    let edge = |p: P| (0..8).any(|k| {
        let (s, c) = (k as f32 * std::f32::consts::FRAC_PI_4).sin_cos();
        !g.is(&g.inside, [p[0] + c * 0.8, p[1] + s * 0.8])
    });
    let spots: Vec<P> = floor.iter().map(|f| f.1).filter(|p| edge(*p) && doors.iter().all(|d| len(sub(*d, *p)) > 1.0)).collect();
    let wide = ((half * 2.0 / 360.0 * BINS as f32).round() as usize).max(1);
    let mut best: Option<(f32, usize, P, P)> = None;
    for at in thin(spots, 160) {
        let mut score = [0.0f32; BINS];
        let mut count = [0usize; BINS];
        for (_, p) in &floor {
            let d = sub(*p, at);
            let l = len(d);
            if l > 0.3 && l <= range && g.sees(at, *p) {
                let b = ((d[1].atan2(d[0]) / std::f32::consts::TAU).rem_euclid(1.0) * BINS as f32) as usize % BINS;
                score[b] += if l <= near { 1.0 } else { 0.5 };
                count[b] += 1;
            }
        }
        for b in 0..BINS {
            let total: f32 = (0..wide).map(|k| score[(b + k) % BINS]).sum();
            if best.is_none_or(|x| total > x.0) {
                let a = (b as f32 + wide as f32 / 2.0) / BINS as f32 * std::f32::consts::TAU;
                best = Some((total, (0..wide).map(|k| count[(b + k) % BINS]).sum(), at, [a.cos(), a.sin()]));
            }
        }
    }
    best.map(|(_, n, at, dir)| Pick { at, dir: Some(dir), share: n as f32 / floor.len() as f32, shape: g.view(at, dir, range, half) })
        .into_iter().collect()
}

/// `sides` are the directions that point into the room from its walls.
pub fn solve(g: &Grid, sides: &[P], doors: &[P]) -> Picks {
    if !g.walk.contains(&true) {
        return Picks::default();
    }
    Picks {
        dots: [
            turned(g, doors, DOTS[0].0, DOTS[0].0, DOTS[0].1),
            all_around(g, DOTS[1].0, true),
            on_wall(g, sides, doors, DOTS[2], 2),
        ],
        // The picture shows further than the 5 m the camera needs to record something.
        camera: turned(g, doors, 20.0, CAMERA.0, CAMERA.1),
        book: all_around(g, TOUCH, false),
        crucifix: CRUCIFIX.map(|r| all_around(g, r, false)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn room(w: usize, h: usize) -> Grid {
        Grid { origin: [0.0, 0.0], step: 0.25, width: w * 4, height: h * 4, inside: vec![true; w * h * 16], walk: vec![true; w * h * 16], tall: vec![false; w * h * 16] }
    }
    const SIDES: [P; 4] = [[1.0, 0.0], [-1.0, 0.0], [0.0, 1.0], [0.0, -1.0]];

    #[test]
    fn small_square_room() {
        let p = solve(&room(4, 4), &SIDES, &[]);
        assert!(p.dots[2][0].share > 0.7, "{}", p.dots[2][0].share);
        // Two of them fill nearly everything.
        assert!(p.dots[2][1].share > 0.95, "{}", p.dots[2][1].share);
        // A corner view of 80 degrees sees most of a square room.
        assert!(p.camera[0].share > 0.85, "{}", p.camera[0].share);
        let c = p.crucifix[0][0].at;
        assert!(len(sub(c, [2.0, 2.0])) < 0.5 && p.crucifix[0][0].share > 0.99);
    }

    #[test]
    fn keeps_away_from_doors() {
        let door = [0.0, 2.0];
        let p = solve(&room(4, 4), &SIDES, &[door]);
        assert!(len(sub(p.dots[2][0].at, door)) > 1.0 && len(sub(p.camera[0].at, door)) > 1.0);
    }

    #[test]
    fn walls_block_the_view() {
        let mut g = room(4, 4);
        // A tall shelf across the whole room.
        for i in 0..g.tall.len() {
            if i / g.width == 8 {
                g.tall[i] = true;
                g.walk[i] = false;
            }
        }
        assert!(solve(&g, &SIDES, &[]).dots[2][0].share < 0.55);
    }
}
