use crate::find;
use crate::seek::{self, Go, Seek};
use crate::game::{self, Evidence, Game};
use crate::plain;
use crate::rules::{self, Mark};
use crate::sound::Sound;
use crate::voice::Voices;
use crate::hud::{self, Hud, Look, Mode};
use crate::gear::{self, BoardTab, StoreTab};
use crate::flow;
use crate::photo::{self, Album, Key as Shot};
use crate::collect::CollectTab;
use crate::speech::SpeechTab;
use crate::tabs::{GuideTab, MapTab, MediaTab, RollTab};
use eframe::egui::{self, Align2, Color32, FontId, Key, RichText, Ui, Vec2};
use global_hotkey::hotkey::{Code, HotKey, Modifiers};
use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver};
use std::time::{Duration, Instant};

// if ur name isnt antar this path is just decoration
const DEFAULT_DIR: &str = r"D:\SteamLibrary\steamapps\common\Phasmophobia";
const GREEN: Color32 = Color32::from_rgb(120, 200, 130);
const AMBER: Color32 = Color32::from_rgb(230, 180, 90);
const RED: Color32 = Color32::from_rgb(225, 110, 100);
/// Taps further apart than this start a new count.
// 2 seconds without a tap: either it stopped or u did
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
    Overlay,
    NextGhost,
    RuleOut,
    ReadBoard,
    Minimap,
    NextFloor,
    Journal,
}

#[derive(Clone, Copy, PartialEq)]
enum Tab {
    Ghosts,
    Board,
    Store,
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

/// The overlay's own keys, with Ctrl+Alt like the evidence. Not the F keys: graphics drivers like to take those, and
/// Alt+F4 closes the game.
// alt+f4 is not a feature. ask me how i know
const OVERLAY_KEYS: [(Action, Code); 7] = [(Action::Journal, Code::KeyJ), (Action::ReadBoard, Code::KeyO), (Action::Minimap, Code::KeyM), (Action::NextFloor, Code::KeyN), (Action::Overlay, Code::KeyR), (Action::NextGhost, Code::Digit4), (Action::RuleOut, Code::Digit5)];

enum Pressed {
    Do(Action),
    Evidence(usize),
}

/// All keys that work in the game. Without Ctrl they also work while Shift is held to run.
// left hand: hotkeys. right hand: shaking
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
    for (action, code) in OVERLAY_KEYS {
        out.push((HotKey::new(Some(Modifiers::CONTROL | Modifiers::ALT), code), Pressed::Do(action)));
    }
    out
}

const TABS: [(Tab, &str); 9] = [(Tab::Ghosts, "Ghosts"), (Tab::Board, "Objectives"), (Tab::Map, "Map"), (Tab::Store, "Store"), (Tab::Media, "Media money"), (Tab::Roll, "Random"), (Tab::Speech, "Speech"), (Tab::Collect, "Collection"), (Tab::Guide, "Team guide")];

const HELP: [(&str, &[(&str, &str)]); 6] = [
    ("Anywhere, also while you play", &[
        ("F1 / Ctrl+F1", "hunt / cursed hunt start"),
        ("F2", "hunt end"),
        ("F3", "smudged"),
        ("F4", "tap a footstep"),
        ("Ctrl+F2", "setup start"),
        ("Ctrl+F3", "reset all"),
        ("Ctrl+Alt + 1 2 3 Q E Z `", "evidence: found, no, clear"),
        ("Ctrl+Alt+R", "overlay: full, small, off"),
        ("Ctrl+Alt+4", "overlay: next ghost that is left"),
        ("Ctrl+Alt+5", "rule that ghost out"),
        ("Ctrl+Alt+J", "overlay: journal, every ghost that is left"),
        ("Ctrl+Alt+O", "read the objectives off the board on the screen"),
        ("Ctrl+Alt+M / N", "overlay: map on or off / next floor"),
    ]),
    ("In this window", &[
        ("1 2 3 Q E Z `", "evidence, in the order of the list"),
        ("Shift + the same", "evidence: no"),
        ("Tab / Shift+Tab", "next / previous tab"),
        ("Ctrl+A / Ctrl+D", "previous / next map"),
        ("Ctrl+S / Ctrl+W", "easier / harder difficulty"),
        ("A", "undo, also after a reset"),
        ("Ctrl+F", "search everything. Up, Down and Enter pick"),
        ("X", "search ghosts: name, speed, sanity, evidence, clue"),
        ("C", "small window on top"),
        ("Esc", "clear the search, open or close this"),
        ("Ctrl + / Ctrl -", "bigger / smaller text"),
    ]),
    ("Ghosts tab", &[("W / S", "pick a ghost"), ("D", "rule out the picked ghost, or bring it back")]),
    ("Map tab", &[("W / S", "floor up / down"), ("A / D", "what to place"), ("Shift+A / Shift+D", "tier, then on the floor")]),
    ("Speech tab", &[("W / S", "pick a line"), ("F", "microphone on / off"), ("R", "hear it")]),
    ("Team guide tab", &[("W / S", "previous / next page"), ("A / D", "how many players")]),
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
/// The parts of a ghost's page.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Block {
    Evidence(usize),
    Few,
    Spot,
    More,
    Careful,
    Prints,
    Myths,
    Hunt,
    Zero,
    Others,
    Numbers,
}

impl Block {
    const PAGE: [Self; 9] = [Self::Evidence(0), Self::Evidence(1), Self::Evidence(2), Self::Few, Self::Spot, Self::More, Self::Careful, Self::Prints, Self::Myths];
    /// Goes under the table when there is room.
    const UNDER: [Self; 4] = [Self::Hunt, Self::Zero, Self::Numbers, Self::Others];
}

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

/// Whether measured steps can be this ghost while it does not see anyone. 5% off is as good as tapping gets.
fn speed_fits(ghost: i32, v: f32, factor: f32) -> bool {
    let s = rules::speed(ghost);
    (s.min * factor * 0.95..=s.max * factor * 1.05).contains(&v)
}

fn key(action: Action) -> &'static str {
    KEYS.iter().find(|k| k.0 == action).map_or("", |k| k.3)
}

// one struct to haunt them all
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
    /// The search over everything, in the top bar.
    seek: Seek,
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
    /// Steps a minute, the last that were tapped or heard.
    measured: Option<f32>,
    /// Listens during a hunt.
    ear: Option<crate::sense::Ear>,
    /// The board while it is being read, and a word for the overlay with the time it was said.
    board_read: Option<crate::tabs::Slot<Vec<crate::read::Word>>>,
    note: Option<(String, Instant)>,
    /// The minimap that is shown. Kept, since making it takes longer than comparing it.
    mini: Option<Result<std::sync::Arc<crate::tabs::Mini>, String>>,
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
    voices: Voices,
    album: Album,
    kits: crate::kit::Kits,
    /// The small house to try a ghost in, and whether it shows instead of the drawing.
    house: crate::hunt::Hunt,
    trying: bool,
    /// Running around a counter from this ghost, instead of the two above.
    looping: bool,
    ring: crate::ring::Looper,
    board: BoardTab,
    store: StoreTab,
    /// The player's own level, 0 if not told.
    level: i32,
    muted: bool,
    /// When the sounds were last checked against the timers.
    checked: Instant,
    /// The overlay as the player set it, and what it shows now.
    look: Look,
    /// What is in front, and when that was last looked at.
    front: crate::sense::Front,
    looked: Instant,
    /// Wanted without the game too, to see what it looks like.
    preview: bool,
    /// Whether the overlay is on the screen now.
    showing: bool,
    /// The game had the screen for itself when it was last in front.
    alone_seen: bool,
    journal: bool,
    hud: hud::Shared,
}

