use crate::game::{self, Evidence, Game};
use crate::rules::{self, Mark};
use crate::sound::Sound;
use crate::collect::CollectTab;
use crate::speech::SpeechTab;
use crate::tabs::{GuideTab, MapTab, MediaTab, RollTab};
use eframe::egui::{self, Align2, Color32, FontId, Key, RichText, Ui, Vec2};
use global_hotkey::hotkey::{Code, HotKey, Modifiers};
use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver};
use std::time::{Duration, Instant};

const DEFAULT_DIR: &str = r"D:\SteamLibrary\steamapps\common\Phasmophobia";
const GREEN: Color32 = Color32::from_rgb(120, 200, 130);
const AMBER: Color32 = Color32::from_rgb(230, 180, 90);
const RED: Color32 = Color32::from_rgb(225, 110, 100);
/// Taps further apart than this start a new count.
const TAP_GAP: Duration = Duration::from_secs(2);

type Loaded = Result<Game, String>;

enum State {
    Loading(Receiver<Loaded>),
    Failed(String),
    Ready(Game),
}

#[derive(Clone, Copy, PartialEq)]
enum Action {
    Start,
    Smudge,
    Hunt,
    CursedHunt,
    Cooldown,
    Tap,
    Reset,
}

#[derive(Clone, Copy, PartialEq)]
enum Tab {
    Ghosts,
    Map,
    Media,
    Roll,
    Speech,
    Collect,
    Guide,
}

/// Everything is in reach of a left hand on WASD. These work while the game has focus, so they avoid what the game
/// itself uses by default: WASD, Q E F G T C X V B J H, 1 to 4, Shift and Space.
const KEYS: [(Action, bool, Code, &str); 7] = [
    (Action::Hunt, false, Code::F1, "F1"),
    (Action::Cooldown, false, Code::F2, "F2"),
    (Action::Smudge, false, Code::F3, "F3"),
    (Action::Tap, false, Code::F4, "F4"),
    (Action::CursedHunt, true, Code::F1, "Ctrl+F1"),
    (Action::Start, true, Code::F2, "Ctrl+F2"),
    (Action::Reset, true, Code::F3, "Ctrl+F3"),
];

/// One key for each evidence, in this window. With Ctrl+Alt also in the game. Q, E and the numbers only touch the
/// inventory there. X would open the game's text box, so it is not used.
const EVIDENCE_KEYS: [(Code, Key, &str); 7] = [
    (Code::Digit1, Key::Num1, "1"), (Code::Digit2, Key::Num2, "2"), (Code::Digit3, Key::Num3, "3"), (Code::KeyQ, Key::Q, "Q"),
    (Code::KeyE, Key::E, "E"), (Code::KeyZ, Key::Z, "Z"), (Code::Backquote, Key::Backtick, "`"),
];

enum Pressed {
    Do(Action),
    Evidence(usize),
}

/// All keys that work in the game. Without Ctrl they also work while Shift is held to run.
fn hotkeys() -> Vec<(HotKey, Pressed)> {
    let mut out = Vec::new();
    for (action, ctrl, code, _) in KEYS {
        if ctrl {
            out.push((HotKey::new(Some(Modifiers::CONTROL), code), Pressed::Do(action)));
        } else {
            out.push((HotKey::new(None, code), Pressed::Do(action)));
            out.push((HotKey::new(Some(Modifiers::SHIFT), code), Pressed::Do(action)));
        }
    }
    for (i, k) in EVIDENCE_KEYS.iter().enumerate() {
        out.push((HotKey::new(Some(Modifiers::CONTROL | Modifiers::ALT), k.0), Pressed::Evidence(i)));
    }
    out
}

const TABS: [(Tab, &str); 7] = [(Tab::Ghosts, "Ghosts"), (Tab::Map, "Map"), (Tab::Media, "Media money"), (Tab::Roll, "Random"), (Tab::Speech, "Speech"), (Tab::Collect, "Collection"), (Tab::Guide, "Team guide")];

const HELP: [(&str, &[(&str, &str)]); 5] = [
    ("Anywhere, also while you play", &[
        ("F1 / Ctrl+F1", "hunt / cursed hunt start"),
        ("F2", "hunt end"),
        ("F3", "smudged"),
        ("F4", "tap a footstep"),
        ("Ctrl+F2", "setup start"),
        ("Ctrl+F3", "reset all"),
        ("Ctrl+Alt + 1 2 3 Q E Z `", "evidence: found, no, clear"),
    ]),
    ("In this window", &[
        ("1 2 3 Q E Z `", "evidence, in the order of the list"),
        ("Shift + the same", "evidence: no"),
        ("Tab / Shift+Tab", "next / previous tab"),
        ("Ctrl+A / Ctrl+D", "previous / next map"),
        ("Ctrl+S / Ctrl+W", "easier / harder difficulty"),
        ("A", "undo, also after a reset"),
        ("X", "search names and abilities"),
        ("C", "small window on top"),
        ("Esc", "clear the search, open or close this"),
        ("Ctrl + / Ctrl -", "bigger / smaller text"),
    ]),
    ("Ghosts tab", &[("W / S", "pick a ghost"), ("D", "rule out the picked ghost")]),
    ("Map tab", &[("W / S", "floor up / down"), ("A / D", "what to place"), ("Shift+A / Shift+D", "tier, then on the floor")]),
    ("Speech tab", &[("W / S", "pick a line"), ("F", "microphone on / off"), ("R", "hear it")]),
];

#[derive(Clone, Copy, PartialEq)]
enum Sort {
    Name,
    Speed,
    Hunt,
}

/// What undo brings back.
#[derive(Clone, PartialEq)]
struct Snapshot {
    marks: [Mark; 7],
    excluded: Vec<i32>,
    hunt_sanity: Option<i32>,
}

