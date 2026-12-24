mod unity;

use flate2::{write::GzEncoder, Compression};
use std::collections::HashMap;
use std::error::Error;
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use unity::{Cursor, SerializedFile, MONO_BEHAVIOUR, MONO_SCRIPT};

const DEFAULT_DIR: &str = r"D:\SteamLibrary\steamapps\common\Phasmophobia";
const NAV_MESH_AGENT: i32 = 195;
const TEXT_ASSET: i32 = 49;
const MAX_OBJECT: u32 = 8 << 20;
/// Small enough to copy over a slow connection.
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

/// path id -> class name for every script the game defines.
fn script_names(data: &Path) -> io::Result<HashMap<i64, String>> {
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

fn unity_files(data: &Path) -> io::Result<Vec<PathBuf>> {
    let mut files: Vec<PathBuf> = fs::read_dir(data)?.filter_map(|e| e.ok()).map(|e| e.path())
        .filter(|p| {
            let n = p.file_name().unwrap_or_default().to_string_lossy().into_owned();
            n.ends_with(".assets") || n.strip_prefix("level").is_some_and(|r| r.parse::<u32>().is_ok())
        }).collect();
    files.sort();
    Ok(files)
}

fn dump(game: &Path) -> Result<(), Box<dyn Error>> {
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

fn main() {
    let dir = std::env::args().nth(1).unwrap_or_else(|| DEFAULT_DIR.into());
    if let Err(e) = dump(Path::new(&dir)) {
        println!("failed: {e}");
    }
    println!("press Enter to close");
    let _ = io::stdin().read_line(&mut String::new());
}
