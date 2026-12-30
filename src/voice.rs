//! Ghost sounds, read and decoded from the user's own game files when a play button is pressed.
//! The game keeps them as FSB5 banks: Vorbis packets whose setup header is only named by its checksum.
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::collections::HashMap;
use std::error::Error;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver};

use eframe::egui::{Context, Ui};
use lewton::{audio, header};

use crate::game::objects;
use crate::rules::id;
use crate::unity::{Cursor, SerializedFile};

type Res<T> = Result<T, Box<dyn Error + Send + Sync>>;
type Pointer = (i32, i64);

/// Vorbis setup headers by checksum, made with libvorbis (BSD) from the settings listed in python-fsb5 (MIT).
/// Each: checksum, length, the two block sizes as powers of two, then the header.
const SETUPS: &[u8] = include_bytes!("../assets/vorbis.gz");

/// The sounds of one kind, such as every Banshee scream.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
// a spotify playlist nobody asked for
pub enum Kind {
    BansheeScream,
    Whisper,
    DeogenBreath,
    Answer,
    /// Spirit Box answers by the question they belong to.
    Where,
    Age,
    Mood,
    Man,
    Woman,
    Event,
    StepWood,
    StepCarpet,
    /// A door falling shut, whoever moved it.
    DoorShut,
    DoorRattle,
    DoorCreak,
    DoorSlam,
    /// Tier from 0, and whether it is the level 5 sound.
    Emf(usize, bool),
}

/// Sounds that help to tell a ghost, with ordinary ones to compare them to.
pub fn of(ghost: i32) -> &'static [(Kind, &'static str)] {
    match ghost {
        id::BANSHEE => &[(Kind::BansheeScream, "Banshee scream"), (Kind::Whisper, "Normal ghost")],
        id::DEOGEN => &[(Kind::DeogenBreath, "Deogen on the Spirit Box"), (Kind::Answer, "Normal ghost")],
        id::YUREI => &[(Kind::DoorSlam, "Slam: its power, sanity -15%"), (Kind::DoorShut, "Click: any door falls shut"), (Kind::DoorCreak, "Slow creak"), (Kind::DoorRattle, "Rattle before a ghost moves it")],
        id::MYLING => &[(Kind::StepWood, "Ghost steps on wood"), (Kind::StepCarpet, "Ghost steps on carpet")],
        _ => &[],
    }
}

/// Where one clip is in the game's files.
#[derive(Clone, Debug, PartialEq)]
struct Clip {
    name: String,
    file: String,
    offset: u64,
    size: usize,
}

fn text<E: ToString>(e: E) -> Box<dyn Error + Send + Sync> {
    e.to_string().into()
}

fn pointers(c: &mut Cursor) -> std::io::Result<Vec<Pointer>> {
    let n = c.count()?;
    (0..n).map(|_| c.ptr()).collect()
}

/// Reads an AudioClip: only where its data is.
fn clip(raw: &[u8]) -> Res<Clip> {
    let mut c = Cursor::new(raw);
    let name = c.string()?;
    // Load type, channels, rate, bits, length, then flags whose number changes with the Unity version.
    c.take(20)?;
    while c.pos + 24 <= raw.len() {
        let mut at = Cursor { data: raw, pos: c.pos };
        if let Ok(file) = at.string() {
            if file.ends_with(".resource") {
                let (offset, size) = (at.i64()?, at.i64()?);
                return Ok(Clip { name, file: file.rsplit('/').next().unwrap_or(&file).to_owned(), offset: offset as u64, size: usize::try_from(size)? });
            }
        }
        c.pos += 4;
    }
    Err("sound without data".into())
}