/// Short name and colour of an evidence, for the list.
fn chip(e: Evidence) -> (&'static str, Color32) {
    match e {
        Evidence::Emf => ("EMF", Color32::from_rgb(235, 110, 100)),
        Evidence::SpiritBox => ("Box", Color32::from_rgb(240, 165, 80)),
        Evidence::Ultraviolet => ("UV", Color32::from_rgb(190, 135, 240)),
        Evidence::Orb => ("Orb", Color32::from_rgb(235, 215, 110)),
        Evidence::Writing => ("Book", Color32::from_rgb(110, 165, 245)),
        Evidence::Freezing => ("Cold", Color32::from_rgb(120, 215, 235)),
        Evidence::Dots => ("DOTS", Color32::from_rgb(120, 210, 130)),
    }
}

fn next_mark(m: Mark) -> Mark {
    match m {
        Mark::Unknown => Mark::Found,
        Mark::Found => Mark::RuledOut,
        Mark::RuledOut => Mark::Unknown,
    }
}

fn capital(s: &str) -> String {
    let mut c = s.chars();
    c.next().map_or_else(String::new, |f| f.to_uppercase().chain(c).collect())
}

fn speed_text(ghost: i32, factor: f32) -> String {
    let s = rules::speed(ghost);
    let (a, b) = (s.min * factor, s.max * factor);
    if a == b { format!("{a:.2}") } else { format!("{a:.2} to {b:.2}") }
}

fn hunt_text(ghost: i32) -> String {
    let h = rules::hunt(ghost);
    if h.min == h.max { format!("{}%", h.max) } else { format!("{} to {}%", h.min, h.max) }
}

fn key(action: Action) -> &'static str {
    KEYS.iter().find(|k| k.0 == action).map_or("", |k| k.3)
}

pub struct App {
    dir: String,
    state: State,
    /// Kept alive so the hotkeys stay registered.
    _hotkeys: Option<GlobalHotKeyManager>,
    hotkeys_ok: bool,
    difficulty: usize,
    map: usize,
    blood_moon: bool,
    cursed: bool,
    marks: [Mark; 7],
    hunt_sanity: Option<i32>,
    selected: Option<i32>,
    /// Ghosts the user ruled out by hand.
    excluded: Vec<i32>,
    search: String,
    focus_search: bool,
    sort: Sort,
    help: bool,
    /// Tabs to move by, from the Tab key.
    turn_tab: isize,
    undo: Vec<Snapshot>,
    /// The state undo compares against, one per frame.
    last: Snapshot,
    ghost_name: String,
    alone: bool,
    start: Option<Instant>,
    smudge: Option<Instant>,
    hunt: Option<Instant>,
    cooldown: Option<Instant>,
    taps: Vec<Instant>,
    /// Steps per minute of a 1.7 m/s ghost, measured by the user.
    step_base: Option<f32>,
    /// Speed of the played footsteps, in m/s.
    play_speed: f32,
    playing: bool,
    compact: bool,
    tab: Tab,
    map_tab: MapTab,
    media: MediaTab,
    roll: RollTab,
    speech: SpeechTab,
    collect: CollectTab,
    guide: GuideTab,
    sound: Sound,
    muted: bool,
    /// When the sounds were last checked against the timers.
    checked: Instant,
}

fn start_load(dir: &str, ctx: &egui::Context) -> State {
    let (tx, rx) = channel();
    let (dir, ctx) = (PathBuf::from(dir), ctx.clone());
    std::thread::spawn(move || {
        let _ = tx.send(game::load(&dir).map_err(|e| e.to_string()));
        ctx.request_repaint();
    });
    State::Loading(rx)
}

/// The built-in font has no phonetic letters, so the system's own font fills in.
fn fallback_font(ctx: &egui::Context) {
    let found = ["C:\\Windows\\Fonts\\segoeui.ttf", "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf"].iter().find_map(|p| std::fs::read(p).ok());
    let Some(raw) = found else { return };
    let mut fonts = egui::FontDefinitions::default();
    fonts.font_data.insert("system".into(), std::sync::Arc::new(egui::FontData::from_owned(raw)));
    for family in fonts.families.values_mut() {
        family.push("system".into());
    }
    ctx.set_fonts(fonts);
}

impl App {
    pub fn new(cc: &eframe::CreationContext) -> Self {
        fallback_font(&cc.egui_ctx);
        cc.egui_ctx.set_theme(egui::Theme::Dark);
        let get = |k| cc.storage.and_then(|s| s.get_string(k));
        let dir = std::env::args().nth(1).or_else(|| get("dir")).unwrap_or_else(|| DEFAULT_DIR.into());
        let manager = GlobalHotKeyManager::new().ok();
        let hotkeys_ok = manager.as_ref().is_some_and(|m| {
            // Both are tried in full, so one taken key does not disable the rest.
            hotkeys().iter().filter(|k| m.register(k.0).is_err()).count() == 0
        });
        // Wake the window up even while the game has focus.
        let ctx = cc.egui_ctx.clone();
        let (tx, rx) = channel();
        GlobalHotKeyEvent::set_event_handler(Some(move |e: GlobalHotKeyEvent| {
            let _ = tx.send(e);
            ctx.request_repaint();
        }));
        HOTKEYS.with(|h| *h.borrow_mut() = Some(rx));
        Self {
            state: start_load(&dir, &cc.egui_ctx),
            dir,
            _hotkeys: manager,
            hotkeys_ok,
            difficulty: get("difficulty").and_then(|s| s.parse().ok()).unwrap_or(0),
            map: get("map").and_then(|s| s.parse().ok()).unwrap_or(0),
            blood_moon: false,
            cursed: false,
            marks: Default::default(),
            hunt_sanity: None,
            selected: None,
            excluded: Vec::new(),
            search: String::new(),
            focus_search: false,
            sort: Sort::Name,
            help: false,
            turn_tab: 0,
            undo: Vec::new(),
            last: Snapshot { marks: Default::default(), excluded: Vec::new(), hunt_sanity: None },
            ghost_name: String::new(),
            alone: false,
            start: None,
            smudge: None,
            hunt: None,
            cooldown: None,
            taps: Vec::new(),
            step_base: get("step_base").and_then(|s| s.parse().ok()),
            play_speed: rules::BASE_SPEED,
            playing: false,
            compact: false,
            tab: Tab::Ghosts,
            map_tab: MapTab::default(),
            media: MediaTab::default(),
            roll: RollTab::default(),
            speech: SpeechTab::load(get("microphone").unwrap_or_default(), &get("lines").unwrap_or_default()),
            collect: CollectTab::load(&get("collected").unwrap_or_default()),
            guide: GuideTab::default(),
            sound: Sound::new(),
            muted: get("muted").is_some_and(|s| s == "true"),
            checked: Instant::now(),
        }
    }

