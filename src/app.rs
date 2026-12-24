use crate::game::{self, Evidence, Game};
use crate::rules::{self, Mark};
use eframe::egui::{self, Color32, RichText, Ui};
use global_hotkey::hotkey::{Code, HotKey};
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
    Smudge,
    Hunt,
    Cooldown,
    Tap,
    Reset,
}

const KEYS: [(Action, Code, &str); 5] = [
    (Action::Smudge, Code::F6, "F6"),
    (Action::Hunt, Code::F7, "F7"),
    (Action::Cooldown, Code::F8, "F8"),
    (Action::Tap, Code::F9, "F9"),
    (Action::Reset, Code::F10, "F10"),
];

fn key(action: Action) -> &'static str {
    KEYS.iter().find(|k| k.0 == action).map_or("", |k| k.2)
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
    smudge: Option<Instant>,
    hunt: Option<Instant>,
    cooldown: Option<Instant>,
    taps: Vec<Instant>,
    /// Steps per minute of a 1.7 m/s ghost, measured by the user.
    step_base: Option<f32>,
    compact: bool,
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

impl App {
    pub fn new(cc: &eframe::CreationContext) -> Self {
        cc.egui_ctx.set_theme(egui::Theme::Dark);
        let get = |k| cc.storage.and_then(|s| s.get_string(k));
        let dir = std::env::args().nth(1).or_else(|| get("dir")).unwrap_or_else(|| DEFAULT_DIR.into());
        let manager = GlobalHotKeyManager::new().ok();
        let hotkeys_ok = manager.as_ref().is_some_and(|m| KEYS.iter().all(|k| m.register(HotKey::new(None, k.1)).is_ok()));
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
            smudge: None,
            hunt: None,
            cooldown: None,
            taps: Vec::new(),
            step_base: get("step_base").and_then(|s| s.parse().ok()),
            compact: false,
        }
    }

    fn act(&mut self, action: Action) {
        let now = Instant::now();
        match action {
            Action::Smudge => self.smudge = Some(now),
            Action::Hunt => {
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
                if let Some(k) = KEYS.iter().find(|k| HotKey::new(None, k.1).id() == e.id) {
                    self.act(k.0);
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

    fn bpm(&self) -> Option<f32> {
        let n = self.taps.len();
        (n >= 4).then(|| 60.0 * (n - 1) as f32 / (self.taps[n - 1] - self.taps[0]).as_secs_f32())
    }

    fn timer_row(&self, ui: &mut Ui, label: &str, started: Option<Instant>, steps: &[(f32, &str)]) {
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

    fn timers(&mut self, ui: &mut Ui, g: &Game) {
        let d = &g.difficulties[self.difficulty];
        let map = &g.maps[self.map];
        ui.horizontal_wrapped(|ui| {
            for (a, name) in [(Action::Smudge, "Smudged"), (Action::Hunt, "Hunt start"), (Action::Cooldown, "Hunt end")] {
                if ui.button(format!("{name} ({})", key(a))).clicked() {
                    self.act(a);
                }
            }
        });
        self.timer_row(ui, "Smudge", self.smudge, &[(60.0, "until a Demon can hunt"), (90.0, "until others can hunt"), (180.0, "until a Spirit can hunt")]);
        let length = rules::hunt_length(map.size, d.hunt_length) + if self.cursed { rules::CURSED_EXTRA } else { 0.0 };
        let grace = if self.cursed { 0.0 } else { d.grace as f32 };
        self.timer_row(ui, "Hunt", self.hunt, &[(grace, "grace period"), (grace + length, "until the hunt ends")]);
        self.timer_row(ui, "Cooldown", self.cooldown, &[(20.0, "until a Demon can hunt"), (25.0, "until others can hunt")]);
        ui.checkbox(&mut self.cursed, "Cursed hunt (+20 s, no grace)");
        ui.weak(format!("{length:.0} s hunt on {} map, {} s grace", ["a small", "a medium", "a large"][map.size.clamp(0, 2) as usize], grace));
    }

    fn evidence(&mut self, ui: &mut Ui) {
        for e in Evidence::ALL {
            let mark = &mut self.marks[e as usize - 1];
            ui.horizontal(|ui| {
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
            });
        }
    }

    fn remaining<'a>(&self, g: &'a Game) -> Vec<&'a game::Ghost> {
        let shown = g.difficulties[self.difficulty].evidence;
        g.ghosts.iter()
            .filter(|x| rules::possible(x, &self.marks, shown))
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
        if self.step_base.is_none() {
            ui.weak("Not calibrated yet, so it cannot show m/s.");
        }
    }

    fn side(&mut self, ui: &mut Ui, g: &Game) {
        let d = &g.difficulties[self.difficulty];
        egui::ComboBox::from_id_salt("difficulty").width(210.0).selected_text(&d.name).show_ui(ui, |ui| {
            for (i, x) in g.difficulties.iter().enumerate() {
                ui.selectable_value(&mut self.difficulty, i, &x.name);
            }
        });
        egui::ComboBox::from_id_salt("map").width(210.0).selected_text(&g.maps[self.map].name).show_ui(ui, |ui| {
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
        ui.separator();
        ui.strong("Evidence");
        self.evidence(ui);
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

    fn list(&mut self, ui: &mut Ui, g: &Game) {
        let left = self.remaining(g);
        let factor = rules::speed_factor(&g.difficulties[self.difficulty], self.blood_moon);
        ui.heading(format!("{} of {} ghosts possible", left.len(), g.ghosts.len()));
        if left.is_empty() {
            ui.colored_label(AMBER, "Nothing fits. Check the evidence and the difficulty.");
        }
        for x in left {
            let (s, h) = (rules::speed(x.id), rules::hunt(x.id));
            let open = self.selected == Some(x.id);
            egui::Frame::group(ui.style()).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal_wrapped(|ui| {
                    if ui.selectable_label(open, RichText::new(&x.name).strong().size(16.0)).clicked() {
                        self.selected = if open { None } else { Some(x.id) };
                    }
                    let kept = rules::guaranteed(x.id);
                    for e in x.evidence {
                        let t = RichText::new(e.name());
                        ui.label(match self.marks[e as usize - 1] {
                            Mark::Found => t.color(GREEN),
                            Mark::RuledOut => t.weak().strikethrough(),
                            Mark::Unknown if kept == Some(e) => t.underline(),
                            Mark::Unknown => t,
                        });
                    }
                    if x.id == rules::id::MIMIC {
                        ui.label("+ always Ghost Orb");
                    }
                });
                let range = |a: f32, b: f32| if a == b { format!("{a:.2}") } else { format!("{a:.2} to {b:.2}") };
                let hunts = if h.min == h.max { format!("{}%", h.max) } else { format!("{} to {}%", h.min, h.max) };
                ui.weak(format!("{} m/s   hunts at {hunts} sanity", range(s.min * factor, s.max * factor)));
                let abilities = rules::abilities(x.id);
                if !open {
                    ui.label(*abilities.first().unwrap_or(&""));
                } else {
                    ui.strong("Signature abilities");
                    for a in abilities {
                        ui.label(format!("\u{2022} {a}"));
                    }
                    ui.separator();
                    if !s.note.is_empty() {
                        ui.label(format!("Speed (before difficulty): {}.", s.note));
                    }
                    ui.label(if s.sight {
                        format!("Speeds up while it sees a player, up to x{}.", rules::SIGHT_MAX)
                    } else {
                        "Does not speed up from seeing a player.".into()
                    });
                    if !h.note.is_empty() {
                        ui.label(format!("Hunt sanity: {}.", h.note));
                    }
                    ui.label(format!("Smudge stops hunts for {:.0} s. {:.0} s between hunts.", rules::smudge(x.id), rules::cooldown(x.id)));
                    if let Some(e) = rules::guaranteed(x.id) {
                        ui.label(format!("{} is never hidden when the difficulty shows any evidence.", e.name()));
                    }
                    if !x.text.is_empty() {
                        ui.separator();
                        ui.label(RichText::new(x.text.trim()).italics());
                    }
                }
            });
        }
    }

    fn compact_view(&mut self, ui: &mut Ui, g: &Game) {
        self.evidence(ui);
        ui.separator();
        self.timers(ui, g);
        ui.separator();
        let left = self.remaining(g);
        ui.strong(format!("{} possible", left.len()));
        ui.label(left.iter().map(|x| x.name.as_str()).collect::<Vec<_>>().join(", "));
    }

    fn top(&mut self, ui: &mut Ui) {
        ui.horizontal_wrapped(|ui| {
            if ui.checkbox(&mut self.compact, "Small window on top").changed() {
                let (level, size) = if self.compact {
                    (egui::WindowLevel::AlwaysOnTop, [330.0, 560.0])
                } else {
                    (egui::WindowLevel::Normal, [980.0, 720.0])
                };
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::WindowLevel(level));
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::InnerSize(size.into()));
            }
            if !self.hotkeys_ok {
                ui.colored_label(AMBER, "Some hotkeys are taken by another program.");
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
    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        storage.set_string("dir", self.dir.clone());
        storage.set_string("difficulty", self.difficulty.to_string());
        storage.set_string("map", self.map.to_string());
        if let Some(b) = self.step_base {
            storage.set_string("step_base", b.to_string());
        }
    }

    fn ui(&mut self, ui: &mut Ui, _: &mut eframe::Frame) {
        self.poll();
        if self.smudge.or(self.hunt).or(self.cooldown).is_some() {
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
        if self.compact {
            egui::CentralPanel::default().show(ui, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| self.compact_view(ui, &g));
            });
        } else {
            egui::Panel::left("side").default_size(300.0).show(ui, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| self.side(ui, &g));
            });
            egui::CentralPanel::default().show(ui, |ui| {
                egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| self.list(ui, &g));
            });
        }
        self.state = State::Ready(g);
    }
}
