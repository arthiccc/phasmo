//! Reads the game's own map screen: floor pictures, and where things can be on them.
use crate::game::{fields, objects};
use crate::unity::{Cursor, SerializedFile, BOX_COLLIDER, MONO_BEHAVIOUR, RECT_TRANSFORM};
use std::collections::HashMap;
use std::error::Error;
use std::io;
use std::path::Path;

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

fn rotate(q: [f32; 4], v: V3) -> V3 {
    let [x, y, z, w] = q;
    let c = [y * v[2] - z * v[1] + w * v[0], z * v[0] - x * v[2] + w * v[1], x * v[1] - y * v[0] + w * v[2]];
    [v[0] + 2.0 * (y * c[2] - z * c[1]), v[1] + 2.0 * (z * c[0] - x * c[2]), v[2] + 2.0 * (x * c[1] - y * c[0])]
}

fn vec3(c: &mut Cursor) -> io::Result<V3> {
    Ok([c.f32()?, c.f32()?, c.f32()?])
}

fn ptrs(c: &mut Cursor) -> io::Result<Vec<(i32, i64)>> {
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
    for raw in s.all("LevelRoom")? {
        let (parts, object) = s.owner(&raw)?;
        let Some(label) = room_name(&object) else { continue };
        // The largest box is the room itself, others are corners.
        let area = |b: &(i64, V3, V3)| b.2[0] * b.2[2];
        if let Some((id, centre, _)) = s.boxes(&parts)?.into_iter().max_by(|a, b| area(a).total_cmp(&area(b))) {
            shared.push(Spot { kind: Kind::Room, at: s.to_world(id, centre)?, label });
        }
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
        let mut floors: Vec<Floor> = plan.iter().map(|(sprite, number, _)| Floor { number: *number, sprite: sprite.clone(), markers: Vec::new() }).collect();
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

pub fn picture(data: &Path, (file, id): &Sprite) -> Res<Picture> {
    let mut f = SerializedFile::open(&data.join(file))?;
    let raw = f.raw(*id)?;
    let mut c = Cursor::new(&raw);
    c.string()?;
    c.take(16 + 8 + 16 + 4 + 8 + 4 + 4)?; // rect, offset, border, scale, pivot, extrude, polygon flag
    c.take(16 + 8)?; // key
    for _ in 0..c.count()? {
        c.string()?; // atlas tags
    }
    if c.ptr()?.1 != 0 {
        return Err("the picture is packed in an atlas".into());
    }
    let (other, texture) = c.ptr()?;
    if other != 0 {
        let file = f.externals.get(other as usize - 1).ok_or("bad file number")?.clone();
        f = SerializedFile::open(&data.join(file))?;
    }

    let raw = f.raw(texture)?;
    let mut c = Cursor::new(&raw);
    c.string()?;
    c.i32()?; // flags
    let (w, h) = (c.count()?, c.count()?);
    c.take(8)?;
    let format = c.i32()?;
    c.take(8)?; // mip count, flags
    c.string()?;
    c.take(4 + 4 + 40)?; // streaming, image count, sampler settings, colour space
    let n = c.count()?;
    c.take(n)?;
    c.align();
    let n = c.count()?;
    if n > 0 {
        return Ok(Picture { size: [w, h], rgba: decode(format, w, h, c.take(n)?)? });
    }
    let offset = c.i64()? as u64;
    let size = c.count()?;
    let path = c.string()?;
    let name = path.rsplit('/').next().unwrap_or_default();
    let bytes = {
        use std::io::{Read, Seek, SeekFrom};
        let mut f = std::fs::File::open(data.join(name))?;
        if offset + size as u64 > f.metadata()?.len() {
            return Err("the picture file is cut short".into());
        }
        f.seek(SeekFrom::Start(offset))?;
        let mut out = vec![0; size];
        f.read_exact(&mut out)?;
        out
    };
    Ok(Picture { size: [w, h], rgba: decode(format, w, h, &bytes)? })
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
