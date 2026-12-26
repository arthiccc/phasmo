//! Packs the game code and a few raw objects, for working out rules after a game update.
use flate2::{write::GzEncoder, Compression};
use std::error::Error;
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use crate::game::script_names;
use crate::unity::{self, SerializedFile, MONO_BEHAVIOUR, TEXT_ASSET};

const NAV_MESH_AGENT: i32 = 195;
const MAX_OBJECT: u32 = 8 << 20;
/// Small enough to copy over a slow connection.
// split in pieces because the internet is also haunted
const PART: usize = 15 << 20;

const WANTED: &[&str] = &[
    "GhostAI", "GhostCollection", "GhostData", "Ghost", "GhostInfo", "GhostActivity",
    "GhostInteraction", "GhostHearing", "GhostAudio", "GhostController", "GhostModel",
    "GhostHuntingTrigger", "SanityDrainer", "PlayerSanity", "EvidenceMediaDB",
    "EvidenceController", "CursedItemsController", "Difficulty", "DifficultySettings",
    "WeeklyDifficultyChallenges", "Map", "MapController", "LevelController", "SetupPhaseController",
];

/// Gzip output cut into numbered parts.
struct Parts {
    base: PathBuf,
    index: usize,
    used: usize,
    file: Option<File>,
}

impl Write for Parts {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        if self.file.is_none() || self.used == PART {
            let name = format!("{}.{:03}", self.base.display(), self.index);
            self.file = Some(File::create(name)?);
            self.index += 1;
            self.used = 0;
        }
        let n = buf.len().min(PART - self.used);
        self.file.as_mut().unwrap().write_all(&buf[..n])?;
        self.used += n;
        Ok(n)
    }
    fn flush(&mut self) -> io::Result<()> {
        self.file.as_mut().map_or(Ok(()), |f| f.flush())
    }
}

fn gz(path: PathBuf) -> GzEncoder<Parts> {
    GzEncoder::new(Parts { base: path, index: 0, used: 0, file: None }, Compression::best())
}

fn contains(data: &[u8], word: &[u8]) -> bool {
    data.windows(word.len()).any(|w| w.eq_ignore_ascii_case(word))
}

fn unity_files(data: &Path) -> io::Result<Vec<PathBuf>> {
    let mut files: Vec<PathBuf> = fs::read_dir(data)?.filter_map(|e| e.ok()).map(|e| e.path())
        .filter(|p| {
            let n = p.file_name().unwrap_or_default().to_string_lossy().into_owned();
            n.ends_with(".assets") || n.strip_prefix("level").is_some_and(|r| r.parse::<u32>().is_ok())
        }).collect();
    files.sort();
    Ok(files)
}

// yeets the interesting bits into a zip and runs
pub fn run(game: &Path) -> Result<(), Box<dyn Error>> {
    let data = game.join("Phasmophobia_Data");
    if !data.is_dir() {
        return Err(format!("no Phasmophobia_Data folder in {}", game.display()).into());
    }
    let out = game.join("phasmo-dump");
    fs::create_dir_all(&out)?;

    println!("reading script names...");
    let names = script_names(&data)?;
    println!("  {} scripts", names.len());
    let mut list = File::create(out.join("scripts.txt"))?;
    let mut sorted: Vec<_> = names.iter().collect();
    sorted.sort();
    for (id, name) in sorted {
        writeln!(list, "{id}\t{name}")?;
    }

    // Record: header line "file \t path id \t class id \t script \t size \n", then the raw bytes.
    let mut objects = gz(out.join("objects.gz"));
    let mut kept = 0;
    for path in unity_files(&data)? {
        let file_name = path.file_name().unwrap().to_string_lossy().into_owned();
        let mut f = match SerializedFile::open(&path) {
            Ok(f) => f,
            Err(e) => {
                println!("  skipped {file_name}: {e}");
                continue;
            }
        };
        let globals = f.externals.iter().position(|e| e == "globalgamemanagers.assets").map(|i| i as i32 + 1);
        let todo: Vec<_> = f.objects.iter()
            .filter(|o| matches!(o.class_id, MONO_BEHAVIOUR | TEXT_ASSET | NAV_MESH_AGENT) && o.size <= MAX_OBJECT)
            .map(|o| (o.path_id, o.offset, o.size as usize, o.class_id)).collect();
        let before = kept;
        for (id, offset, size, class) in todo {
            let raw = f.read(offset, size)?;
            let script = match unity::script_ref(&raw) {
                Some((file, pid)) if class == MONO_BEHAVIOUR && Some(file) == globals =>
                    names.get(&pid).map_or("", |s| s.as_str()),
                _ => "",
            };
            // Levels repeat the same controllers, so text hits are only kept from asset files.
            let text_hit = file_name.ends_with(".assets") && contains(&raw, b"banshee");
            if class == NAV_MESH_AGENT || WANTED.contains(&script) || text_hit {
                writeln!(objects, "{file_name}\t{id}\t{class}\t{script}\t{size}")?;
                objects.write_all(&raw)?;
                kept += 1;
            }
        }
        println!("  {file_name}: {}", kept - before);
    }
    objects.finish()?.flush()?;

    println!("packing GameAssembly.dll (about a minute)...");
    let mut code = gz(out.join("GameAssembly.dll.gz"));
    io::copy(&mut File::open(game.join("GameAssembly.dll"))?, &mut code)?;
    code.finish()?.flush()?;
    println!("done: {} objects saved in {}", kept, out.display());
    Ok(())
}

