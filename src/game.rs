//! Everything the app shows that is stored as data in the installed game.
use crate::gear;
use crate::collect::{self, Item};
use crate::unity::{Cursor, SerializedFile, BUILD_SETTINGS, MONO_BEHAVIOUR, MONO_SCRIPT, PLAYER_SETTINGS, TEXT_ASSET};
use std::collections::HashMap;
use std::error::Error;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub type Res<T> = Result<T, Box<dyn Error>>;

/// Game order, ids 1 to 7.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Evidence {
    Emf = 1,
    SpiritBox,
    Ultraviolet,
    Orb,
    Writing,
    Freezing,
    Dots,
}

impl Evidence {
    pub const ALL: [Self; 7] = [
        Self::Emf, Self::SpiritBox, Self::Ultraviolet, Self::Orb, Self::Writing, Self::Freezing, Self::Dots,
    ];
    pub fn name(self) -> &'static str {
        ["EMF 5", "Spirit Box", "Ultraviolet", "Ghost Orb", "Writing", "Freezing", "D.O.T.S"][self as usize - 1]
    }
    fn from_id(id: i32) -> Res<Self> {
        Self::ALL.into_iter().find(|e| *e as i32 == id).ok_or_else(|| format!("unknown evidence {id}").into())
    }
}