    fn act(&mut self, action: Action) {
        let now = Instant::now();
        match action {
            Action::Smudge => self.smudge = Some(now),
            Action::Start => self.start = Some(now),
            Action::Hunt | Action::CursedHunt => {
                self.cursed = action == Action::CursedHunt;
                self.hunt = Some(now);
                self.cooldown = None;
            }
            Action::Cooldown => {
                self.cooldown = Some(now);
                self.hunt = None;
            }
            Action::Tap => {
                if self.taps.last().is_some_and(|t| now - *t > TAP_GAP) {
                    self.taps.clear();
                }
                self.taps.push(now);
                if self.taps.len() > 12 {
                    self.taps.remove(0);
                }
            }
            Action::Reset => {
                self.marks = Default::default();
                self.hunt_sanity = None;
                self.selected = None;
                self.excluded.clear();
                self.ghost_name.clear();
                self.alone = false;
                self.start = None;
                self.media.clear();
                (self.smudge, self.hunt, self.cooldown) = (None, None, None);
                self.taps.clear();
                (self.blood_moon, self.cursed) = (false, false);
            }
        }
    }

    fn poll(&mut self) {
        let pressed: Vec<_> = HOTKEYS.with(|h| h.borrow().as_ref().map(|r| r.try_iter().collect()).unwrap_or_default());
        for e in pressed {
            if e.state == HotKeyState::Pressed {
                match hotkeys().into_iter().find(|k| k.0.id() == e.id).map(|k| k.1) {
                    Some(Pressed::Do(a)) => self.act(a),
                    Some(Pressed::Evidence(i)) => self.marks[i] = next_mark(self.marks[i]),
                    None => {}
                }
            }
        }
        if let State::Loading(rx) = &self.state {
            if let Ok(done) = rx.try_recv() {
                self.state = match done {
                    Ok(g) => {
                        self.difficulty = self.difficulty.min(g.difficulties.len() - 1);
                        self.map = self.map.min(g.maps.len() - 1);
                        State::Ready(g)
                    }
                    Err(e) => State::Failed(e),
                };
            }
        }
    }

    fn snapshot(&self) -> Snapshot {
        Snapshot { marks: self.marks, excluded: self.excluded.clone(), hunt_sanity: self.hunt_sanity }
    }

    /// Notes a change made since the last frame, wherever it came from.
    fn track(&mut self, busy: bool) {
        let now = self.snapshot();
        // A dragged slider counts as one change, once it is let go.
        if now != self.last && !busy {
            self.undo.push(std::mem::replace(&mut self.last, now));
            if self.undo.len() > 100 {
                self.undo.remove(0);
            }
        }
    }

    fn undo(&mut self) {
        if let Some(s) = self.undo.pop() {
            (self.marks, self.excluded, self.hunt_sanity) = (s.marks, s.excluded.clone(), s.hunt_sanity);
            self.last = s;
        }
    }