/// Follows references from `f` to clips.
fn follow(data: &Path, f: &mut SerializedFile, list: &[Pointer], through_wrapper: bool) -> Res<Vec<Clip>> {
    let mut others: HashMap<i32, SerializedFile> = HashMap::new();
    let mut out = Vec::new();
    for (file, id) in list {
        let from = if *file == 0 {
            &mut *f
        } else {
            if !others.contains_key(file) {
                let name = f.externals.get(*file as usize - 1).ok_or("bad file number")?;
                others.insert(*file, SerializedFile::open(&data.join(name))?);
            }
            others.get_mut(file).unwrap()
        };
        let mut raw = from.raw(*id)?;
        if through_wrapper {
            // RecordableAudioClip: its first field is the clip.
            let (mut c, _) = crate::game::fields(&raw)?;
            let (same, id) = c.ptr()?;
            if same != 0 {
                continue;
            }
            raw = from.raw(id)?;
        }
        out.push(clip(&raw)?);
    }
    if out.is_empty() { Err("no sounds in the list".into()) } else { Ok(out) }
}

/// One of the Spirit Box's lists: each entry has a name, clips and a volume curve.
fn box_list(c: &mut Cursor, valid: &dyn Fn(Pointer) -> bool) -> Option<Vec<Pointer>> {
    let n = c.count().ok().filter(|n| (1..64).contains(n))?;
    let mut out = Vec::new();
    for _ in 0..n {
        c.string().ok()?;
        let clips = pointers_checked(c, valid)?;
        out.extend(clips);
        let keys = c.count().ok().filter(|k| *k < 1000)?;
        c.take(keys * 28 + 12).ok()?;
    }
    (!out.is_empty()).then_some(out)
}

fn pointers_checked(c: &mut Cursor, valid: &dyn Fn(Pointer) -> bool) -> Option<Vec<Pointer>> {
    let n = c.count().ok().filter(|n| *n < 500)?;
    (0..n).map(|_| c.ptr().ok().filter(|p| valid(*p))).collect()
}

/// The Spirit Box's four lists: wrong difficulty, where, about itself, Deogen.
fn box_lists(raw: &[u8], valid: &dyn Fn(Pointer) -> bool) -> Option<[Vec<Pointer>; 4]> {
    (28..raw.len()).step_by(4).find_map(|pos| {
        let mut c = Cursor { data: raw, pos };
        Some([box_list(&mut c, valid)?, box_list(&mut c, valid)?, box_list(&mut c, valid)?, box_list(&mut c, valid)?])
    })
}

/// Every list of references in an object, in order.
fn lists(raw: &[u8], valid: &dyn Fn(Pointer) -> bool) -> Vec<Vec<Pointer>> {
    let mut out = Vec::new();
    let mut c = Cursor { data: raw, pos: 28 };
    while c.pos + 4 <= raw.len() {
        let start = c.pos;
        match pointers_checked(&mut c, valid).filter(|l| !l.is_empty()) {
            Some(l) => out.push(l),
            None => c.pos = start + 4,
        }
    }
    out
}

/// The name of the object a script sits on.
fn object_name(f: &mut SerializedFile, raw: &[u8]) -> Res<String> {
    let mut c = Cursor::new(raw);
    c.i32()?;
    let object = f.raw(c.i64()?)?;
    let mut c = Cursor::new(&object);
    let n = c.count()?;
    c.take(12 * n + 4)?;
    Ok(c.string()?)
}

