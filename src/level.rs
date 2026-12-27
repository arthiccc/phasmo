//! Reads the game's own map screen: floor pictures, and where things can be on them.
use crate::game::{fields, objects};
use crate::place::{self, Area, Grid, Picks, Shared};
use crate::unity::{Cursor, SerializedFile, BOX_COLLIDER, MESH_COLLIDER, MONO_BEHAVIOUR, RECT_TRANSFORM};
use std::collections::HashMap;
use std::error::Error;
use std::io;
use std::path::Path;
use std::sync::Arc;

type Res<T> = Result<T, Box<dyn Error>>;
type V3 = [f32; 3];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    FuseBox,
    Ouija,
    MusicBox,
    Tarot,
    Circle,
    Mirror,
    Voodoo,
    MonkeyPaw,
    Hiding,
    Closet,
    Exit,
    Key,
    Water,
    Switch,
    Room,
}

impl Kind {
    pub const ALL: [Self; 15] = [
        Self::FuseBox, Self::Ouija, Self::MusicBox, Self::Tarot, Self::Circle, Self::Mirror, Self::Voodoo, Self::MonkeyPaw,
        Self::Hiding, Self::Closet, Self::Exit, Self::Key, Self::Water, Self::Switch, Self::Room,
    ];
    /// The order the game stores cursed item spots in.
    const CURSED: [Self; 7] = [Self::Ouija, Self::MusicBox, Self::Tarot, Self::Circle, Self::Mirror, Self::Voodoo, Self::MonkeyPaw];

    pub fn name(self) -> &'static str {
        ["Breaker", "Ouija board", "Music box", "Tarot cards", "Summoning circle", "Haunted mirror", "Voodoo doll", "Monkey paw",
         "Hiding spots", "Closets", "Exit", "Keys", "Sinks", "Light switches", "Room names"][self as usize]
    }
}

#[derive(Clone, Debug)]
pub struct Marker {
    pub kind: Kind,
    /// Position on the picture, 0 to 1 from the top left.
    pub at: [f32; 2],
    pub label: String,
}

/// File name and object id of a picture.
pub type Sprite = (String, i64);

#[derive(Clone, Debug)]
pub struct Floor {
    /// 0 basement, then 1, 2, 3...
    pub number: i32,
    pub sprite: Sprite,
    pub markers: Vec<Marker>,
    pub rooms: Vec<Room>,
    /// Spots that work for two rooms at once.
    pub pairs: Vec<Shared>,
    /// Turns metres on the world's x and z axes into a place on the picture: start, x, z.
    pub metres: [[f32; 2]; 3],
    /// Where one can walk, and what stands there.
    pub plan: Option<Arc<Plan>>,
}

/// One storey seen from above.
#[derive(Debug)]
pub struct Plan {
    pub grid: Grid,
    /// Corners of every wall and piece of furniture, how high its top is above the floor, and whether it is a wall.
    pub shapes: Vec<([place::P; 4], f32, bool)>,
}

impl Floor {
    pub fn on_picture(&self, p: place::P) -> [f32; 2] {
        std::array::from_fn(|i| self.metres[0][i] + p[0] * self.metres[1][i] + p[1] * self.metres[2][i])
    }
}

#[derive(Clone, Debug)]
/// One separate part of a room. The game can treat a bedroom with its bathroom as one room.
pub struct Room {
    pub label: String,
    /// Number of this part, and how many there are.
    pub part: (usize, usize),
    /// The whole room this belongs to.
    pub whole: usize,
    pub centre: place::P,
    pub picks: Picks,
    /// Corners of the boxes that make up the room.
    pub outline: Vec<[place::P; 4]>,
}

/// The full map, or one of the parts a restricted contract can open.
#[derive(Clone, Debug)]
pub struct View {
    pub name: String,
    pub restricted: bool,
    pub floors: Vec<Floor>,
}

pub struct Picture {
    pub size: [usize; 2],
    pub rgba: Vec<u8>,
}

struct Transform {
    turn: [f32; 4],
    pos: V3,
    scale: V3,
    size: [f32; 2],
    pivot: [f32; 2],
    parent: i64,
    rect: bool,
}

// quaternions. nobody knows how they work, dont let anyone lie to u
pub fn rotate(q: [f32; 4], v: V3) -> V3 {
    let [x, y, z, w] = q;
    let c = [y * v[2] - z * v[1] + w * v[0], z * v[0] - x * v[2] + w * v[1], x * v[1] - y * v[0] + w * v[2]];
    [v[0] + 2.0 * (y * c[2] - z * c[1]), v[1] + 2.0 * (z * c[0] - x * c[2]), v[2] + 2.0 * (x * c[1] - y * c[0])]
}

pub fn vec3(c: &mut Cursor) -> io::Result<V3> {
    Ok([c.f32()?, c.f32()?, c.f32()?])
}

pub fn ptrs(c: &mut Cursor) -> io::Result<Vec<(i32, i64)>> {
    (0..c.count()?).map(|_| c.ptr()).collect()
}

struct Scene<'a> {
    file: SerializedFile,
    scripts: &'a HashMap<i64, String>,
    cache: HashMap<i64, std::rc::Rc<Transform>>,
}