const TRANSFORM: i32 = 4;
const MESH: i32 = 43;
const CLIP: i32 = 74;
const AVATAR: i32 = 90;
const SKINNED: i32 = 137;
const MATERIAL: i32 = 21;
const TEXTURE: i32 = 28;
const SHADER: i32 = 48;

/// Collects objects together with everything that hangs on the same thing.
struct Catch<'a> {
    data: &'a Path,
    files: std::collections::HashMap<String, SerializedFile>,
    done: std::collections::HashSet<(String, i64)>,
    out: GzEncoder<Parts>,
    kept: usize,
}

impl Catch<'_> {
    fn open(&mut self, name: &str) -> io::Result<&mut SerializedFile> {
        if !self.files.contains_key(name) {
            self.files.insert(name.to_owned(), SerializedFile::open(&self.data.join(name))?);
        }
        Ok(self.files.get_mut(name).unwrap())
    }

    fn keep(&mut self, name: &str, id: i64) -> io::Result<Vec<u8>> {
        let f = self.open(name)?;
        let class = f.find(id).map_or(-1, |o| o.class_id);
        let raw = f.raw(id)?;
        if self.done.insert((name.to_owned(), id)) {
            writeln!(self.out, "{name}\t{id}\t{class}\t\t{}", raw.len())?;
            self.out.write_all(&raw)?;
            self.kept += 1;
            if class == MESH {
                self.shape(name, id, &raw)?;
            }
        }
        Ok(raw)
    }

    /// The corners of a mesh are often in a second file: place, size and file name are its last fields.
    fn shape(&mut self, name: &str, id: i64, raw: &[u8]) -> io::Result<()> {
        let Some(at) = (raw.len().saturating_sub(80)..raw.len()).find(|p| raw[*p..].starts_with(b"archive:") || raw[*p..].starts_with(b"resources.assets") || raw[*p..].starts_with(b"sharedassets")) else { return Ok(()) };
        if at < 16 {
            return Ok(());
        }
        let mut c = unity::Cursor::new(&raw[at - 16..]);
        let (offset, size, path) = (c.i64()? as u64, c.count()?, c.string()?);
        if size == 0 || size > 64 << 20 {
            return Ok(());
        }
        match crate::level::stream(self.data, &path, offset, size) {
            Ok(all) => {
                writeln!(self.out, "{name}\t{id}\t-43\t\t{}", all.len())?;
                self.out.write_all(&all)?;
            }
            Err(e) => println!("  shape {id}: {e}"),
        }
        Ok(())
    }

    /// Everything of this class that the raw data points to.
    fn pointed(&mut self, name: &str, raw: &[u8], class: i32) -> io::Result<Vec<(String, i64)>> {
        let externals = self.open(name)?.externals.clone();
        let mut out = Vec::new();
        for at in (0..raw.len().saturating_sub(11)).step_by(4) {
            let file = i32::from_le_bytes(raw[at..at + 4].try_into().unwrap());
            let id = i64::from_le_bytes(raw[at + 4..at + 12].try_into().unwrap());
            let to = match file {
                0 => name.to_owned(),
                n if n > 0 && (n as usize) <= externals.len() => externals[n as usize - 1].rsplit('/').next().unwrap_or_default().to_owned(),
                _ => continue,
            };
            if id > 0 && (to.ends_with(".assets") || to.starts_with("level")) && self.open(&to).is_ok_and(|f| f.find(id).is_some_and(|o| o.class_id == class)) {
                out.push((to, id));
            }
        }
        Ok(out)
    }

    /// A transform and all below it, with the parts on each.
    fn tree(&mut self, name: &str, transform: i64) -> io::Result<()> {
        let mut open = vec![transform];
        while let Some(t) = open.pop() {
            if self.done.contains(&(name.to_owned(), t)) {
                continue;
            }
            let raw = self.keep(name, t)?;
            let mut c = unity::Cursor::new(&raw);
            let object = c.ptr()?.1;
            c.take(40)?;
            for _ in 0..c.count()? {
                open.push(c.ptr()?.1);
            }
            let raw = self.keep(name, object)?;
            let mut c = unity::Cursor::new(&raw);
            for _ in 0..c.count()? {
                let id = c.ptr()?.1;
                let Some((class, size)) = self.open(name)?.find(id).map(|o| (o.class_id, o.size)) else { continue };
                if size > MAX_OBJECT {
                    continue;
                }
                let part = self.keep(name, id)?;
                if class == SKINNED {
                    for (file, mesh) in self.pointed(name, &part, MESH)? {
                        self.keep(&file, mesh)?;
                    }
                }
            }
        }
        Ok(())
    }
}