/// Every clip of this kind, from the lists the game's code picks from.
fn clips(data: &Path, scripts: &HashMap<i64, String>, kind: Kind) -> Res<Vec<Clip>> {
    if matches!(kind, Kind::BansheeScream | Kind::Whisper | Kind::Man | Kind::Woman) {
        let mut f = SerializedFile::open(&data.join("resources.assets"))?;
        let raw = objects(&mut f, scripts, "ParanormalSoundConfiguration").map_err(text)?.into_iter().next().ok_or("the list of ghost sounds is gone")?;
        let (mut c, _) = crate::game::fields(&raw)?;
        let (male, female, banshee) = (pointers(&mut c)?, pointers(&mut c)?, pointers(&mut c)?);
        let list = match kind {
            Kind::Man => male,
            Kind::Woman => female,
            Kind::Whisper => [male, female].concat(),
            _ => banshee,
        };
        return follow(data, &mut f, &list, true);
    }
    let class = match kind {
        Kind::Emf(..) => "EMFReader",
        Kind::Event => "GhostAudio",
        Kind::StepWood | Kind::StepCarpet => "Footstep",
        Kind::DoorShut => "HingeDoor",
        Kind::DoorRattle | Kind::DoorCreak | Kind::DoorSlam => "SoundController",
        _ => "EVPRecorder",
    };
    for level in 0..200 {
        let path = data.join(format!("level{level}"));
        if !path.is_file() {
            continue;
        }
        let mut f = SerializedFile::open(&path)?;
        let files = f.externals.len() as i32;
        let valid = |(file, id): Pointer| (1..=files).contains(&file) && (1..10_000_000).contains(&id);
        for raw in objects(&mut f, scripts, class).map_err(text)? {
            let list = match kind {
                Kind::Emf(tier, five) => {
                    let name = object_name(&mut f, &raw)?;
                    if name.split('.').next().unwrap_or_default().trim() != ["EMF Reader I", "EMF Reader II", "EMF Reader III"][tier.min(2)] {
                        continue;
                    }
                    // Its sounds are the last references. Tier 2 has one, the others a normal one and the one for level 5.
                    let mut last: Vec<Pointer> = Vec::new();
                    let mut pos = raw.len().saturating_sub(12) & !3;
                    while pos >= 28 && last.len() < if tier == 1 { 1 } else { 2 } {
                        let p = Cursor { data: &raw, pos }.ptr()?;
                        if valid(p) && follow(data, &mut f, &[p], false).is_ok() {
                            last.push(p);
                            pos = pos.saturating_sub(8);
                        }
                        pos = pos.saturating_sub(4);
                    }
                    let at = if five { 0 } else { 1 };
                    vec![*last.get(at).ok_or("this reader has no such sound")?]
                }
                // The training map only has a few of them.
                Kind::Event => match lists(&raw, &valid).into_iter().find(|l| l.len() > 5) {
                    Some(l) => l,
                    None => continue,
                },
                // Print pictures come first, then the floors in the game's order: carpet, concrete, wood, each walking and running.
                Kind::StepCarpet => lists(&raw, &valid).into_iter().nth(1).ok_or("no steps")?,
                Kind::StepWood => lists(&raw, &valid).into_iter().nth(5).ok_or("no steps")?,
                // Found by the name of their first sound: not every door or map has all of them.
                Kind::DoorShut | Kind::DoorRattle | Kind::DoorCreak | Kind::DoorSlam => {
                    let word = match kind { Kind::DoorShut => "door close", Kind::DoorRattle => "door_rattle", Kind::DoorCreak => "door_squeak", _ => "door_slam" };
                    let found = lists(&raw, &valid).into_iter().find(|l| follow(data, &mut f, &l[..1], false).is_ok_and(|c| c[0].name.to_lowercase().contains(word)));
                    match found {
                        Some(l) => l,
                        None => continue,
                    }
                }
                _ => {
                    let [mood, place, about, deogen] = box_lists(&raw, &valid).ok_or("cannot read the Spirit Box")?;
                    match kind {
                        Kind::DeogenBreath => deogen,
                        Kind::Where => place,
                        Kind::Age => about,
                        Kind::Mood => mood,
                        _ => [place, about].concat(),
                    }
                }
            };
            return follow(data, &mut f, &list, false);
        }
    }
    Err("this sound is not in the game files".into())
}

/// Decoded sound.
struct Pcm {
    rate: u32,
    channels: u16,
    samples: Vec<i16>,
}

// 137 mystery headers in a trenchcoat pretending to be one audio format
fn setup(checksum: u32) -> Res<(u8, u8, Vec<u8>)> {
    let mut all = Vec::new();
    flate2::read::GzDecoder::new(SETUPS).read_to_end(&mut all)?;
    let mut c = Cursor::new(&all);
    while c.pos < all.len() {
        let found = c.i32()? as u32;
        let n = u16::from_le_bytes(c.take(2)?.try_into()?) as usize;
        let (short, long) = (c.u8()?, c.u8()?);
        let body = c.take(n)?;
        if found == checksum {
            return Ok((short, long, body.to_vec()));
        }
    }
    Err(format!("unknown sound format {checksum}").into())
}

