//! Listens the way the game does: the game's own recogniser (libRecognissimo.dll, which is Vosk) with its own English
//! model, fed only with the game's phrases. Runs as a second copy of this program, so trouble in there cannot take the app along.
//! Talks to the app in lines: commands come in, what it heard goes out.
use std::ffi::{c_char, c_void, CStr, CString, OsStr};
use std::io::{BufRead, Write};
use std::os::windows::ffi::OsStrExt;
use std::path::Path;
use std::sync::mpsc::{channel, TryRecvError};
use std::time::{Duration, Instant};

// 16 khz. enough to hear u scream
const RATE: usize = 16000;
type Ptr = *mut c_void;

#[link(name = "kernel32")]
extern "system" {
    fn LoadLibraryW(name: *const u16) -> Ptr;
    fn GetProcAddress(lib: Ptr, name: *const c_char) -> Ptr;
}

#[repr(C)]
struct Format { tag: u16, channels: u16, rate: u32, bytes: u32, block: u16, bits: u16, extra: u16 }
#[repr(C)]
struct Header { data: *mut i16, len: u32, recorded: u32, user: usize, flags: u32, loops: u32, next: usize, reserved: usize }
#[repr(C)]
struct Caps { maker: u16, product: u16, driver: u32, name: [u16; 32], formats: u32, channels: u16, reserved: u16 }

#[link(name = "winmm")]
extern "system" {
    fn waveInGetNumDevs() -> u32;
    fn waveInGetDevCapsW(id: usize, caps: *mut Caps, size: u32) -> u32;
    fn waveInMessage(id: usize, message: u32, a: *mut u32, b: *mut u32) -> u32;
    fn waveInOpen(h: *mut Ptr, id: u32, format: *const Format, callback: usize, user: usize, flags: u32) -> u32;
    fn waveInPrepareHeader(h: Ptr, header: *mut Header, size: u32) -> u32;
    fn waveInUnprepareHeader(h: Ptr, header: *mut Header, size: u32) -> u32;
    fn waveInAddBuffer(h: Ptr, header: *mut Header, size: u32) -> u32;
    fn waveInStart(h: Ptr) -> u32;
    fn waveInReset(h: Ptr) -> u32;
    fn waveInClose(h: Ptr) -> u32;
    fn PlaySoundW(sound: *const u8, module: Ptr, flags: u32) -> i32;
}

#[repr(C)]
struct Outcome { whole: i32, text: *const c_char }
#[repr(C)]
struct Trouble { code: i32, text: *const c_char }

/// The functions of the game's recogniser.
struct Api {
    model: extern "C" fn(*const c_char) -> Ptr,
    algorithm: extern "C" fn(i32) -> Ptr,
    algorithm_free: extern "C" fn(Ptr),
    setup: extern "C" fn(Ptr, *const c_char, i32, i32) -> i32,
    result: extern "C" fn(Ptr, *mut Outcome) -> i32,
    context: extern "C" fn(Ptr) -> Ptr,
    context_free: extern "C" fn(Ptr),
    start: extern "C" fn(Ptr, Ptr, i32) -> i32,
    abort: extern "C" fn(Ptr),
    feed: extern "C" fn(Ptr, *const i16, i32),
    event: extern "C" fn(Ptr) -> i32,
    error: extern "C" fn(Ptr) -> Trouble,
}

const STARTED: i32 = 1;
const FINISHED: i32 = 2;
const RESULT: i32 = 4;

impl Api {
    fn load(dll: &Path) -> Result<Self, String> {
        let name: Vec<u16> = OsStr::new(dll).encode_wide().chain([0]).collect();
        // SAFETY: a zero-ended string.
        let lib = unsafe { LoadLibraryW(name.as_ptr()) };
        if lib.is_null() {
            return Err(format!("the game's recogniser did not load ({})", std::io::Error::last_os_error()));
        }
        macro_rules! get {
            ($n:literal) => {{
                // SAFETY: a zero-ended name. The types match how the game calls these.
                let p = unsafe { GetProcAddress(lib, concat!("Recognissimo_", $n, "\0").as_ptr().cast()) };
                if p.is_null() {
                    return Err(concat!("the game's recogniser has no ", $n).to_owned());
                }
                unsafe { std::mem::transmute(p) }
            }};
        }
        Ok(Self {
            model: get!("LanguageModel_Create"), algorithm: get!("Algorithm_Create"), algorithm_free: get!("Algorithm_Free"),
            setup: get!("SpeechRecognizer_Setup"), result: get!("SpeechRecognizer_Result"), context: get!("Context_Create"),
            context_free: get!("Context_Free"), start: get!("Context_Start"), abort: get!("Context_Abort"),
            feed: get!("Context_EnqueuePCM16"), event: get!("Context_NextEvent"), error: get!("Context_LastError"),
        })
    }
}

