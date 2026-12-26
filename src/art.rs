//! Pictures for the collection, read from the game when they are needed: card and badge images, and trophies drawn from their 3D models.
use crate::collect::Item;
use crate::game::Res;
use crate::level::{self, ptrs, rotate, vec3, Picture, Sprite};
use crate::unity::{Cursor, SerializedFile, MONO_BEHAVIOUR};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

type V3 = [f32; 3];
const CARDS: &str = "sharedassets0.assets";
// they called the lobby level2. ok. sure
const LOBBY: &str = "level2";
const RESOURCE_MANAGER: i32 = 147;
const SPRITE: i32 = 213;
const TEXTURE: i32 = 28;
const TRANSFORM: i32 = 4;
const RECT_TRANSFORM: i32 = 224;
const MESH_FILTER: i32 = 33;
const MESH_RENDERER: i32 = 23;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Art {
    Sprite(Sprite),
    /// An object in the lobby.
    Model(i64),
}

/// The pictures of one item. The first is the main one.
#[derive(Clone, Debug, Default)]
pub struct Arts {
    pub main: Option<Art>,
    /// The shiny layer of a foil card.
    pub foil: Option<Art>,
    /// Badges that move have more than one.
    pub frames: Vec<Art>,
}

/// Every object of a class, with its id.
fn all(f: &mut SerializedFile, names: &HashMap<i64, String>, classes: &[&str]) -> Res<Vec<(i64, Vec<u8>)>> {
    let globals = f.externals.iter().position(|e| e == "globalgamemanagers.assets").map(|i| i as i32 + 1);
    let ids: Vec<i64> = f.objects.iter().filter(|o| o.class_id == MONO_BEHAVIOUR && f.scripts.get(o.script.max(0) as usize)
        .is_some_and(|(file, id)| Some(*file) == globals && names.get(id).is_some_and(|n| classes.contains(&n.as_str())))).map(|o| o.path_id).collect();
    ids.into_iter().map(|id| Ok((id, f.raw(id)?))).collect()
}

struct Theme {
    badges: Vec<Art>,
    card: Option<Art>,
    foil: Option<Art>,
}

struct Cosmetic {
    icon: String,
    category: i32,
    about: String,
    theme: i64,
    foil: bool,
    /// The foil version of this one.
    other: i64,
}

fn cosmetic(raw: &[u8], badge: bool) -> Res<Cosmetic> {
    let (mut c, _) = crate::game::fields(raw)?;
    let icon = c.string()?;
    let category = c.i32()?;
    c.string()?; // name
    let about = c.string()?;
    let mut out = Cosmetic { icon, category, about, theme: 0, foil: false, other: 0 };
    if badge {
        c.i32()?; // price
        c.string()?; // requirement
        c.string()?; // promotion
        c.take(5 * 4 + 4)?; // level, prestige, premium, source, collaboration, limited time
        c.string()?; // first day
        c.string()?; // last day
        c.string()?; // id
        out.theme = c.ptr()?.1;
        out.foil = c.i32()? != 0;
        c.take(8)?; // foil without base, has a foil version
        out.other = c.ptr()?.1;
    }
    Ok(out)
}

/// Finds the pictures of ID cards, badges and charms, by the key of the text that tells how to get them.
fn cards(data: &Path, scripts: &HashMap<i64, String>) -> Res<HashMap<String, Arts>> {
    let mut f = SerializedFile::open(&data.join(CARDS))?;
    let externals = f.externals.clone();
    let sprite = |(file, id): (i32, i64)| -> Option<Art> {
        let name = if file == 0 { CARDS } else { externals.get(file as usize - 1)? };
        (id != 0).then(|| Art::Sprite((name.to_owned(), id)))
    };
    let mut themes = HashMap::new();
    for (id, raw) in all(&mut f, scripts, &["Prestige"])? {
        let (mut c, _) = crate::game::fields(&raw)?;
        c.i32()?; // role
        let badges = ptrs(&mut c)?.into_iter().filter_map(sprite).collect();
        themes.insert(id, Theme { badges, card: sprite(c.ptr()?), foil: sprite(c.ptr()?) });
    }
    let mut list = Vec::new();
    for (id, raw) in all(&mut f, scripts, &["BadgeCosmeticData"])? {
        list.push((id, cosmetic(&raw, true)?));
    }
    let mut out: HashMap<String, Arts> = HashMap::new();
    let arts = |x: &Cosmetic| -> Option<Arts> {
        let t = themes.get(&x.theme)?;
        Some(if x.category == 100 {
            Arts { main: t.card.clone(), foil: t.foil.clone().filter(|f| x.foil && Some(f) != t.card.as_ref()), frames: Vec::new() }
        } else {
            Arts { main: t.badges.first().cloned(), foil: None, frames: if t.badges.len() > 1 { t.badges.clone() } else { Vec::new() } }
        })
    };
    let key = |x: &Cosmetic| {
        let base = x.about.trim_end_matches("_Desc");
        // Some cards carry the text of the badge, and the other way around.
        match x.category {
            100 => base.replace("SpecialBadge_", "IDBadge_"),
            300 => base.replace("IDBadge_", "SpecialBadge_"),
            _ => base.to_owned(),
        }
    };
    // Prestige 1 to 10 come before their foil versions at 11 to 20, which are not linked to each other.
    for (_, x) in list.iter().filter(|(_, x)| !x.foil) {
        let Some(a) = arts(x) else { continue };
        out.entry(format!("{}#1", key(x))).or_insert(a);
        if let Some(a) = list.iter().find(|(id, _)| *id == x.other).and_then(|(_, x)| arts(x)) {
            out.entry(format!("{}#2", key(x))).or_insert(a);
        }
    }
    let linked: Vec<i64> = list.iter().map(|(_, x)| x.other).collect();
    for (_, x) in list.iter().filter(|(id, x)| x.foil && !linked.contains(id)) {
        let base = key(x);
        let n = if out.contains_key(&format!("{base}#1")) { 2 } else { 1 };
        if let Some(a) = arts(x) {
            out.entry(format!("{base}#{n}")).or_insert(a);
        }
    }

    // Charms name their icon, and a table in another file says where that is.
    let charms: Vec<Cosmetic> = all(&mut f, scripts, &["ClothingCosmeticData"])?.iter().filter_map(|(_, raw)| cosmetic(raw, false).ok())
        .filter(|x| x.about.starts_with("Custom_Slot_Charm_")).collect();
    let icons = icons(data, &charms.iter().map(|x| x.icon.to_lowercase()).collect::<Vec<_>>()).unwrap_or_default();
    for x in charms {
        if let Some(s) = icons.get(&x.icon.to_lowercase()) {
            out.insert(format!("{}#1", key(&x)), Arts { main: Some(Art::Sprite(s.clone())), ..Default::default() });
        }
    }
    Ok(out)
}

fn icons(data: &Path, wanted: &[String]) -> Res<HashMap<String, Sprite>> {
    let mut f = SerializedFile::open(&data.join("globalgamemanagers"))?;
    let id = f.objects.iter().find(|o| o.class_id == RESOURCE_MANAGER).ok_or("no table of resources")?.path_id;
    let raw = f.raw(id)?;
    let mut c = Cursor::new(&raw);
    let mut found: Vec<(String, i32, i64)> = Vec::new();
    for _ in 0..c.count()? {
        let name = c.string()?;
        let (file, id) = c.ptr()?;
        if wanted.contains(&name) {
            found.push((name, file, id));
        }
    }
    let mut files: HashMap<i32, SerializedFile> = HashMap::new();
    let mut out: HashMap<String, Sprite> = HashMap::new();
    for class in [SPRITE, TEXTURE] {
        for (name, file, id) in &found {
            let Some(path) = f.externals.get((*file as usize).wrapping_sub(1)) else { continue };
            if !files.contains_key(file) {
                files.insert(*file, SerializedFile::open(&data.join(path))?);
            }
            if files[file].find(*id).is_some_and(|o| o.class_id == class) && !out.contains_key(name) {
                out.insert(name.clone(), (path.clone(), *id));
            }
        }
    }
    Ok(out)
}