/// Decodes a bank with one sound.
// fsb5: because .ogg would have been too easy and made people happy
fn decode(bank: &[u8]) -> Res<Pcm> {
    let mut c = Cursor::new(bank);
    if c.take(4)? != b"FSB5" {
        return Err("not a sound bank".into());
    }
    let version = c.i32()?;
    c.i32()?;
    let (heads, names, _, mode) = (c.count()?, c.count()?, c.count()?, c.i32()?);
    let start = if version == 0 { 64 } else { 60 };
    c.pos = start;
    let info = c.i64()? as u64;
    let rate = *[4000, 8000, 11000, 11025, 16000, 22050, 24000, 32000, 44100, 48000, 96000].get((info >> 1 & 15) as usize).ok_or("unknown rate")?;
    let channels = *[1u16, 2, 6, 8].get((info >> 5 & 3) as usize).ok_or("unknown channels")?;
    let length = (info >> 34) as usize * channels as usize;
    let (mut more, mut checksum) = (info & 1 != 0, None);
    while more {
        let h = c.i32()? as u32;
        more = h & 1 != 0;
        let body = c.take((h >> 1 & 0xff_ffff) as usize)?;
        if h >> 25 == 11 {
            checksum = body.get(..4).map(|b| u32::from_le_bytes(b.try_into().unwrap()));
        }
    }
    let body = bank.get(start + heads + names..).ok_or("cut off")?;
    let mut samples = Vec::with_capacity(length);
    match mode {
        2 => samples.extend(body.chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]]))),
        15 => {
            let (short, long, body_setup) = setup(checksum.ok_or("no format named")?)?;
            let mut ident = b"\x01vorbis\0\0\0\0".to_vec();
            ident.push(channels as u8);
            ident.extend((rate as u32).to_le_bytes());
            ident.extend([0; 12]);
            ident.push(long << 4 | short);
            ident.push(1);
            let ident = header::read_header_ident(&ident).map_err(text)?;
            let setup = header::read_header_setup(&body_setup, channels as u8, (short, long)).map_err(text)?;
            let mut window = audio::PreviousWindowRight::new();
            let mut p = Cursor::new(body);
            while samples.len() < length {
                let Ok(size) = p.take(2) else { break };
                let size = u16::from_le_bytes([size[0], size[1]]) as usize;
                if size == 0 {
                    break;
                }
                let part = audio::read_audio_packet(&ident, &setup, p.take(size)?, &mut window).map_err(text)?;
                let n = part.first().map_or(0, Vec::len);
                samples.extend((0..n).flat_map(|i| part.iter().map(move |ch| ch[i])));
            }
        }
        m => return Err(format!("unknown sound type {m}").into()),
    }
    samples.truncate(length);
    if samples.is_empty() {
        return Err("empty sound".into());
    }
    Ok(Pcm { rate, channels, samples })
}

/// A complete wave file, evened out so quiet recordings can be heard.
// makes the banshee LOUDER. ur welcome. sorry
fn wave(s: &Pcm) -> Vec<u8> {
    let peak = s.samples.iter().map(|v| v.unsigned_abs()).max().unwrap_or(1).max(1) as f32;
    let gain = (24000.0 / peak).min(8.0);
    let bytes = s.samples.len() as u32 * 2;
    let mut w = b"RIFF".to_vec();
    w.extend((36 + bytes).to_le_bytes());
    w.extend(b"WAVEfmt ");
    w.extend(16u32.to_le_bytes());
    w.extend(1u16.to_le_bytes());
    w.extend(s.channels.to_le_bytes());
    w.extend(s.rate.to_le_bytes());
    w.extend((s.rate * s.channels as u32 * 2).to_le_bytes());
    w.extend((s.channels * 2).to_le_bytes());
    w.extend(16u16.to_le_bytes());
    w.extend(b"data");
    w.extend(bytes.to_le_bytes());
    w.extend(s.samples.iter().flat_map(|v| ((*v as f32 * gain) as i16).to_le_bytes()));
    w
}