    fn set_compact(&mut self, ctx: &egui::Context, on: bool) {
        self.compact = on;
        let (level, size) = if on {
            (egui::WindowLevel::AlwaysOnTop, [330.0, 600.0])
        } else {
            (egui::WindowLevel::Normal, crate::WINDOW)
        };
        ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(level));
        ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(size.into()));
    }

    /// Moves the picked ghost up or down the list.
    fn pick(&mut self, g: &Game, by: isize) {
        let ids: Vec<i32> = self.listed(g).iter().map(|x| x.id).collect();
        if ids.is_empty() {
            return;
        }
        let at = ids.iter().position(|id| Some(*id) == self.selected);
        let to = at.map_or(0, |i| (i as isize + by).clamp(0, ids.len() as isize - 1) as usize);
        self.selected = Some(ids[to]);
        self.tab = Tab::Ghosts;
    }

    /// Rules out one ghost and picks the one that takes its place.
    fn rule_out(&mut self, g: &Game, id: i32) {
        let ids: Vec<i32> = self.listed(g).iter().map(|x| x.id).collect();
        if let Some(i) = ids.iter().position(|x| *x == id) {
            self.selected = ids.get(i + 1).or_else(|| i.checked_sub(1).and_then(|i| ids.get(i))).copied();
            self.excluded.push(id);
        }
    }

    /// Keys that only work while this window has focus.
    fn shortcuts(&mut self, ctx: &egui::Context, g: &Game) {
        let typing = ctx.text_edit_focused();
        if self.tab == Tab::Collect && ctx.input(|i| i.key_pressed(Key::Escape)) && self.collect.close() {
            return;
        }
        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            // The box lets go of the focus by itself.
            if self.search.is_empty() && !typing {
                self.help = !self.help;
            }
            self.search.clear();
        }
        let by = std::mem::take(&mut self.turn_tab);
        if typing {
            return;
        }
        if by != 0 {
            let at = TABS.iter().position(|t| t.0 == self.tab).unwrap_or(0) as isize;
            self.tab = TABS[(at + by).rem_euclid(TABS.len() as isize) as usize].0;
        }
        let on_map = self.tab == Tab::Map && !self.compact;
        let events = ctx.input(|i| i.events.clone());
        for e in events {
            let egui::Event::Key { key, physical_key, pressed: true, modifiers, repeat, .. } = e else { continue };
            // Shift+1 types "!", so the physical key decides.
            let key = physical_key.unwrap_or(key);
            // With Alt these are the keys for in the game.
            if modifiers.alt {
                continue;
            }
            if modifiers.ctrl || modifiers.command {
                let maps = g.maps.len();
                match key {
                    Key::A => self.map = (self.map + maps - 1) % maps,
                    Key::D => self.map = (self.map + 1) % maps,
                    Key::S => self.difficulty = self.difficulty.saturating_sub(1),
                    Key::W => self.difficulty = (self.difficulty + 1).min(g.difficulties.len() - 1),
                    Key::Z => self.undo(),
                    _ => {}
                }
                continue;
            }
            if let Some(i) = EVIDENCE_KEYS.iter().position(|k| k.1 == key) {
                if !repeat {
                    self.marks[i] = match (modifiers.shift, self.marks[i]) {
                        (true, Mark::RuledOut) => Mark::Unknown,
                        (true, _) => Mark::RuledOut,
                        (false, m) => next_mark(m),
                    };
                }
                continue;
            }
            match key {
                Key::W | Key::ArrowUp if on_map => self.map_tab.floor(1),
                Key::S | Key::ArrowDown if on_map => self.map_tab.floor(-1),
                Key::A | Key::D if on_map => {
                    let by = if key == Key::D { 1 } else { -1 };
                    if modifiers.shift { self.map_tab.tier(by) } else { self.map_tab.spot(by) }
                }
                // That tab reads these itself.
                Key::W | Key::S if self.tab == Tab::Speech && !self.compact => {}
                Key::W | Key::ArrowUp => self.pick(g, -1),
                Key::S | Key::ArrowDown => self.pick(g, 1),
                Key::D if self.tab == Tab::Ghosts && !self.compact => {
                    if let Some(id) = self.selected {
                        self.rule_out(g, id);
                    }
                }
                Key::A => self.undo(),
                Key::X => {
                    self.tab = Tab::Ghosts;
                    self.focus_search = true;
                }
                Key::C if !repeat => self.set_compact(ctx, !self.compact),
                _ => {}
            }
        }
    }

    fn help_window(&mut self, ctx: &egui::Context) {
        let mut open = self.help;
        egui::Window::new("Shortcuts").open(&mut open).collapsible(false).resizable(false)
            .anchor(Align2::CENTER_CENTER, Vec2::ZERO).show(ctx, |ui| {
                for (title, keys) in HELP {
                    ui.strong(title);
                    egui::Grid::new(title).num_columns(2).spacing([24.0, 4.0]).show(ui, |ui| {
                        for (k, what) in keys {
                            ui.label(RichText::new(*k).monospace().color(AMBER));
                            ui.label(*what);
                            ui.end_row();
                        }
                    });
                    ui.add_space(8.0);
                }
            });
        self.help = open;
    }

    fn bpm(&self) -> Option<f32> {
        let n = self.taps.len();
        (n >= 4).then(|| 60.0 * (n - 1) as f32 / (self.taps[n - 1] - self.taps[0]).as_secs_f32())
    }

    /// Every timer with its steps: seconds since the start, and what they mean.
    fn timer_steps(&self, g: &Game) -> [(&'static str, Option<Instant>, Vec<(f32, &'static str)>); 4] {
        let d = &g.difficulties[self.difficulty];
        let length = rules::hunt_length(g.maps[self.map].size, d.hunt_length) + if self.cursed { rules::CURSED_EXTRA } else { 0.0 };
        let grace = if self.cursed { 0.0 } else { d.grace as f32 };
        let mut hunt = vec![(grace, "grace period"), (grace + length, "until the hunt ends")];
        hunt.retain(|s| s.0 > 0.0);
        let mut setup = vec![(d.setup as f32, "of setup left")];
        setup.retain(|s| s.0 > 0.0);
        [
            ("Setup", self.start, setup),
            ("Smudge", self.smudge, vec![(60.0, "until a Demon can hunt"), (90.0, "until others can hunt"), (180.0, "until a Spirit can hunt")]),
            ("Hunt", self.hunt, hunt),
            ("Cooldown", self.cooldown, vec![(20.0, "until a Demon can hunt"), (25.0, "until others can hunt")]),
        ]
    }

    /// Beeps when a timer passed one of its steps since the last call.
    fn alerts(&mut self, g: &Game) {
        let now = Instant::now();
        let passed = self.timer_steps(g).iter().any(|(_, started, steps)| {
            started.is_some_and(|t| steps.iter().any(|s| {
                let at = t + Duration::from_secs_f32(s.0);
                self.checked < at && at <= now
            }))
        });
        self.checked = now;
        if passed && !self.muted {
            self.sound.alert();
        }
    }

    fn timers(&mut self, ui: &mut Ui, g: &Game) {
        ui.horizontal_wrapped(|ui| {
            for (a, name) in [
                (Action::Start, "Setup start"), (Action::Smudge, "Smudged"), (Action::Hunt, "Hunt start"),
                (Action::CursedHunt, "Cursed hunt"), (Action::Cooldown, "Hunt end"),
            ] {
                if ui.button(format!("{name} ({})", key(a))).clicked() {
                    self.act(a);
                }
            }
        });
        for (label, started, steps) in self.timer_steps(g) {
            ui.horizontal(|ui| {
                ui.add_sized([70.0, 24.0], egui::Label::new(label));
                let Some(t) = started.map(|t| t.elapsed().as_secs_f32()) else {
                    ui.label(RichText::new("--").monospace().size(20.0).weak());
                    return;
                };
                // Count down to the next step, then up once all have passed.
                match steps.iter().find(|s| t < s.0) {
                    Some((end, what)) => {
                        ui.label(RichText::new(format!("{:5.1}", end - t)).monospace().size(20.0).color(AMBER));
                        ui.label(*what);
                    }
                    None => {
                        ui.label(RichText::new(format!("{t:5.0}")).monospace().size(20.0).color(GREEN));
                        ui.label("since start, all passed");
                    }
                }
            });
        }
        let d = &g.difficulties[self.difficulty];
        let size = g.maps[self.map].size;
        ui.weak(format!("{:.0} s hunt on {} map, {} s grace. Cursed hunts last {:.0} s longer and have no grace.",
            rules::hunt_length(size, d.hunt_length), ["a small", "a medium", "a large"][size.clamp(0, 2) as usize], d.grace, rules::CURSED_EXTRA));
        ui.checkbox(&mut self.muted, "Mute the timer beeps");
    }

    fn evidence(&mut self, ui: &mut Ui, g: &Game) {
        for e in Evidence::ALL {
            let i = e as usize - 1;
            // How many ghosts would be left if this turned up too.
            let left = {
                let mut marks = self.marks;
                marks[i] = Mark::Found;
                self.fitting(g, &marks).len()
            };
            let open = self.marks[i] != Mark::Unknown || left > 0;
            let mark = &mut self.marks[i];
            ui.add_enabled_ui(open, |ui| ui.horizontal(|ui| {
                ui.label(RichText::new(EVIDENCE_KEYS[i].2).monospace().weak());
                if ui.selectable_label(*mark == Mark::Found, RichText::new("found").color(GREEN)).clicked() {
                    *mark = if *mark == Mark::Found { Mark::Unknown } else { Mark::Found };
                }
                if ui.selectable_label(*mark == Mark::RuledOut, RichText::new("no").color(RED)).clicked() {
                    *mark = if *mark == Mark::RuledOut { Mark::Unknown } else { Mark::RuledOut };
                }
                let name = RichText::new(e.name());
                ui.label(match mark {
                    Mark::Found => name.color(GREEN).strong(),
                    Mark::RuledOut => name.weak().strikethrough(),
                    Mark::Unknown => name,
                });
                if *mark == Mark::Unknown && open {
                    ui.weak(format!("{left}")).on_hover_text("Ghosts left if you find this one");
                }
            }));
        }
    }

    fn remaining<'a>(&self, g: &'a Game) -> Vec<&'a game::Ghost> {
        self.fitting(g, &self.marks)
    }

    fn fitting<'a>(&self, g: &'a Game, marks: &[Mark; 7]) -> Vec<&'a game::Ghost> {
        let shown = g.difficulties[self.difficulty].evidence;
        g.ghosts.iter()
            .filter(|x| !self.excluded.contains(&x.id) && rules::possible(x, marks, shown))
            .filter(|x| {
                let h = rules::hunt(x.id);
                self.hunt_sanity.is_none_or(|s| h.unsure || s <= h.max)
            }).collect()
    }

    fn steps(&mut self, ui: &mut Ui, factor: f32) {
        ui.horizontal(|ui| {
            if ui.button(format!("Tap ({})", key(Action::Tap))).clicked() {
                self.act(Action::Tap);
            }
            match self.bpm() {
                Some(b) => ui.label(RichText::new(format!("{b:.0} steps/min")).strong()),
                None => ui.weak("tap at least 4 footsteps"),
            };
        });
        if let Some(b) = self.bpm() {
            if let Some(base) = self.step_base {
                ui.label(format!("about {:.2} m/s", rules::BASE_SPEED * b / base));
            }
            if ui.button(format!("This is a {:.2} m/s ghost", rules::BASE_SPEED * factor))
                .on_hover_text("Calibrates the tool. Use it once, on a normal ghost that does not see you.").clicked() {
                self.step_base = Some(b / factor);
            }
        }
        let Some(base) = self.step_base else {
            ui.weak("Not calibrated yet, so it cannot show m/s or play steps.");
            return;
        };
        let mut changed = false;
        ui.horizontal(|ui| {
            changed |= ui.toggle_value(&mut self.playing, "Play steps at").changed();
            changed |= ui.add(egui::Slider::new(&mut self.play_speed, 0.4..=3.0).step_by(0.05).suffix(" m/s")).changed();
        });
        if changed {
            self.sound.steps(self.playing.then_some(base * self.play_speed / rules::BASE_SPEED));
        }
    }

    fn side(&mut self, ui: &mut Ui, g: &Game) {
        let d = &g.difficulties[self.difficulty];
        egui::ComboBox::from_id_salt("difficulty").width(270.0).selected_text(&d.name).show_ui(ui, |ui| {
            for (i, x) in g.difficulties.iter().enumerate() {
                ui.selectable_value(&mut self.difficulty, i, &x.name);
            }
        });
        egui::ComboBox::from_id_salt("map").width(270.0).selected_text(&g.maps[self.map].name).show_ui(ui, |ui| {
            for (i, x) in g.maps.iter().enumerate() {
                ui.selectable_value(&mut self.map, i, &x.name);
            }
        });
        let d = &g.difficulties[self.difficulty];
        let m = &g.maps[self.map];
        ui.weak(format!("{} evidence, sanity starts at {}, pills +{}", d.evidence, d.start_sanity, d.pill));
        ui.weak(format!("drain x{}, player x{}, ghost x{}, setup {} s", d.drain, d.player_speed, d.ghost_speed, d.setup));
        if m.rooms > 0 {
            ui.weak(format!("{} rooms, {} floors", m.rooms, m.floors));
        }
        ui.checkbox(&mut self.blood_moon, "Blood Moon (ghosts 15% faster)");
        ui.horizontal(|ui| {
            ui.add(egui::TextEdit::singleline(&mut self.ghost_name).hint_text("ghost name").desired_width(120.0));
            ui.checkbox(&mut self.alone, "answers alone");
        });
        ui.separator();
        ui.strong("Evidence");
        self.evidence(ui, g);
        ui.separator();
        ui.strong("Hunt sanity");
        let mut on = self.hunt_sanity.is_some();
        if ui.checkbox(&mut on, "It hunted at average sanity").changed() {
            self.hunt_sanity = on.then_some(50);
        }
        if let Some(s) = &mut self.hunt_sanity {
            ui.add(egui::Slider::new(s, 0..=100).suffix("%"));
            ui.weak("Not for cursed hunts.");
        }
        ui.separator();
        ui.strong("Timers");
        self.timers(ui, g);
        ui.separator();
        ui.strong("Footsteps");
        self.steps(ui, rules::speed_factor(&g.difficulties[self.difficulty], self.blood_moon));
        ui.separator();
        if ui.button(format!("Reset all ({})", key(Action::Reset))).clicked() {
            self.act(Action::Reset);
        }
    }

    /// The remaining ghosts that match the search, in the chosen order.
    fn listed<'a>(&self, g: &'a Game) -> Vec<&'a game::Ghost> {
        let find = self.search.trim().to_lowercase();
        let mut out = self.remaining(g);
        out.retain(|x| x.name.to_lowercase().contains(&find) || rules::abilities(x.id).iter().any(|a| a.to_lowercase().contains(&find)));
        match self.sort {
            Sort::Name => {}
            Sort::Speed => out.sort_by(|a, b| rules::speed(b.id).max.total_cmp(&rules::speed(a.id).max)),
            Sort::Hunt => out.sort_by_key(|x| -rules::hunt(x.id).max),
        }
        out
    }

    fn ghosts(&mut self, ui: &mut Ui, g: &Game) {
        let left = self.remaining(g).len();
        ui.horizontal_wrapped(|ui| {
            ui.heading(format!("{left} of {} ghosts possible", g.ghosts.len()));
            let box_ = ui.add(egui::TextEdit::singleline(&mut self.search).hint_text("search  (X)").desired_width(150.0));
            if std::mem::take(&mut self.focus_search) {
                box_.request_focus();
            }
            // Enter goes back to the list, on the best match.
            if box_.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                self.selected = self.listed(g).first().map(|x| x.id);
            }
            if ui.add_enabled(!self.undo.is_empty(), egui::Button::new("Undo (A)")).clicked() {
                self.undo();
            }
        });
        if !self.excluded.is_empty() {
            ui.horizontal_wrapped(|ui| {
                ui.weak("Ruled out by you, click to bring back:");
                let mut back = None;
                for x in g.ghosts.iter().filter(|x| self.excluded.contains(&x.id)) {
                    if ui.small_button(&x.name).clicked() {
                        back = Some(x.id);
                    }
                }
                self.excluded.retain(|id| Some(*id) != back);
            });
        }
        let list = self.listed(g);
        if list.is_empty() {
            ui.colored_label(AMBER, if left == 0 { "Nothing fits. Check the evidence and the difficulty." } else { "No remaining ghost matches the search." });
            return;
        }
        // The page on the right always shows a ghost.
        let shown = list.iter().find(|x| Some(x.id) == self.selected).unwrap_or(&list[0]);
        self.selected = Some(shown.id);
        ui.add_space(4.0);
        let wide = ui.available_width() > 620.0;
        let height = ui.available_height();
        if wide {
            let half = (ui.available_width() * 0.5).min(520.0);
            ui.horizontal_top(|ui| {
                ui.allocate_ui_with_layout(Vec2::new(half, height), egui::Layout::top_down(egui::Align::Min), |ui| {
                    ui.set_width(half);
                    self.rows(ui, g, &list, height);
                });
                ui.separator();
                ui.vertical(|ui| {
                    egui::ScrollArea::vertical().id_salt("page").auto_shrink(false).show(ui, |ui| self.page(ui, g, shown));
                });
            });
        } else {
            self.rows(ui, g, &list, height * 0.5);
            ui.separator();
            egui::ScrollArea::vertical().id_salt("page").auto_shrink(false).show(ui, |ui| self.page(ui, g, shown));
        }
    }

    fn rows(&mut self, ui: &mut Ui, g: &Game, list: &[&game::Ghost], height: f32) {
        const CHIPS: f32 = 104.0;
        const CHIP: f32 = 42.0;
        const ROW: f32 = 21.0;
        let factor = rules::speed_factor(&g.difficulties[self.difficulty], self.blood_moon);
        let speed_at = CHIPS + 3.0 * CHIP + 8.0;
        let hunt_at = |w: f32| w - 6.0;
        let font = FontId::proportional(14.0);

        let (head, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 20.0), egui::Sense::hover());
        let width = head.width() - 10.0; // room for the scroll bar
        let areas = [(Sort::Name, "Ghost", 0.0, CHIPS), (Sort::Speed, "m/s", speed_at, speed_at + 80.0), (Sort::Hunt, "Hunts at", width - 80.0, width)];
        for (sort, name, from, to) in areas {
            let area = egui::Rect::from_min_max(head.min + Vec2::new(from, 0.0), egui::pos2(head.min.x + to, head.max.y));
            let r = ui.interact(area, ui.scope_id().with(name), egui::Sense::click()).on_hover_text("Click to sort");
            let c = if self.sort == sort { AMBER } else if r.hovered() { ui.visuals().strong_text_color() } else { ui.visuals().weak_text_color() };
            let (at, side) = if sort == Sort::Hunt { (egui::pos2(area.max.x - 6.0, area.center().y), Align2::RIGHT_CENTER) } else { (egui::pos2(area.min.x + 6.0, area.center().y), Align2::LEFT_CENTER) };
            ui.painter().text(at, side, name, FontId::proportional(12.0), c);
            if r.clicked() {
                self.sort = sort;
            }
        }
        let mut out = None;
        egui::ScrollArea::vertical().id_salt("rows").auto_shrink(false).max_height(height - 24.0).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            for (n, x) in list.iter().enumerate() {
                let (row, touch) = ui.allocate_exact_size(Vec2::new(width, ROW), egui::Sense::click());
                let on = self.selected == Some(x.id);
                let v = ui.visuals();
                let back = if on { v.selection.bg_fill } else if touch.hovered() { v.widgets.hovered.weak_bg_fill } else if n % 2 == 1 { v.faint_bg_color } else { Color32::TRANSPARENT };
                let (plain, weak) = (if on { Color32::WHITE } else { v.text_color() }, if on { Color32::WHITE } else { v.weak_text_color() });
                let paint = ui.painter();
                paint.rect_filled(row, 3.0, back);
                let y = row.center().y;
                let at = |dx: f32| egui::pos2(row.min.x + dx, y);
                paint.text(at(6.0), Align2::LEFT_CENTER, &x.name, FontId::proportional(14.5), if on { Color32::WHITE } else { v.strong_text_color() });
                for (i, e) in x.evidence.into_iter().enumerate() {
                    let (name, c) = chip(e);
                    let found = self.marks[e as usize - 1] == Mark::Found;
                    let gone = self.marks[e as usize - 1] == Mark::RuledOut;
                    let area = egui::Rect::from_center_size(at(CHIPS + CHIP * (i as f32 + 0.5)), Vec2::new(CHIP - 4.0, ROW - 5.0));
                    let (fill, ink) = if found { (c, Color32::BLACK) } else if gone { (Color32::from_gray(38), Color32::from_gray(110)) } else { (Color32::from_gray(34), c) };
                    paint.rect_filled(area, 3.0, fill);
                    paint.text(area.center(), Align2::CENTER_CENTER, name, FontId::proportional(11.5), ink);
                }
                paint.text(at(speed_at + 6.0), Align2::LEFT_CENTER, speed_text(x.id, factor), font.clone(), plain);
                paint.text(at(hunt_at(width)), Align2::RIGHT_CENTER, hunt_text(x.id), font.clone(), weak);
                if touch.clicked() {
                    self.selected = Some(x.id);
                }
                if touch.secondary_clicked() {
                    out = Some(x.id);
                }
                if on && ui.input(|i| i.key_pressed(Key::ArrowDown) || i.key_pressed(Key::ArrowUp) || i.key_pressed(Key::W) || i.key_pressed(Key::S)) {
                    touch.scroll_to_me(None);
                }
                touch.on_hover_text(*rules::abilities(x.id).first().unwrap_or(&""));
            }
            ui.add_space(4.0);
            ui.weak("right click a ghost to rule it out");
        });
        if let Some(id) = out {
            self.rule_out(g, id);
        }
    }

    /// Everything about one ghost.
    fn page(&mut self, ui: &mut Ui, g: &Game, x: &game::Ghost) {
        let factor = rules::speed_factor(&g.difficulties[self.difficulty], self.blood_moon);
        let (s, h) = (rules::speed(x.id), rules::hunt(x.id));
        ui.horizontal(|ui| {
            ui.label(RichText::new(&x.name).strong().size(24.0));
            if ui.button("Rule out (D)").clicked() {
                self.rule_out(g, x.id);
            }
        });
        ui.horizontal_wrapped(|ui| {
            for e in x.evidence {
                let c = chip(e).1;
                let name = RichText::new(e.name()).size(15.0);
                ui.label(match self.marks[e as usize - 1] {
                    Mark::Found => name.color(Color32::BLACK).background_color(c),
                    Mark::RuledOut => name.weak().strikethrough(),
                    Mark::Unknown => name.color(c),
                });
            }
            if x.id == rules::id::MIMIC {
                ui.label("+ always Ghost Orb");
            }
        });
        if let Some(e) = rules::guaranteed(x.id) {
            ui.weak(format!("{} is never hidden when the difficulty shows any evidence.", e.name()));
        }
        ui.add_space(6.0);
        egui::Grid::new("facts").num_columns(4).spacing([22.0, 2.0]).show(ui, |ui| {
            for name in ["m/s", "hunts at", "smudge", "between hunts"] {
                ui.weak(name);
            }
            ui.end_row();
            for v in [speed_text(x.id, factor), hunt_text(x.id), format!("{:.0} s", rules::smudge(x.id)), format!("{:.0} s", rules::cooldown(x.id))] {
                ui.label(RichText::new(v).strong().size(17.0));
            }
            ui.end_row();
        });
        ui.add_space(8.0);
        ui.strong("What gives it away");
        for a in rules::abilities(x.id) {
            ui.label(format!("\u{2022} {a}"));
        }
        ui.add_space(8.0);
        ui.strong("Speed");
        if !s.note.is_empty() {
            ui.label(format!("{}{}.", capital(s.note), if factor == 1.0 { "" } else { " (before the difficulty)" }));
        }
        ui.label(if s.sight {
            format!("Speeds up while it sees a player, up to x{}.", rules::SIGHT_MAX)
        } else {
            "Does not speed up from seeing a player.".into()
        });
        if !h.note.is_empty() {
            ui.add_space(8.0);
            ui.strong("Hunt sanity");
            ui.label(format!("{}.", capital(h.note)));
        }
        // Who else fits, and what would tell them apart.
        let others: Vec<_> = self.remaining(g).into_iter().filter(|o| o.id != x.id).collect();
        if !others.is_empty() && others.len() <= 12 {
            ui.add_space(8.0);
            ui.strong("Still in the race");
            for o in others {
                let differ: Vec<_> = o.evidence.iter().filter(|e| !x.evidence.contains(e)).map(|e| e.name()).collect();
                ui.horizontal_wrapped(|ui| {
                    if ui.link(&o.name).clicked() {
                        self.selected = Some(o.id);
                    }
                    ui.weak(if differ.is_empty() { "same evidence".to_owned() } else { format!("would show {}", differ.join(", ")) });
                });
            }
        }
        if !x.text.is_empty() {
            ui.add_space(8.0);
            ui.strong("Journal");
            ui.label(RichText::new(x.text.trim()).italics());
        }
    }

    fn compact_view(&mut self, ui: &mut Ui, g: &Game) {
        self.evidence(ui, g);
        ui.separator();
        self.timers(ui, g);
        ui.separator();
        let left = self.remaining(g);
        ui.strong(format!("{} possible", left.len()));
        ui.label(left.iter().map(|x| x.name.as_str()).collect::<Vec<_>>().join(", "));
    }

    fn top(&mut self, ui: &mut Ui) {
        ui.horizontal_wrapped(|ui| {
            let mut on = self.compact;
            if ui.checkbox(&mut on, "Small window on top (C)").changed() {
                self.set_compact(ui.ctx(), on);
            }
            if ui.button("Shortcuts (Esc)").clicked() {
                self.help = !self.help;
            }
            if !self.hotkeys_ok {
                ui.colored_label(AMBER, "Some hotkeys are taken by another program, the rest work.");
            }
            if let State::Ready(g) = &self.state {
                if g.version == rules::VERSION {
                    if !self.compact {
                        ui.weak(format!("game {}", g.version));
                    }
                } else {
                    ui.colored_label(AMBER, format!("Your game is {}. Speeds, hunt sanity and timers were read from {} and may be out of date.", g.version, rules::VERSION));
                }
            }
        });
    }
}