/// Lobby objects of achievements that are not named after the title.
const TROPHIES: &[(&str, &str)] = &[
    ("I", "Prestige 1"), ("II", "Prestige 2"), ("III", "Prestige 3"), ("No More Training Wheels", "Training"), ("Flawless Execution", "Flawless Exectution"),
    ("Bronze Hunter", "Apoc_Bronze"), ("Silver Hunter", "Apoc_Silver"), ("Gold Hunter", "Apoc_Gold"),
];

/// Gives every item its pictures. `lobby` holds the names and ids of what stands in the lobby.
pub fn attach(items: &mut [Item], lobby: &[(String, i64)], data: &Path, scripts: &HashMap<i64, String>) -> Res<()> {
    for i in items.iter_mut().filter(|i| i.set == 2) {
        let alias = TROPHIES.iter().find(|t| t.0 == i.name).map(|t| t.1);
        i.art.main = lobby.iter().find(|(n, _)| match alias {
            Some(a) => n == a,
            None => n.trim() == i.name || n.trim().ends_with(&format!(" {}", i.name)),
        }).map(|(_, id)| Art::Model(*id));
    }
    let mut found = cards(data, scripts)?;
    for i in items.iter_mut() {
        if let Some(a) = found.remove(&i.key) {
            i.art = a;
        }
    }
    Ok(())
}

#[derive(Default)]
pub(crate) struct Part {
    /// The object it belongs to.
    pub(crate) name: String,
    pub(crate) points: Vec<V3>,
    pub(crate) normals: Vec<V3>,
    pub(crate) uv: Vec<[f32; 2]>,
    pub(crate) faces: Vec<[u32; 3]>,
    pub(crate) colour: V3,
    pub(crate) skin: Option<Arc<Picture>>,
    /// See-through where the texture is.
    pub(crate) cut: bool,
    /// Shines on its own: a texture and its colour.
    pub(crate) shine: Option<(Arc<Picture>, V3)>,
    /// It is a lamp that is off until something happens.
    pub(crate) lamp: bool,
    /// How far each point is along the row of lights or the tube, from 0 to 1.
    pub(crate) along: Vec<f32>,
}

/// A place on a screen: its middle, and half its width and height.
#[derive(Clone, Debug)]
pub struct Spot {
    pub name: String,
    mid: V3,
    right: V3,
    up: V3,
}

/// What moves or shines right now.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pose {
    /// Where the needle points, in degrees.
    pub needle: Option<f32>,
    /// How much of the row of lights is on, or of the tube is full.
    pub part: Option<f32>,
    /// The colour of the lamps that are on.
    pub lamp: Option<V3>,
    /// A closer look: what is in the middle, from -1 to 1, and how many times larger.
    pub near: Option<([f32; 2], f32)>,
}

/// An object from the lobby, centred on zero.
pub struct Model {
    parts: Vec<Part>,
    /// The distance to the furthest point.
    radius: f32,
    /// The angle that shows its front.
    pub view: (f32, f32),
    /// To the right, up and away, seen from the front.
    base: [V3; 3],
    /// What the needle turns around: place, axis, and where it points as it is.
    hub: Option<(V3, V3, f32)>,
    pub spots: Vec<Spot>,
}

const PLAIN: [V3; 3] = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
const NEEDLE: &str = "Needle";

/// Reads pictures and models, and keeps the files and textures it has already seen.
pub struct Reader {
    pub(crate) data: PathBuf,
    files: HashMap<String, SerializedFile>,
    skins: HashMap<Sprite, Option<Arc<Picture>>>,
    /// The level file with the equipment, and its items by lower case name.
    kit: Option<(String, HashMap<String, i64>)>,
}

/// The open shape of each writing book, and how many different pages the ghost can write.
// u handed a murderer a pen
pub const BOOKS: [(&str, usize); 3] = [("Notepad_Open", 3), ("Open_Book_1", 7), ("Writing_Book_3", 3)];

fn book_page(tier: usize, page: usize) -> String {
    let n = page % BOOKS[tier.min(2)].1 + 1;
    match tier {
        0 => format!("Notepad_Writing 1 Mask {n}_AlbedoTransparency"),
        1 => format!("Leather Ghost Book_Leather Book Writing {n}_AlbedoTransparency"),
        _ => format!("Ghost writing 3_3 Writing {n}_AlbedoTransparency"),
    }
}

pub(crate) struct Mesh {
    /// First index, number of indices and the number added to each.
    pub(crate) groups: Vec<(usize, usize, u32)>,
    pub(crate) points: Vec<V3>,
    pub(crate) normals: Vec<V3>,
    pub(crate) uv: Vec<[f32; 2]>,
    pub(crate) indices: Vec<u32>,
    /// Which four bones move each point, and how much.
    pub(crate) held: Vec<[(usize, f32); 4]>,
    /// From the shape to each bone, row by row.
    pub(crate) bind: Vec<[[f32; 4]; 3]>,
}

// 16 bit floats: for when u want math but worse
fn half(v: u16) -> f32 {
    let (sign, e, m) = (if v >> 15 == 1 { -1.0 } else { 1.0 }, (v >> 10 & 31) as i32, (v & 1023) as f32);
    sign * if e == 0 { m * 2f32.powi(-24) } else { (1.0 + m / 1024.0) * 2f32.powi(e - 15) }
}

pub(crate) fn mesh(data: &Path, raw: &[u8]) -> Res<Mesh> {
    let mut c = Cursor::new(raw);
    c.string()?;
    let mut groups = Vec::new();
    for _ in 0..c.count()? {
        let (first, count, shape, base) = (c.count()?, c.count()?, c.i32()?, c.i32()? as u32);
        c.take(8 + 24)?; // vertices, box
        if shape == 0 {
            groups.push((first, count, base));
        }
    }
    let skip = |c: &mut Cursor, size: usize| -> std::io::Result<()> {
        let n = c.count()?;
        c.take(n * size)?;
        c.align();
        Ok(())
    };
    skip(&mut c, 40)?; // blend shapes: vertices, shapes, channels, weights
    skip(&mut c, 12)?;
    for _ in 0..c.count()? {
        c.string()?;
        c.take(12)?;
    }
    skip(&mut c, 4)?;
    let mut bind = Vec::new();
    for _ in 0..c.count()? {
        let mut m = [[0.0; 4]; 3];
        for row in &mut m {
            for v in row {
                *v = c.f32()?;
            }
        }
        c.take(16)?;
        bind.push(m);
    }
    skip(&mut c, 4)?; // bone names
    c.take(4)?;
    skip(&mut c, 24)?; // bone boxes
    skip(&mut c, 4)?; // bone weights
    if c.u8()? != 0 {
        return Err("the model is compressed".into());
    }
    c.take(3)?;
    let wide = c.i32()? != 0;
    let n = c.count()?;
    let index = c.take(n)?;
    c.align();
    let count = c.count()?;
    let mut channels = Vec::new();
    for _ in 0..c.count()? {
        let b = c.take(4)?;
        channels.push((b[0] as usize, b[1] as usize, b[2], (b[3] & 15) as usize));
    }
    let n = c.count()?;
    let inside = c.take(n)?;
    c.align();
    for _ in 0..4 {
        c.take(12)?; // packed positions, texture places, normals, tangents
        skip(&mut c, 1)?;
        c.take(4)?;
    }
    for _ in 0..3 {
        c.take(4)?; // packed weights and signs
        skip(&mut c, 1)?;
        c.take(4)?;
    }
    c.take(12)?; // packed colours
    skip(&mut c, 1)?;
    c.take(4)?;
    for _ in 0..2 {
        c.take(4)?; // packed bones and triangles
        skip(&mut c, 1)?;
        c.take(4)?;
    }
    c.take(4 + 24 + 4 + 4)?; // texture info, box, usage, cooking
    skip(&mut c, 1)?; // collision shapes
    skip(&mut c, 1)?;
    c.take(8)?; // metrics
    let (offset, size, path) = (c.i64()? as u64, c.count()?, c.string()?);
    let outside;
    let bytes = if size > 0 {
        outside = level::stream(data, &path, offset, size)?;
        &outside[..]
    } else {
        inside
    };

    let width = |format: u8| match format { 0 | 10 | 11 => 4, 1 | 4 | 5 | 8 | 9 => 2, _ => 1 };
    let streams = channels.iter().map(|c| c.0).max().unwrap_or(0) + 1;
    let mut starts = Vec::new();
    let mut at = 0;
    for s in 0..streams {
        let stride: usize = channels.iter().filter(|c| c.0 == s).map(|c| c.3 * width(c.2)).sum::<usize>().div_ceil(4) * 4;
        starts.push((at, stride));
        at = (at + stride * count).div_ceil(16) * 16;
    }
    let get = |channel: usize, want: usize| -> Vec<Vec<f32>> {
        let Some(&(s, offset, format, n)) = channels.get(channel).filter(|c| c.3 >= want) else { return Vec::new() };
        let (start, stride) = starts[s];
        let w = width(format);
        (0..count).map(|i| (0..want.min(n)).map(|k| {
            let at = start + i * stride + offset + k * w;
            let Some(b) = bytes.get(at..at + w) else { return f32::NAN };
            match format {
                0 => f32::from_le_bytes([b[0], b[1], b[2], b[3]]),
                1 => half(u16::from_le_bytes([b[0], b[1]])),
                2 => b[0] as f32 / 255.0,
                3 => b[0] as i8 as f32 / 127.0,
                4 => u16::from_le_bytes([b[0], b[1]]) as f32 / 65535.0,
                5 => i16::from_le_bytes([b[0], b[1]]) as f32 / 32767.0,
                6 | 7 => b[0] as f32,
                8 | 9 => u16::from_le_bytes([b[0], b[1]]) as f32,
                10 | 11 => u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as f32,
                _ => f32::NAN,
            }
        }).collect()).collect()
    };
    let points: Vec<V3> = get(0, 3).iter().map(|v| [v[0], v[1], v[2]]).collect();
    if points.is_empty() || points.iter().flatten().any(|v| !v.is_finite()) {
        return Err("the model is cut short".into());
    }
    let normals = get(1, 3).iter().map(|v| [v[0], v[1], v[2]]).collect();
    let uv = get(4, 2).iter().map(|v| [v[0], v[1]]).collect();
    let indices = if wide {
        index.chunks_exact(4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]])).collect()
    } else {
        index.chunks_exact(2).map(|b| u16::from_le_bytes([b[0], b[1]]) as u32).collect()
    };
    let step = if wide { 4 } else { 2 };
    for g in &mut groups {
        g.0 /= step;
    }
    let (much, which) = (get(12, 1), get(13, 1));
    let held = which.iter().enumerate().map(|(i, w)| std::array::from_fn(|k| {
        let part = much.get(i).map_or(if k == 0 { 1.0 } else { 0.0 }, |m| m.get(k).copied().unwrap_or(0.0));
        (w.get(k).copied().unwrap_or(0.0) as usize, part)
    })).collect();
    Ok(Mesh { groups, points, normals, uv, indices, held, bind })
}