/// Packs only the player: body, bones, the points the ghost looks at, and the crouch pose.
// smile, u are being dumped
pub fn player(game: &Path, file: &str, script: &str) -> Result<(), Box<dyn Error>> {
    let data = game.join("Phasmophobia_Data");
    if !data.is_dir() {
        return Err(format!("no Phasmophobia_Data folder in {}", game.display()).into());
    }
    let dir = game.join("phasmo-dump");
    fs::create_dir_all(&dir)?;
    println!("reading script names...");
    let names = script_names(&data)?;
    let mut c = Catch { data: &data, files: Default::default(), done: Default::default(), out: gz(dir.join("player.gz")), kept: 0 };
    let f = c.open(file)?;
    let globals = f.externals.iter().position(|e| e == "globalgamemanagers.assets").map(|i| i as i32 + 1);
    let wanted: Vec<bool> = f.scripts.iter().map(|(file, id)| Some(*file) == globals && names.get(id).is_some_and(|n| n == script)).collect();
    let found: Vec<i64> = f.objects.iter().filter(|o| o.class_id == MONO_BEHAVIOUR && wanted.get(o.script as usize) == Some(&true)).map(|o| o.path_id).collect();
    println!("{} of {script} in {file}", found.len());
    for id in found {
        // Up to the top, then everything below.
        let f = c.open(file)?;
        let raw = f.raw(id)?;
        let object = f.raw(unity::Cursor::new(&raw).ptr()?.1)?;
        let mut o = unity::Cursor::new(&object);
        let mut at = None;
        for _ in 0..o.count()? {
            let id = o.ptr()?.1;
            if f.find(id).is_some_and(|o| matches!(o.class_id, TRANSFORM | unity::RECT_TRANSFORM)) {
                at = Some(id);
            }
        }
        let Some(mut at) = at else { continue };
        loop {
            let raw = f.raw(at)?;
            let mut t = unity::Cursor::new(&raw);
            t.take(52)?;
            let n = t.count()?;
            t.take(n * 12)?;
            match t.ptr()?.1 {
                0 => break,
                up => at = up,
            }
        }
        c.tree(file, at)?;
    }
    if script == "PlayerLOSTarget" {
        // The crouch height, and what draws the red line of the Tier I Thermometer: paint, shape and shader.
        let f = c.open(file)?;
        let globals = f.externals.iter().position(|e| e == "globalgamemanagers.assets").map(|i| i as i32 + 1);
        let crouch: Vec<bool> = f.scripts.iter().map(|(file, id)| Some(*file) == globals && names.get(id).is_some_and(|n| n == "PCCrouch")).collect();
        let ids: Vec<i64> = f.objects.iter().filter(|o| o.class_id == MONO_BEHAVIOUR && crouch.get(o.script as usize) == Some(&true)).map(|o| o.path_id).collect();
        for id in ids {
            c.keep(file, id)?;
        }
        println!("thermometer...");
        let f = c.open("sharedassets2.assets")?;
        let wanted: Vec<i64> = f.objects.iter().filter(|o| matches!(o.class_id, MATERIAL | MESH | TEXTURE)).map(|o| o.path_id).collect();
        for id in wanted {
            let raw = c.open("sharedassets2.assets")?.raw(id)?;
            let name = unity::Cursor::new(&raw).string().unwrap_or_default().to_lowercase();
            if !name.contains("thermo_1") && !name.contains("thermo level 1") && !name.contains("thermo_level1") && !name.contains("thermometer_1") {
                continue;
            }
            c.keep("sharedassets2.assets", id)?;
            for class in [TEXTURE, SHADER] {
                for (to, id) in c.pointed("sharedassets2.assets", &raw, class)? {
                    let raw = c.keep(&to, id)?;
                    c.shape(&to, id, &raw)?;
                }
            }
        }
    }
    println!("clothes...");
    let skinned: Vec<i64> = c.open("level2")?.objects.iter().filter(|o| o.class_id == SKINNED).map(|o| o.path_id).collect();
    for id in skinned {
        let raw = c.open("level2")?.raw(id)?;
        for (to, mesh) in c.pointed("level2", &raw, MESH)? {
            if to == "resources.assets" {
                c.keep(&to, mesh)?;
            }
        }
    }
    println!("crouch pose...");
    let clips: Vec<(i64, u64, usize, i32)> = c.open(file)?.objects.iter().filter(|o| matches!(o.class_id, CLIP | AVATAR) && o.size <= MAX_OBJECT).map(|o| (o.path_id, o.offset, o.size as usize, o.class_id)).collect();
    let mut left = 60;
    for (id, offset, size, class) in clips {
        let head = c.open(file)?.read(offset, size.min(200))?;
        let name = unity::Cursor::new(&head).string().unwrap_or_default().to_lowercase();
        if left > 0 && (name.contains("crouch") || class == AVATAR && (name.contains("player") || name.contains("pc") || name.contains("rigged"))) {
            c.keep(file, id)?;
            left -= 1;
        }
    }
    let kept = c.kept;
    c.out.finish()?.flush()?;
    println!("done: {kept} objects saved in {}", dir.display());
    Ok(())
}
