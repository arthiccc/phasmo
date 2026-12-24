//! Ghost sounds, read and decoded from the user's own game files when a play button is pressed.
//! The game keeps them as FSB5 banks: Vorbis packets whose setup header is only named by its checksum.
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
pub enum Kind {
    BansheeScream,
    Whisper,
    DeogenBreath,
    Answer,
}

/// Which ghost has a sound no other ghost makes, with an ordinary one to compare it to.
pub fn of(ghost: i32) -> &'static [(Kind, &'static str)] {
    match ghost {
        id::BANSHEE => &[(Kind::BansheeScream, "Banshee scream"), (Kind::Whisper, "Normal ghost")],
        id::DEOGEN => &[(Kind::DeogenBreath, "Deogen on the Spirit Box"), (Kind::Answer, "Normal ghost")],
        _ => &[],
    }
}

/// Where one clip is in the game's files.
#[derive(Clone, Debug, PartialEq)]
struct Clip {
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
    c.string()?;
    // Load type, channels, rate, bits, length, then flags whose number changes with the Unity version.
    c.take(20)?;
    while c.pos + 24 <= raw.len() {
        let mut at = Cursor { data: raw, pos: c.pos };
        if let Ok(file) = at.string() {
            if file.ends_with(".resource") {
                let (offset, size) = (at.i64()?, at.i64()?);
                return Ok(Clip { file: file.rsplit('/').next().unwrap_or(&file).to_owned(), offset: offset as u64, size: usize::try_from(size)? });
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

/// Every clip of this kind, from the lists the game's code picks from.
fn clips(data: &Path, scripts: &HashMap<i64, String>, kind: Kind) -> Res<Vec<Clip>> {
    if matches!(kind, Kind::BansheeScream | Kind::Whisper) {
        let mut f = SerializedFile::open(&data.join("resources.assets"))?;
        let raw = objects(&mut f, scripts, "ParanormalSoundConfiguration").map_err(text)?.into_iter().next().ok_or("the list of ghost sounds is gone")?;
        let (mut c, _) = crate::game::fields(&raw)?;
        let (mut male, female, banshee) = (pointers(&mut c)?, pointers(&mut c)?, pointers(&mut c)?);
        male.extend(female);
        return follow(data, &mut f, if kind == Kind::Whisper { &male } else { &banshee }, true);
    }
    for level in 0..200 {
        let path = data.join(format!("level{level}"));
        if !path.is_file() {
            continue;
        }
        let mut f = SerializedFile::open(&path)?;
        let Some(raw) = objects(&mut f, scripts, "EVPRecorder").map_err(text)?.into_iter().next() else { continue };
        let files = f.externals.len() as i32;
        let [_, place, about, deogen] = box_lists(&raw, &|(file, id)| (1..=files).contains(&file) && id > 0).ok_or("cannot read the Spirit Box")?;
        let list = if kind == Kind::DeogenBreath { deogen } else { [place, about].concat() };
        return follow(data, &mut f, &list, false);
    }
    Err("no Spirit Box in the game files".into())
}

/// Decoded sound.
struct Pcm {
    rate: u32,
    channels: u16,
    samples: Vec<i16>,
}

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

/// The play buttons on a ghost's page.
#[derive(Default)]
pub struct Voices {
    known: HashMap<Kind, Vec<Clip>>,
    next: HashMap<Kind, usize>,
    busy: Option<(Kind, Receiver<Played>)>,
    says: Option<(Kind, String)>,
}

impl Voices {
    pub fn buttons(&mut self, ui: &mut Ui, ghost: i32, data: &Path, scripts: &HashMap<i64, String>) {
        let sounds = of(ghost);
        if sounds.is_empty() {
            return;
        }
        if let Some((kind, rx)) = &self.busy {
            if let Ok(done) = rx.try_recv() {
                let kind = *kind;
                self.busy = None;
                self.says = Some((kind, match done {
                    Ok((list, n)) => {
                        let says = if list.len() > 1 { format!("{} of {}, press again for the next one", n + 1, list.len()) } else { "from the game's files".into() };
                        self.next.insert(kind, (n + 1) % list.len());
                        self.known.insert(kind, list);
                        says
                    }
                    Err(e) => format!("Cannot play it: {e}"),
                }));
            }
        }
        ui.horizontal_wrapped(|ui| {
            for (kind, name) in sounds {
                if ui.add_enabled(self.busy.is_none(), eframe::egui::Button::new(format!("\u{25b6} {name}"))).clicked() {
                    self.start(ui.ctx(), *kind, data.to_owned(), scripts);
                }
            }
            if let Some((_, says)) = self.says.as_ref().filter(|s| sounds.iter().any(|k| k.0 == s.0)) {
                ui.weak(says);
            }
        });
    }

    fn start(&mut self, ctx: &Context, kind: Kind, data: PathBuf, scripts: &HashMap<i64, String>) {
        let (tx, rx) = channel();
        let (ctx, known, n) = (ctx.clone(), self.known.get(&kind).cloned(), self.next.get(&kind).copied().unwrap_or(0));
        // The names are only needed to find the sounds the first time.
        let scripts = if known.is_none() { scripts.clone() } else { HashMap::new() };
        self.busy = Some((kind, rx));
        std::thread::spawn(move || {
            let run = || -> Res<(Vec<Clip>, usize)> {
                let list = match known {
                    Some(l) => l,
                    None => clips(&data, &scripts, kind)?,
                };
                play(load(&data, &list[n % list.len()])?);
                Ok((list, n))
            };
            let _ = tx.send(run().map_err(|e| e.to_string()));
            ctx.request_repaint();
        });
    }
}

/// Tries every ghost sound, for the `check` command.
pub fn check(data: &Path, scripts: &HashMap<i64, String>) {
    for kind in [Kind::BansheeScream, Kind::Whisper, Kind::DeogenBreath, Kind::Answer] {
        match clips(data, scripts, kind) {
            Err(e) => println!("{kind:?}: failed: {e}"),
            Ok(list) => {
                let bad: Vec<String> = list.iter().filter_map(|c| load(data, c).err().map(|e| e.to_string())).collect();
                println!("{kind:?}: {} sounds, {} work {}", list.len(), list.len() - bad.len(), bad.first().map_or("", |s| s));
            }
        }
    }
}

#[cfg(test)]
mod tests {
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
