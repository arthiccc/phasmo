//! Eyes and ears on the computer itself: the sound it plays and a picture of the screen. Both only when asked, both stay in
//! memory, and neither goes near the game. A recording program does the same.
use crate::read::Word;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

/// Listens for footsteps until it is dropped.
// drop it like it's haunted
pub struct Ear {
    stop: Arc<AtomicBool>,
    /// Steps a minute right now, or what went wrong.
    heard: Arc<Mutex<Result<Option<f32>, String>>>,
}

impl Ear {
    pub fn new(ctx: &eframe::egui::Context) -> Self {
        let (stop, heard) = (Arc::new(AtomicBool::new(false)), Arc::new(Mutex::new(Ok(None))));
        let (end, out, ctx) = (stop.clone(), heard.clone(), ctx.clone());
        std::thread::spawn(move || {
            let tell = |now: Result<Option<f32>, String>| {
                if let Ok(mut old) = out.lock() {
                    if *old != now {
                        *old = now;
                        ctx.request_repaint();
                    }
                }
            };
            while !end.load(Ordering::Relaxed) {
                // It ends by itself when the headphones are changed. Then it starts again with the new ones.
                if let Err(e) = sys::listen(&end, &|b| tell(Ok(b))) {
                    tell(Err(e));
                    std::thread::sleep(std::time::Duration::from_secs(1));
                }
            }
        });
        Self { stop, heard }
    }
    pub fn heard(&self) -> Result<Option<f32>, String> {
        self.heard.lock().map(|h| h.clone()).unwrap_or(Ok(None))
    }
}

impl Drop for Ear {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

/// What is in front on the screen.
#[cfg_attr(not(windows), allow(dead_code))]
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Front {
    /// The game is not open.
    #[default]
    NoGame,
    Game,
    /// The game has the screen for itself. Then Windows draws no other window over it.
    Alone,
    /// This app, while the game is open.
    Phasmo,
    Other,
}

/// Looks only at which window is in front and what it is called.
pub fn front() -> Front {
    sys::front()
}

/// Every word on the screen the game is on.
pub fn screen() -> Result<Vec<Word>, String> {
    sys::screen()
}

/// The middle of a picture, twice as large. Small letters are read better like that.
#[cfg_attr(not(windows), allow(dead_code))]
fn closer(p: &[u8], w: usize, h: usize) -> (Vec<u8>, usize, usize) {
    let (x0, y0) = (w / 4, h / 4);
    let (nw, nh) = ((w - 2 * x0) * 2 - 2, (h - 2 * y0) * 2 - 2);
    let mut out = Vec::with_capacity(nw * nh * 4);
    for y in 0..nh {
        for x in 0..nw {
            let at = ((y0 + y / 2) * w + x0 + x / 2) * 4;
            let (right, down) = ((x % 2) * 4, (y % 2) * w * 4);
            for c in 0..4 {
                let sum: u32 = [0, right, down, right + down].iter().map(|d| p[at + d + c] as u32).sum();
                out.push((sum / 4) as u8);
            }
        }
    }
    (out, nw, nh)
}

#[cfg(windows)]
mod sys {
    use super::*;
    use crate::steps::Tracker;
    use std::time::{Duration, Instant};
    use windows::core::{w, Result as Win, HSTRING};
    use windows::Globalization::Language;
    use windows::Graphics::Imaging::{BitmapPixelFormat, SoftwareBitmap};
    use windows::Media::Ocr::OcrEngine;
    use windows::Security::Cryptography::CryptographicBuffer;
    use windows::Win32::Foundation::RECT;
    use windows::Win32::Graphics::Gdi::*;
    use windows::Win32::Media::Audio::*;
    use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoTaskMemFree, CLSCTX_ALL, COINIT_MULTITHREADED};
    use windows::Win32::UI::WindowsAndMessaging::{FindWindowW, GetForegroundWindow, GetWindowRect, GetWindowThreadProcessId};
    use windows::Win32::UI::Shell::{SHQueryUserNotificationState, QUNS_RUNNING_D3D_FULL_SCREEN};