fn say(parts: &[&str]) {
    let line = parts.iter().map(|p| p.replace(['\t', '\r', '\n'], " ")).collect::<Vec<_>>().join("\t");
    let mut out = std::io::stdout().lock();
    let _ = writeln!(out, "{line}").and_then(|_| out.flush());
}

// testing testing. ghost is this thing on
fn microphones() -> Vec<String> {
    // SAFETY: plain calls with a buffer of the right size.
    unsafe {
        (0..waveInGetNumDevs()).map(|i| {
            let mut c: Caps = std::mem::zeroed();
            waveInGetDevCapsW(i as usize, &mut c, std::mem::size_of::<Caps>() as u32);
            let (name, end) = (c.name, c.name.iter().position(|x| *x == 0).unwrap_or(32));
            String::from_utf16_lossy(&name[..end])
        }).collect()
    }
}
fn preferred() -> usize {
    let (mut id, mut flags) = (0, 0);
    // SAFETY: asks the mapper which device is the default one.
    let r = unsafe { waveInMessage(usize::MAX, 0x2015, &mut id, &mut flags) };
    if r == 0 { id as usize } else { 0 }
}

/// An open microphone with a ring of small buffers.
struct Mic {
    handle: Ptr,
    rings: Vec<(Box<Header>, Vec<i16>)>,
    next: usize,
}

const HEADER: u32 = std::mem::size_of::<Header>() as u32;

impl Mic {
    fn open(id: usize) -> Result<Self, u32> {
        let format = Format { tag: 1, channels: 1, rate: RATE as u32, bytes: RATE as u32 * 2, block: 2, bits: 16, extra: 0 };
        let mut handle = std::ptr::null_mut();
        // SAFETY: the format lives through the call. The buffers stay in place until they are given back in drop.
        unsafe {
            let e = waveInOpen(&mut handle, id as u32, &format, 0, 0, 0);
            if e != 0 {
                return Err(e);
            }
            let mut me = Self { handle, rings: Vec::new(), next: 0 };
            for _ in 0..16 {
                let mut data = vec![0i16; RATE / 20];
                let mut h = Box::new(Header { data: data.as_mut_ptr(), len: data.len() as u32 * 2, recorded: 0, user: 0, flags: 0, loops: 0, next: 0, reserved: 0 });
                waveInPrepareHeader(handle, &mut *h, HEADER);
                waveInAddBuffer(handle, &mut *h, HEADER);
                me.rings.push((h, data));
            }
            match waveInStart(handle) {
                0 => Ok(me),
                e => Err(e),
            }
        }
    }

    /// What was recorded since the last call.
    fn read(&mut self) -> Vec<i16> {
        const DONE: u32 = 1;
        let mut out = Vec::new();
        for _ in 0..self.rings.len() {
            let (h, data) = &mut self.rings[self.next];
            // SAFETY: Windows changes the flag from its own thread, and leaves the buffer alone once it is set.
            unsafe {
                if std::ptr::read_volatile(&h.flags) & DONE == 0 {
                    break;
                }
                out.extend_from_slice(&data[..(h.recorded as usize / 2).min(data.len())]);
                h.flags &= !DONE;
                waveInAddBuffer(self.handle, &mut **h, HEADER);
            }
            self.next = (self.next + 1) % self.rings.len();
        }
        out
    }
}

impl Drop for Mic {
    fn drop(&mut self) {
        // SAFETY: gives every buffer back before it is freed.
        unsafe {
            waveInReset(self.handle);
            for (h, _) in &mut self.rings {
                waveInUnprepareHeader(self.handle, &mut **h, HEADER);
            }
            waveInClose(self.handle);
        }
    }
}

/// The value after every `"name" :` in the recogniser's answer.
fn values<'a>(json: &'a str, name: &str) -> Vec<&'a str> {
    json.split(&format!("\"{name}\"")).skip(1).filter_map(|r| {
        let r = r.trim_start().strip_prefix(':')?.trim_start();
        Some(match r.strip_prefix('"') {
            Some(t) => &t[..t.find('"')?],
            None => &r[..r.find([',', '}', '\n']).unwrap_or(r.len())],
        })
    }).collect()
}