thread_local! {
    static HOTKEYS: std::cell::RefCell<Option<Receiver<GlobalHotKeyEvent>>> = const { std::cell::RefCell::new(None) };
}

impl eframe::App for App {
    /// Tab switches the tabs here, so it is taken before the window uses it to walk through the buttons.
    fn raw_input_hook(&mut self, ctx: &egui::Context, raw: &mut egui::RawInput) {
        if ctx.text_edit_focused() {
            return;
        }
        raw.events.retain(|e| match e {
            egui::Event::Key { key: Key::Tab, pressed, modifiers, .. } if !modifiers.ctrl && !modifiers.alt => {
                if *pressed {
                    self.turn_tab += if modifiers.shift { -1 } else { 1 };
                }
                false
            }
            _ => true,
        });
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        storage.set_string("dir", self.dir.clone());
        storage.set_string("difficulty", self.difficulty.to_string());
        storage.set_string("map", self.map.to_string());
        storage.set_string("collected", self.collect.saved());
        storage.set_string("microphone", self.speech.wanted.clone());
        storage.set_string("lines", self.speech.lines());
        storage.set_string("muted", self.muted.to_string());
        if let Some(b) = self.step_base {
            storage.set_string("step_base", b.to_string());
        }
    }

    fn ui(&mut self, ui: &mut Ui, _: &mut eframe::Frame) {
        self.poll();
        if self.smudge.or(self.hunt).or(self.cooldown).or(self.start).is_some() {
            ui.ctx().request_repaint_after(Duration::from_millis(100));
        }
        egui::Panel::top("top").show(ui, |ui| self.top(ui));
        if !matches!(self.state, State::Ready(_)) {
            egui::CentralPanel::default().show(ui, |ui| {
                match &self.state {
                    State::Failed(e) => {
                        ui.colored_label(RED, format!("Could not read the game: {e}"));
                        ui.label("Phasmophobia folder:");
                        ui.add(egui::TextEdit::singleline(&mut self.dir).desired_width(f32::INFINITY));
                        if ui.button("Try again").clicked() {
                            self.state = start_load(self.dir.trim().trim_matches('"'), ui.ctx());
                        }
                    }
                    _ => {
                        ui.horizontal(|ui| {
                            ui.spinner();
                            ui.label("Reading your game files...");
                        });
                    }
                }
            });
            return;
        }
        // Taken out so the views can borrow the game while changing the app.
        let State::Ready(g) = std::mem::replace(&mut self.state, State::Failed(String::new())) else { return };
        self.alerts(&g);
        self.shortcuts(ui.ctx(), &g);
        if self.compact || self.tab != Tab::Speech {
            self.speech.leave();
        }
        if self.compact {
            egui::CentralPanel::default().show(ui, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| self.compact_view(ui, &g));
            });
        } else {
            egui::Panel::left("side").default_size(300.0).show(ui, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| self.side(ui, &g));
            });
            egui::CentralPanel::default().show(ui, |ui| {
                ui.horizontal(|ui| {
                    for (tab, name) in TABS {
                        ui.selectable_value(&mut self.tab, tab, RichText::new(name).size(15.0)).on_hover_text("Tab / Shift+Tab");
                    }
                });
                ui.separator();
                match self.tab {
                    Tab::Ghosts => self.ghosts(ui, &g),
                    Tab::Map => self.map_tab.show(ui, &g, &g.maps[self.map]),
                    Tab::Media => self.media.show(ui, &g),
                    Tab::Guide => self.guide.show(ui, &g.maps[self.map], &g.difficulties[self.difficulty], self.blood_moon),
                    Tab::Collect => self.collect.show(ui, &g.items, &g.data),
                    Tab::Speech => self.speech.show(ui, &g.phrases, &g.data),
                    Tab::Roll => {
                        if let Some(m) = self.roll.show(ui, &g) {
                            self.map = m;
                            self.tab = Tab::Map;
                        }
                    }
                }
            });
        }
        self.help_window(ui.ctx());
        self.track(ui.input(|i| i.pointer.any_down()));
        self.state = State::Ready(g);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hotkeys_do_not_clash() {
        let mut ids: Vec<u32> = hotkeys().iter().map(|k| k.0.id()).collect();
        assert_eq!(ids.len(), 18);
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), 18);
    }
}