/// What a trophy is painted with.
#[derive(Debug, Default, PartialEq)]
pub(crate) struct Paint {
    pub(crate) name: String,
    pub(crate) texture: Option<(i32, i64)>,
    pub(crate) colour: V3,
    pub(crate) cut: bool,
    /// What shines by itself, and in which colour.
    pub(crate) shine: Option<(i32, i64)>,
    /// It is switched off as the game starts.
    pub(crate) dark: bool,
    pub(crate) shines: V3,
}

pub(crate) fn paint(raw: &[u8]) -> Res<Paint> {
    let mut c = Cursor::new(raw);
    let mut out = Paint { name: c.string()?, colour: [1.0; 3], shines: [1.0; 3], ..Default::default() };
    let mut lit = false;
    c.ptr()?; // shader
    for _ in 0..2 {
        for _ in 0..c.count()? {
            lit |= c.string()? == "_EMISSION"; // keywords
        }
    }
    c.take(4 + 4 + 4)?; // light flags, two switches, queue
    for _ in 0..2 * c.count()? {
        c.string()?; // tags
    }
    for _ in 0..c.count()? {
        c.string()?; // passes
    }
    let mut best = 0;
    for _ in 0..c.count()? {
        let name = c.string()?;
        let p = c.ptr()?;
        c.take(16)?;
        let rank = match name.as_str() { "_BaseMap" => 3, "_Albedo" => 2, "_MainTex" => 1, _ => 0 };
        // The first is the engine's own, which only counts when it is switched on. The other is the EMF Reader's.
        if p.1 != 0 && (name == "_EmissionMap" || name == "_Emission") {
            (out.shine, out.dark) = (Some(p), name == "_EmissionMap" && !lit);
        }
        if p.1 != 0 && rank > best {
            (best, out.texture) = (rank, Some(p));
        }
    }
    for _ in 0..c.count()? {
        c.string()?;
        c.i32()?;
    }
    for _ in 0..c.count()? {
        let name = c.string()?;
        let v = c.f32()?;
        out.cut |= name == "_AlphaClip" && v > 0.0;
    }
    for _ in 0..c.count()? {
        let name = c.string()?;
        let v = vec3(&mut c)?;
        c.f32()?;
        if name == "_EmissionColor" {
            out.shines = v.map(|v| v.clamp(0.0, 1.0));
        }
        if name == "_BaseColor" {
            out.colour = v.map(|v| v.clamp(0.0, 1.0));
        }
    }
    Ok(out)
}

/// Turn, place and size, from the object itself up to the world.
type Steps = Vec<([f32; 4], V3, V3)>;

impl Reader {
    pub fn new(data: &Path) -> Self {
        Self { data: data.to_owned(), files: HashMap::new(), skins: HashMap::new(), kit: None }
    }

    pub(crate) fn file(&mut self, name: &str) -> Res<&mut SerializedFile> {
        if !self.files.contains_key(name) {
            self.files.insert(name.to_owned(), SerializedFile::open(&self.data.join(name))?);
        }
        Ok(self.files.get_mut(name).unwrap())
    }

    pub(crate) fn follow(&mut self, own: &str, (file, id): (i32, i64)) -> Res<Sprite> {
        let name = if file == 0 { own.to_owned() } else { self.file(own)?.externals.get(file as usize - 1).ok_or("bad file number")?.clone() };
        Ok((name, id))
    }

    /// A sprite without its empty border, about `want` pixels on its longest side.
    pub fn sprite(&mut self, (name, id): &Sprite, want: usize) -> Res<Picture> {
        let f = self.file(name)?;
        let (texture, rect) = if f.find(*id).is_some_and(|o| o.class_id == TEXTURE) {
            ((name.clone(), *id), None)
        } else {
            let (t, r) = level::placed(f, name, *id)?;
            (t, Some(r))
        };
        let raw = self.file(&texture.0)?.raw(texture.1)?;
        let mut c = Cursor::new(&raw);
        c.string()?;
        c.i32()?;
        let full = [c.count()? as f32, c.count()? as f32];
        let rect = rect.unwrap_or([0.0, 0.0, full[0], full[1]]);
        let mut halve = 0;
        while rect[2].max(rect[3]) / (2 << halve) as f32 >= want as f32 {
            halve += 1;
        }
        let p = level::texture(&self.data, &raw, halve)?;
        let scale = p.size[0] as f32 / full[0];
        let [x, y, w, h] = rect.map(|v| (v * scale).round() as usize);
        crop(&p, x, p.size[1].saturating_sub(y + h), w, h)
    }

    /// The first object of this class with this name in one of the files.
    fn named(&mut self, class: i32, name: &str) -> Res<Sprite> {
        for file in ["sharedassets2.assets", "sharedassets3.assets", "sharedassets4.assets", "sharedassets14.assets"] {
            let Ok(f) = self.file(file) else { continue };
            let all: Vec<(i64, u64, usize)> = f.objects.iter().filter(|o| o.class_id == class).map(|o| (o.path_id, o.offset, o.size as usize)).collect();
            for (id, offset, size) in all {
                let head = f.read(offset, size.min(120))?;
                if Cursor::new(&head).string().is_ok_and(|n| n == name) {
                    return Ok((file.to_owned(), id));
                }
            }
        }
        Err(format!("{name} is not in the game files").into())
    }