/// Stand-in data without a game, to try the windows themselves.
fn sample() -> Game {
    use Evidence::*;
    let ghost = |id, name: &str, evidence| game::Ghost { id, name: name.into(), evidence, text: String::new() };
    Game {
        version: rules::VERSION.into(),
        ghosts: vec![ghost(rules::id::SPIRIT, "Spirit", [Emf, SpiritBox, Writing]), ghost(rules::id::JINN, "Jinn", [Emf, Ultraviolet, Freezing]), ghost(rules::id::REVENANT, "Revenant", [Orb, Writing, Freezing])],
        difficulties: vec![game::Difficulty { name: "Sample".into(), pill: 40, start_sanity: 100, drain: 1.0, player_speed: 1.0, evidence: 3, hunt_length: game::Level::Medium, grace: 3, ghost_speed: 1.0, setup: 120 }],
        maps: vec![game::Map { name: "Sample".into(), size: 0, rooms: 1, floors: 1, restricted: false, level: None }],
        media: Vec::new(), equipment: Vec::new(), phrases: Vec::new(), items: Vec::new(), board: Default::default(), store: Err("sample".into()), hand: None,
        data: PathBuf::new(), scripts: Default::default(),
    }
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
fn set_fonts(ctx: &egui::Context, hand: Option<Vec<u8>>) {
    let mut fonts = egui::FontDefinitions::default();
    let system = ["C:\\Windows\\Fonts\\segoeui.ttf", "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf"].iter().find_map(|p| std::fs::read(p).ok());
    if let Some(raw) = system {
        fonts.font_data.insert("system".into(), std::sync::Arc::new(egui::FontData::from_owned(raw)));
        for family in fonts.families.values_mut() {
            family.push("system".into());
        }
    }
    let mut written = fonts.families[&egui::FontFamily::Proportional].clone();
    if let Some(raw) = hand {
        fonts.font_data.insert(gear::HAND.into(), std::sync::Arc::new(egui::FontData::from_owned(raw)));
        written.insert(0, gear::HAND.into());
    }
    fonts.families.insert(egui::FontFamily::Name(gear::HAND.into()), written);
    ctx.set_fonts(fonts);
}

/// A little more light on the text and more room around things than egui has by default.
fn style(s: &mut egui::Style) {
    s.spacing.button_padding = Vec2::new(9.0, 4.0);
    s.spacing.item_spacing = Vec2::new(8.0, 5.0);
    s.spacing.interact_size.y = 22.0;
    let v = &mut s.visuals;
    v.panel_fill = Color32::from_gray(24);
    v.faint_bg_color = Color32::from_gray(31);
    v.weak_text_color = Some(Color32::from_gray(150));
    v.widgets.noninteractive.fg_stroke.color = Color32::from_gray(200);
    v.widgets.inactive.fg_stroke.color = Color32::from_gray(215);
    v.widgets.noninteractive.bg_stroke.color = Color32::from_gray(52);
    for w in [&mut v.widgets.noninteractive, &mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open] {
        w.corner_radius = 5.into();
    }
}

/// A tick or a cross, drawn because not every font has them.
fn sign(p: &egui::Painter, c: egui::Pos2, yes: bool, colour: Color32) {
    let line = egui::Stroke::new(2.0, colour);
    let go = |a: (f32, f32), b: (f32, f32)| {
        p.line_segment([c + Vec2::new(a.0, a.1), c + Vec2::new(b.0, b.1)], line);
    };
    if yes {
        go((-5.0, 0.0), (-1.5, 4.0));
        go((-1.5, 4.0), (5.5, -4.5));
    } else {
        go((-4.0, -4.0), (4.0, 4.0));
        go((-4.0, 4.0), (4.0, -4.0));
    }
}

/// A key as it looks on a keyboard. Returns its width.
fn keycap(p: &egui::Painter, left: egui::Pos2, text: &str) -> f32 {
    let g = p.layout_no_wrap(text.to_owned(), FontId::proportional(11.0), Color32::from_gray(165));
    let area = egui::Rect::from_min_size(left - Vec2::new(0.0, 8.5), Vec2::new((g.size().x + 9.0).max(18.0), 17.0));
    p.rect(area, 3.0, Color32::from_gray(38), egui::Stroke::new(1.0, Color32::from_gray(66)), egui::StrokeKind::Inside);
    p.galley(area.center() - g.size() / 2.0, g, Color32::WHITE);
    area.width()
}

impl App {
    pub fn new(cc: &eframe::CreationContext) -> Self {
        set_fonts(&cc.egui_ctx, None);
        cc.egui_ctx.set_theme(egui::Theme::Dark);
        cc.egui_ctx.all_styles_mut(style);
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
            state: if dir == "sample" { State::Ready(sample()) } else { start_load(&dir, &cc.egui_ctx) },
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
            seek: Seek::default(),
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
            measured: None,
            ear: None,
            board_read: None,
            note: None,
            mini: None,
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
            voices: Voices::default(),
            album: Album::default(),
            kits: Default::default(),
            house: Default::default(),
            trying: false,
            looping: false,
            ring: Default::default(),
            board: BoardTab::default(),
            store: StoreTab::default(),
            level: get("level").and_then(|s| s.parse().ok()).unwrap_or(0),
            muted: get("muted").is_some_and(|s| s == "true"),
            checked: Instant::now(),
            look: Look::load(&get("overlay2").unwrap_or_default()),
            front: Default::default(),
            looked: Instant::now(),
            preview: false,
            showing: false,
            alone_seen: false,
            journal: false,
            hud: Default::default(),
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
                // A new hunt is a new count.
                self.taps.clear();
                self.measured = None;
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
                let n = self.taps.len();
                if n >= 4 {
                    self.measured = Some(60.0 * (n - 1) as f32 / (self.taps[n - 1] - self.taps[0]).as_secs_f32());
                }
            }
            Action::Overlay => {
                // Without the game the first press shows it.
                self.look.mode = if self.showing || self.look.mode == Mode::Off { self.look.mode.next() } else { Mode::Full };
                self.preview = self.look.mode != Mode::Off;
            }
            Action::Minimap => self.look.map = !self.look.map,
            // It opens the overlay too. Nobody asks for a journal to see nothing.
            Action::Journal => {
                self.journal = !self.journal || !self.showing;
                self.preview = true;
                if self.look.mode == Mode::Off {
                    self.look.mode = Mode::Full;
                }
            }
            Action::NextFloor => self.map_tab.next_floor(),
            // These need the game's data, so poll does them.
            Action::NextGhost | Action::RuleOut | Action::ReadBoard => {}
            Action::Reset => {
                self.marks = Default::default();
                self.hunt_sanity = None;
                self.selected = None;
                self.excluded.clear();
                self.ghost_name.clear();
                self.alone = false;
                self.start = None;
                self.media.clear();
                self.board.clear();
                (self.smudge, self.hunt, self.cooldown) = (None, None, None);
                self.taps.clear();
                (self.measured, self.note) = (None, None);
                (self.blood_moon, self.cursed) = (false, false);
            }
        }
    }

    fn poll(&mut self, ctx: &egui::Context) {
        let pressed: Vec<_> = HOTKEYS.with(|h| h.borrow().as_ref().map(|r| r.try_iter().collect()).unwrap_or_default());
        for e in pressed {
            if e.state == HotKeyState::Pressed {
                match hotkeys().into_iter().find(|k| k.0.id() == e.id).map(|k| k.1) {
                    Some(Pressed::Do(a @ (Action::NextGhost | Action::RuleOut))) => self.with_game(|app, g| app.step_ghost(g, a == Action::RuleOut)),
                    Some(Pressed::Do(Action::ReadBoard)) if self.board_read.is_none() => {
                        self.say("reading the board...");
                        self.board_read = Some(crate::tabs::Slot::start(ctx, crate::sense::screen));
                    }
                    Some(Pressed::Do(a)) => self.act(a),
                    Some(Pressed::Evidence(i)) => self.marks[i] = next_mark(self.marks[i]),
                    None => {}
                }
            }
        }
        if let State::Loading(rx) = &self.state {
            if let Ok(done) = rx.try_recv() {
                if let Some(hand) = done.as_ref().ok().and_then(|g| g.hand.clone()) {
                    set_fonts(ctx, Some(hand));
                }
                self.state = match done {
                    Ok(g) => {
                        self.difficulty = self.difficulty.min(g.difficulties.len() - 1);
                        self.map = self.map.min(g.maps.len() - 1);
                        self.seek.forget();
                        State::Ready(g)
                    }
                    Err(e) => State::Failed(e),
                };
            }
        }
    }

    /// Takes the game out for a moment, so that the app can be changed while reading it.
    fn with_game(&mut self, f: impl FnOnce(&mut Self, &Game)) {
        match std::mem::replace(&mut self.state, State::Failed(String::new())) {
            State::Ready(g) => {
                f(self, &g);
                self.state = State::Ready(g);
            }
            other => self.state = other,
        }
    }

    /// Goes to the next ghost that is left, for the overlay. With `out` the one it leaves is ruled out.
    fn step_ghost(&mut self, g: &Game, out: bool) {
        let left: Vec<i32> = self.remaining(g).iter().map(|x| x.id).collect();
        let at = left.iter().position(|id| Some(*id) == self.selected);
        if out {
            // Only what the overlay shows, never a guess.
            let Some(i) = at else { return };
            self.rule_out(left[i]);
        }
        self.selected = match at {
            _ if left.is_empty() => None,
            None => Some(left[0]),
            Some(_) if out && left.len() == 1 => None,
            Some(i) => Some(left[(i + 1) % left.len()]),
        };
    }

    /// A word in the overlay that goes away by itself.
    fn say(&mut self, what: impl Into<String>) {
        self.note = Some((what.into(), Instant::now()));
    }

    /// Everything that goes on by itself: the ear, the board and the minimap.
    fn senses(&mut self, ctx: &egui::Context, g: &Game) {
        // Only from the start of a hunt until shortly after its end.
        let over = self.timer_steps(g)[2].2.last().map_or(0.0, |s| s.0) + 5.0;
        let hunted = self.look.ear && self.hunt.is_some_and(|t| t.elapsed().as_secs_f32() < over);
        match (hunted, self.ear.is_some()) {
            (true, false) => self.ear = Some(crate::sense::Ear::new(ctx)),
            (false, true) => self.ear = None,
            _ => {}
        }
        if let Some(Ok(Some(b))) = self.ear.as_ref().map(|e| e.heard()) {
            self.measured = Some(b);
        }
        if let Some(done) = self.board_read.as_mut().and_then(|s| s.poll().map(|r| r.as_ref().map(|w| crate::read::objectives(w, &g.board)).map_err(|e| e.clone()))) {
            self.board_read = None;
            match done {
                Ok(found) if found.is_empty() => self.say("no objectives found. Stand close to the board, look straight at it and try again"),
                Ok(found) => {
                    let n = found.len();
                    // What was read before stays when only a part is on the screen now.
                    let old: Vec<(i32, bool)> = if n >= 3 { self.board.picked.iter().filter(|p| found.contains(&p.0)).copied().collect() } else { self.board.picked.clone() };
                    self.board.picked = old;
                    for kind in found {
                        if self.board.picked.len() < 3 && !self.board.picked.iter().any(|p| p.0 == kind) {
                            self.board.picked.push((kind, false));
                        }
                    }
                    self.say(if n == 1 { "read 1 objective".to_owned() } else { format!("read {n} objectives") });
                }
                Err(e) => self.say(e),
            }
        }
        if self.note.as_ref().is_some_and(|n| n.1.elapsed() > Duration::from_secs(6)) {
            self.note = None;
        } else if self.note.is_some() {
            ctx.request_repaint_after(Duration::from_millis(500));
        }
        if self.showing && self.look.map {
            let now = self.map_tab.mini(ctx, g, &g.maps[self.map]).map(std::sync::Arc::new);
            if self.mini.as_ref() != Some(&now) {
                self.mini = Some(now);
            }
        }
    }

    /// What the overlay shows right now.
    fn hud_now(&self, g: &Game) -> Hud {
        let left = self.remaining(g);
        let factor = rules::speed_factor(&g.difficulties[self.difficulty], self.blood_moon);
        let clues = Evidence::ALL.iter().map(|e| {
            let i = *e as usize - 1;
            let mut marks = self.marks;
            marks[i] = Mark::Found;
            let open = self.fitting(g, &marks).iter().any(|x| !self.excluded.contains(&x.id));
            (EVIDENCE_KEYS[i].2, chip(*e).0, chip(*e).1, self.marks[i], open)
        }).collect();
        let timers = self.timer_steps(g).into_iter().filter_map(|(name, started, steps)| {
            let t = started?.elapsed().as_secs_f32();
            let next = steps.iter().find(|s| t < s.0);
            let from = steps.iter().rev().find(|x| x.0 <= t).map_or(0.0, |x| x.0);
            Some(hud::Timer {
                name: match name { "Smudge" => "Incense", "Cooldown" => "Hunt over", n => n },
                seconds: next.map_or(t, |s| (s.0 - t).ceil()) as i32,
                until: next.map(|s| s.1),
                // In steps, for the same reason as whole seconds.
                part: next.map_or(0.0, |s| (((s.0 - t) / (s.0 - from)) * 100.0).ceil() / 100.0),
            })
        }).collect();
        let steps = self.bpm().map(|b| {
            let v = rules::speed_of_steps(b);
            let own = rules::OWN_STEPS.iter().any(|s| (b * s / 60.0 - 1.0).abs() < 0.03);
            (format!("{v:.2} m/s"), left.iter().filter(|x| speed_fits(x.id, v, factor)).map(|x| x.name.clone()).collect(), own)
        });
        let ear = self.ear.as_ref().map(|e| match e.heard() {
            Ok(_) => "listening for its steps, stand still".to_owned(),
            Err(e) => format!("cannot listen: {e}"),
        });
        let tasks = self.board.picked.iter().filter_map(|(k, done)| g.board.side.iter().find(|o| o.kind == *k).map(|o| (o.text.clone(), *done))).collect();
        let note = self.note.as_ref().map(|n| n.0.clone());
        let map = self.mini.clone().filter(|_| self.look.map);
        let picked = left.iter().take(if left.len() <= 3 { 3 } else { 0 }).find(|x| Some(x.id) == self.selected).or(left.first().filter(|_| left.len() == 1)).map(|x| hud::Picked {
            name: x.name.clone(),
            tell: rules::abilities(x.id).first().map_or(String::new(), |a| (*a).to_owned()),
            looping: self.ring.known(x.id, self.map).or_else(|| self.guide.ring.known(x.id, self.map)),
        });
        Hud { look: self.look.clone(), clues, left: left.iter().map(|x| x.name.clone()).collect(), timers, steps, ear, tasks, note, map, picked, journal: self.journal.then(|| self.journal_now(g, factor)) }
    }

    fn journal_now(&self, g: &Game, factor: f32) -> hud::Journal {
        let left = self.remaining(g);
        let span = |a: f32, b: f32| if a == b { format!("{a:.2}") } else { format!("{a:.1}-{b:.1}") };
        let ghosts = left.iter().map(|x| {
            let (s, h) = (rules::speed(x.id), rules::hunt(x.id));
            hud::Entry {
                name: x.name.clone(),
                clues: x.evidence.iter().map(|e| (chip(*e).0, chip(*e).1, self.marks[*e as usize - 1] == Mark::Found)).collect(),
                speed: span(s.min * factor, s.max * factor),
                hunts: if h.min == h.max { format!("{}%", h.max) } else { format!("{}-{}%", h.min, h.max) },
                picked: Some(x.id) == self.selected,
            }
        }).collect();
        // The best clue is the one whose worse outcome leaves the fewest.
        let with = |e: Evidence, m: Mark| {
            let mut marks = self.marks;
            marks[e as usize - 1] = m;
            self.fitting(g, &marks).iter().filter(|x| !self.excluded.contains(&x.id)).count()
        };
        let next = Evidence::ALL.iter().filter(|e| self.marks[**e as usize - 1] == Mark::Unknown)
            .map(|e| (*e, with(*e, Mark::Found), with(*e, Mark::RuledOut)))
            .filter(|n| n.1 > 0 && n.1.max(n.2) < left.len()).min_by_key(|n| n.1.max(n.2))
            .map(|(e, a, b)| (e.name(), chip(e).1, a, b));
        let tells = self.selected.filter(|id| left.iter().any(|x| x.id == *id)).map_or(Vec::new(), |id| rules::abilities(id).iter().map(|a| (*a).to_owned()).collect());
        hud::Journal { ghosts, next, tells }
    }

    /// Tells the overlay when something changed. It is only drawn again then, so it costs the game next to nothing.
    fn update_hud(&mut self, ctx: &egui::Context) {
        let now = match &self.state {
            State::Ready(g) if self.showing => self.hud_now(g),
            _ => return,
        };
        if let Ok(mut old) = self.hud.lock() {
            if *old != now {
                *old = now;
                ctx.request_repaint_of(hud::id());
            }
        }
    }

    fn overlay_menu(&mut self, ui: &mut Ui) {
        let mut on = if self.front == crate::sense::Front::NoGame { self.showing } else { self.look.mode != Mode::Off };
        if ui.toggle_value(&mut on, "Overlay").on_hover_text("Comes up by itself over the game. Click to see it now").clicked() {
            self.look.mode = if on { Mode::Full } else { Mode::Off };
            self.preview = on;
        }
        let menu = egui::containers::menu::MenuConfig::new().close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside);
        egui::containers::menu::MenuButton::new("Overlay settings").config(menu).ui(ui, |ui| {
            ui.set_width(270.0);
            egui::Grid::new("overlay corner").num_columns(2).show(ui, |ui| {
                for (i, name) in hud::CORNERS.iter().enumerate() {
                    ui.selectable_value(&mut self.look.corner, i, *name);
                    if i % 2 == 1 {
                        ui.end_row();
                    }
                }
            });
            ui.horizontal(|ui| {
                ui.label("dark");
                ui.add(egui::Slider::new(&mut self.look.dark, 0.0..=1.0).show_value(false));
            });
            ui.checkbox(&mut self.look.map, "minimap (Ctrl+Alt+M, floors with N)").on_hover_text("The map you picked in phasmo. It cannot show where you or the ghost are");
            ui.checkbox(&mut self.look.ear, "count footsteps in a hunt").on_hover_text("Listens to what your computer plays while the hunt timer runs. Nothing is saved");
            ui.checkbox(&mut self.look.keys, "show the keys");
            ui.separator();
            ui.weak("Clicks go through it, so use the keys. It only knows what you mark, it never looks into the game.");
        });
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

    /// Strikes a ghost through, or brings it back. It keeps its place in the list.
    // u are dead to me (reversible)
    fn rule_out(&mut self, id: i32) {
        match self.excluded.iter().position(|x| *x == id) {
            Some(i) => { self.excluded.remove(i); }
            None => self.excluded.push(id),
        }
    }

    /// The same for the picked ghost. Then it goes on to the next one that is left.
    fn rule_out_picked(&mut self, g: &Game, id: i32) {
        self.rule_out(id);
        if self.excluded.contains(&id) {
            let ids: Vec<i32> = self.listed(g).iter().map(|x| x.id).collect();
            let at = ids.iter().position(|x| *x == id).unwrap_or(0);
            let left = |x: &&i32| !self.excluded.contains(x);
            self.selected = ids[at..].iter().find(left).or_else(|| ids[..at].iter().rfind(left)).copied().or(self.selected);
        }
    }

    /// Keys that only work while this window has focus.
    fn shortcuts(&mut self, ctx: &egui::Context, g: &Game) {
        let typing = ctx.text_edit_focused();
        if self.tab == Tab::Collect && ctx.input(|i| i.key_pressed(Key::Escape)) && self.collect.close() {
            return;
        }
        if ctx.input(|i| i.key_pressed(Key::Escape)) && self.seek.close() {
            return;
        }
        if !self.compact && ctx.input(|i| i.modifiers.command && !i.modifiers.alt && i.key_pressed(Key::F)) {
            self.seek.ask(None);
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
        let on_guide = self.tab == Tab::Guide && !self.compact;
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
                Key::W | Key::ArrowUp if on_guide => self.guide.go(-1),
                Key::S | Key::ArrowDown if on_guide => self.guide.go(1),
                Key::A | Key::D if on_guide => self.guide.size(if key == Key::D { 1 } else { -1 }),
                // That tab reads these itself.
                Key::W | Key::S if self.tab == Tab::Speech && !self.compact => {}
                Key::W | Key::ArrowUp => self.pick(g, -1),
                Key::S | Key::ArrowDown => self.pick(g, 1),
                Key::D if self.tab == Tab::Ghosts && !self.compact => {
                    if let Some(id) = self.selected {
                        self.rule_out_picked(g, id);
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

    /// Opens what a search found.
    fn go(&mut self, ctx: &egui::Context, g: &Game, to: Go) {
        match to {
            Go::Ghost(id) => {
                self.tab = Tab::Ghosts;
                self.selected = Some(id);
                // The tab itself says why a ghost that is out is not in the list.
                let here = self.fitting(g, &self.marks).iter().any(|x| x.id == id);
                self.search = g.ghosts.iter().find(|x| x.id == id && !here).map_or(String::new(), |x| x.name.clone());
            }
            Go::Evidence(e) => {
                self.tab = Tab::Ghosts;
                self.search = e.name().to_owned();
            }
            Go::Item(n) => {
                self.tab = Tab::Store;
                self.store.jump(n);
            }
            Go::Objective => self.tab = Tab::Board,
            Go::Map(n) => (self.tab, self.map) = (Tab::Map, n),
            Go::Difficulty(n) => self.difficulty = n,
            Go::Guide(page, team, line) => {
                self.tab = Tab::Guide;
                self.guide.jump(page, team);
                seek::point(ctx, &line);
            }
            Go::Media(n, kind) => {
                self.tab = Tab::Media;
                self.media.jump(kind);
                seek::point(ctx, &g.media[n].name);
            }
            Go::Phrase(n) => {
                self.tab = Tab::Speech;
                self.speech.jump(&g.phrases, n);
            }
            Go::Collect(set, name) => {
                self.tab = Tab::Collect;
                self.collect.jump(set, name);
            }
            Go::Tab(n) => self.tab = TABS[n].0,
            Go::Keys => self.help = true,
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

    /// Steps a minute, tapped or heard, whichever was last.
    fn bpm(&self) -> Option<f32> {
        self.measured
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

    /// One row for each timer. A click starts it, a right click clears it.
    fn timers(&mut self, ui: &mut Ui, g: &Game) {
        let d = &g.difficulties[self.difficulty];
        let size = g.maps[self.map].size;
        let hunt = format!("{:.0} s hunt on {} map, {} s grace. A cursed hunt lasts {:.0} s longer and has no grace.",
            rules::hunt_length(size, d.hunt_length), ["a small", "a medium", "a large"][size.clamp(0, 2) as usize], d.grace, rules::CURSED_EXTRA);
        let names = [
            (Action::Start, "Setup", "Click when the setup phase starts"), (Action::Smudge, "Smudge", "Click when you burn incense at the ghost"),
            (Action::Hunt, "Hunt", hunt.as_str()), (Action::Cooldown, "Hunt over", "Click when a hunt ends, to see when the next can start"),
        ];
        ui.spacing_mut().item_spacing.y = 4.0;
        for ((action, name, about), (_, started, steps)) in names.into_iter().zip(self.timer_steps(g)) {
            let time = started.map(|t| t.elapsed().as_secs_f32());
            let next = time.and_then(|t| steps.iter().find(|s| t < s.0));
            let (area, touch) = ui.allocate_exact_size(Vec2::new(ui.available_width(), if time.is_some() { 42.0 } else { 28.0 }), egui::Sense::click());
            let v = ui.visuals();
            let fill = if touch.hovered() { v.widgets.hovered.weak_bg_fill } else { v.widgets.inactive.weak_bg_fill };
            let (plain, strong) = (v.text_color(), v.strong_text_color());
            let paint = ui.painter().with_clip_rect(area.intersect(ui.clip_rect()));
            paint.rect_filled(area, 5.0, fill);
            if let (Some(t), Some(s)) = (time, next) {
                // Runs empty towards the next step.
                let from = steps.iter().rev().find(|x| x.0 <= t).map_or(0.0, |x| x.0);
                let part = ((s.0 - t) / (s.0 - from)).clamp(0.0, 1.0);
                paint.rect_filled(egui::Rect::from_min_size(area.min, Vec2::new(area.width() * part, area.height())), 5.0, AMBER.gamma_multiply(0.16));
            }
            let y = area.min.y + 14.0;
            let cap = keycap(&paint, egui::pos2(area.min.x + 7.0, y), key(action));
            paint.text(egui::pos2(area.min.x + 15.0 + cap, y), Align2::LEFT_CENTER, name, FontId::proportional(14.0), strong);
            let right = egui::pos2(area.max.x - 9.0, y);
            if let Some(t) = time {
                let (text, colour, what) = match next {
                    Some(s) => (format!("{:.1}", s.0 - t), AMBER, s.1),
                    None => (format!("{t:.0}"), GREEN, "since start, all passed"),
                };
                paint.text(right + Vec2::new(0.0, 1.0), Align2::RIGHT_CENTER, text, FontId::monospace(19.0), colour);
                paint.text(egui::pos2(area.min.x + 9.0, area.max.y - 10.0), Align2::LEFT_CENTER, what, FontId::proportional(12.0), plain);
            }
            // Cursed hunts share the row, as only one hunt can run.
            let mut cursed = false;
            if action == Action::Hunt && time.is_none() {
                let g = paint.layout_no_wrap("cursed".into(), FontId::proportional(12.0), plain);
                let b = egui::Rect::from_center_size(right - Vec2::new(g.size().x / 2.0 + 2.0, 0.0), g.size() + Vec2::new(14.0, 6.0));
                let hit = ui.interact(b, ui.scope_id().with("cursed"), egui::Sense::click()).on_hover_text(format!("Starts a cursed hunt ({})", key(Action::CursedHunt)));
                paint.rect_filled(b, 4.0, if hit.hovered() { Color32::from_gray(80) } else { Color32::from_gray(66) });
                paint.galley(b.center() - g.size() / 2.0, g, Color32::WHITE);
                cursed = hit.clicked();
            }
            if cursed {
                self.act(Action::CursedHunt);
            } else if touch.clicked() {
                self.act(action);
            } else if touch.secondary_clicked() {
                *match action {
                    Action::Start => &mut self.start,
                    Action::Smudge => &mut self.smudge,
                    Action::Hunt => &mut self.hunt,
                    _ => &mut self.cooldown,
                } = None;
            }
            touch.on_hover_text(if time.is_some() { format!("{about}. Click to start again, right click to clear") } else { about.to_owned() });
        }
    }

    fn evidence(&mut self, ui: &mut Ui, g: &Game) {
        ui.spacing_mut().item_spacing.y = 4.0;
        for e in Evidence::ALL {
            let i = e as usize - 1;
            // How many ghosts would be left if this turned up too.
            let left = {
                let mut marks = self.marks;
                marks[i] = Mark::Found;
                self.fitting(g, &marks).iter().filter(|x| !self.excluded.contains(&x.id)).count()
            };
            let mark = self.marks[i];
            let open = mark != Mark::Unknown || left > 0;
            let (area, touch) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 28.0), egui::Sense::click());
            let (_, ink) = chip(e);
            let paint = ui.painter();
            let fill = match mark {
                Mark::Found => GREEN.gamma_multiply(0.22),
                Mark::RuledOut => RED.gamma_multiply(0.13),
                Mark::Unknown if touch.hovered() && open => ui.visuals().widgets.hovered.weak_bg_fill,
                Mark::Unknown => ui.visuals().widgets.inactive.weak_bg_fill,
            };
            paint.rect_filled(area, 5.0, if open { fill } else { Color32::TRANSPARENT });
            let y = area.center().y;
            let cap = keycap(paint, egui::pos2(area.min.x + 7.0, y), EVIDENCE_KEYS[i].2);
            let colour = match mark {
                _ if !open => Color32::from_gray(95),
                Mark::RuledOut => Color32::from_gray(140),
                _ => ink,
            };
            let name = paint.text(egui::pos2(area.min.x + 15.0 + cap, y), Align2::LEFT_CENTER, e.name(), FontId::proportional(14.5), colour);
            if mark == Mark::RuledOut {
                paint.line_segment([egui::pos2(name.min.x, y + 1.0), egui::pos2(name.max.x, y + 1.0)], egui::Stroke::new(1.0, colour));
            }
            let button = |x: f32| egui::Rect::from_center_size(egui::pos2(x, y), Vec2::new(28.0, 22.0));
            let (yes, no) = (button(area.max.x - 48.0), button(area.max.x - 17.0));
            let hit = |area, name: &str, tip: &str| ui.interact(area, ui.scope_id().with((name, i)), egui::Sense::click()).on_hover_text(tip);
            let (found, gone) = (hit(yes, "yes", "Found"), hit(no, "no", "Not this one"));
            for (area, hit, is, on, c) in [(yes, &found, true, mark == Mark::Found, GREEN), (no, &gone, false, mark == Mark::RuledOut, RED)] {
                if on || (hit.hovered() && open) {
                    paint.rect_filled(area, 4.0, if on { c } else { Color32::from_gray(75) });
                }
                sign(paint, area.center(), is, if on { Color32::BLACK } else if open { c } else { Color32::from_gray(70) });
            }
            if mark == Mark::Unknown {
                paint.text(egui::pos2(yes.min.x - 8.0, y), Align2::RIGHT_CENTER, left.to_string(), FontId::proportional(13.0), Color32::from_gray(150));
            }
            if open {
                // Anywhere on the row means found. A right click or the cross means no.
                let to = if gone.clicked() || touch.secondary_clicked() { Some(Mark::RuledOut) } else if found.clicked() || touch.clicked() { Some(Mark::Found) } else { None };
                if let Some(to) = to {
                    self.marks[i] = if mark == to { Mark::Unknown } else { to };
                }
            }
            touch.on_hover_text(if !open { "No ghost that is left has this".to_owned() } else if mark == Mark::Unknown { format!("{left} ghosts left if you find this one") } else { "Click to clear".to_owned() });
        }
    }

    fn remaining<'a>(&self, g: &'a Game) -> Vec<&'a game::Ghost> {
        let mut out = self.fitting(g, &self.marks);
        out.retain(|x| !self.excluded.contains(&x.id));
        out
    }

    fn fitting<'a>(&self, g: &'a Game, marks: &[Mark; 7]) -> Vec<&'a game::Ghost> {
        let shown = g.difficulties[self.difficulty].evidence;
        g.ghosts.iter()
            .filter(|x| rules::possible(x, marks, shown))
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
            let v = rules::speed_of_steps(b);
            ui.label(RichText::new(format!("{v:.2} m/s")).size(18.0).strong().color(AMBER)).on_hover_text("From the game's own timing of ghost steps. Can be about 5% off");
            if v > rules::SIGHT_MAX * rules::BASE_SPEED * factor * 1.05 {
                ui.weak("faster than a normal ghost that sees you");
            }
        }
        ui.checkbox(&mut self.look.ear, "Count them by itself in a hunt").on_hover_text("Listens to what your computer plays while the hunt timer runs, and looks for steps. Nothing is saved. Stand still, or it counts your own.");
        let mut changed = false;
        ui.horizontal(|ui| {
            changed |= ui.toggle_value(&mut self.playing, "Play steps at").changed();
            changed |= ui.add(egui::Slider::new(&mut self.play_speed, 0.4..=3.0).step_by(0.05).suffix(" m/s")).changed();
        });
        if changed {
            self.sound.steps(self.playing.then(|| rules::steps_of_speed(self.play_speed)));
        }
    }

    fn side(&mut self, ui: &mut Ui, g: &Game) {
        let d = &g.difficulties[self.difficulty];
        egui::ComboBox::from_id_salt("difficulty").width(ui.available_width() - 2.0).selected_text(&d.name).show_ui(ui, |ui| {
            for (i, x) in g.difficulties.iter().enumerate() {
                ui.selectable_value(&mut self.difficulty, i, &x.name);
            }
        });
        egui::ComboBox::from_id_salt("map").width(ui.available_width() - 2.0).selected_text(&g.maps[self.map].name).show_ui(ui, |ui| {
            for (i, x) in g.maps.iter().enumerate() {
                ui.selectable_value(&mut self.map, i, &x.name);
            }
        });
        let d = &g.difficulties[self.difficulty];
        let m = &g.maps[self.map];
        ui.weak(format!("{} evidence, setup {} s, {} rooms", d.evidence, d.setup, m.rooms)).on_hover_text(format!(
            "Sanity starts at {}, pills +{}\nSanity drain x{}, player speed x{}, ghost speed x{}\n{} floors",
            d.start_sanity, d.pill, d.drain, d.player_speed, d.ghost_speed, m.floors));
        ui.add_space(6.0);
        self.left(ui, g);
        ui.scope(|ui| self.evidence(ui, g));
        let mut on = self.hunt_sanity.is_some();
        if ui.checkbox(&mut on, "It hunted at average sanity").on_hover_text("Removes the ghosts that cannot hunt that early. Not for cursed hunts.").changed() {
            self.hunt_sanity = on.then_some(50);
        }
        if let Some(s) = &mut self.hunt_sanity {
            ui.add(egui::Slider::new(s, 0..=100).suffix("%"));
        }
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.strong("Timers");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let mut beeps = !self.muted;
                if ui.checkbox(&mut beeps, "beep").on_hover_text("Beeps at every step of a timer").changed() {
                    self.muted = !beeps;
                }
            });
        });
        ui.scope(|ui| self.timers(ui, g));
        ui.add_space(6.0);
        if !self.board.picked.is_empty() {
            ui.strong("Objectives");
            self.board.ticks(ui, &g.board);
            ui.add_space(6.0);
        }
        egui::CollapsingHeader::new(RichText::new("Footsteps").strong()).id_salt("steps").default_open(true).show(ui, |ui| {
            self.steps(ui, rules::speed_factor(&g.difficulties[self.difficulty], self.blood_moon));
        });
        egui::CollapsingHeader::new(RichText::new("Notes").strong()).id_salt("notes").default_open(true).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.add(egui::TextEdit::singleline(&mut self.ghost_name).hint_text("ghost name").desired_width(120.0));
                ui.checkbox(&mut self.alone, "answers alone");
            });
            ui.checkbox(&mut self.blood_moon, "Blood Moon").on_hover_text("Ghosts are 15% faster");
        });
    }

    /// How many ghosts are left, by name once it is a handful.
    fn left(&mut self, ui: &mut Ui, g: &Game) {
        let left = self.remaining(g);
        let ids: Vec<(i32, String)> = left.iter().map(|x| (x.id, x.name.clone())).collect();
        match ids.len() {
            0 => { ui.label(RichText::new("No ghost fits").size(17.0).strong().color(RED)); }
            1 => { ui.label(RichText::new(format!("It is the {}", ids[0].1)).size(17.0).strong().color(GREEN)); }
            n => { ui.label(RichText::new(format!("{n} ghosts left")).size(17.0).strong()); }
        }
        if (2..=5).contains(&ids.len()) {
            ui.horizontal_wrapped(|ui| {
                for (id, name) in ids {
                    if ui.small_button(name).clicked() {
                        self.selected = Some(id);
                        self.tab = Tab::Ghosts;
                    }
                }
            });
        }
    }

    /// The ghosts that match the search, in the chosen order. Those ruled out by hand stay in between.
    fn listed<'a>(&self, g: &'a Game) -> Vec<&'a game::Ghost> {
        let mut out = self.fitting(g, &self.marks);
        match self.sort {
            Sort::Name => {}
            Sort::Speed => out.sort_by(|a, b| rules::speed(b.id).max.total_cmp(&rules::speed(a.id).max)),
            Sort::Hunt => out.sort_by_key(|x| -rules::hunt(x.id).max),
        }
        // Best match first, then the chosen order.
        self.found(g, &out).list.into_iter().map(|i| out[i]).collect()
    }

    fn found(&self, g: &Game, list: &[&game::Ghost]) -> find::Found {
        find::search(&self.search, list, rules::speed_factor(&g.difficulties[self.difficulty], self.blood_moon))
    }

    fn ghosts(&mut self, ui: &mut Ui, g: &Game) {
        let left = self.remaining(g).len();
        ui.horizontal_wrapped(|ui| {
            ui.heading(format!("{left} of {} ghosts", g.ghosts.len()));
            let box_ = ui.add(egui::TextEdit::singleline(&mut self.search).hint_text("name, speed, clue...  (X)").desired_width(190.0));
            if std::mem::take(&mut self.focus_search) {
                box_.request_focus();
            }
            // Enter goes back to the list, on the best match.
            if box_.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                let list = self.listed(g);
                self.selected = list.iter().find(|x| !self.excluded.contains(&x.id)).or(list.first()).map(|x| x.id);
            }
            if ui.add_enabled(!self.undo.is_empty(), egui::Button::new("Undo (A)")).clicked() {
                self.undo();
            }
            if !self.excluded.is_empty() && ui.button(format!("Bring back all {}", self.excluded.len())).clicked() {
                self.excluded.clear();
            }
        });
        let list = self.listed(g);
        if !self.search.trim().is_empty() && !list.is_empty() {
            let meaning = self.found(g, &self.remaining(g)).meaning;
            if !meaning.is_empty() {
                ui.colored_label(AMBER, format!("{}: {}", if list.len() == 1 { "1 ghost".to_owned() } else { format!("{} ghosts", list.len()) }, meaning));
            }
        }
        if list.is_empty() {
            // A ghost that exists but does not fit the evidence any more.
            let all: Vec<_> = g.ghosts.iter().collect();
            let gone = self.found(g, &all);
            if let (true, [first, ..]) = (left > 0 && gone.meaning.is_empty() && !self.search.trim().is_empty(), &gone.list[..]) {
                ui.colored_label(AMBER, format!("{} is out: it does not fit what you marked.", all[*first].name));
                return;
            }
            ui.colored_label(AMBER, if left == 0 { "Nothing fits. Check the evidence and the difficulty." } else { "Nothing found. Try a name (typos are fine), a speed like 2.5, a sanity like 60%, an evidence like orb, or a clue like salt." });
            if left > 0 && ui.button(format!("Search everything for \"{}\"  (Ctrl+F)", self.search.trim())).clicked() {
                self.seek.ask(Some(self.search.trim()));
            }
            return;
        }
        // The page on the right always shows a ghost.
        let shown = list.iter().find(|x| Some(x.id) == self.selected).or_else(|| list.iter().find(|x| !self.excluded.contains(&x.id))).unwrap_or(&list[0]);
        self.selected = Some(shown.id);
        ui.add_space(4.0);
        let wide = ui.available_width() > 760.0;
        let height = ui.available_height();
        if wide {
            // Wide enough for the whole last column, once there is room for it next to the page.
            // Never narrower than the first three columns.
            let all = ui.available_width();
            let half = (all * 0.54).max(if all > 1250.0 { 850.0 } else { 432.0 }).min(960.0);
            // What is left under the table shows more about the picked ghost.
            let table = 20.0 * 2.0 + 21.0 * list.len() as f32 + 16.0;
            let rest = height - table;
            let under = half > 700.0 && rest > 190.0;
            ui.horizontal_top(|ui| {
                ui.allocate_ui_with_layout(Vec2::new(half, height), egui::Layout::top_down(egui::Align::Min), |ui| {
                    ui.set_width(half);
                    self.rows(ui, g, &list, if under { table } else { height });
                    if under {
                        ui.separator();
                        egui::ScrollArea::vertical().id_salt("under").auto_shrink(false).show(ui, |ui| self.blocks(ui, g, shown, &Block::UNDER, 3));
                    }
                });
                ui.separator();
                ui.vertical(|ui| {
                    egui::ScrollArea::vertical().id_salt("page").auto_shrink(false).show(ui, |ui| self.page(ui, g, shown, !under));
                });
            });
        } else {
            self.rows(ui, g, &list, height * 0.5);
            ui.separator();
            egui::ScrollArea::vertical().id_salt("page").auto_shrink(false).show(ui, |ui| self.page(ui, g, shown, true));
        }
    }

    fn rows(&mut self, ui: &mut Ui, g: &Game, list: &[&game::Ghost], height: f32) {
        const CHIPS: f32 = 104.0;
        const CHIP: f32 = 42.0;
        const ROW: f32 = 21.0;
        let factor = rules::speed_factor(&g.difficulties[self.difficulty], self.blood_moon);
        let speed_at = CHIPS + 3.0 * CHIP + 8.0;
        let font = FontId::proportional(14.0);

        let (head, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 20.0), egui::Sense::hover());
        let width = head.width() - 10.0; // room for the scroll bar
        // More columns as the window gets wider.
        let hunt_at = speed_at + 96.0;
        let sight_at = hunt_at + 84.0;
        let smudge_at = sight_at + 70.0;
        let tell_at = smudge_at + 62.0;
        let (sight, smudge, tell) = (width >= smudge_at, width >= tell_at, width >= tell_at + 270.0);
        let areas = [
            (Some(Sort::Name), "Ghost", 0.0, CHIPS, true, "Click to sort"),
            (Some(Sort::Speed), "m/s", speed_at, hunt_at, true, "How fast it is when it hunts. Click to sort"),
            (Some(Sort::Hunt), "Hunts at", hunt_at, sight_at, true, "It can hunt when the team's sanity is this low. Click to sort"),
            (None, "Sees you", sight_at, smudge_at, sight, "Whether it gets faster and faster while it sees you in a hunt"),
            (None, "Incense", smudge_at, tell_at, smudge, "How long it cannot start a hunt after incense"),
            (None, "How to tell", tell_at, width, tell, "The one thing to remember about it"),
        ];
        for (sort, name, from, to, _, hint) in areas.into_iter().filter(|a| a.4) {
            let area = egui::Rect::from_min_max(head.min + Vec2::new(from, 0.0), egui::pos2(head.min.x + to, head.max.y));
            let r = ui.interact(area, ui.scope_id().with(name), if sort.is_some() { egui::Sense::click() } else { egui::Sense::hover() }).on_hover_text(hint);
            let c = if sort == Some(self.sort) { AMBER } else if sort.is_some() && r.hovered() { ui.visuals().strong_text_color() } else { ui.visuals().weak_text_color() };
            ui.painter().text(egui::pos2(area.min.x + 6.0, area.center().y), Align2::LEFT_CENTER, name, FontId::proportional(12.0), c);
            if let Some(sort) = sort.filter(|_| r.clicked()) {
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
                let struck = self.excluded.contains(&x.id);
                let grey = Color32::from_gray(if on { 190 } else { 92 });
                let (plain, weak) = if struck { (grey, grey) } else { (if on { Color32::WHITE } else { v.text_color() }, if on { Color32::WHITE } else { v.weak_text_color() }) };
                let paint = ui.painter();
                paint.rect_filled(row, 3.0, back);
                let y = row.center().y;
                let at = |dx: f32| egui::pos2(row.min.x + dx, y);
                paint.text(at(6.0), Align2::LEFT_CENTER, &x.name, FontId::proportional(14.5), if struck { grey } else if on { Color32::WHITE } else { v.strong_text_color() });
                for (i, e) in x.evidence.into_iter().enumerate() {
                    let (name, c) = chip(e);
                    let found = self.marks[e as usize - 1] == Mark::Found;
                    let gone = self.marks[e as usize - 1] == Mark::RuledOut;
                    let area = egui::Rect::from_center_size(at(CHIPS + CHIP * (i as f32 + 0.5)), Vec2::new(CHIP - 4.0, ROW - 5.0));
                    let (fill, ink) = if struck { (Color32::from_gray(30), grey) } else if found { (c, Color32::BLACK) } else if gone { (Color32::from_gray(38), Color32::from_gray(110)) } else { (Color32::from_gray(34), c) };
                    paint.rect_filled(area, 3.0, fill);
                    paint.text(area.center(), Align2::CENTER_CENTER, name, FontId::proportional(11.5), ink);
                }
                paint.text(at(speed_at + 6.0), Align2::LEFT_CENTER, speed_text(x.id, factor), font.clone(), plain);
                paint.text(at(hunt_at + 6.0), Align2::LEFT_CENTER, hunt_text(x.id), font.clone(), plain);
                // What differs from most ghosts stands out.
                if sight {
                    let faster = rules::speed(x.id).sight;
                    paint.text(at(sight_at + 6.0), Align2::LEFT_CENTER, if faster { "faster" } else { "same" }, font.clone(), if faster { weak } else { plain });
                }
                if smudge {
                    let s = rules::smudge(x.id);
                    paint.text(at(smudge_at + 6.0), Align2::LEFT_CENTER, format!("{s:.0} s"), font.clone(), if s == 90.0 { weak } else { plain });
                }
                if tell {
                    let area = row.with_min_x(row.min.x + tell_at);
                    paint.with_clip_rect(area.intersect(paint.clip_rect())).text(at(tell_at + 6.0), Align2::LEFT_CENTER, plain::tell(x.id), FontId::proportional(13.5), plain);
                }
                if struck {
                    paint.line_segment([at(3.0), egui::pos2(row.max.x - 3.0, y)], egui::Stroke::new(1.5, if on { Color32::WHITE } else { Color32::from_gray(125) }));
                }
                if touch.clicked() {
                    self.selected = Some(x.id);
                }
                if touch.secondary_clicked() {
                    out = Some(x.id);
                }
                if on && ui.input(|i| i.key_pressed(Key::ArrowDown) || i.key_pressed(Key::ArrowUp) || i.key_pressed(Key::W) || i.key_pressed(Key::S)) {
                    touch.scroll_to_me(None);
                }
                touch.on_hover_text(plain::tell(x.id));
            }
            ui.add_space(4.0);
            ui.weak("right click a ghost to rule it out, and again to bring it back");
        });
        if let Some(id) = out {
            self.rule_out(id);
        }
    }

    /// Everything about one ghost.
    // a dating profile, but for ghosts
    fn page(&mut self, ui: &mut Ui, g: &Game, x: &game::Ghost, all: bool) {
        ui.horizontal(|ui| {
            ui.label(RichText::new(&x.name).strong().size(24.0));
            if ui.button(if self.excluded.contains(&x.id) { "Bring back (D)" } else { "Rule out (D)" }).clicked() {
                self.rule_out_picked(g, x.id);
            }
            // These open on top, so the page stays where it is.
            ui.menu_button("All numbers", |ui| {
                ui.set_max_width(440.0);
                self.numbers(ui, g, x);
            });
            if !x.text.is_empty() {
                ui.menu_button("Story", |ui| {
                    ui.set_max_width(440.0);
                    ui.label(RichText::new(x.text.trim()).italics());
                });
            }
        });
        ui.add_space(4.0);
        let mut list = Block::PAGE.to_vec();
        if all {
            list.extend(Block::UNDER);
        }
        self.blocks(ui, g, x, &list, 2);
    }

    /// The blocks that have something to say about this ghost, in columns.
    fn blocks(&mut self, ui: &mut Ui, g: &Game, x: &game::Ghost, list: &[Block], most: usize) {
        let shown = g.difficulties[self.difficulty].evidence;
        let others = self.remaining(g).len();
        let list: Vec<Block> = list.iter().copied().filter(|b| match b {
            Block::Evidence(_) => shown > 0,
            Block::Few => (1..3).contains(&shown) || x.id == rules::id::MIMIC && shown > 0,
            Block::More => x.id == rules::id::DEOGEN,
            Block::Careful => plain::careful(x.id).is_some(),
            Block::Prints => !photo::of(x.id).is_empty(),
            Block::Myths => crate::myth::about(x.id),
            Block::Others => (2..=9).contains(&others),
            _ => true,
        }).collect();
        // The first thing to know without evidence is how to do without.
        let mut list = list;
        if shown == 0 {
            list.sort_by_key(|b| *b != Block::Zero);
        }
        let cols = flow::columns(ui, 275.0, most);
        flow::flow(ui, ("ghost", x.id, shown, others), cols, list.len(), &mut |ui, i| flow::card(ui, |ui| self.block(ui, g, x, list[i])));
    }

    fn block(&mut self, ui: &mut Ui, g: &Game, x: &game::Ghost, b: Block) {
        let shown = g.difficulties[self.difficulty].evidence;
        let head = |ui: &mut Ui, text: &str| {
            ui.label(RichText::new(text).strong().size(15.0));
        };
        let dots = |ui: &mut Ui, lines: &[&str]| lines.iter().for_each(|l| crate::tabs::bullet(ui, l));
        match b {
            Block::Evidence(n) => {
                let e = x.evidence[n];
                let mark = self.marks[e as usize - 1];
                ui.horizontal(|ui| {
                    let (at, _) = ui.allocate_exact_size(Vec2::new(14.0, 18.0), egui::Sense::hover());
                    match mark {
                        Mark::Unknown => { ui.painter().circle_stroke(at.center(), 4.0, egui::Stroke::new(1.5, chip(e).1)); }
                        m => sign(ui.painter(), at.center(), m == Mark::Found, if m == Mark::Found { GREEN } else { RED }),
                    }
                    ui.label(RichText::new(e.name()).strong().size(15.0).color(chip(e).1));
                });
                // Once found there is nothing left to explain.
                if mark == Mark::Unknown {
                    ui.label(plain::how(e));
                    crate::clue::show(ui, g, &mut self.album, &mut self.kits, &mut self.voices, e);
                }
            }
            Block::Few => {
                if x.id == rules::id::MIMIC {
                    ui.label("Ghost Orb always shows too.");
                }
                if shown < 3 {
                    ui.label(match rules::guaranteed(x.id) {
                        Some(e) => format!("This difficulty shows only {shown} of the 3, but {} always shows.", e.name()),
                        _ => format!("This difficulty shows only {shown} of the 3."),
                    });
                }
            }
            Block::Spot => {
                ui.horizontal(|ui| {
                    head(ui, "How to spot it");
                    let now = (self.trying, self.looping);
                    for (name, to, about) in [
                        ("Watch", (false, false), "What it does"),
                        ("Try it", (true, false), "Use its ability, or run from it in a hunt with the game's real speeds"),
                        ("Loop it", (false, true), "Run around a counter with this ghost behind you, on a real map"),
                    ] {
                        if ui.selectable_label(now == to, name).on_hover_text(about).clicked() {
                            (self.trying, self.looping) = to;
                        }
                    }
                });
                let wide = ui.available_width().min(620.0);
                let size = Vec2::new(wide, (wide * 0.42).clamp(150.0, 200.0));
                let says = if self.looping { self.ring.small(ui, &g, x.id, size) } else if self.trying { self.house.show(ui, x.id, size) } else { crate::haunt::show(ui, x.id, size) };
                // Always the same height, so that the page does not jump when the text changes.
                let room = if wide < 420.0 { 50.0 } else { 34.0 };
                ui.allocate_ui(Vec2::new(wide, room), |ui| {
                    ui.set_min_height(room);
                    ui.label(RichText::new(says).strong());
                });
                dots(ui, plain::spot(x.id));
                self.voices.buttons(ui, crate::voice::of(x.id), &g.data, &g.scripts);
            }
            Block::More => {
                let wide = ui.available_width().min(620.0);
                if let Some(says) = crate::haunt::more(ui, x.id, Vec2::new(wide, (wide * 0.42).clamp(150.0, 200.0))) {
                    ui.label(RichText::new(says).strong());
                }
            }
            Block::Careful => {
                ui.colored_label(AMBER, RichText::new("Careful").strong().size(15.0));
                ui.label(plain::careful(x.id).unwrap_or_default());
            }
            Block::Prints => {
                let prints: Vec<_> = photo::of(x.id).iter().map(|(name, about)| (Shot::Print(name), *about)).collect();
                // Normal and special stay next to each other.
                for pair in prints.chunks(2) {
                    self.album.rows(ui, &g.data, pair, 66.0);
                }
            }
            Block::Myths => {
                head(ui, "True or false?");
                crate::myth::show(ui, x.id);
            }
            Block::Hunt => {
                head(ui, "When it hunts");
                ui.label(plain::danger(x.id));
                ui.label(plain::speed(x.id));
                ui.add_space(4.0);
                head(ui, "Stay safe");
                ui.label(plain::safe(x.id));
            }
            Block::Zero => {
                head(ui, "With 0 evidence");
                dots(ui, plain::zero(x.id));
            }
            Block::Others => {
                head(ui, "It could also be");
                for o in self.remaining(g).into_iter().filter(|o| o.id != x.id) {
                    let differ: Vec<_> = o.evidence.iter().filter(|e| !x.evidence.contains(e)).map(|e| e.name()).collect();
                    ui.horizontal_wrapped(|ui| {
                        if ui.link(&o.name).clicked() {
                            self.selected = Some(o.id);
                        }
                        ui.label(if differ.is_empty() && shown > 0 { "has the same evidence".to_owned() } else if shown > 0 { format!("if you find {}", differ.join(" or ")) } else { String::new() });
                    });
                }
            }
            Block::Numbers => {
                let factor = rules::speed_factor(&g.difficulties[self.difficulty], self.blood_moon);
                egui::Grid::new("facts").num_columns(2).spacing([14.0, 3.0]).show(ui, |ui| {
                    for (name, v) in [("speed, m/s", speed_text(x.id, factor)), ("hunts at", hunt_text(x.id)), ("after incense", format!("{:.0} s", rules::smudge(x.id))), ("between hunts", format!("{:.0} s", rules::cooldown(x.id)))] {
                        ui.weak(name);
                        ui.label(RichText::new(v).strong().size(16.0));
                        ui.end_row();
                    }
                });
            }
        }
    }

    fn numbers(&self, ui: &mut Ui, g: &Game, x: &game::Ghost) {
        let factor = rules::speed_factor(&g.difficulties[self.difficulty], self.blood_moon);
        let (s, h) = (rules::speed(x.id), rules::hunt(x.id));
        ui.strong("What gives it away");
        for a in rules::abilities(x.id) {
            crate::tabs::bullet(ui, a);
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
    }

    fn compact_view(&mut self, ui: &mut Ui, g: &Game) {
        ui.scope(|ui| self.evidence(ui, g));
        ui.add_space(6.0);
        ui.scope(|ui| self.timers(ui, g));
        ui.add_space(6.0);
        if !self.board.picked.is_empty() {
            self.board.ticks(ui, &g.board);
            ui.add_space(6.0);
        }
        let left = self.remaining(g);
        match left.len() {
            0 => { ui.label(RichText::new("No ghost fits").size(16.0).strong().color(RED)); }
            1 => { ui.label(RichText::new(format!("It is the {}", left[0].name)).size(16.0).strong().color(GREEN)); }
            n => { ui.label(RichText::new(format!("{n} ghosts left")).size(16.0).strong()); }
        }
        if left.len() > 4 {
            ui.label(left.iter().map(|x| x.name.as_str()).collect::<Vec<_>>().join(", "));
            return;
        }
        // Few enough to say how to tell them apart.
        let factor = rules::speed_factor(&g.difficulties[self.difficulty], self.blood_moon);
        for x in left {
            ui.horizontal_wrapped(|ui| {
                ui.colored_label(AMBER, &x.name);
                ui.weak(format!("{} m/s, hunts at {}", speed_text(x.id, factor), hunt_text(x.id)));
            });
            if let Some(a) = rules::abilities(x.id).first() {
                ui.label(*a);
            }
        }
    }

    fn top(&mut self, ui: &mut Ui) {
        ui.horizontal_wrapped(|ui| {
            let mut on = self.compact;
            if ui.checkbox(&mut on, if self.compact { "Small (C)" } else { "Small window on top (C)" }).changed() {
                self.set_compact(ui.ctx(), on);
            }
            if ui.button(format!("New game ({})", key(Action::Reset))).on_hover_text("Clears evidence and timers. A brings the evidence back").clicked() {
                self.act(Action::Reset);
            }
            if matches!(self.state, State::Ready(_)) {
                self.overlay_menu(ui);
            }
            if ui.button("Shortcuts (Esc)").clicked() {
                self.help = !self.help;
            }
            if !self.compact && matches!(self.state, State::Ready(_)) {
                self.seek.bar(ui);
            }
            if !self.hotkeys_ok {
                ui.colored_label(AMBER, "Some keys are taken. Is another phasmo open? Close it and start this one again.");
            }
            if self.front == crate::sense::Front::Alone || self.alone_seen {
                ui.colored_label(RED, "The overlay cannot show: the game is in exclusive fullscreen. Set it to borderless window.");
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
        storage.set_string("level", self.level.to_string());
        storage.set_string("overlay2", self.look.saved());
        storage.set_string("muted", self.muted.to_string());
    }

    /// See-through where the overlay shows nothing. The main window paints all of itself.
    fn clear_color(&self, _: &egui::Visuals) -> [f32; 4] {
        [0.0; 4]
    }

    /// Runs before every pass, and also while the window is minimized. So keys, beeps and the overlay go on then.
    fn logic(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        self.poll(ctx);
        let before = self.showing;
        if self.looked.elapsed() > Duration::from_millis(400) {
            let now = crate::sense::front();
            if now == crate::sense::Front::Alone && self.front != now && !self.muted {
                // It cannot be shown there, but it can be heard.
                self.sound.alert();
            }
            if matches!(now, crate::sense::Front::Alone | crate::sense::Front::Game | crate::sense::Front::NoGame) {
                self.alone_seen = now == crate::sense::Front::Alone;
            }
            (self.front, self.looked) = (now, Instant::now());
        }
        // Over the game and over this window, but not over everything else.
        self.showing = matches!(self.state, State::Ready(_)) && self.look.mode != Mode::Off && match self.front {
            crate::sense::Front::NoGame => self.preview,
            crate::sense::Front::Other => false,
            _ => true,
        };
        self.with_game(|app, g| {
            app.alerts(g);
            app.senses(ctx, g);
        });
        self.update_hud(ctx);
        if before != self.showing {
            // The overlay is opened and closed by a pass of the main window, even a hidden one.
            ctx.send_viewport_cmd_to(egui::ViewportId::ROOT, egui::ViewportCommand::RequestPaintWhileHidden);
        }
        ctx.request_repaint_after(Duration::from_millis(500));
        if self.smudge.or(self.hunt).or(self.cooldown).or(self.start).is_some() {
            ctx.request_repaint_after(Duration::from_millis(100));
        }
    }

    fn ui(&mut self, ui: &mut Ui, _: &mut eframe::Frame) {
        if self.showing {
            hud::show(ui.ctx(), &self.hud);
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
                ui.horizontal_wrapped(|ui| {
                    for (tab, name) in TABS {
                        ui.selectable_value(&mut self.tab, tab, RichText::new(name).size(15.5)).on_hover_text("Tab / Shift+Tab");
                    }
                });
                ui.separator();
                match self.tab {
                    Tab::Ghosts => self.ghosts(ui, &g),
                    Tab::Map => self.map_tab.show(ui, &g, &g.maps[self.map], &mut self.album),
                    Tab::Board => self.board.show(ui, &g.board, &g.maps[self.map], &mut self.level, &mut self.ghost_name, &mut self.alone),
                    Tab::Store => self.store.show(ui, &g, &mut self.level, &mut self.album, &mut self.kits, &mut self.voices, g.difficulties[self.difficulty].pill),
                    Tab::Media => self.media.show(ui, &g),
                    Tab::Guide => self.guide.show(ui, &g, &mut self.album, &g.maps[self.map], &g.difficulties[self.difficulty], self.blood_moon, &self.board.picked),
                    Tab::Collect => self.collect.show(ui, &g.items, &g.data),
                    Tab::Speech => self.speech.show(ui, &g.phrases, &g.data),
                    Tab::Roll => {
                        if let Some(m) = self.roll.show(ui, &g, &mut self.album) {
                            self.map = m;
                            self.tab = Tab::Map;
                        }
                    }
                }
            });
        }
        if !self.compact {
            let keys: Vec<(&str, &str)> = HELP.iter().flat_map(|h| h.1.iter().copied()).collect();
            let factor = rules::speed_factor(&g.difficulties[self.difficulty], self.blood_moon);
            if let Some(to) = self.seek.show(ui.ctx(), &g, factor, &keys, &TABS.map(|t| t.1)) {
                self.go(ui.ctx(), &g, to);
            }
        }
        self.help_window(ui.ctx());
        self.track(ui.input(|i| i.pointer.any_down()));
        self.state = State::Ready(g);
        self.update_hud(ui.ctx());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hotkeys_do_not_clash() {
        let mut ids: Vec<u32> = hotkeys().iter().map(|k| k.0.id()).collect();
        assert_eq!(ids.len(), 25);
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), 25);
    }

    #[test]
    fn steps_fit_the_right_ghosts() {
        use crate::rules::id;
        assert!(speed_fits(id::SPIRIT, 1.68, 1.0) && !speed_fits(id::SPIRIT, 2.2, 1.0));
        assert!(speed_fits(id::REVENANT, 2.9, 1.0) && !speed_fits(id::ASWANG, 1.7, 1.0));
        // Everything is 15% faster on a Blood Moon.
        assert!(speed_fits(id::SPIRIT, 1.95, 1.15));
    }
}