impl Scene<'_> {
    fn transform(&mut self, id: i64) -> Res<std::rc::Rc<Transform>> {
        if let Some(t) = self.cache.get(&id) {
            return Ok(t.clone());
        }
        let rect = self.file.find(id).is_some_and(|o| o.class_id == RECT_TRANSFORM);
        let raw = self.file.raw(id)?;
        let mut c = Cursor::new(&raw);
        c.ptr()?;
        let turn = [c.f32()?, c.f32()?, c.f32()?, c.f32()?];
        let mut pos = vec3(&mut c)?;
        let scale = vec3(&mut c)?;
        ptrs(&mut c)?;
        let parent = c.ptr()?.1;
        let (mut size, mut pivot) = ([0.0; 2], [0.0; 2]);
        if rect {
            // The game places these from their anchors, not from the stored position.
            let mut pair = || -> io::Result<[f32; 2]> { Ok([c.f32()?, c.f32()?]) };
            let (min, max, at, delta) = (pair()?, pair()?, pair()?, pair()?);
            pivot = pair()?;
            let up = if parent != 0 { Some(self.transform(parent)?) } else { None };
            let (up_size, up_pivot) = up.filter(|t| t.rect).map_or(([0.0; 2], [0.0; 2]), |t| (t.size, t.pivot));
            for i in 0..2 {
                size[i] = delta[i] + up_size[i] * (max[i] - min[i]);
                let anchor = min[i] + (max[i] - min[i]) * pivot[i];
                pos[i] = (anchor - up_pivot[i]) * up_size[i] + at[i];
            }
        }
        let t = std::rc::Rc::new(Transform { turn, pos, scale, size, pivot, parent, rect });
        self.cache.insert(id, t.clone());
        Ok(t)
    }

    fn to_world(&mut self, mut id: i64, mut p: V3) -> Res<V3> {
        while id != 0 {
            let t = self.transform(id)?;
            p = rotate(t.turn, std::array::from_fn(|i| p[i] * t.scale[i]));
            p = std::array::from_fn(|i| p[i] + t.pos[i]);
            id = t.parent;
        }
        Ok(p)
    }

    fn to_local(&mut self, id: i64, p: V3) -> Res<V3> {
        let t = self.transform(id)?;
        let p = if t.parent != 0 { self.to_local(t.parent, p)? } else { p };
        let [x, y, z, w] = t.turn;
        let p = rotate([-x, -y, -z, w], std::array::from_fn(|i| p[i] - t.pos[i]));
        Ok(std::array::from_fn(|i| p[i] / t.scale[i]))
    }

    /// Components (the transform first) and name of a game object.
    fn object(&mut self, id: i64) -> Res<(Vec<i64>, String)> {
        let raw = self.file.raw(id)?;
        let mut c = Cursor::new(&raw);
        let parts = ptrs(&mut c)?.into_iter().map(|p| p.1).collect();
        c.i32()?; // layer
        Ok((parts, c.string()?))
    }

    /// The game object a component belongs to.
    fn owner(&mut self, component: &[u8]) -> Res<(Vec<i64>, String)> {
        let id = Cursor::new(component).ptr()?.1;
        self.object(id)
    }

    fn all(&mut self, class: &str) -> Res<Vec<Vec<u8>>> {
        objects(&mut self.file, self.scripts, class)
    }

    fn one(&mut self, class: &str) -> Res<Vec<u8>> {
        self.all(class)?.into_iter().next().ok_or_else(|| format!("this level has no {class}").into())
    }

    fn position(&mut self, transform: i64) -> Res<V3> {
        self.to_world(transform, [0.0; 3])
    }

    /// Transform, centre and size of every box on a game object.
    fn boxes(&mut self, parts: &[i64]) -> Res<Vec<(i64, V3, V3)>> {
        let mut out = Vec::new();
        for id in &parts[1..] {
            if self.file.find(*id).is_some_and(|o| o.class_id == BOX_COLLIDER) {
                let raw = self.file.raw(*id)?;
                let mut c = Cursor::new(raw.get(raw.len().saturating_sub(24)..).unwrap_or(&[]));
                let size = vec3(&mut c)?;
                out.push((parts[0], vec3(&mut c)?, size));
            }
        }
        Ok(out)
    }

    fn sprite(&self, (file, id): (i32, i64), own: &str) -> Res<Sprite> {
        let name = if file == 0 { own } else { self.file.externals.get(file as usize - 1).ok_or("bad file number")? };
        Ok((name.to_owned(), id))
    }

    /// The picture shown by a floor of the map screen.
    fn floor_sprite(&mut self, floor: i64, own: &str) -> Res<Sprite> {
        let raw = self.file.raw(floor)?;
        for id in self.owner(&raw)?.0 {
            let Some(o) = self.file.find(id) else { continue };
            let script = self.file.scripts.get(o.script.max(0) as usize).copied();
            if o.class_id == MONO_BEHAVIOUR && script.is_some_and(|s| self.scripts.get(&s.1).is_some_and(|n| n == "Image")) {
                let raw = self.file.raw(id)?;
                let mut c = Cursor::new(&raw);
                c.take(88)?;
                return self.sprite(c.ptr()?, own);
            }
        }
        Err("a floor has no picture".into())
    }
}

/// Decides which floor a height belongs to, the way the game does.
// floors: also a type of ghost bait
struct Heights {
    /// (box, floor) areas that override the heights.
    areas: Vec<((i64, V3, V3), i32)>,
    /// (floor, height below which it applies), lowest first.
    tops: Vec<(i32, f32)>,
}

impl Heights {
    fn read(s: &mut Scene) -> Res<Self> {
        let raw = s.one("SoundController")?;
        let (mut c, _) = fields(&raw)?;
        let list = ptrs(&mut c)?;
        c.take(6 * 12)?;
        let mut tops = Vec::new();
        for _ in 0..c.count()? {
            let floor = c.i32()?;
            c.take(24)?;
            tops.push((floor, c.f32()?));
        }
        let mut areas = Vec::new();
        for (_, id) in list {
            let raw = s.file.raw(id)?;
            let floor = Cursor::new(&raw[raw.len() - 4..]).i32()?;
            let parts = s.owner(&raw)?.0;
            areas.extend(s.boxes(&parts)?.into_iter().map(|b| (b, floor)));
        }
        Ok(Self { areas, tops })
    }

    fn floor(&self, s: &mut Scene, p: V3) -> Res<i32> {
        for ((id, centre, size), floor) in &self.areas {
            let q = s.to_local(*id, p)?;
            if (0..3).all(|i| (q[i] - centre[i]).abs() <= size[i] / 2.0) {
                return Ok(*floor);
            }
        }
        Ok(self.tops.iter().find(|t| t.1 > p[1]).map_or(0, |t| t.0))
    }
}