    pub fn front() -> Front {
        // SAFETY: asks Windows about windows, changes nothing.
        unsafe {
            // A folder can have the game's name as well, so what kind of window it is counts too.
            let game = FindWindowW(w!("UnityWndClass"), w!("Phasmophobia")).or_else(|e| if std::env::var_os("PHASMO_SAMPLE").is_some() { FindWindowW(None, w!("Phasmophobia")) } else { Err(e) });
            let Ok(game) = game else { return Front::NoGame };
            let top = GetForegroundWindow();
            if top == game {
                return if SHQueryUserNotificationState().is_ok_and(|s| s == QUNS_RUNNING_D3D_FULL_SCREEN) { Front::Alone } else { Front::Game };
            }
            let mut owner = 0;
            GetWindowThreadProcessId(top, Some(&mut owner));
            if owner == std::process::id() { Front::Phasmo } else { Front::Other }
        }
    }

    fn text<E: std::fmt::Display>(e: E) -> String {
        e.to_string()
    }

    pub fn listen(stop: &AtomicBool, tell: &dyn Fn(Option<f32>)) -> Result<(), String> {
        // SAFETY: the usual order of calls for recording what a device plays. Every buffer is given back before the next.
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let all: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).map_err(text)?;
            let device = all.GetDefaultAudioEndpoint(eRender, eConsole).map_err(|_| "no sound device found".to_owned())?;
            let client: IAudioClient = device.Activate(CLSCTX_ALL, None).map_err(text)?;
            let format = client.GetMixFormat().map_err(text)?;
            let f = std::ptr::read_unaligned(format);
            let (rate, channels, bits) = (f.nSamplesPerSec, f.nChannels as usize, f.wBitsPerSample);
            let ready = client.Initialize(AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_LOOPBACK, 5_000_000, 0, format, None);
            CoTaskMemFree(Some(format as *const _));
            ready.map_err(text)?;
            if bits != 32 && bits != 16 || channels == 0 {
                return Err(format!("unknown sound format, {bits} bits"));
            }
            let sound: IAudioCaptureClient = client.GetService().map_err(text)?;
            client.Start().map_err(text)?;
            let mut ear = Tracker::new(rate as f32);
            let (mut from, mut fed, mut one) = (Instant::now(), 0u64, Vec::new());
            while !stop.load(Ordering::Relaxed) {
                std::thread::sleep(Duration::from_millis(20));
                one.clear();
                while sound.GetNextPacketSize().map_err(text)? > 0 {
                    let (mut data, mut frames, mut flags) = (std::ptr::null_mut(), 0u32, 0u32);
                    sound.GetBuffer(&mut data, &mut frames, &mut flags, None, None).map_err(text)?;
                    let n = frames as usize * channels;
                    if flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0 || data.is_null() {
                        one.resize(one.len() + frames as usize, 0.0);
                    } else if bits == 32 {
                        let s = std::slice::from_raw_parts(data as *const f32, n);
                        one.extend(s.chunks_exact(channels).map(|c| c.iter().sum::<f32>() / channels as f32));
                    } else {
                        let s = std::slice::from_raw_parts(data as *const i16, n);
                        one.extend(s.chunks_exact(channels).map(|c| c.iter().map(|v| *v as f32 / 32768.0).sum::<f32>() / channels as f32));
                    }
                    sound.ReleaseBuffer(frames).map_err(text)?;
                }
                // Windows sends nothing at all while nothing plays. That time has to count too.
                fed += one.len() as u64;
                let due = (from.elapsed().as_secs_f64() * rate as f64) as u64;
                if due > fed + rate as u64 / 5 {
                    let gap = (due - fed).min(rate as u64);
                    one.resize(one.len() + gap as usize, 0.0);
                    (from, fed) = (Instant::now(), 0);
                }
                if let Some(now) = ear.feed(&one) {
                    tell(now);
                }
            }
            let _ = client.Stop();
        }
        Ok(())
    }

    /// The pixels of the screen the front window is on: blue, green, red, nothing.
    fn picture() -> Result<(Vec<u8>, usize, usize), String> {
        // SAFETY: plain GDI calls. Everything that is made is freed, also when something fails.
        unsafe {
            let screen = MonitorFromWindow(GetForegroundWindow(), MONITOR_DEFAULTTOPRIMARY);
            let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
            if !GetMonitorInfoW(screen, &mut info).as_bool() {
                return Err("no screen found".into());
            }
            let r = info.rcMonitor;
            let (w, h) = (r.right - r.left, r.bottom - r.top);
            let from = GetDC(None);
            let to = CreateCompatibleDC(Some(from));
            let map = CreateCompatibleBitmap(from, w, h);
            let old = SelectObject(to, map.into());
            let copied = BitBlt(to, 0, 0, w, h, Some(from), r.left, r.top, SRCCOPY);
            SelectObject(to, old);
            let mut head = BITMAPINFO::default();
            head.bmiHeader = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..Default::default() };
            let mut out = vec![0u8; (w * h * 4) as usize];
            let lines = GetDIBits(to, map, 0, h as u32, Some(out.as_mut_ptr() as *mut _), &mut head, DIB_RGB_COLORS);
            let _ = DeleteObject(map.into());
            let _ = DeleteDC(to);
            ReleaseDC(None, from);
            copied.map_err(text)?;
            if lines == 0 {
                return Err("the picture of the screen is empty".into());
            }
            // The overlay lists objectives as well. It must not read itself.
            let mut own = RECT::default();
            if FindWindowW(None, w!("phasmo overlay")).is_ok_and(|o| GetWindowRect(o, &mut own).is_ok()) {
                for y in (own.top - r.top).clamp(0, h)..(own.bottom - r.top).clamp(0, h) {
                    let (a, b) = ((own.left - r.left).clamp(0, w), (own.right - r.left).clamp(0, w));
                    out[((y * w + a) * 4) as usize..((y * w + b) * 4) as usize].fill(0);
                }
            }
            Ok((out, w as usize, h as usize))
        }
    }

    pub(super) fn words(pixels: &[u8], w: usize, h: usize) -> Result<Vec<Word>, String> {
        let all = || -> Win<Vec<Word>> {
            let english = Language::CreateLanguage(&HSTRING::from("en-US"))?;
            let engine = OcrEngine::TryCreateFromLanguage(&english).or_else(|_| OcrEngine::TryCreateFromUserProfileLanguages())?;
            let raw = CryptographicBuffer::CreateFromByteArray(pixels)?;
            let picture = SoftwareBitmap::CreateCopyFromBuffer(&raw, BitmapPixelFormat::Bgra8, w as i32, h as i32)?;
            let found = engine.RecognizeAsync(&picture)?.join()?;
            let mut out = Vec::new();
            for line in found.Lines()? {
                for word in line.Words()? {
                    let r = word.BoundingRect()?;
                    out.push(Word { text: word.Text()?.to_string_lossy(), at: [r.X, r.Y, r.Width, r.Height] });
                }
            }
            Ok(out)
        };
        all().map_err(|e| format!("Windows could not read the picture: {e}"))
    }

    pub fn screen() -> Result<Vec<Word>, String> {
        // SAFETY: may be called again on a thread that did it already.
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        let (mut all, mut w, mut h) = picture()?;
        // There is a largest size it takes, 10000 on new versions and 2600 on old ones.
        let most = OcrEngine::MaxImageDimension().unwrap_or(2600) as usize;
        while w.max(h) > most {
            let (nw, nh) = (w / 2, h / 2);
            all = (0..nh).flat_map(|y| (0..nw).map(move |x| (y * 2 * w + x * 2) * 4)).flat_map(|i| [all[i], all[i + 1], all[i + 2], all[i + 3]]).collect();
            (w, h) = (nw, nh);
        }
        let mut out = words(&all, w, h)?;
        // The second look lies far below the first, so that the two never mix.
        let (near, nw, nh) = closer(&all, w, h);
        if nw.max(nh) <= most {
            let below = (h * 4) as f32;
            out.extend(words(&near, nw, nh)?.into_iter().map(|mut word| {
                word.at[1] += below;
                word
            }));
        }
        Ok(out)
    }
}