    /// An open writing book of this tier (from 0) seen from above, with one of its written pages.
    // first try it drew the cover. upside down. art
    pub fn book(&mut self, tier: usize, page: usize) -> Res<Picture> {
        let (shape, _) = BOOKS[tier.min(2)];
        let (file, id) = self.named(43, shape)?;
        let raw = self.file(&file)?.raw(id)?;
        let mesh = mesh(&self.data, &raw)?;
        // Each book lies differently in its own file. To the right, up and away, as it is placed in the game.
        let view = |p: &V3| -> V3 { if tier == 2 { [-p[0], -p[1], p[2]] } else { [-p[2], p[1], p[0]] } };
        let points: Vec<V3> = mesh.points.iter().map(view).collect();
        let (mut low, mut high) = ([f32::MAX; 3], [f32::MIN; 3]);
        for p in &points {
            low = std::array::from_fn(|i| low[i].min(p[i]));
            high = std::array::from_fn(|i| high[i].max(p[i]));
        }
        let points: Vec<V3> = points.iter().map(|p| std::array::from_fn(|i| p[i] - (low[i] + high[i]) / 2.0)).collect();
        let radius = points.iter().fold(0f32, |r, p| r.max(dot(*p, *p).sqrt()));
        let texture = self.named(TEXTURE, &book_page(tier, page))?;
        let skin = self.skin(texture).ok_or("the page has no picture")?;
        let faces = mesh.groups.iter().flat_map(|(first, count, base)| mesh.indices.get(*first..first + count).unwrap_or_default().chunks_exact(3).map(move |t| [t[0] + base, t[1] + base, t[2] + base]))
            .filter(|t| t.iter().all(|i| (*i as usize) < points.len())).collect();
        let normals = mesh.normals.iter().map(|n| unit(view(n))).collect();
        let part = Part { points, normals, uv: mesh.uv, faces, colour: [1.0; 3], skin: Some(skin), ..Default::default() };
        let p = Model { parts: vec![part], radius, view: (0.0, 0.0), base: PLAIN, hub: None, spots: Vec::new() }.draw((0.0, 0.0), 420);
        crop(&p, 0, 0, 420, 420)
    }

    pub(crate) fn skin(&mut self, key: Sprite) -> Option<Arc<Picture>> {
        if let Some(s) = self.skins.get(&key) {
            return s.clone();
        }
        let read = |me: &mut Self| -> Res<Picture> {
            let raw = me.file(&key.0)?.raw(key.1)?;
            let mut c = Cursor::new(&raw);
            c.string()?;
            c.i32()?;
            let side = c.count()?.max(c.count()?);
            level::texture(&me.data, &raw, (side / 1024).max(1).ilog2())
        };
        let s = read(self).ok().map(Arc::new);
        self.skins.insert(key, s.clone());
        s
    }

    /// Adds what can be seen of an object and everything under it.
    // turtles all the way down
    fn gather(&mut self, own: &str, object: i64, above: &Steps, depth: u32, parts: &mut Vec<Part>) -> Res<()> {
        // Equipment in a level comes with outlines and spare models that are switched off.
        let kit = own != LOBBY;
        let f = self.file(own)?;
        let raw = f.raw(object)?;
        let mut c = Cursor::new(&raw);
        let components = ptrs(&mut c)?;
        c.i32()?; // layer
        let name = c.string()?;
        // What the player does not have yet is switched off one step below the top.
        let on = raw.last() == Some(&1);
        if !on && depth > if kit { 0 } else { 1 } || name.contains("LOD1") || name.contains("LOD2") || kit && (name.contains("Canvas") || name.starts_with("Helper")) {
            return Ok(());
        }
        let (mut shape, mut paints, mut place, mut below) = (None, Vec::new(), None, Vec::new());
        for (_, id) in components {
            let Some(class) = f.find(id).map(|o| o.class_id) else { continue };
            if ![TRANSFORM, RECT_TRANSFORM, MESH_FILTER, MESH_RENDERER].contains(&class) {
                continue;
            }
            let raw = f.raw(id)?;
            let mut c = Cursor::new(&raw);
            c.ptr()?;
            match class {
                MESH_FILTER => shape = Some(c.ptr()?),
                MESH_RENDERER => {
                    if kit && raw.get(12) == Some(&0) {
                        continue;
                    }
                    c.take(60)?;
                    paints = ptrs(&mut c)?;
                }
                _ => {
                    let turn = [c.f32()?, c.f32()?, c.f32()?, c.f32()?];
                    place = Some((turn, vec3(&mut c)?, vec3(&mut c)?));
                    below = ptrs(&mut c)?;
                }
            }
        }
        let mut steps = vec![place.ok_or("an object without a place")?];
        steps.extend(above.iter().copied());
        if let Some(shape) = shape.filter(|s| s.1 != 0 && !paints.is_empty()) {
            // Flames and glow use shapes built into the engine, which are not in the game's files.
            if let Err(e) = self.part(own, &name, shape, &paints, &steps, parts) {
                if std::env::var_os("PHASMO_MARKERS").is_some() {
                    eprintln!("{name}: {e}");
                }
            }
        }
        for (_, t) in below {
            let raw = self.file(own)?.raw(t)?;
            self.gather(own, Cursor::new(&raw).ptr()?.1, &steps, depth + 1, parts)?;
        }
        Ok(())
    }

    fn part(&mut self, level: &str, object: &str, shape: (i32, i64), paints: &[(i32, i64)], steps: &Steps, parts: &mut Vec<Part>) -> Res<()> {
        let (card, kit) = (object.starts_with("Tarot_Card"), level != LOBBY);
        let (name, id) = self.follow(level, shape)?;
        let raw = self.file(&name)?.raw(id)?;
        let mesh = mesh(&self.data, &raw)?;
        let world = |mut p: V3, whole: bool| {
            for (turn, place, scale) in steps {
                p = std::array::from_fn(|i| if whole { p[i] * scale[i] } else { p[i] / if scale[i] == 0.0 { 1.0 } else { scale[i] } });
                p = rotate(*turn, p);
                if whole {
                    p = std::array::from_fn(|i| p[i] + place[i]);
                }
            }
            p
        };
        let points: Vec<V3> = mesh.points.iter().map(|p| world(*p, true)).collect();
        let normals: Vec<V3> = mesh.normals.iter().map(|p| unit(world(*p, false))).collect();
        for (n, (first, count, base)) in mesh.groups.iter().enumerate() {
            let Some(p) = paints.get(n) else { continue };
            let (file, id) = self.follow(level, *p)?;
            let raw = self.file(&file)?.raw(id)?;
            let mut p = paint(&raw)?;
            let own = file.clone();
            if card {
                // Cards lie face down as blanks until they are found.
                if let Some(real) = self.tarot(&file) {
                    p = real;
                }
            }
            let liquid = kit && object == "Thermo Liquid";
            if !liquid && p.texture.is_none() && ["noise", "liqu", "flame", "fire", "glow", "ice"].iter().any(|w| p.name.to_lowercase().contains(w)) {
                continue;
            }
            let skin = match p.texture {
                Some(t) => {
                    let key = self.follow(&own, t)?;
                    self.skin(key)
                }
                None => None,
            };
            let faces = mesh.indices.get(*first..first + count).ok_or("the model is cut short")?.chunks_exact(3)
                .map(|t| [t[0] + base, t[1] + base, t[2] + base]).filter(|t| t.iter().all(|i| (*i as usize) < points.len())).collect();
            let mut part = Part { name: object.to_owned(), points: points.clone(), normals: normals.clone(), uv: mesh.uv.clone(), faces, colour: p.colour, skin, cut: p.cut, ..Default::default() };
            if let Some(t) = p.shine.filter(|_| kit) {
                let key = self.follow(&own, t)?;
                part.shine = self.skin(key).map(|s| (s, p.shines));
                part.lamp = p.dark || object.to_lowercase().starts_with("spirit");
                part.along = row(&mesh.points, &part);
            }
            if liquid {
                (part.colour, part.skin) = ([0.85, 0.06, 0.05], None);
                part.along = tube(&mesh.points);
            }
            parts.push(part);
        }
        Ok(())
    }

    fn tarot(&mut self, file: &str) -> Option<Paint> {
        let f = self.file(file).ok()?;
        let ids: Vec<i64> = f.objects.iter().filter(|o| o.class_id == 21).map(|o| o.path_id).collect();
        ids.into_iter().filter_map(|id| paint(&f.raw(id).ok()?).ok()).find(|p| p.name == "Tarot Cards" && p.texture.is_some())
    }