fn load(data: &Path, clip: &Clip) -> Res<Vec<u8>> {
    use std::io::{Seek, SeekFrom};
    let mut f = std::fs::File::open(data.join(&clip.file))?;
    if clip.size > 64 << 20 {
        return Err("sound too large".into());
    }
    f.seek(SeekFrom::Start(clip.offset))?;
    let mut bank = vec![0; clip.size];
    f.read_exact(&mut bank)?;
    Ok(wave(&decode(&bank)?))
}

/// How high the Tier II beep is at a level from 2 to 5, from the game's code.
fn emf_pitch(level: usize) -> f32 {
    0.58378f32.powf(1.0 / (level.clamp(2, 5) - 1) as f32)
}

/// Higher and shorter, or lower and longer: the same samples at another speed.
fn pitched(mut wave: Vec<u8>, pitch: f32) -> Vec<u8> {
    for at in [24, 28] {
        let v = u32::from_le_bytes([wave[at], wave[at + 1], wave[at + 2], wave[at + 3]]) as f32 * pitch;
        // Both have to fit whole samples.
        wave[at..at + 4].copy_from_slice(&(v as u32 / 4 * 4).to_le_bytes());
    }
    let (rate, block) = (u32::from_le_bytes([wave[24], wave[25], wave[26], wave[27]]), u16::from_le_bytes([wave[32], wave[33]]) as u32);
    wave[28..32].copy_from_slice(&(rate * block).to_le_bytes());
    wave
}

/// Plays a wave file and stops the one before it.
#[cfg(windows)]
fn play(wave: Vec<u8>) {
    use std::sync::Mutex;
    #[link(name = "winmm")]
    extern "system" {
        fn PlaySoundW(sound: *const u8, module: *mut std::ffi::c_void, flags: u32) -> i32;
    }
    const ASYNC_NO_DEFAULT_FROM_MEMORY: u32 = 1 | 2 | 4;
    static PLAYING: Mutex<Vec<u8>> = Mutex::new(Vec::new());
    let mut now = PLAYING.lock().unwrap_or_else(|e| e.into_inner());
    // SAFETY: the old sound is stopped before its memory is replaced, and the new one stays in the static.
    unsafe {
        PlaySoundW(std::ptr::null(), std::ptr::null_mut(), 0);
        *now = wave;
        PlaySoundW(now.as_ptr(), std::ptr::null_mut(), ASYNC_NO_DEFAULT_FROM_MEMORY);
    }
}
#[cfg(not(windows))]
fn play(wave: Vec<u8>) {
    let path = std::env::temp_dir().join("phasmo-sound.wav");
    if std::fs::write(&path, wave).is_ok() {
        if let Ok(mut p) = std::process::Command::new("paplay").arg(path).spawn() {
            std::thread::spawn(move || p.wait());
        }
    }
}

type Played = Result<(Vec<Clip>, usize), String>;

/// The triangle is drawn, because the font on some computers has none and shows a square.
// rip the play button that was a square. 2026 - 2026. it did its best
struct PlayButton<'a>(&'a str);

impl eframe::egui::Widget for PlayButton<'_> {
    fn ui(self, ui: &mut Ui) -> eframe::egui::Response {
        use eframe::egui::{vec2, Button, Shape, Stroke};
        // Blanks keep room for the triangle.
        let r = ui.add(Button::new(format!("      {}", self.0)));
        let c = ui.style().interact(&r).text_color();
        let at = r.rect.left_center() + vec2(ui.spacing().button_padding.x + 1.0, 0.0);
        ui.painter().add(Shape::convex_polygon(vec![at + vec2(0.0, -5.5), at + vec2(10.0, 0.0), at + vec2(0.0, 5.5)], c, Stroke::NONE));
        r
    }
}