/// There is no such thing outside of Windows, where the game runs. For trying the rest, these say what they are told to.
#[cfg(not(windows))]
mod sys {
    use super::*;

    pub fn front() -> Front {
        match std::env::var("PHASMO_FRONT").as_deref() {
            Ok("game") => Front::Game,
            Ok("alone") => Front::Alone,
            _ => Front::NoGame,
        }
    }
    pub fn listen(stop: &AtomicBool, tell: &dyn Fn(Option<f32>)) -> Result<(), String> {
        let said = std::env::var("PHASMO_EAR").map_err(|_| "only on Windows".to_owned())?;
        tell(said.parse().ok());
        while !stop.load(Ordering::Relaxed) {
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        Ok(())
    }
    pub fn screen() -> Result<Vec<Word>, String> {
        let said = std::env::var("PHASMO_BOARD").map_err(|_| "only on Windows".to_owned())?;
        Ok(said.split('|').enumerate().flat_map(|(i, l)| {
            let mut x = 0.0;
            l.split(' ').map(|t| {
                let w = Word { text: t.into(), at: [x, i as f32 * 80.0, t.len() as f32 * 10.0, 20.0] };
                x += t.len() as f32 * 10.0 + 8.0;
                w
            }).collect::<Vec<_>>()
        }).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn closer_keeps_the_middle() {
        // One white dot in the middle of a small picture.
        let (w, h) = (16, 12);
        let mut p = vec![0u8; w * h * 4];
        p[(6 * w + 8) * 4..][..4].fill(255);
        let (q, nw, nh) = closer(&p, w, h);
        assert_eq!(q.len(), nw * nh * 4);
        assert_eq!(q[((6 - 3) * 2 * nw + (8 - 4) * 2) * 4], 255);
    }

    #[test]
    fn a_dropped_ear_stops() {
        let ear = Ear::new(&eframe::egui::Context::default());
        std::thread::sleep(std::time::Duration::from_millis(300));
        // Without a sound device it says so. It must not fall over.
        println!("ear: {:?}", ear.heard());
        let left = ear.stop.clone();
        drop(ear);
        assert!(left.load(Ordering::Relaxed));
    }

    /// Writes a board, lets Windows read it, and looks for the objectives.
    #[cfg(windows)]
    #[test]
    fn windows_reads_a_board() {
        use crate::gear::{Board, Objective};
        use windows::core::HSTRING;
        use windows::Win32::Foundation::{COLORREF, RECT};
        use windows::Win32::Graphics::Gdi::*;
        let side = ["Get a ghost to blow out a Firelight", "Get a photo of the ghost", "Get a video of the ghost", "Detect a ghost with a Motion Sensor", "Have a member of your team witness a ghost event"];
        let board = Board { side: side.iter().enumerate().map(|(i, t)| Objective { kind: i as i32, text: (*t).into(), level: 0, reward: 0 }).collect(), ..Default::default() };
        for (font, size) in [("Segoe UI", 26), ("Segoe Print", 26), ("Comic Sans MS", 24), ("Ink Free", 30)] {
            let (w, h) = (1280i32, 720i32);
            let mut p = vec![0u8; (w * h * 4) as usize];
            unsafe {
                let dc = CreateCompatibleDC(None);
                let mut head = BITMAPINFO::default();
                head.bmiHeader = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..Default::default() };
                let mut bits = std::ptr::null_mut();
                let map = CreateDIBSection(Some(dc), &head, DIB_RGB_COLORS, &mut bits, None, 0).unwrap();
                SelectObject(dc, map.into());
                FillRect(dc, &RECT { left: 0, top: 0, right: w, bottom: h }, HBRUSH(GetStockObject(WHITE_BRUSH).0));
                let f = CreateFontW(size, 0, 0, 0, 400, 0, 0, 0, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, CLEARTYPE_QUALITY, 0, &HSTRING::from(font));
                SelectObject(dc, f.into());
                SetTextColor(dc, COLORREF(0x202020));
                for (i, x, y) in [(0, 120, 200), (1, 120, 300), (4, 120, 400)] {
                    let line: Vec<u16> = side[i].encode_utf16().collect();
                    let _ = TextOutW(dc, x, y, &line);
                }
                let _ = GdiFlush();
                std::ptr::copy_nonoverlapping(bits as *const u8, p.as_mut_ptr(), p.len());
                let _ = DeleteDC(dc);
            }
            match sys::words(&p, w as usize, h as usize) {
                Ok(words) => {
                    let read = words.iter().map(|w| w.text.as_str()).collect::<Vec<_>>().join(" ");
                    let mut got = crate::read::objectives(&words, &board);
                    got.sort();
                    println!("board in {font}: {got:?} from {read}");
                    if font == "Segoe UI" {
                        assert_eq!(got, [0, 1, 4]);
                    }
                }
                Err(e) => println!("board in {font}: {e}"),
            }
        }
        println!("screen: {:?}", screen().map(|w| w.len()));
    }
}