    fn name(&mut self, object: i64) -> Res<String> {
        let raw = self.file(LOBBY)?.raw(object)?;
        let mut c = Cursor::new(&raw);
        ptrs(&mut c)?;
        c.i32()?;
        Ok(c.string()?)
    }

    pub fn model(&mut self, object: i64) -> Res<Model> {
        // Everything above the object, so it stands the way it does in the lobby.
        let f = self.file(LOBBY)?;
        let raw = f.raw(object)?;
        let mut above = Steps::new();
        let mut next = ptrs(&mut Cursor::new(&raw))?.into_iter().map(|p| p.1)
            .find(|id| f.find(*id).is_some_and(|o| o.class_id == TRANSFORM || o.class_id == RECT_TRANSFORM)).unwrap_or(0);
        let mut first = true;
        let mut front = [0.0, 0.0, 1.0];
        while next != 0 {
            let raw = f.raw(next)?;
            let mut c = Cursor::new(&raw);
            c.ptr()?;
            let turn = [c.f32()?, c.f32()?, c.f32()?, c.f32()?];
            let step = (turn, vec3(&mut c)?, vec3(&mut c)?);
            ptrs(&mut c)?;
            next = c.ptr()?.1;
            front = rotate(turn, front);
            if !first {
                above.push(step);
            }
            first = false;
        }
        let mut parts = Vec::new();
        self.gather(LOBBY, object, &above, 0, &mut parts)?;
        let (_, radius) = centre(&mut parts)?;
        // Seen a little from the side and from above. Cards lie flat.
        let view = if self.name(object)?.starts_with("Tarot_Card") {
            (0.0, 1.5)
        } else if front[0].hypot(front[2]) > 0.9 {
            (front[0].atan2(-front[2]) + 0.45, 0.3)
        } else {
            (0.45, 0.3)
        };
        Ok(Model { parts, radius, view, base: PLAIN, hub: None, spots: Vec::new() })
    }
}

/// Moves the middle of all parts to zero. Returns where it was, and the distance to the furthest point.
fn centre(parts: &mut [Part]) -> Res<(V3, f32)> {
    let (mut low, mut high) = ([f32::MAX; 3], [f32::MIN; 3]);
    for p in parts.iter().flat_map(|p| &p.points) {
        for i in 0..3 {
            low[i] = low[i].min(p[i]);
            high[i] = high[i].max(p[i]);
        }
    }
    let mid: V3 = std::array::from_fn(|i| (low[i] + high[i]) / 2.0);
    let mut radius = 0f32;
    for p in parts.iter_mut().flat_map(|p| &mut p.points) {
        *p = std::array::from_fn(|i| p[i] - mid[i]);
        radius = radius.max(dot(*p, *p).sqrt());
    }
    if radius <= 0.0 {
        return Err("the model could not be read".into());
    }
    Ok((mid, radius))
}

/// Low and high end on each axis.
fn ends<'a>(points: impl Iterator<Item = &'a V3>) -> [(f32, f32); 3] {
    points.fold([(f32::MAX, f32::MIN); 3], |e, p| std::array::from_fn(|i| (e[i].0.min(p[i]), e[i].1.max(p[i]))))
}

/// Finds the row of lights on a part: how far along it every point is, from the green end to the red one.
// played the ghost hunting game. ended up hunting for 5 leds in a texture
fn row(own: &[V3], part: &Part) -> Vec<f32> {
    let Some((shine, _)) = &part.shine else { return Vec::new() };
    if part.uv.len() != own.len() {
        return Vec::new();
    }
    // Points on the shape that shine, with how red they are.
    let mut seen: Vec<(V3, f32)> = Vec::new();
    for f in &part.faces {
        for a in 0..5 {
            for b in 0..5 - a {
                let w = [a as f32 / 4.0, b as f32 / 4.0, (4 - a - b) as f32 / 4.0];
                let mix = |k: usize| (0..3).map(|i| w[i] * part.uv[f[i] as usize][k]).sum::<f32>();
                let uv = [mix(0), mix(1)];
                let c = sample(shine, uv);
                if c[0].max(c[1]).max(c[2]) > 0.3 {
                    let own_colour = part.skin.as_ref().map_or(c, |s| sample(s, uv));
                    let red = (c[0] - c[1]) + 0.5 * (own_colour[0] - own_colour[1]);
                    seen.push((std::array::from_fn(|k| (0..3).map(|i| w[i] * own[f[i] as usize][k]).sum()), red));
                }
            }
        }
    }
    if seen.is_empty() {
        return Vec::new();
    }
    let e = ends(seen.iter().map(|s| &s.0));
    let axis = (0..3).max_by(|a, b| (e[*a].1 - e[*a].0).total_cmp(&(e[*b].1 - e[*b].0))).unwrap();
    let (low, long) = (e[axis].0, (e[axis].1 - e[axis].0).max(1e-6));
    let n = seen.len() as f32;
    let (x, r) = seen.iter().fold((0.0, 0.0), |s, p| (s.0 + p.0[axis] / n, s.1 + p.1 / n));
    let red_up = seen.iter().map(|p| (p.0[axis] - x) * (p.1 - r)).sum::<f32>() >= 0.0;
    own.iter().map(|p| { let v = (p[axis] - low) / long; if red_up { v } else { 1.0 - v } }).collect()
}

/// How far up a tube every point is. The bulb is the wide end, at the bottom.
fn tube(own: &[V3]) -> Vec<f32> {
    let e = ends(own.iter());
    let axis = (0..3).max_by(|a, b| (e[*a].1 - e[*a].0).total_cmp(&(e[*b].1 - e[*b].0))).unwrap();
    let up = |p: &V3| (p[axis] - e[axis].0) / (e[axis].1 - e[axis].0).max(1e-6);
    let wide = |bottom: bool| { let e = ends(own.iter().filter(|p| if bottom { up(p) < 0.15 } else { up(p) > 0.85 })); (0..3).filter(|i| *i != axis).map(|i| e[i].1 - e[i].0).sum::<f32>() };
    let turned = wide(false) > wide(true);
    own.iter().map(|p| if turned { 1.0 - up(p) } else { up(p) }).collect()
}

/// The level that holds every item in the truck. It is looked for if a game update moves it.
const KIT: usize = 14;

impl Reader {
    fn kit_item(&mut self, want: &str) -> Res<(String, i64)> {
        if self.kit.is_none() {
            for n in std::iter::once(KIT).chain(3..63) {
                let name = format!("level{n}");
                let Ok(f) = self.file(&name) else { continue };
                f.load()?;
                let ids: Vec<i64> = f.objects.iter().filter(|o| o.class_id == 1).map(|o| o.path_id).collect();
                let mut found = HashMap::new();
                for id in ids {
                    let raw = f.raw(id)?;
                    let mut c = Cursor::new(&raw);
                    let parts = ptrs(&mut c)?;
                    c.i32()?;
                    let name = c.string()?.trim().to_lowercase();
                    // Copies are numbered: "Igniter I.4".
                    let name = name.split_once('.').map_or(name.as_str(), |n| n.0).to_owned();
                    // Items can fall, so they have a body.
                    if (name.ends_with('i') || name == "head mounted camera") && parts.iter().any(|p| f.find(p.1).is_some_and(|o| o.class_id == 54)) {
                        found.entry(name).or_insert(id);
                    }
                }
                if found.contains_key("emf reader ii") {
                    self.kit = Some((name, found));
                    break;
                }
                self.files.remove(&name);
            }
        }
        let (level, items) = self.kit.as_ref().ok_or("no level with the equipment")?;
        Ok((level.clone(), *items.get(want).ok_or_else(|| format!("{want} is not in {level}"))?))
    }