#[derive(Clone, Debug)]
pub struct Ghost {
    pub id: i32,
    pub name: String,
    pub evidence: [Evidence; 3],
    /// The in-game journal text.
    pub text: String,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Level {
    Low = 1,
    Medium,
    High,
}

#[derive(Clone, Debug)]
pub struct Difficulty {
    pub name: String,
    pub pill: i32,
    pub start_sanity: i32,
    pub drain: f32,
    pub player_speed: f32,
    pub evidence: usize,
    pub hunt_length: Level,
    pub grace: i32,
    pub ghost_speed: f32,
    pub setup: i32,
}

#[derive(Clone, Debug)]
pub struct Map {
    pub name: String,
    /// 0 small, 1 medium, 2 large.
    pub size: i32,
    pub rooms: i32,
    pub floors: i32,
    /// Only a part of the map is open, picked at random.
    pub restricted: bool,
    /// Number of the level file.
    pub level: Option<usize>,
}

/// Something that earns money when photographed, filmed or recorded.
#[derive(Clone, Debug)]
pub struct Media {
    pub name: String,
    /// Bits: 1 photo, 2 video, 4 sound.
    pub kinds: i32,
    pub unique: i32,
    pub duplicate: i32,
}

#[derive(Clone, Debug)]
pub struct Game {
    pub version: String,
    pub ghosts: Vec<Ghost>,
    pub difficulties: Vec<Difficulty>,
    pub maps: Vec<Map>,
    pub media: Vec<Media>,
    pub equipment: Vec<String>,
    /// Everything the game listens for.
    pub phrases: Vec<Phrase>,
    pub items: Vec<Item>,
    pub board: gear::Board,
    pub store: Result<Vec<gear::Item>, String>,
    /// The game's handwriting font.
    pub hand: Option<Vec<u8>>,
    pub data: PathBuf,
    pub scripts: Arc<HashMap<i64, String>>,
}

#[derive(Clone, Debug)]
/// Something a player can say to the ghost.
pub struct Phrase {
    /// 0 ghost commands, 1 Spirit Box, 2 Ouija Board, 3 Monkey Paw.
    pub group: usize,
    /// The game's name for it, which tells what kind of question it is.
    pub key: String,
    pub text: String,
}

/// These are in the table, but the game's code never uses them.
// cut content. the real ghosts
const UNUSED: [&str; 4] = ["Ouija_Close3", "Ouija_Close4", "Ouija_Close5", "Wish_More"];

fn phrases(text: &HashMap<String, String>) -> Vec<Phrase> {
    let mut found: Vec<(usize, &str, &str)> = text.iter().filter(|(k, _)| !UNUSED.contains(&k.as_str())).filter_map(|(k, v)| {
        let group = if k.starts_with("Phrase_") { 0 } else if k.starts_with("Q_") { 1 } else if k.starts_with("Ouija_") { 2 }
            else if k.starts_with("Wish_") || k == "VoiceRecognition_WeatherWind" { 3 } else { return None };
        Some((group, k.as_str(), v.as_str()))
    }).collect();
    found.sort_unstable();
    // One entry can hold several ways to say it.
    found.into_iter().flat_map(|(group, k, v)| v.split('@').map(move |t| Phrase { group, key: k.to_owned(), text: t.trim().to_owned() })).collect()
}

/// path id -> class name for every script the game defines.
pub fn script_names(data: &Path) -> io::Result<HashMap<i64, String>> {
    let mut f = SerializedFile::open(&data.join("globalgamemanagers.assets"))?;
    let scripts: Vec<_> = f.objects.iter().filter(|o| o.class_id == MONO_SCRIPT)
        .map(|o| (o.path_id, o.offset, o.size as usize)).collect();
    let mut out = HashMap::new();
    for (id, offset, size) in scripts {
        let raw = f.read(offset, size)?;
        if let Ok(name) = Cursor::new(&raw).string() {
            out.insert(id, name);
        }
    }
    Ok(out)
}

/// Raw bytes of every object whose script is called `class`.
pub fn objects(f: &mut SerializedFile, names: &HashMap<i64, String>, class: &str) -> Res<Vec<Vec<u8>>> {
    let globals = f.externals.iter().position(|e| e == "globalgamemanagers.assets").map(|i| i as i32 + 1);
    let wanted: Vec<bool> = f.scripts.iter()
        .map(|(file, id)| Some(*file) == globals && names.get(id).is_some_and(|n| n == class)).collect();
    let todo: Vec<_> = f.objects.iter()
        .filter(|o| o.class_id == MONO_BEHAVIOUR && wanted.get(o.script as usize) == Some(&true))
        .map(|o| (o.offset, o.size as usize)).collect();
    Ok(todo.into_iter().map(|(o, s)| f.read(o, s)).collect::<io::Result<_>>()?)
}

/// Cursor placed after the MonoBehaviour header, on the first game field. Also returns the object name.
pub fn fields(raw: &[u8]) -> io::Result<(Cursor<'_>, String)> {
    let mut c = Cursor::new(raw);
    c.take(28)?;
    let name = c.string()?;
    Ok((c, name))
}

fn level(id: i32) -> Res<Level> {
    match id {
        1 => Ok(Level::Low),
        2 => Ok(Level::Medium),
        3 => Ok(Level::High),
        _ => Err(format!("unknown level {id}").into()),
    }
}

fn localisation(f: &mut SerializedFile) -> Res<HashMap<String, String>> {
    let texts: Vec<_> = f.objects.iter().filter(|o| o.class_id == TEXT_ASSET).map(|o| (o.offset, o.size as usize)).collect();
    for (offset, size) in texts {
        let raw = f.read(offset, size)?;
        let mut c = Cursor::new(&raw);
        if c.string()? != "localisation" {
            continue;
        }
        let n = c.count()?;
        let mut csv = csv::ReaderBuilder::new().flexible(true).from_reader(c.take(n)?);
        let mut out = HashMap::new();
        for row in csv.records().flatten() {
            if let (Some(k), Some(v)) = (row.get(0), row.get(1)) {
                out.insert(k.to_owned(), v.to_owned());
            }
        }
        return Ok(out);
    }
    Err("the localisation table was not found".into())
}

fn ghost(raw: &[u8], text: &HashMap<String, String>) -> Res<Ghost> {
    let (mut c, object_name) = fields(raw)?;
    let id = c.i32()?;
    let key = c.string()?;
    let evidence = [Evidence::from_id(c.i32()?)?, Evidence::from_id(c.i32()?)?, Evidence::from_id(c.i32()?)?];
    // Two journal entries do not follow the naming of their titles.
    let stem = match key.trim_start_matches("Journal_").trim_end_matches("Title") {
        "Poltergeist" => "Polter",
        "Mimic" => "TheMimic",
        s => s,
    };
    Ok(Ghost {
        id,
        name: text.get(&key).cloned().unwrap_or(object_name),
        evidence,
        text: text.get(&format!("Journal2_{stem}")).cloned().unwrap_or_default(),
    })
}

/// Returns None for the training preset, which has no name.
fn difficulty(raw: &[u8], text: &HashMap<String, String>) -> Res<Option<(i32, Difficulty)>> {
    let (mut c, object_name) = fields(raw)?;
    let order = c.i32()?;
    let key = c.string()?;
    c.string()?;
    if key.is_empty() {
        return Ok(None);
    }
    let mut name = text.get(&key).cloned().unwrap_or_else(|| object_name.clone());
    // The three Apocalypse presets share one name key. The object name starts with the numeral.
    if key == "Contract_Apocalypse" {
        name = format!("{name} {}", object_name.split(' ').next().unwrap_or_default());
    }
    c.i32()?; // required level
    let pill = c.i32()?;
    let start_sanity = c.i32()?;
    let drain = c.f32()?;
    c.i32()?; // sprinting
    c.take(8)?; // flashlights, lose items
    let player_speed = c.f32()?;
    let evidence = c.count()?;
    c.take(12)?; // changing room, interactions, events
    let hunt_length = level(c.i32()?)?;
    let grace = c.i32()?;
    c.take(8)?; // fingerprint chance and duration
    c.take(12)?; // friendly ghost, kills extend, roaming
    let ghost_speed = c.f32()?;
    c.i32()?; // ghost type override
    let setup = c.i32()?;
    let d = Difficulty { name, pill, start_sanity, drain, player_speed, evidence, hunt_length, grace, ghost_speed, setup };
    Ok(Some((order, d)))
}

fn map(raw: &[u8], scenes: &[String]) -> Res<Option<Map>> {
    let (mut c, _) = fields(raw)?;
    let kind = c.i32()?;
    let size = c.i32()?;
    let restricted = c.i32()? != 0;
    let name = c.string()?;
    c.string()?;
    let rooms = c.i32()?;
    let floors = c.i32()?;
    c.take(36)?; // three pictures
    let scene = format!("Assets/{}.unity", c.string()?);
    let level = scenes.iter().position(|s| *s == scene);
    // 0 is the tutorial, 14 the developers' test level.
    Ok((kind != 0 && kind != 14).then_some(Map { name, size, rooms, floors, restricted, level }))
}

fn media(raw: &[u8], text: &HashMap<String, String>) -> Res<Media> {
    let (mut c, object_name) = fields(raw)?;
    c.take(12)?; // ids
    let kinds = c.i32()?;
    let key = c.string()?;
    c.string()?;
    let unique = c.i32()?;
    let duplicate = c.i32()?;
    Ok(Media { name: text.get(&key).cloned().unwrap_or(object_name), kinds, unique, duplicate })
}

/// Paths of all scenes. Scene n is stored in the file `level{n}`.
fn scenes(data: &Path) -> Res<Vec<String>> {
    let mut f = SerializedFile::open(&data.join("globalgamemanagers"))?;
    let id = f.objects.iter().find(|o| o.class_id == BUILD_SETTINGS).map(|o| o.path_id).ok_or("no scene list")?;
    let raw = f.raw(id)?;
    let mut c = Cursor::new(&raw);
    Ok((0..c.count()?).map(|_| c.string()).collect::<io::Result<_>>()?)
}

/// Text keys of the items players can bring. The table also holds names of removed items.
const EQUIPMENT: [&str; 20] = [
    "DOTSProjector", "EMFReader", "GhostWritingBook", "SpiritBox", "Thermometer", "UVLight", "VideoCamera", "Flashlight", "Crucifix", "Firelight",
    "HeadGear", "Igniter", "Repellent", "MotionSensor", "ParabolicMicrophone", "PhotoCamera", "Salt", "SanityMedication", "SoundRecorder", "Tripod",
];

/// The version string, such as 0.21.1.0.
fn version(data: &Path) -> Res<String> {
    let mut f = SerializedFile::open(&data.join("globalgamemanagers"))?;
    let (offset, size) = f.objects.iter().find(|o| o.class_id == PLAYER_SETTINGS)
        .map(|o| (o.offset, o.size as usize)).ok_or("no player settings")?;
    let raw = f.read(offset, size)?;
    raw.split(|b| !b.is_ascii_digit() && *b != b'.')
        .filter_map(|s| std::str::from_utf8(s).ok())
        .find(|s| s.split('.').count() == 4 && s.split('.').all(|p| !p.is_empty()))
        .map(str::to_owned).ok_or_else(|| "game version not found".into())
}

// opens a 900 MB file to find 30 guys
pub fn load(dir: &Path) -> Res<Game> {
    let data = dir.join("Phasmophobia_Data");
    if !data.is_dir() {
        return Err("this folder has no Phasmophobia_Data inside".into());
    }
    let names = script_names(&data)?;
    let mut res = SerializedFile::open(&data.join("resources.assets"))?;
    let text = localisation(&mut res)?;

    let mut ghosts = Vec::new();
    for raw in objects(&mut res, &names, "GhostData")? {
        ghosts.push(ghost(&raw, &text)?);
    }
    ghosts.sort_by(|a, b| a.name.cmp(&b.name));

    let mut found = Vec::new();
    for raw in objects(&mut res, &names, "MediaValues")? {
        found.push(media(&raw, &text)?);
    }
    found.sort_by(|a, b| b.unique.cmp(&a.unique).then(a.name.cmp(&b.name)));
    let equipment = EQUIPMENT.iter().filter_map(|k| text.get(&format!("Equipment_{k}")).cloned()).collect();

    let phrases = phrases(&text);
    let mut items = collect::items(&text);
    // Nothing else needs the lobby, so the app also works without it.
    let (standing, seen) = collect::lobby(&data, &names).unwrap_or_default();
    items.extend(standing);
    // Without pictures the list still works.
    if let Err(e) = crate::art::attach(&mut items, &seen, &data, &names) {
        eprintln!("no collection pictures: {e}");
    }

    let scenes = scenes(&data)?;
    let mut maps = Vec::new();
    for raw in objects(&mut res, &names, "Map")? {
        maps.extend(map(&raw, &scenes)?);
    }
    maps.sort_by(|a, b| a.name.cmp(&b.name));

    // These two are extras, so the app also works without them.
    let board = gear::board(&data, &names, &maps, &text).unwrap_or_else(|e| {
        eprintln!("no objectives: {e}");
        Default::default()
    });
    let store = gear::store(&data, &names, &text).map_err(|e| e.to_string());

    let hand = gear::handwriting(&data).ok();

    // The main menu's own file holds the standard presets.
    let mut menu = SerializedFile::open(&data.join("sharedassets2.assets"))?;
    let mut difficulties = Vec::new();
    for raw in objects(&mut menu, &names, "Difficulty")? {
        difficulties.extend(difficulty(&raw, &text)?);
    }
    difficulties.sort_by_key(|(order, _)| *order);
    let difficulties: Vec<_> = difficulties.into_iter().map(|(_, d)| d).collect();

    if ghosts.is_empty() || maps.is_empty() || difficulties.is_empty() {
        return Err("the game files were readable but ghost, map or difficulty data is missing".into());
    }
    Ok(Game { version: version(&data)?, ghosts, difficulties, maps, media: found, equipment, phrases, items, board, store, hand, data, scripts: Arc::new(names) })
}


#[cfg(test)]
mod tests {
    use super::*;

    fn text(out: &mut Vec<u8>, s: &str) {
        out.extend((s.len() as i32).to_le_bytes());
        out.extend(s.as_bytes());
        out.resize(out.len().next_multiple_of(4), 0);
    }

    #[test]
    fn difficulty_layout() {
        let mut raw = vec![0; 28];
        text(&mut raw, "II Test");
        raw.extend(10i32.to_le_bytes());
        text(&mut raw, "Contract_Apocalypse");
        text(&mut raw, "");
        let f = |x: f32| x.to_bits() as i32;
        for v in [50, 5, 60, f(2.0), 0, 1, 1, f(0.75), 1, 3, 1, 1, 3, 2, f(1.0), 60, 0, 3, 3, f(1.5), 24, 7] {
            raw.extend(v.to_le_bytes());
        }
        let (order, d) = difficulty(&raw, &HashMap::new()).unwrap().unwrap();
        assert_eq!((order, d.pill, d.start_sanity, d.evidence, d.grace, d.setup), (10, 5, 60, 1, 2, 7));
        assert_eq!((d.drain, d.player_speed, d.ghost_speed, d.hunt_length), (2.0, 0.75, 1.5, Level::High));
    }
}