/// The play buttons on a ghost's page.
#[derive(Default)]
pub struct Voices {
    known: HashMap<Kind, Vec<Clip>>,
    next: HashMap<Kind, usize>,
    busy: Option<(Kind, Receiver<Played>)>,
    says: Option<(Kind, String)>,
    /// The scenes beep along, with the reader of this tier.
    pub loud: bool,
    pub tier: usize,
    /// The step, tier and switch that were last heard.
    heard: (usize, usize, bool),
    /// The reading that has to sound as soon as nothing else is loading.
    wish: Option<(usize, usize)>,
    /// Counts up with every sound, so that one that was slow to load does not play over a newer one.
    turn: Arc<AtomicUsize>,
    /// Finds the EMF sounds ahead of time.
    ahead: Option<Receiver<(Kind, Vec<Clip>)>>,
}

impl Voices {
    pub fn buttons(&mut self, ui: &mut Ui, sounds: &[(Kind, &str)], data: &Path, scripts: &HashMap<i64, String>) {
        if sounds.is_empty() {
            return;
        }
        self.finish();
        ui.horizontal_wrapped(|ui| {
            for (kind, name) in sounds {
                if ui.add_enabled(self.busy.is_none(), PlayButton(name)).clicked() {
                    self.start(ui.ctx(), *kind, 1.0, data.to_owned(), scripts);
                }
            }
            if let Some((_, says)) = self.says.as_ref().filter(|s| sounds.iter().any(|k| k.0 == s.0)) {
                ui.weak(says);
            }
        });
    }

    /// The sound of an EMF Reader at a level from 2 to 5, as the game plays it.
    // beep. beep. bEEp. BEEP. (this is what 4 years of college sounds like)
    pub fn emf(&mut self, ctx: &Context, tier: usize, level: usize, data: &Path, scripts: &HashMap<i64, String>) {
        // Whatever is still loading is not wanted any more.
        self.turn.fetch_add(1, Ordering::Relaxed);
        self.wish = (level > 1).then_some((tier, level));
        self.next_wish(ctx, data, scripts);
    }

    /// Keeps going while no scene runs.
    pub fn hold(&mut self, ctx: &Context, data: &Path, scripts: &HashMap<i64, String>) {
        self.heard.0 = 0;
        self.next_wish(ctx, data, scripts);
    }

    fn next_wish(&mut self, ctx: &Context, data: &Path, scripts: &HashMap<i64, String>) {
        self.finish();
        let ahead = self.ahead.get_or_insert_with(|| {
            let (tell, told) = channel();
            let (data, scripts) = (data.to_owned(), scripts.clone());
            std::thread::spawn(move || {
                for (tier, five) in [(0, false), (0, true), (1, true), (2, false), (2, true)] {
                    if let Ok(list) = clips(&data, &scripts, Kind::Emf(tier, five)) {
                        let _ = tell.send((Kind::Emf(tier, five), list));
                    }
                }
            });
            told
        });
        for (kind, list) in ahead.try_iter() {
            self.known.entry(kind).or_insert(list);
        }
        if self.busy.is_some() {
            return;
        }
        let Some((tier, level)) = self.wish.take() else { return };
        // Tier II has one beep that gets higher with each level. The others have their own sound for 5.
        let kind = Kind::Emf(tier, tier == 1 || level == 5);
        self.start(ctx, kind, if tier == 1 { emf_pitch(level) } else { 1.0 }, data.to_owned(), scripts);
    }

    /// Plays along with the scene: at once when its step, the tier or the switch changes.
    pub fn along(&mut self, ctx: &Context, beat: usize, level: usize, data: &Path, scripts: &HashMap<i64, String>) {
        let now = (beat, self.tier, self.loud);
        if self.heard != now {
            self.heard = now;
            if self.loud {
                self.emf(ctx, self.tier, level, data, scripts);
            } else {
                self.wish = None;
            }
        }
        self.next_wish(ctx, data, scripts);
    }