    /// The model of an item as it is held in the game. `tier` counts from 0.
    pub fn kit(&mut self, item: &str, tier: usize) -> Res<Model> {
        let name = match item {
            "Spirit Box" => "spiritbox",
            "D.O.T.S. Projector" => "dots",
            "Ghost Writing Book" => "ghost writing",
            "Head Gear" => "head mounted",
            "Incense" => "repellent",
            "Dowsing Rods" => "dowsing_rods",
            other => other,
        };
        let want = format!("{} {}", name.to_lowercase(), ["i", "ii", "iii"][tier.min(2)]);
        let (level, id) = self.kit_item(if want == "head mounted i" { "head mounted camera" } else { &want })?;
        let (mut parts, mut spots, mut hub, mut frame) = (Vec::new(), Vec::new(), None, None);
        for child in self.below(&level, id)? {
            self.gather(&level, child, &Steps::new(), 1, &mut parts)?;
            self.marks(&level, child, &Steps::new(), None, &mut spots, &mut hub, &mut frame)?;
        }
        // Glass would hide the needle, the scale and the tube.
        let glass: Vec<V3> = parts.iter().filter(|p| p.name.contains("Glass")).flat_map(|p| p.points.iter().copied()).collect();
        if parts.iter().any(|p| !p.name.contains("Glass")) {
            parts.retain(|p| !p.name.contains("Glass"));
        }
        let (mid, radius) = centre(&mut parts)?;
        for s in &mut spots {
            s.mid = std::array::from_fn(|i| s.mid[i] - mid[i]);
        }
        if let Some((at, ..)) = &mut hub {
            *at = std::array::from_fn(|i| at[i] - mid[i]);
        }
        // Without its lights it would never react.
        if item == "EMF Reader" && tier == 1 && parts.iter().all(|p| p.along.is_empty()) {
            return Err("its lights were not found".into());
        }
        let base = match frame {
            Some(b) => b,
            None => front(&parts, &glass.iter().map(|p| std::array::from_fn(|i| p[i] - mid[i])).collect::<Vec<_>>()),
        };
        Ok(Model { parts, radius, view: (0.22, 0.12), base, hub, spots })
    }

    fn below(&mut self, level: &str, object: i64) -> Res<Vec<i64>> {
        let f = self.file(level)?;
        let raw = f.raw(object)?;
        let place = ptrs(&mut Cursor::new(&raw))?.into_iter().map(|p| p.1).find(|id| f.find(*id).is_some_and(|o| o.class_id == TRANSFORM || o.class_id == RECT_TRANSFORM)).ok_or("an object without a place")?;
        let raw = f.raw(place)?;
        let mut c = Cursor::new(&raw);
        c.take(12 + 40)?;
        ptrs(&mut c)?.into_iter().map(|t| Ok(Cursor::new(&f.raw(t.1)?).ptr()?.1)).collect()
    }

    /// Finds what is on the screen and what the needle turns around. `around` is the size and pivot of the screen part above.
    #[allow(clippy::too_many_arguments)]
    fn marks(&mut self, level: &str, object: i64, above: &Steps, around: Option<([f32; 2], [f32; 2], String)>, spots: &mut Vec<Spot>, hub: &mut Option<(V3, V3, f32)>, frame: &mut Option<[V3; 3]>) -> Res<()> {
        let f = self.file(level)?;
        let raw = f.raw(object)?;
        let mut c = Cursor::new(&raw);
        let components = ptrs(&mut c)?;
        c.i32()?;
        let name = c.string()?;
        // The empty digits behind the real ones, and the menus for questions.
        if name == "Background" || name.ends_with("Shadow") || name.contains("Answers") || name.starts_with("Helper") {
            return Ok(());
        }
        let Some((place, rect)) = components.iter().find_map(|p| f.find(p.1).filter(|o| [TRANSFORM, RECT_TRANSFORM].contains(&o.class_id)).map(|o| (o.path_id, o.class_id == RECT_TRANSFORM))) else { return Ok(()) };
        let raw = f.raw(place)?;
        let mut c = Cursor::new(&raw);
        c.ptr()?;
        let turn = [c.f32()?, c.f32()?, c.f32()?, c.f32()?];
        let (mut at, scale) = (vec3(&mut c)?, vec3(&mut c)?);
        let below = ptrs(&mut c)?;
        c.ptr()?;
        let mut size = None;
        if rect {
            let mut v = [0f32; 10];
            for x in &mut v {
                *x = c.f32()?;
            }
            let (big, pivot, path) = around.unwrap_or(([0.0; 2], [0.0; 2], String::new()));
            let own: [f32; 2] = std::array::from_fn(|i| big[i] * (v[2 + i] - v[i]) + v[6 + i]);
            for i in 0..2 {
                at[i] = big[i] * (v[i] + (v[2 + i] - v[i]) * v[8 + i] - pivot[i]) + v[4 + i];
            }
            let path = if path.is_empty() { name.clone() } else { format!("{path}/{name}") };
            size = Some((own, [v[8], v[9]], path));
        }
        let mut steps = vec![(turn, at, scale)];
        steps.extend(above.iter().copied());
        let world = |p: V3, whole: bool| steps.iter().fold(p, |p, (turn, place, scale)| {
            let p = rotate(*turn, if whole { std::array::from_fn(|i| p[i] * scale[i]) } else { p });
            if whole { std::array::from_fn(|i| p[i] + place[i]) } else { p }
        });
        if let Some((own, pivot, path)) = &size {
            let spot = |x: f32, y: f32| world([own[0] * (x - pivot[0]), own[1] * (y - pivot[1]), 0.0], true);
            let mid = spot(0.5, 0.5);
            let half = |p: V3| -> V3 { std::array::from_fn(|i| p[i] - mid[i]) };
            if !spots.iter().any(|s| s.name == *path) {
                spots.push(Spot { name: path.clone(), mid, right: half(spot(1.0, 0.5)), up: half(spot(0.5, 1.0)) });
            }
            if path == "Canvas" {
                *frame = Some([[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]].map(|a| world(a, false)));
            }
        }
        if name == NEEDLE {
            // Only ever turned around this one axis.
            let now = 2.0 * turn[2].atan2(turn[3]).to_degrees();
            *hub = Some((world([0.0; 3], true), unit(world([0.0, 0.0, 1.0], false)), now));
            // The scale is on the far side of its axis, so the front is seen from there.
            let still = |a: V3| above.iter().fold(a, |p, s| rotate(s.0, p));
            *frame = Some([still([-1.0, 0.0, 0.0]), still([0.0, 1.0, 0.0]), still([0.0, 0.0, -1.0])]);
        }
        for (_, t) in below {
            let raw = self.file(level)?.raw(t)?;
            self.marks(level, Cursor::new(&raw).ptr()?.1, &steps, size.clone(), spots, hub, frame)?;
        }
        Ok(())
    }
}

/// Guesses the front of an item without a screen: where it shines, else where its glass is, else its widest side.
fn front(parts: &[Part], glass: &[V3]) -> [V3; 3] {
    let e = ends(parts.iter().flat_map(|p| &p.points));
    let long = |i: usize| e[i].1 - e[i].0;
    let mut toward = [0f32; 3];
    for p in parts.iter().filter(|p| p.along.len() == p.points.len()) {
        if let Some((shine, _)) = &p.shine {
            for (uv, n) in p.uv.iter().zip(&p.normals) {
                let c = sample(shine, *uv);
                if c[0].max(c[1]).max(c[2]) > 0.3 {
                    toward = std::array::from_fn(|i| toward[i] + n[i]);
                }
            }
        }
    }
    let thin = (0..3).min_by(|a, b| long(*a).total_cmp(&long(*b))).unwrap();
    if dot(toward, toward) < 1e-3 {
        toward = [0.0; 3];
        let at = if glass.is_empty() { 0.0 } else { glass.iter().map(|p| p[thin]).sum::<f32>() / glass.len() as f32 };
        toward[thin] = if at < 0.0 || glass.is_empty() && thin == 2 { -1.0 } else { 1.0 };
    }
    // Straight along one axis, and the longer of the other two stands up.
    let axis = (0..3).max_by(|a, b| toward[*a].abs().total_cmp(&toward[*b].abs())).unwrap();
    let mut away = [0.0; 3];
    away[axis] = -toward[axis].signum();
    let (a, b) = ((axis + 1) % 3, (axis + 2) % 3);
    let tall = if long(a) > long(b) * 1.15 { a } else if long(b) > long(a) * 1.15 { b } else if axis == 1 { 2 } else { 1 };
    let mut up = [0.0; 3];
    up[tall] = 1.0;
    let right = [up[1] * away[2] - up[2] * away[1], up[2] * away[0] - up[0] * away[2], up[0] * away[1] - up[1] * away[0]];
    [right, up, away]
}