/// A box somewhere in the world.
struct Solid {
    centre: V3,
    /// Rows that turn a world offset into box units, where the box runs from -1 to 1.
    inverse: [V3; 3],
    /// Length of half the box along its own axes.
    half: V3,
    low: V3,
    high: V3,
    /// Seen from above.
    corners: [place::P; 4],
    wall: bool,
    /// Tier 2 and 3 D.O.T.S can hang on it.
    mount: bool,
    /// An L shaped wall. Only its outline is known.
    bent: bool,
}

fn cross(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
fn dot(a: V3, b: V3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

impl Solid {
    fn new(s: &mut Scene, id: i64, centre: V3, size: V3) -> Res<Option<Self>> {
        let c = s.to_world(id, centre)?;
        let mut axes = [[0.0; 3]; 3];
        for (i, axis) in axes.iter_mut().enumerate() {
            let mut p = centre;
            p[i] += size[i].abs().max(0.01) / 2.0;
            let q = s.to_world(id, p)?;
            *axis = std::array::from_fn(|k| q[k] - c[k]);
        }
        let volume = dot(axes[0], cross(axes[1], axes[2]));
        if volume.abs() < 1e-12 {
            return Ok(None);
        }
        let row = |a: V3, b: V3| cross(a, b).map(|v| v / volume);
        let reach: V3 = std::array::from_fn(|k| axes.iter().map(|a| a[k].abs()).sum());
        Ok(Some(Self {
            centre: c,
            inverse: [row(axes[1], axes[2]), row(axes[2], axes[0]), row(axes[0], axes[1])],
            half: axes.map(|a| dot(a, a).sqrt()),
            low: std::array::from_fn(|k| c[k] - reach[k]),
            high: std::array::from_fn(|k| c[k] + reach[k]),
            corners: [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].map(|(x, z)| [0, 2].map(|k| c[k] + axes[0][k] * x + axes[2][k] * z)),
            wall: false,
            mount: false,
            bent: false,
        }))
    }
    /// Whether a point is inside, or within `slack` metres of it.
    fn holds(&self, p: V3, slack: f32) -> bool {
        let d = std::array::from_fn(|i| p[i] - self.centre[i]);
        // Slack is for the sides, not for the height.
        (0..3).all(|i| dot(self.inverse[i], d).abs() <= 1.0 + if i == 1 && slack < 0.0 { 0.0 } else { slack / self.half[i] })
    }
}

/// Size of a mesh: centre and full size of the box around it.
fn mesh_box(raw: &[u8]) -> io::Result<(V3, V3)> {
    let mut c = Cursor::new(raw);
    c.string()?;
    let (mut low, mut high) = ([f32::MAX; 3], [f32::MIN; 3]);
    for _ in 0..c.count()? {
        c.take(24)?;
        let (mid, half) = (vec3(&mut c)?, vec3(&mut c)?);
        for i in 0..3 {
            low[i] = low[i].min(mid[i] - half[i]);
            high[i] = high[i].max(mid[i] + half[i]);
        }
    }
    Ok((std::array::from_fn(|i| (low[i] + high[i]) / 2.0), std::array::from_fn(|i| high[i] - low[i])))
}

/// Walls and furniture on the layers the game counts when it works out where ghosts can walk.
/// Also returns the leaves of doors, with the object they are on.
fn solids(s: &mut Scene, data: &Path) -> Res<(Vec<Solid>, Vec<(i64, Solid)>)> {
    const LAYERS: [i32; 5] = [0, 11, 13, 25, 26];
    const WALLS: i32 = 13;
    const DOORS: i32 = 14;
    let ids: Vec<(i64, bool)> = s.file.objects.iter()
        .filter(|o| o.class_id == BOX_COLLIDER || o.class_id == MESH_COLLIDER).map(|o| (o.path_id, o.class_id == MESH_COLLIDER)).collect();
    let mut files: HashMap<i32, Option<SerializedFile>> = HashMap::new();
    let mut meshes: HashMap<(i32, i64), Option<(V3, V3)>> = HashMap::new();
    let (mut out, mut leaves) = (Vec::new(), Vec::new());
    for (id, mesh) in ids {
        let raw = s.file.raw(id)?;
        // Byte 36 marks triggers, which nothing bumps into.
        if raw.len() < 60 || raw[36] != 0 {
            continue;
        }
        let object = s.file.raw(Cursor::new(&raw).ptr()?.1)?;
        let mut c = Cursor::new(&object);
        let transform = ptrs(&mut c)?.first().map_or(0, |p| p.1);
        let layer = c.i32()?;
        c.string()?;
        c.i16()?; // tag
        if !(LAYERS.contains(&layer) || layer == DOORS) || c.u8()? == 0 {
            continue;
        }
        let mut c = Cursor::new(&raw[raw.len() - if mesh { 12 } else { 24 }..]);
        let (centre, size) = if mesh {
            let key = c.ptr()?;
            let found = meshes.entry(key).or_insert_with(|| {
                if key.0 == 0 {
                    return mesh_box(&s.file.raw(key.1).ok()?).ok();
                }
                let file = files.entry(key.0).or_insert_with(|| SerializedFile::open(&data.join(s.file.externals.get(key.0 as usize - 1)?)).ok());
                mesh_box(&file.as_mut()?.raw(key.1).ok()?).ok()
            });
            let Some(b) = *found else { continue };
            b
        } else {
            let size = vec3(&mut c)?;
            (vec3(&mut c)?, size)
        };
        let Some(mut b) = Solid::new(s, transform, centre, size)? else { continue };
        if layer == DOORS {
            // Handles and locks are small, a leaf is not.
            if b.high[1] - b.low[1] > 1.2 && b.half[0].max(b.half[2]) > 0.25 {
                leaves.push((transform, b));
            }
            continue;
        }
        // The box around an L shaped corner piece would fill the room, so it only counts between rooms.
        b.wall = layer == WALLS;
        // Floor and lights are the other layers.
        b.mount = b.wall || layer == 0;
        b.bent = b.wall && (b.high[0] - b.low[0]).min(b.high[2] - b.low[2]) > 0.6;
        out.push(b);
    }
    Ok((out, leaves))
}

/// Rooms whose floors differ less than this are on the same storey.
const STOREY: f32 = 1.5;

/// Everything needed to work out one room.
struct Work {
    label: String,
    at: V3,
    boxes: Vec<Solid>,
    /// The boxes the ghost picks random places from.
    areas: Vec<[place::P; 3]>,
}

/// Boxes with a free view between them are one part. `own` is the box of each square, from 1.
/// Returns the part of each box, from 1, largest first.
fn parts(boxes: &[Solid], own: &[u8], open: &[bool], width: usize) -> Vec<u8> {
    let mut part: Vec<u8> = (1..=boxes.len() as u8).collect();
    // How many squares two boxes share a free edge on.
    let mut links: HashMap<(u8, u8), usize> = HashMap::new();
    for i in (0..own.len()).filter(|i| own[*i] > 0 && open[*i]) {
        for n in [i + 1, i + width] {
            if n < own.len() && own[n] > 0 && own[n] != own[i] && open[n] {
                *links.entry((own[i].min(own[n]), own[i].max(own[n]))).or_default() += 1;
            }
        }
    }
    for ((a, b), _) in links.into_iter().filter(|l| l.1 >= 2) {
        let (from, to) = (part[a as usize - 1].max(part[b as usize - 1]), part[a as usize - 1].min(part[b as usize - 1]));
        part.iter_mut().filter(|p| **p == from).for_each(|p| *p = to);
    }
    let area = |p: u8| -> f32 { boxes.iter().zip(&part).filter(|(_, q)| **q == p).map(|(b, _)| b.half[0] * b.half[2]).sum() };
    let mut order = part.clone();
    order.sort_unstable();
    order.dedup();
    order.sort_by(|a, b| area(*b).total_cmp(&area(*a)));
    part.iter().map(|p| order.iter().position(|o| o == p).unwrap_or(0) as u8 + 1).collect()
}

/// Works out one storey. `mine` are the rooms on it. Returns the number and the finished parts of each room,
/// and the spots that serve two rooms.
fn furnish(works: &[Work], mine: &[usize], solids: &[Solid], doors: &[Solid]) -> (Vec<(usize, Room)>, Vec<Shared>, Plan) {
    let all: Vec<&Work> = mine.iter().map(|i| &works[*i]).collect();
    let edge = |i: usize, high: bool| all.iter().flat_map(|w| &w.boxes).map(|b| if high { b.high[i] } else { b.low[i] }).fold(if high { f32::MIN } else { f32::MAX }, if high { f32::max } else { f32::min });
    let start = [edge(0, false) - 0.7, edge(2, false) - 0.7];
    let size = [edge(0, true) + 0.7 - start[0], edge(2, true) + 0.7 - start[1]];
    let step = (size[0] * size[1] / 160_000.0).sqrt().max(0.2);
    let (width, height) = ((size[0] / step).ceil() as usize, (size[1] / step).ceil() as usize);
    let cells = width * height;
    let mut g = Grid { origin: start, step, width, height, room: vec![0; cells], part: vec![0; cells], walk: vec![false; cells], open: vec![false; cells], top: vec![0.0; cells], hard: vec![false; cells] };
    let at = |i: usize| [start[0] + ((i % width) as f32 + 0.5) * step, start[1] + ((i / width) as f32 + 0.5) * step];
    // Calls `f` for every square that a box can touch.
    let under = |b: &Solid, slack: f32, f: &mut dyn FnMut(usize, [f32; 2])| {
        let from = |k: usize, v: f32, n: usize| (((v - start[k]) / step).floor().max(0.0) as usize).min(n);
        for y in from(1, b.low[2] - slack, height)..from(1, b.high[2] + slack + step, height) {
            for x in from(0, b.low[0] - slack, width)..from(0, b.high[0] + slack + step, width) {
                let i = y * width + x;
                f(i, at(i));
            }
        }
    };
    // The box of each square in its room, whether it is well inside, and how many boxes are close.
    let mut own = vec![0u8; cells];
    let mut deep = vec![false; cells];
    let mut near: Vec<(u16, u16)> = vec![(0, 0); cells];
    let mut feet = vec![f32::MAX; cells];
    let mut outer = vec![false; cells];
    for (r, w) in all.iter().enumerate() {
        for (n, b) in w.boxes.iter().enumerate() {
            under(b, 0.6, &mut |i, p| {
                let within = |slack: f32| b.holds([p[0], b.centre[1], p[1]], slack);
                if !within(0.6) {
                    return;
                }
                feet[i] = feet[i].min(b.low[1]);
                outer[i] = true;
                if !within(0.4) {
                    return;
                }
                // Up to two different boxes, which makes it a strip between them.
                let id = (r * 16 + n) as u16 + 1;
                if near[i].0 == 0 { near[i].0 = id } else if near[i].0 != id { near[i].1 = id }
                if within(0.0) && g.room[i] == 0 {
                    g.room[i] = r as u16 + 1;
                    own[i] = n as u8 + 1;
                    feet[i] = b.low[1];
                }
                deep[i] |= within(-step);
            });
        }
    }
    // What stands on each square: whether a ghost fits, and how high it is.
    let mut free = vec![true; cells];
    let mut tall = vec![false; cells];
    for b in solids {
        under(b, step, &mut |i, p| {
            if b.mount && outer[i] && !b.bent && b.low[1] < feet[i] + 1.1 && b.high[1] > feet[i] + 1.3 && b.holds([p[0], feet[i] + 1.2, p[1]], if b.wall { step * 0.55 } else { 0.0 }) {
                g.hard[i] = true;
            }
            let inside = g.room[i] > 0;
            let strip = !inside && near[i].1 > 0;
            let edge = inside && !deep[i];
            if !(inside || strip) || (b.bent && !strip && !edge) {
                return;
            }
            // Between what a ghost steps over and its height.
            let (low, high) = (feet[i] + 0.4, feet[i] + 1.5);
            if b.low[1] >= high || b.high[1] <= low {
                return;
            }
            let y = b.centre[1].clamp(low, high);
            // Walls can be thinner than a square, so they reach out a little.
            let slack = if b.wall && !b.bent { step * 0.55 } else { 0.0 };
            if b.holds([p[0], y, p[1]], if strip || b.bent { slack } else { slack.max(0.15) }) {
                free[i] = false;
                if b.holds([p[0], y, p[1]], slack) {
                    tall[i] |= b.low[1] < feet[i] + 1.1 && b.high[1] > feet[i] + 1.1;
                    if b.low[1] < feet[i] + 0.8 {
                        g.top[i] = g.top[i].max(b.high[1] - feet[i]);
                    }
                }
            }
        });
    }
    for i in 0..cells {
        let inside = g.room[i] > 0 || near[i].1 > 0;
        g.walk[i] = inside && free[i];
        g.open[i] = inside && !tall[i];
    }
    // The leaf of a door fills its opening when it is closed. Doors count as open, for ghosts and for light.
    let floor = edge(1, false);
    let mut gates = Vec::new();
    for d in doors.iter().filter(|d| d.low[1] > floor - 1.0 && d.low[1] < floor + STOREY + 0.5) {
        gates.push([d.centre[0], d.centre[2]]);
        under(d, 0.3, &mut |i, p| {
            let q = [p[0] - d.centre[0], 0.0, p[1] - d.centre[2]];
            // Along the leaf as wide as it is, through it as thick as a wall.
            let (long, thin) = if d.half[0] >= d.half[2] { (0, 2) } else { (2, 0) };
            if feet[i] < f32::MAX && dot(d.inverse[long], q).abs() <= 0.95 && dot(d.inverse[thin], q).abs() * d.half[thin] <= 0.3 {
                g.walk[i] = true;
                g.open[i] = true;
                g.top[i] = 0.0;
            }
        });
    }
    // Some walls are hollow. What cannot be reached from a room is not a doorway.
    let mut reached: Vec<bool> = g.room.iter().map(|r| *r > 0).collect();
    let mut queue: Vec<usize> = (0..cells).filter(|i| reached[*i] && g.open[*i]).collect();
    while let Some(i) = queue.pop() {
        for n in [i.wrapping_sub(1), i + 1, i.wrapping_sub(width), i + width] {
            if n < cells && !reached[n] && g.open[n] {
                reached[n] = true;
                queue.push(n);
            }
        }
    }
    for i in (0..cells).filter(|i| !reached[*i]) {
        g.walk[i] = false;
        g.open[i] = false;
    }
    let mut areas = Vec::new();
    let mut split = Vec::new();
    for (r, w) in all.iter().enumerate() {
        let only: Vec<u8> = own.iter().zip(&g.room).map(|(o, room)| if *room as usize == r + 1 { *o } else { 0 }).collect();
        let part = parts(&w.boxes, &only, &g.open, width);
        for (i, o) in only.iter().enumerate().filter(|(_, o)| **o > 0) {
            g.part[i] = part[*o as usize - 1];
        }
        // The room's own two flat axes, both ways.
        let main = w.boxes.iter().max_by(|a, b| (a.half[0] * a.half[2]).total_cmp(&(b.half[0] * b.half[2])));
        let mut sides = Vec::new();
        for row in main.iter().flat_map(|b| [b.inverse[0], b.inverse[2]]) {
            let l = row[0].hypot(row[2]).max(1e-6);
            sides.extend([[row[0] / l, row[2] / l], [-row[0] / l, -row[2] / l]]);
        }
        areas.push(Area { boxes: w.areas.clone(), sides, parts: part.iter().copied().max().unwrap_or(0) });
        split.push(part);
    }
    let mut shapes = Vec::new();
    for b in solids.iter().filter(|b| !b.bent) {
        let feet = g.cell([b.centre[0], b.centre[2]]).filter(|i| outer[*i]).map_or(floor, |i| feet[i]);
        if b.low[1] < feet + 1.5 && b.high[1] > feet + 0.25 && (0..2).all(|k| b.high[k * 2] > start[k] && b.low[k * 2] < start[k] + size[k]) {
            shapes.push((b.corners, b.high[1] - feet, b.wall));
        }
    }
    // Low things first, so that tall ones are drawn over them.
    shapes.sort_by(|a, b| a.1.total_cmp(&b.1));
    let (picks, mut shared) = place::solve(&g, &areas, &gates);
    let mut rooms = Vec::new();
    for ((r, w), picks) in all.iter().enumerate().zip(picks) {
        let count = picks.len();
        for (n, picks) in picks.into_iter().enumerate() {
            let boxes: Vec<&Solid> = w.boxes.iter().zip(&split[r]).filter(|(_, p)| **p as usize == n + 1).map(|(b, _)| b).collect();
            let main = boxes.iter().max_by(|a, b| (a.half[0] * a.half[2]).total_cmp(&(b.half[0] * b.half[2])));
            rooms.push((mine[r], Room {
                label: if n == 0 { w.label.clone() } else { format!("{} ({})", w.label, n + 1) },
                part: (n + 1, count),
                whole: mine[r],
                centre: main.map_or([0.0; 2], |b| [b.centre[0], b.centre[2]]),
                picks,
                outline: boxes.iter().map(|b| b.corners).collect(),
            }));
        }
    }
    for s in &mut shared {
        for room in &mut s.rooms {
            room.0 = mine[room.0];
        }
    }
    (rooms, shared, Plan { grid: g, shapes })
}

#[derive(Clone)]
struct Spot {
    kind: Kind,
    at: V3,
    label: String,
}

struct Variation {
    name: String,
    floors: Vec<((i32, i64), i32, i64)>,
    fuse: Vec<i64>,
    cursed: [Vec<i64>; 7],
    /// The rooms that stay open.
    rooms: Vec<i64>,
}

fn variation(c: &mut Cursor) -> io::Result<Variation> {
    let ids = |c: &mut Cursor| -> io::Result<Vec<i64>> { Ok(ptrs(c)?.into_iter().map(|p| p.1).collect()) };
    let name = c.string()?;
    let floors = (0..c.count()?).map(|_| Ok((c.ptr()?, c.i32()?, c.ptr()?.1))).collect::<io::Result<_>>()?;
    ptrs(c)?; // doors to lock
    ptrs(c)?; // cameras
    let mut rooms = ids(c)?;
    ptrs(c)?; // objects to show
    ptrs(c)?; // objects to hide
    let fuse = ids(c)?;
    ptrs(c)?; // blocked zones
    rooms.extend(ids(c)?); // rooms used in hunts, which adds the corridors
    ptrs(c)?; // doors locked in hunts
    let mut cursed: [Vec<i64>; 7] = Default::default();
    for list in &mut cursed {
        *list = ids(c)?;
    }
    Ok(Variation { name, floors, fuse, cursed, rooms })
}

/// "ROOM_Upstairs Toilet" -> "Upstairs Toilet".
fn room_name(object: &str) -> Option<String> {
    let name = object.strip_prefix("ROOM_").or_else(|| object.strip_prefix("Room_"))?;
    Some(name.replace('_', " ").trim().to_owned())
}

pub fn load(data: &Path, number: usize, scripts: &HashMap<i64, String>) -> Res<Vec<View>> {
    let own = format!("level{number}");
    let mut s = Scene { file: SerializedFile::open(&data.join(&own))?, scripts, cache: HashMap::new() };
    s.file.load()?;

    let raw = s.one("MapController")?;
    let mut c = Cursor::new(&raw);
    c.take(84)?;
    let mut full = Vec::new();
    for _ in 0..c.count()? {
        let (number, id) = (c.i32()?, c.ptr()?.1);
        full.push((s.floor_sprite(id, &own)?, number, id));
    }

    let raw = s.one("LevelController")?;
    let (mut c, _) = fields(&raw)?;
    let variations = (0..c.count()?).map(|_| variation(&mut c)).collect::<io::Result<Vec<_>>>()?;
    c.take(36)?; // two rooms and the ghost, filled in while playing
    for _ in 0..3 {
        ptrs(&mut c)?; // doors, rooms, rooms
    }
    let fuse_spots: Vec<i64> = ptrs(&mut c)?.into_iter().map(|p| p.1).collect();

    let raw = s.one("CursedItemsController")?;
    let mut c = Cursor::new(&raw);
    c.take(116)?;
    let mut cursed: [Vec<i64>; 7] = Default::default();
    for list in &mut cursed {
        *list = ptrs(&mut c)?.into_iter().map(|p| p.1).collect();
    }

    // Things that are the same in every view.
    let mut shared = Vec::new();
    for (class, kind) in [
        ("HidingSpot", Kind::Hiding), ("ClosetZone", Kind::Closet), ("ExitLevel", Kind::Exit), ("Key", Kind::Key),
        ("Sink", Kind::Water), ("LightSwitch", Kind::Switch),
    ] {
        for raw in s.all(class)? {
            let parts = s.owner(&raw)?.0;
            shared.push(Spot { kind, at: s.position(parts[0])?, label: String::new() });
        }
    }
    let mut hinges = Vec::new();
    for class in ["HingeDoor", "ClothDoor", "SlidingDoor"] {
        for raw in s.all(class)? {
            hinges.push(s.owner(&raw)?.0[0]);
        }
    }
    let (solids, leaves) = solids(&mut s, data)?;
    let mut doors = Vec::new();
    for (transform, b) in leaves {
        // The leaf can sit a few levels below the object that has the hinge.
        let mut up = transform;
        for _ in 0..5 {
            if hinges.contains(&up) {
                doors.push(b);
                break;
            }
            up = s.transform(up)?.parent;
            if up == 0 {
                break;
            }
        }
    }
    // Height, position on the floor and the finished room.
    let mut works = Vec::new();
    for raw in s.all("LevelRoom")? {
        let (parts, object) = s.owner(&raw)?;
        let Some(label) = room_name(&object) else { continue };
        let mut c = Cursor::new(&raw);
        c.take(32)?;
        ptrs(&mut c)?;
        ptrs(&mut c)?;
        ptrs(&mut c)?;
        // Boxes that belong to the room but are left out when the ghost picks a place.
        let skipped: Vec<i64> = ptrs(&mut c)?.into_iter().map(|p| p.1).collect();
        let mut work = Work { label, at: [0.0; 3], boxes: Vec::new(), areas: Vec::new() };
        let ids: Vec<i64> = parts[1..].iter().copied().filter(|id| s.file.find(*id).is_some_and(|o| o.class_id == BOX_COLLIDER)).collect();
        for (id, (transform, centre, size)) in ids.into_iter().zip(s.boxes(&parts)?) {
            let Some(b) = Solid::new(&mut s, transform, centre, size)? else { continue };
            if !skipped.contains(&id) {
                let [a, b, _, d] = b.corners;
                work.areas.push([a, [b[0] - a[0], b[1] - a[1]], [d[0] - a[0], d[1] - a[1]]]);
            }
            work.boxes.push(b);
        }
        if work.boxes.is_empty() {
            continue;
        }
        if work.areas.is_empty() {
            work.areas = work.boxes.iter().map(|b| b.corners).map(|[a, b, _, d]| [a, [b[0] - a[0], b[1] - a[1]], [d[0] - a[0], d[1] - a[1]]]).collect();
        }
        // The largest box is the room itself, others are corners or side rooms.
        if let Some(b) = work.boxes.iter().max_by(|a, b| (a.half[0] * a.half[2]).total_cmp(&(b.half[0] * b.half[2]))) {
            work.at = b.centre;
        }
        works.push(work);
    }
    // Rooms on the same storey are worked out together, since light goes through open doors.
    let low = |w: &Work| w.boxes.iter().map(|b| b.low[1]).fold(f32::MAX, f32::min);
    let mut order: Vec<usize> = (0..works.len()).collect();
    order.sort_by(|a, b| low(&works[*a]).total_cmp(&low(&works[*b])));
    let mut storeys: Vec<Vec<usize>> = Vec::new();
    for i in order {
        match storeys.last_mut() {
            Some(s) if low(&works[i]) - low(&works[s[0]]) < STOREY => s.push(i),
            _ => storeys.push(vec![i]),
        }
    }
    let (mut done, mut pairs, mut plans_of) = (Vec::new(), Vec::new(), HashMap::new());
    for storey in &mut storeys {
        storey.sort_unstable();
        let (rooms, shared, plan) = furnish(&works, storey, &solids, &doors);
        let plan = Arc::new(plan);
        plans_of.extend(storey.iter().map(|i| (*i, plan.clone())));
        done.extend(rooms);
        pairs.extend(shared);
    }
    done.sort_by_key(|(i, r)| (*i, r.part.0));
    let mut rooms = Vec::new();
    for (i, room) in done {
        let at = [room.centre[0], works[i].at[1], room.centre[1]];
        shared.push(Spot { kind: Kind::Room, at, label: room.label.clone() });
        rooms.push((at, room));
    }
    let heights = Heights::read(&mut s)?;

    let mut fuse = fuse_spots;
    if fuse.is_empty() {
        for raw in s.all("FuseBox")? {
            fuse.push(s.owner(&raw)?.0[0]);
        }
    }
    let mut plans = vec![("Whole map".to_owned(), None, full, fuse, cursed)];
    for v in variations {
        let mut open = Vec::new();
        for id in v.rooms {
            let raw = s.file.raw(id)?;
            let parts = s.owner(&raw)?.0;
            open.extend(s.boxes(&parts)?);
        }
        // "Small Map 1 (West_GroundFloor)" -> "West GroundFloor"
        let name = v.name.split(['(', ')']).nth(1).unwrap_or(&v.name).replace('_', " ");
        let floors = v.floors.into_iter().map(|(p, n, id)| Ok((s.sprite(p, &own)?, n, id))).collect::<Res<_>>()?;
        plans.push((name, Some(open), floors, v.fuse, v.cursed));
    }

    let mut views = Vec::new();
    for (name, open, plan, fuse, cursed) in plans {
        let restricted = open.is_some();
        let mut floors: Vec<Floor> = plan.iter().map(|(sprite, number, _)| Floor { number: *number, sprite: sprite.clone(), markers: Vec::new(), rooms: Vec::new(), pairs: Vec::new(), metres: [[0.0; 2]; 3], plan: None }).collect();
        let mut spots = Vec::new();
        for id in fuse {
            spots.push(Spot { kind: Kind::FuseBox, at: s.position(id)?, label: String::new() });
        }
        for (kind, ids) in Kind::CURSED.into_iter().zip(cursed) {
            for id in ids {
                spots.push(Spot { kind, at: s.position(id)?, label: String::new() });
            }
        }
        for spot in &shared {
            let mut inside = open.is_none();
            for (id, centre, size) in open.iter().flatten() {
                let q = s.to_local(*id, spot.at)?;
                // Half a metre of slack, since switches and doors sit in the walls.
                inside |= (0..3).all(|i| (q[i] - centre[i]).abs() <= size[i] / 2.0 + 0.5);
            }
            if inside {
                spots.push(spot.clone());
            }
        }
        for spot in &spots {
            let number = heights.floor(&mut s, spot.at)?;
            // A single floor map shows everything, whatever its height.
            let i = if floors.len() == 1 && !restricted { Some(0) } else { floors.iter().position(|f| f.number == number) };
            let Some(i) = i else { continue };
            let id = plan[i].2;
            let t = s.transform(id)?;
            let p = s.to_local(id, spot.at)?;
            let at = [p[0] / t.size[0] + t.pivot[0], 1.0 - (p[1] / t.size[1] + t.pivot[1])];
            if at.iter().all(|x| (0.0..=1.0).contains(x)) {
                floors[i].markers.push(Marker { kind: spot.kind, at, label: spot.label.clone() });
            }
        }
        for (at, room) in &rooms {
            let mut inside = open.is_none();
            for (id, centre, size) in open.iter().flatten() {
                let q = s.to_local(*id, *at)?;
                inside |= (0..3).all(|i| (q[i] - centre[i]).abs() <= size[i] / 2.0 + 0.1);
            }
            let number = heights.floor(&mut s, *at)?;
            let i = if floors.len() == 1 && !restricted { Some(0) } else { floors.iter().position(|f| f.number == number) };
            if let (true, Some(i)) = (inside, i) {
                floors[i].rooms.push(room.clone());
            }
        }
        for floor in &mut floors {
            // Only if both rooms are on this floor and open in this version of the map.
            let here = |n: usize| floor.rooms.iter().any(|r| r.whole == n);
            floor.plan = floor.rooms.first().and_then(|r| plans_of.get(&r.whole)).cloned();
            floor.pairs = pairs.iter().filter(|p| p.rooms.iter().all(|r| here(r.0))).cloned().collect();
        }
        for (i, floor) in floors.iter_mut().enumerate() {
            let id = plan[i].2;
            let t = s.transform(id)?;
            let mut to = |p: V3| -> Res<[f32; 2]> {
                let p = s.to_local(id, p)?;
                Ok([p[0] / t.size[0] + t.pivot[0], 1.0 - (p[1] / t.size[1] + t.pivot[1])])
            };
            let zero = to([0.0; 3])?;
            let (x, z) = (to([10.0, 0.0, 0.0])?, to([0.0, 0.0, 10.0])?);
            floor.metres = [zero, std::array::from_fn(|k| (x[k] - zero[k]) / 10.0), std::array::from_fn(|k| (z[k] - zero[k]) / 10.0)];
        }
        floors.sort_by_key(|f| f.number);
        views.push(View { name, restricted, floors });
    }
    Ok(views)
}

/// Turns raw texture data into rows of RGBA, top row first.
fn decode(format: i32, w: usize, h: usize, data: &[u8]) -> Res<Vec<u8>> {
    let n = w * h;
    let need = |bytes: usize| data.get(..bytes).ok_or("the picture is cut short");
    let blocks = w.div_ceil(4) * h.div_ceil(4);
    let mut px = vec![0u32; n];
    let pixels: Vec<[u8; 4]> = match format {
        1 => need(n)?.iter().map(|a| [255, 255, 255, *a]).collect(),
        3 => need(n * 3)?.chunks_exact(3).map(|p| [p[0], p[1], p[2], 255]).collect(),
        4 => need(n * 4)?.chunks_exact(4).map(|p| [p[0], p[1], p[2], p[3]]).collect(),
        5 => need(n * 4)?.chunks_exact(4).map(|p| [p[1], p[2], p[3], p[0]]).collect(),
        14 => need(n * 4)?.chunks_exact(4).map(|p| [p[2], p[1], p[0], p[3]]).collect(),
        10 | 12 | 25 | 28 | 29 => {
            match format {
                10 => texture2ddecoder::decode_bc1(need(blocks * 8)?, w, h, &mut px)?,
                12 => texture2ddecoder::decode_bc3(need(blocks * 16)?, w, h, &mut px)?,
                25 => texture2ddecoder::decode_bc7(need(blocks * 16)?, w, h, &mut px)?,
                _ => texture2ddecoder::decode_unity_crunch(data, w, h, &mut px)?,
            }
            px.iter().map(|p| p.to_le_bytes()).map(|[b, g, r, a]| [r, g, b, a]).collect()
        }
        _ => return Err(format!("unknown picture format {format}").into()),
    };
    Ok(pixels.chunks(w).rev().flatten().flatten().copied().collect())
}

/// Bytes that a file keeps in its .resS neighbour.
pub fn stream(data: &Path, path: &str, offset: u64, size: usize) -> Res<Vec<u8>> {
    use std::io::{Read, Seek, SeekFrom};
    let mut f = std::fs::File::open(data.join(path.rsplit('/').next().unwrap_or_default()))?;
    if offset + size as u64 > f.metadata()?.len() {
        return Err("the picture file is cut short".into());
    }
    f.seek(SeekFrom::Start(offset))?;
    let mut out = vec![0; size];
    f.read_exact(&mut out)?;
    Ok(out)
}

/// Reads a texture, up to `halve` times at half size when the file has smaller copies.
pub fn texture(data: &Path, raw: &[u8], halve: u32) -> Res<Picture> {
    let mut c = Cursor::new(raw);
    c.string()?;
    c.i32()?; // flags
    let (mut w, mut h) = (c.count()?, c.count()?);
    c.take(8)?;
    let format = c.i32()?;
    let copies = c.i32()?;
    c.take(4)?; // flags
    c.string()?;
    c.take(4 + 4 + 40)?; // streaming, image count, sampler settings, colour space
    let n = c.count()?;
    c.take(n)?; // platform data
    c.align();
    let n = c.count()?;
    let whole;
    let mut bytes = if n > 0 {
        c.take(n)?
    } else {
        let (offset, size) = (c.i64()? as u64, c.count()?);
        whole = stream(data, &c.string()?, offset, size)?;
        &whole
    };
    for _ in 1..copies.min(halve as i32 + 1) {
        let size = match format {
            10 => w.div_ceil(4) * h.div_ceil(4) * 8,
            12 | 25 => w.div_ceil(4) * h.div_ceil(4) * 16,
            1 => w * h,
            3 => w * h * 3,
            4 | 5 | 14 => w * h * 4,
            _ => break,
        };
        bytes = bytes.get(size..).ok_or("the picture is cut short")?;
        (w, h) = ((w / 2).max(1), (h / 2).max(1));
    }
    Ok(Picture { size: [w, h], rgba: decode(format, w, h, bytes)? })
}

/// Where a sprite sits on its texture: file, texture and x, y, width, height from the bottom left.
pub fn placed(f: &mut SerializedFile, own: &str, id: i64) -> Res<(Sprite, [f32; 4])> {
    let raw = f.raw(id)?;
    let mut c = Cursor::new(&raw);
    c.string()?;
    let rect = [c.f32()?, c.f32()?, c.f32()?, c.f32()?];
    c.take(8 + 16 + 4 + 8 + 4 + 4)?; // offset, border, scale, pivot, extrude, polygon flag
    c.take(16 + 8)?; // key
    for _ in 0..c.count()? {
        c.string()?; // atlas tags
    }
    if c.ptr()?.1 != 0 {
        return Err("the picture is packed in an atlas".into());
    }
    let (other, texture) = c.ptr()?;
    let file = if other == 0 { own } else { f.externals.get(other as usize - 1).ok_or("bad file number")? };
    Ok(((file.to_owned(), texture), rect))
}

pub fn picture(data: &Path, (file, id): &Sprite) -> Res<Picture> {
    let mut f = SerializedFile::open(&data.join(file))?;
    let ((other, id), _) = placed(&mut f, file, *id)?;
    if other != *file {
        f = SerializedFile::open(&data.join(other))?;
    }
    texture(data, &f.raw(id)?, 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours_and_row_order() {
        // One BC1 block: rows 0-3 red, except the bottom row in file order, which is blue.
        let red_blue = [0x00, 0xf8, 0x1f, 0x00, 0x55, 0, 0, 0];
        let out = decode(10, 4, 4, &red_blue).unwrap();
        assert_eq!(&out[..4], &[255, 0, 0, 255]);
        assert_eq!(&out[48..52], &[0, 0, 255, 255]);
        let raw = [1, 2, 3, 4, 5, 6, 7, 8];
        assert_eq!(decode(4, 1, 2, &raw).unwrap(), [5, 6, 7, 8, 1, 2, 3, 4]);
        assert!(decode(4, 2, 2, &raw).is_err());
    }

    #[test]
    fn quarter_turn() {
        let h = std::f32::consts::FRAC_1_SQRT_2;
        let v = rotate([0.0, h, 0.0, h], [0.0, 0.0, 1.0]);
        assert!((v[0] - 1.0).abs() < 1e-5 && v[2].abs() < 1e-5);
    }
}