    fn finish(&mut self) {
        if let Some((kind, rx)) = &self.busy {
            if let Ok(done) = rx.try_recv() {
                let kind = *kind;
                self.busy = None;
                self.says = Some((kind, match done {
                    Ok((list, n)) => {
                        let name = &list[n % list.len()].name;
                        let says = if list.len() > 1 { format!("{name} ({} of {}, press again for the next one)", n % list.len() + 1, list.len()) } else { name.clone() };
                        self.next.insert(kind, (n + 1) % list.len());
                        self.known.insert(kind, list);
                        says
                    }
                    Err(e) => format!("Cannot play it: {e}"),
                }));
            }
        }
    }

    fn start(&mut self, ctx: &Context, kind: Kind, pitch: f32, data: PathBuf, scripts: &HashMap<i64, String>) {
        let (tx, rx) = channel();
        let (ctx, known, n) = (ctx.clone(), self.known.get(&kind).cloned(), self.next.get(&kind).copied().unwrap_or(0));
        // The names are only needed to find the sounds the first time.
        let scripts = if known.is_none() { scripts.clone() } else { HashMap::new() };
        self.busy = Some((kind, rx));
        let (turn, mine) = (self.turn.clone(), self.turn.fetch_add(1, Ordering::Relaxed) + 1);
        std::thread::spawn(move || {
            let run = || -> Res<(Vec<Clip>, usize)> {
                let list = match known {
                    Some(l) => l,
                    None => clips(&data, &scripts, kind)?,
                };
                let sound = pitched(load(&data, &list[n % list.len()])?, pitch);
                if turn.load(Ordering::Relaxed) == mine {
                    play(sound);
                }
                Ok((list, n))
            };
            let _ = tx.send(run().map_err(|e| e.to_string()));
            ctx.request_repaint();
        });
    }
}