fn dot(a: V3, b: V3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
pub(crate) fn unit(v: V3) -> V3 {
    let n = dot(v, v).sqrt().max(1e-12);
    v.map(|x| x / n)
}

/// Cuts a piece out of a picture and drops the see-through border around it.
fn crop(p: &Picture, x: usize, y: usize, w: usize, h: usize) -> Res<Picture> {
    let (right, bottom) = ((x + w).min(p.size[0]), (y + h).min(p.size[1]));
    let (mut a, mut b) = ([usize::MAX; 2], [0; 2]);
    for row in y..bottom {
        for col in x..right {
            if p.rgba[(row * p.size[0] + col) * 4 + 3] > 8 {
                a = [a[0].min(col), a[1].min(row)];
                b = [b[0].max(col + 1), b[1].max(row + 1)];
            }
        }
    }
    if a[0] >= b[0] {
        return Err("the picture is empty".into());
    }
    let rgba = (a[1]..b[1]).flat_map(|row| &p.rgba[(row * p.size[0] + a[0]) * 4..(row * p.size[0] + b[0]) * 4]).copied().collect();
    Ok(Picture { size: [b[0] - a[0], b[1] - a[1]], rgba })
}

impl Model {
    /// Draws the model seen from `yaw` and `pitch` (radians) on a see-through square.
    pub fn draw(&self, view: (f32, f32), side: usize) -> Picture {
        self.draw_as(view, side, Pose::default())
    }

    /// Where a point ends up: to the right, up and away from the viewer.
    fn seen(&self, (yaw, pitch): (f32, f32), p: V3) -> V3 {
        let p = self.base.map(|a| dot(a, p));
        let (sy, cy) = yaw.sin_cos();
        let (sp, cp) = pitch.sin_cos();
        let (x, z) = (p[0] * cy + p[2] * sy, p[2] * cy - p[0] * sy);
        [x, p[1] * cp + z * sp, z * cp - p[1] * sp]
    }

    /// From where the needle turns to its tip, from -1 to 1 in the picture.
    pub fn needle(&self, view: (f32, f32), to: f32) -> Option<[[f32; 2]; 2]> {
        let (at, axis, now) = self.hub?;
        let far = |p: &V3| dot(std::array::from_fn(|i| p[i] - at[i]), std::array::from_fn(|i| p[i] - at[i]));
        let tip = self.parts.iter().filter(|p| p.name == NEEDLE).flat_map(|p| &p.points).max_by(|a, b| far(a).total_cmp(&far(b)))?;
        let (sin, cos) = ((to - now).to_radians() / 2.0).sin_cos();
        let tip = rotate([axis[0] * sin, axis[1] * sin, axis[2] * sin, cos], std::array::from_fn(|i| tip[i] - at[i]));
        let reach = self.reach(view);
        Some([at, std::array::from_fn(|i| tip[i] + at[i])].map(|p| { let p = self.seen(view, p); [p[0] / reach, -p[1] / reach] }))
    }

    /// Where the liquid ends when the tube is this full, from -1 to 1 in the picture.
    pub fn tube_at(&self, view: (f32, f32), full: f32) -> Option<[f32; 2]> {
        let part = self.parts.iter().find(|p| p.shine.is_none() && !p.along.is_empty())?;
        let end = |v: f32| part.points.iter().zip(&part.along).min_by(|a, b| (a.1 - v).abs().total_cmp(&(b.1 - v).abs())).map(|p| p.1).copied();
        // The middle of the points at both ends of the tube.
        let mid = |at: f32| {
            let all: Vec<V3> = part.points.iter().zip(&part.along).filter(|p| (p.1 - at).abs() < 0.02).map(|p| self.seen(view, *p.0)).collect();
            (!all.is_empty()).then(|| [0, 1].map(|i| all.iter().map(|p| p[i]).sum::<f32>() / all.len() as f32))
        };
        let (low, high, reach) = (mid(end(0.0)?)?, mid(end(1.0)?)?, self.reach(view));
        Some([(low[0] + (high[0] - low[0]) * full) / reach, -(low[1] + (high[1] - low[1]) * full) / reach])
    }

    /// Half the width of the picture, in the size of the model.
    pub(crate) fn reach(&self, view: (f32, f32)) -> f32 {
        self.parts.iter().flat_map(|p| &p.points).map(|p| self.seen(view, *p)).fold(self.radius * 0.35, |r, p| r.max(p[0].abs()).max(p[1].abs())) / 0.94
    }

    /// The corners of a place on the screen, from -1 to 1 in the picture, starting at the top left.
    pub fn corners_of(&self, view: (f32, f32), spot: &Spot) -> [[f32; 2]; 4] {
        let reach = self.reach(view);
        [(-1.0, 1.0), (1.0, 1.0), (1.0, -1.0), (-1.0, -1.0)].map(|(x, y)| {
            let p = self.seen(view, std::array::from_fn(|i| spot.mid[i] + x * spot.right[i] + y * spot.up[i]));
            [p[0] / reach, -p[1] / reach]
        })
    }

    pub fn draw_as(&self, view: (f32, f32), side: usize, pose: Pose) -> Picture {
        const FINE: usize = 2;
        let n = side * FINE;
        let turn = |p: V3| self.seen(view, p);
        // The needle turns around its own axis, everything else stays.
        let spin = self.hub.zip(pose.needle).map(|((at, axis, now), to)| {
            let (sin, cos) = ((to - now).to_radians() / 2.0).sin_cos();
            (at, [axis[0] * sin, axis[1] * sin, axis[2] * sin, cos])
        });
        let moved = |part: &Part, p: V3, place: bool| match spin.filter(|_| part.name == NEEDLE) {
            Some((at, q)) if place => { let p = rotate(q, std::array::from_fn(|i| p[i] - at[i])); std::array::from_fn(|i| p[i] + at[i]) }
            Some((_, q)) => rotate(q, p),
            None => p,
        };
        // Fits the picture, not the ball around the model, so long thin things are not tiny.
        let seen: Vec<Vec<V3>> = self.parts.iter().map(|part| part.points.iter().map(|p| turn(moved(part, *p, true))).collect()).collect();
        let (aim, near) = pose.near.unwrap_or(([0.0; 2], 1.0));
        let half = n as f32 / 2.0;
        let scale = half / self.reach(view) * near;
        let mid = [half - aim[0] * near * half, half - aim[1] * near * half];
        let sun = unit([-0.45, 0.75, -0.75]);
        let mut depth = vec![f32::MAX; n * n];
        let mut out = vec![[0f32; 4]; n * n];
        for (part, seen) in self.parts.iter().zip(&seen) {
            for f in &part.faces {
                let v = f.map(|i| seen[i as usize]);
                let s = v.map(|p| [mid[0] + p[0] * scale, mid[1] - p[1] * scale]);
                let area = (s[1][0] - s[0][0]) * (s[2][1] - s[0][1]) - (s[1][1] - s[0][1]) * (s[2][0] - s[0][0]);
                if area.abs() < 1e-6 {
                    continue;
                }
                let e = |a: V3, b: V3| -> V3 { std::array::from_fn(|i| b[i] - a[i]) };
                let (a, b) = (e(v[0], v[1]), e(v[0], v[2]));
                let flat = unit([a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]);
                let normals = f.map(|i| part.normals.get(i as usize).map_or(flat, |x| turn(moved(part, *x, false))));
                let edge = |i: usize, f: fn(f32, f32) -> f32| f(f(s[0][i], s[1][i]), s[2][i]);
                let from = [edge(0, f32::min).max(0.0) as usize, edge(1, f32::min).max(0.0) as usize];
                let to = [(edge(0, f32::max) as usize + 1).min(n), (edge(1, f32::max) as usize + 1).min(n)];
                for y in from[1]..to[1] {
                    for x in from[0]..to[0] {
                        let p = [x as f32 + 0.5, y as f32 + 0.5];
                        let w1 = ((p[0] - s[0][0]) * (s[2][1] - s[0][1]) - (p[1] - s[0][1]) * (s[2][0] - s[0][0])) / area;
                        let w2 = ((s[1][0] - s[0][0]) * (p[1] - s[0][1]) - (s[1][1] - s[0][1]) * (p[0] - s[0][0])) / area;
                        let w = [1.0 - w1 - w2, w1, w2];
                        if w.iter().any(|w| *w < 0.0) {
                            continue;
                        }
                        let z = w[0] * v[0][2] + w[1] * v[1][2] + w[2] * v[2][2];
                        let at = y * n + x;
                        if z >= depth[at] {
                            continue;
                        }
                        let mut c = [part.colour[0], part.colour[1], part.colour[2]];
                        let along = if part.along.is_empty() { 0.0 } else { (0..3).map(|i| w[i] * part.along.get(f[i] as usize).copied().unwrap_or(0.0)).sum::<f32>() };
                        let on = pose.part.is_none_or(|v| part.along.is_empty() || along <= v);
                        if part.shine.is_none() && !on {
                            continue; // the empty part of the tube
                        }
                        if let Some(skin) = part.skin.as_ref().filter(|_| !part.uv.is_empty()) {
                            let uv: [f32; 2] = std::array::from_fn(|k| (0..3).map(|i| w[i] * part.uv[f[i] as usize][k]).sum::<f32>());
                            let t = sample(skin, uv);
                            if part.cut && t[3] < 0.5 {
                                continue;
                            }
                            c = std::array::from_fn(|i| c[i] * t[i]);
                        }
                        let mut m = unit(std::array::from_fn(|k| (0..3).map(|i| w[i] * normals[i][k]).sum()));
                        if m[2] > 0.0 && normals[0] == flat {
                            m = m.map(|v| -v);
                        }
                        // Game textures are dark, as the game adds its own lamps.
                        let light = 0.55 + 0.75 * dot(m, sun).max(0.0) + 0.15 * (-m[2]).max(0.0);
                        let mut glow = [0.0; 3];
                        if let Some((shine, colour)) = part.shine.as_ref().filter(|_| on && !part.uv.is_empty() && (!part.lamp || pose.lamp.is_some())) {
                            let t = sample(shine, std::array::from_fn(|k| (0..3).map(|i| w[i] * part.uv[f[i] as usize][k]).sum::<f32>()));
                            let colour = if part.lamp { pose.lamp.unwrap_or_default() } else { *colour };
                            glow = std::array::from_fn(|i| t[i] * colour[i]);
                        }
                        // A light that is off is darker than its paint, or the row looks full at any level.
                        if let Some((shine, _)) = part.shine.as_ref().filter(|_| !on && !part.uv.is_empty()) {
                            let t = sample(shine, std::array::from_fn(|k| (0..3).map(|i| w[i] * part.uv[f[i] as usize][k]).sum::<f32>()));
                            let much = t[0].max(t[1]).max(t[2]).min(1.0);
                            c = c.map(|v| v * (1.0 - 0.72 * much));
                        }
                        depth[at] = z;
                        out[at] = [(c[0] * light + glow[0]).min(1.0), (c[1] * light + glow[1]).min(1.0), (c[2] * light + glow[2]).min(1.0), 1.0];
                    }
                }
            }
        }
        let mut rgba = Vec::with_capacity(side * side * 4);
        for y in 0..side {
            for x in 0..side {
                let mut sum = [0f32; 4];
                for (dy, dx) in [(0, 0), (0, 1), (1, 0), (1, 1)] {
                    let p = out[(y * FINE + dy) * n + x * FINE + dx];
                    for i in 0..4 {
                        sum[i] += p[i];
                    }
                }
                let a = sum[3].max(1.0);
                rgba.extend([sum[0] / a, sum[1] / a, sum[2] / a, sum[3] / 4.0].map(|v| (v * 255.0) as u8));
            }
        }
        Picture { size: [side, side], rgba }
    }

    /// A model that is seen along the given axes: to the right, up and away. Nothing is moved.
    pub(crate) fn plain(parts: Vec<Part>, base: [V3; 3]) -> Self {
        let radius = parts.iter().flat_map(|p| &p.points).map(|p| dot(*p, *p).sqrt()).fold(0.01, f32::max);
        Self { parts, radius, view: (0.0, 0.0), base, hub: None, spots: Vec::new() }
    }

    pub fn textured(&self) -> bool {
        self.parts.iter().any(|p| p.skin.is_some())
    }
    pub fn corners(&self) -> usize {
        self.parts.iter().map(|p| p.points.len()).sum()
    }
}

fn sample(p: &Picture, uv: [f32; 2]) -> [f32; 4] {
    let [w, h] = p.size;
    let x = ((uv[0] - uv[0].floor()) * w as f32) as usize;
    let y = ((1.0 - (uv[1] - uv[1].floor())) * h as f32) as usize;
    let at = (y.min(h - 1) * w + x.min(w - 1)) * 4;
    std::array::from_fn(|i| p.rgba[at + i] as f32 / 255.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lights_are_counted_from_green_to_red() {
        // A strip with a green light on its right and a red one on its left, so level 1 is on the right.
        let mut shine = Picture { size: [10, 1], rgba: vec![0; 40] };
        shine.rgba[..4].copy_from_slice(&[255, 0, 0, 255]);
        shine.rgba[36..].copy_from_slice(&[0, 255, 0, 255]);
        let own = vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [1.0, 0.1, 0.0], [0.0, 0.1, 0.0]];
        let part = Part { uv: vec![[0.0, 0.0], [0.99, 0.0], [0.99, 1.0], [0.0, 1.0]], faces: vec![[0, 1, 2], [0, 2, 3]], shine: Some((Arc::new(shine), [1.0; 3])), ..Default::default() };
        assert_eq!(row(&own, &part), [1.0, 0.0, 0.0, 1.0]);
        assert!(row(&own, &Part::default()).is_empty());
        // The bulb of a thermometer is its wide end.
        let glass = [[0.0, 9.0, 0.0], [3.0, 9.0, 0.0], [1.0, 0.0, 0.0], [2.0, 0.0, 0.0]];
        assert_eq!(tube(&glass), [0.0, 0.0, 1.0, 1.0]);
    }

    #[test]
    fn half_floats() {
        assert_eq!([half(0x3c00), half(0xc000), half(0x3800), half(0)], [1.0, -2.0, 0.5, 0.0]);
    }

    #[test]
    fn border_is_dropped() {
        let mut p = Picture { size: [4, 4], rgba: vec![0; 64] };
        p.rgba[(4 + 2) * 4..][..4].copy_from_slice(&[9, 8, 7, 255]);
        let c = crop(&p, 0, 0, 4, 4).unwrap();
        assert_eq!((c.size, c.rgba), ([1, 1], vec![9, 8, 7, 255]));
        assert!(crop(&p, 0, 2, 4, 2).is_err());
    }

    #[test]
    fn models_are_drawn_the_right_way_round() {
        // A flat square facing the viewer. The texture is red on the left and blue on the right, green at the bottom.
        let skin = Picture { size: [2, 2], rgba: vec![255, 0, 0, 255, 0, 0, 255, 255, 0, 255, 0, 255, 0, 255, 0, 255] };
        let part = Part {
            points: vec![[-1.0, -1.0, 0.0], [1.0, -1.0, 0.0], [1.0, 1.0, 0.0], [-1.0, 1.0, 0.0]],
            normals: vec![[0.0, 0.0, -1.0]; 4],
            uv: vec![[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]],
            faces: vec![[0, 1, 2], [0, 2, 3]],
            colour: [1.0; 3],
            skin: Some(Arc::new(skin)),
            ..Default::default()
        };
        let m = Model { parts: vec![part], radius: 1.42, view: (0.0, 0.0), base: PLAIN, hub: None, spots: Vec::new() };
        let p = m.draw((0.0, 0.0), 64);
        let at = |x: usize, y: usize| &p.rgba[(y * 64 + x) * 4..][..4];
        assert!(at(16, 16)[0] > 100 && at(16, 16)[2] == 0);
        assert!(at(48, 16)[2] > 100 && at(48, 16)[0] == 0);
        assert!(at(32, 48)[1] > 100);
        assert_eq!(at(0, 0)[3], 0);
    }
}