fn wave(samples: &[i16]) -> Vec<u8> {
    let bytes = samples.len() as u32 * 2;
    let mut out = Vec::with_capacity(44 + bytes as usize);
    out.extend(b"RIFF");
    out.extend((36 + bytes).to_le_bytes());
    out.extend(b"WAVEfmt ");
    out.extend(16u32.to_le_bytes());
    out.extend([1, 0, 1, 0]);
    out.extend((RATE as u32).to_le_bytes());
    out.extend((RATE as u32 * 2).to_le_bytes());
    out.extend([2, 0, 16, 0]);
    out.extend(b"data");
    out.extend(bytes.to_le_bytes());
    out.extend(samples.iter().flat_map(|s| s.to_le_bytes()));
    out
}

/// One stretch of listening.
struct Session {
    algorithm: Ptr,
    context: Ptr,
    /// The device to open once the recogniser is ready.
    device: usize,
    mic: Option<Mic>,
    /// Recorded sound that is played in instead of a microphone, for tests.
    file: Option<Vec<i16>>,
    ready: bool,
}

pub fn run(dll: &Path, model: &Path) -> Result<(), String> {
    let mut input = std::io::stdin().lock().lines().map_while(Result::ok);
    let n: usize = input.next().and_then(|l| l.trim().parse().ok()).ok_or("no phrases")?;
    let phrases: Vec<String> = input.by_ref().take(n).collect();
    drop(input);
    let (tx, commands) = channel();
    std::thread::spawn(move || {
        for l in std::io::stdin().lock().lines().map_while(Result::ok) {
            if tx.send(l).is_err() {
                break;
            }
        }
    });

    let api = Api::load(dll)?;
    // The same form the game uses: lower case, as a list.
    let list = phrases.iter().map(|p| format!("\"{}\"", p.to_lowercase().replace(['"', '\\'], ""))).collect::<Vec<_>>().join(", ");
    let grammar = CString::new(format!("[{list}]")).map_err(|e| e.to_string())?;
    let path = CString::new(model.to_string_lossy().as_bytes()).map_err(|e| e.to_string())?;
    let model = (api.model)(path.as_ptr());

    let mut session: Option<Session> = None;
    let mut heard: Vec<i16> = Vec::new();
    let mut clip: Vec<u8> = Vec::new();
    let (mut level, mut told, mut guess) = (0u32, u32::MAX, String::new());
    let mut quiet_until = Instant::now();
    let mut hushed = false;

    let close = |s: Session| {
        drop(s.mic);
        (api.abort)(s.context);
        (api.context_free)(s.context);
        (api.algorithm_free)(s.algorithm);
        say(&["OFF"]);
    };
    loop {
        match commands.try_recv() {
            Ok(line) => {
                let mut a = line.trim_end().split('\t');
                match a.next().unwrap_or_default() {
                    kind @ ("OPEN" | "FILE") => {
                        if let Some(s) = session.take() {
                            close(s);
                        }
                        let rest = a.next().unwrap_or_default();
                        let names = microphones();
                        let file = (kind == "FILE").then(|| std::fs::read(rest).map(|b| b[44.min(b.len())..].chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]])).collect::<Vec<_>>()).unwrap_or_default());
                        if file.is_none() {
                            let mut line = vec!["DEVICES"];
                            line.extend(names.iter().map(|n| n.as_str()));
                            say(&line);
                            if names.is_empty() {
                                say(&["NOMIC", "Windows lists no microphone"]);
                                continue;
                            }
                        }
                        let device = names.iter().position(|n| n == rest).unwrap_or_else(preferred);
                        say(&["MIC", names.get(device).map_or("", |n| n)]);
                        let algorithm = (api.algorithm)(0);
                        (api.setup)(algorithm, grammar.as_ptr(), 1, 0);
                        let context = (api.context)(algorithm);
                        (api.start)(context, model, RATE as i32);
                        heard.clear();
                        guess.clear();
                        told = u32::MAX;
                        session = Some(Session { algorithm, context, device, mic: None, file, ready: false });
                    }
                    "CLOSE" => {
                        if let Some(s) = session.take() {
                            close(s);
                        }
                    }
                    // The app is about to make sound, which must not count as the player talking.
                    "HUSH" => hushed = true,
                    "WAKE" => {
                        hushed = false;
                        quiet_until = Instant::now() + Duration::from_millis(400);
                    }
                    "MINE" => {
                        if !clip.is_empty() {
                            const FROM_MEMORY: u32 = 4;
                            // SAFETY: a complete wave file in memory, and the call returns when it has played.
                            unsafe { PlaySoundW(clip.as_ptr(), std::ptr::null_mut(), FROM_MEMORY) };
                            // Forget what the microphone picked up meanwhile.
                            if let Some(m) = session.as_mut().and_then(|s| s.mic.as_mut()) {
                                m.read();
                            }
                            quiet_until = Instant::now() + Duration::from_millis(400);
                        }
                        say(&["SAID"]);
                    }
                    _ => {}
                }
            }
            Err(TryRecvError::Disconnected) => std::process::exit(0),
            Err(TryRecvError::Empty) => {}
        }
        let Some(s) = &mut session else {
            std::thread::sleep(Duration::from_millis(30));
            continue;
        };

        // Sound in.
        let mut new = s.mic.as_mut().map(|m| m.read()).unwrap_or_default();
        if s.ready {
            if let Some(f) = &mut s.file {
                let n = f.len().min(RATE / 50);
                new = f.drain(..n).collect();
                if n == 0 {
                    // The recogniser only ends a phrase when silence follows.
                    new = vec![0; RATE / 50];
                }
            }
        }
        if !new.is_empty() {
            if hushed || Instant::now() < quiet_until {
                // Silence instead of nothing, so that a phrase in progress ends.
                new.iter_mut().for_each(|s| *s = 0);
            }
            (api.feed)(s.context, new.as_ptr(), new.len() as i32);
            let loud = new.iter().map(|s| s.unsigned_abs() as u32).max().unwrap_or(0) as f32 / 32768.0;
            // Decibels from -50 to 0, as loudness is heard.
            let now = ((loud.max(1e-5).log10() * 20.0 + 50.0) * 2.0).clamp(0.0, 100.0) as u32;
            level = now.max(level.saturating_sub(12));
            if level != told {
                told = level;
                say(&["LEVEL", &level.to_string()]);
            }
            heard.extend(new);
            if guess.is_empty() && heard.len() > RATE {
                heard.drain(..heard.len() - RATE);
            } else if heard.len() > RATE * 15 {
                heard.drain(..heard.len() - RATE * 15);
            }
        }

        // Words out.
        let mut ended = false;
        loop {
            match (api.event)(s.context) {
                0 => break,
                STARTED => {
                    s.ready = true;
                    if s.file.is_none() {
                        match Mic::open(s.device) {
                            Ok(m) => s.mic = Some(m),
                            Err(e) => {
                                say(&["NOMIC", &format!("Windows error {e}")]);
                                ended = true;
                                break;
                            }
                        }
                    }
                    say(&["ON"]);
                }
                RESULT => {
                    let mut r = Outcome { whole: 0, text: std::ptr::null() };
                    if (api.result)(s.algorithm, &mut r) != 1 || r.text.is_null() {
                        continue;
                    }
                    // SAFETY: a zero-ended text that stays until the next result is asked for.
                    let text = unsafe { CStr::from_ptr(r.text) }.to_string_lossy();
                    if r.whole != 1 {
                        let now = values(&text, "partial").first().copied().unwrap_or_default();
                        if now != guess && !now.is_empty() {
                            guess = now.to_owned();
                            say(&["GUESS", now]);
                        }
                        continue;
                    }
                    let whole = values(&text, "text").last().copied().unwrap_or_default();
                    if !whole.is_empty() {
                        let (words, sure) = (values(&text, "word"), values(&text, "conf"));
                        let mean = sure.iter().filter_map(|c| c.trim().parse::<f32>().ok()).sum::<f32>() / sure.len().max(1) as f32;
                        clip = wave(&heard);
                        say(&["CLIP"]);
                        let mean = mean.to_string();
                        let mut line = vec!["HEARD", &mean, whole];
                        for (w, c) in words.iter().zip(&sure) {
                            line.extend([*w, c.trim()]);
                        }
                        say(&line);
                    } else if !guess.is_empty() {
                        say(&["UNSURE"]);
                    }
                    guess.clear();
                    heard.clear();
                }
                FINISHED => ended = true,
                _ => {
                    let e = (api.error)(s.context);
                    // SAFETY: a zero-ended text owned by the context.
                    let why = if e.text.is_null() { String::new() } else { unsafe { CStr::from_ptr(e.text) }.to_string_lossy().into_owned() };
                    say(&["ERROR", if why.is_empty() { "the game's recogniser stopped" } else { &why }]);
                    ended = true;
                }
            }
            if ended {
                break;
            }
        }
        if ended {
            close(session.take().unwrap());
        }
        std::thread::sleep(Duration::from_millis(15));
    }
}