/// Tries every ghost sound, for the `check` command.
// screams 21 times in a row to make sure screaming works
pub fn check(data: &Path, scripts: &HashMap<i64, String>) {
    for kind in [Kind::BansheeScream, Kind::Whisper, Kind::DeogenBreath, Kind::Answer, Kind::Where, Kind::Age, Kind::Mood, Kind::Man, Kind::Woman, Kind::Event, Kind::StepWood, Kind::StepCarpet,
        Kind::DoorShut, Kind::DoorRattle, Kind::DoorCreak, Kind::DoorSlam, Kind::Emf(0, false), Kind::Emf(0, true), Kind::Emf(1, true), Kind::Emf(2, false), Kind::Emf(2, true)] {
        match clips(data, scripts, kind) {
            Err(e) => println!("{kind:?}: failed: {e}"),
            Ok(list) => {
                let bad: Vec<String> = list.iter().filter_map(|c| load(data, c).err().map(|e| e.to_string())).collect();
                println!("{kind:?}: {} sounds ({}), {} work {}", list.len(), list[0].name, list.len() - bad.len(), bad.first().map_or("", |s| s));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    /// Needs the game: PHASMO_GAME=folder. Plays the ghost's real steps at known speeds.
    #[test]
    fn hears_the_real_footsteps() {
        let Ok(dir) = std::env::var("PHASMO_GAME") else { return };
        let data = Path::new(&dir).join("Phasmophobia_Data");
        let scripts = crate::game::script_names(&data).unwrap();
        for kind in [Kind::StepWood, Kind::StepCarpet] {
            let clips: Vec<Vec<f32>> = clips(&data, &scripts, kind).unwrap().iter().filter_map(|c| {
                let raw = load(&data, c).ok()?;
                let (channels, rate) = (raw[22] as usize, u32::from_le_bytes(raw[24..28].try_into().unwrap()));
                let all: Vec<f32> = raw[44..].chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]]) as f32 / 32768.0).collect();
                let one: Vec<f32> = all.chunks(channels).map(|c| c.iter().sum::<f32>() / channels as f32).collect();
                Some((0..one.len() * 48000 / rate as usize).map(|i| one[i * rate as usize / 48000]).collect())
            }).collect();
            println!("{kind:?}: {} clips", clips.len());
            for hiss in [0.002, 0.03] {
                for want in [0.45f32, 0.7, 1.0, 1.2, 1.53, 1.7, 1.9, 2.25, 2.5, 2.8, 3.0, 3.45] {
                    let all: Vec<Option<f32>> = (1..=20).map(|seed| crate::steps::tests::hear(&crate::steps::tests::haunt(want, 9.0, hiss, seed, &clips)).map(crate::rules::speed_of_steps)).collect();
                    let got: Vec<f32> = all.iter().flatten().copied().collect();
                    let mean = got.iter().sum::<f32>() / got.len() as f32;
                    let worst = got.iter().map(|g| (g / want - 1.0).abs()).fold(0.0, f32::max);
                    println!("  hiss {hiss}: {want} m/s heard {}x of 20, mean {mean:.2}, worst {:.0}% off", got.len(), worst * 100.0);
                }
            }
        }
    }
    use super::*;

    #[test]
    fn every_setup_header_is_readable() {
        let mut all = Vec::new();
        flate2::read::GzDecoder::new(SETUPS).read_to_end(&mut all).unwrap();
        let (mut c, mut n) = (Cursor::new(&all), 0);
        while c.pos < all.len() {
            let sum = c.i32().unwrap() as u32;
            let size = u16::from_le_bytes(c.take(2).unwrap().try_into().unwrap()) as usize;
            let blocks = (c.u8().unwrap(), c.u8().unwrap());
            let body = c.take(size).unwrap();
            assert!([1, 2].iter().any(|ch| header::read_header_setup(body, *ch, blocks).is_ok()), "{sum}");
            n += 1;
        }
        assert_eq!(n, 137);
        assert!(setup(1).is_err());
    }

    #[test]
    fn switching_the_tier_sounds_at_once() {
        let (ctx, none) = (Context::default(), HashMap::new());
        let mut v = Voices { loud: true, ..Default::default() };
        let go = |v: &mut Voices, beat| {
            // Something else is still loading, so the wish stays visible.
            v.busy = Some((Kind::Whisper, channel().1));
            v.along(&ctx, beat, 3, Path::new("nowhere"), &none);
            v.wish.take()
        };
        assert_eq!(go(&mut v, 3), Some((0, 3)));
        assert_eq!(go(&mut v, 3), None);
        v.tier = 2;
        assert_eq!(go(&mut v, 3), Some((2, 3)));
        v.loud = false;
        assert_eq!(go(&mut v, 4), None);
        v.loud = true;
        assert_eq!(go(&mut v, 4), Some((2, 3)));
    }

    #[test]
    fn beeps_get_higher() {
        let all: Vec<u32> = (2..=5).map(|l| (emf_pitch(l) * 1000.0).round() as u32).collect();
        assert_eq!(all, [584, 764, 836, 874]);
        let w = pitched(wave(&Pcm { rate: 48000, channels: 2, samples: vec![0; 8] }), 0.5);
        assert_eq!((&w[24..28], &w[28..32]), (&24000u32.to_le_bytes()[..], &96000u32.to_le_bytes()[..]));
    }

    #[test]
    fn plain_samples() {
        let mut bank = b"FSB5".to_vec();
        for v in [1u32, 1, 8, 0, 8, 2] {
            bank.extend(v.to_le_bytes());
        }
        bank.resize(60, 0);
        bank.extend((8u64 << 1 | 3 << 34).to_le_bytes());
        bank.extend([1, 0, 2, 0, 3, 0, 9, 9]);
        let s = decode(&bank).unwrap();
        assert_eq!((s.rate, s.channels, &s.samples[..]), (44100, 1, &[1i16, 2, 3][..]));
        assert_eq!(wave(&s).len(), 44 + 6);
        assert!(decode(b"nope").is_err());
    }
}
