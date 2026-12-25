//! Checklist of everything that can be collected: ID cards, badges, achievements, charms and what stands in the lobby.
use crate::art::{Art, Arts, Model, Reader};
use crate::game::Res;
use crate::level::Picture;
use crate::unity::{Cursor, SerializedFile};
use eframe::egui::{self, Align2, Color32, FontId, RichText, Sense, Stroke, TextureHandle, Ui, Vec2};
use std::collections::{BTreeSet, HashMap};
use std::path::Path;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum When {
    /// Nothing in its text ties it to a date.
    Always,
    Event,
    /// Staff, partners, translators and contest winners.
    Special,
}

#[derive(Clone, Debug)]
pub struct Item {
    pub set: usize,
    pub key: String,
    pub name: String,
    pub how: String,
    pub when: When,
    pub art: Arts,
}

// gotta catch em all (legally different)
pub const SETS: [&str; 6] = ["ID cards", "Badges", "Achievements", "Charms", "Event trophies", "Lobby pieces"];

/// Titles that have another key than the card itself.
const TITLES: &[(&str, &str)] = &[
    ("PvtInvestigator", "PrivateInvestigator"), ("HolidayHaunter", "Holiday22"), ("EggHunter", "Easter23"), ("WitchOfTheLodge", "Halloween23"),
    ("SnowmanSlayer", "Holiday23"), ("ForestSpirit", "Easter24"), ("LighthouseKeeper", "Keeper"), ("FerrymanOfTheDrowned", "Ferryman"),
    ("ApocalypseAdept", "Apoc1"), ("ApocalypseMaster", "Apoc2"), ("ApocalypseLegend", "Apoc3"), ("Ranger", "Campsites"), ("Inmate", "Asylum"),
    ("Completionist", "Achievement"), ("Summoner", "Halloween24"), ("WintersPatron", "Holiday24"), ("HeroOfTheHollow", "Easter25"),
    ("StreamSentinel", "TwitchChronicle"), ("AHAAdvocate", "AmericanHeartAssociation"), ("Reaper", "TwitchGrafton"), ("Farmhand", "Farmhouse"),
    ("Veteran", "Anniversary25"), ("Subscriber", "TwitchCon"), ("ChildOfTheCult", "Halloween25"), ("Nomad", "NellsDiner"),
    ("GhostInTheMachine", "GhostinMachine"), ("MoneyBags", "Moneybags"), ("ToySoldier", "Holiday25"), ("Suburbanite", "Tanglewood"),
    ("TheHunted", "TwitchTanglewood"), ("CrimsonEye26", "Halloween26"),
];

fn when(how: &str) -> When {
    let has = |words: &[&str]| words.iter().any(|w| how.contains(w));
    if has(&["Become a", "Win the", "Win a ", "fundraising"]) {
        When::Special
    } else if has(&["Community Goal", "Personal Goal", "Twitch", "Complete all objectives from", "Log into", "event."]) {
        When::Event
    } else {
        When::Always
    }
}

/// Splits "Card 1: ... Card 2: ..." and drops the small print.
fn split(how: &str) -> Vec<String> {
    let lines: Vec<&str> = how.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with("Please note")).collect();
    let numbered: Vec<String> = lines.iter().filter_map(|l| l.strip_prefix("Card ").or(l.strip_prefix("Badge "))
        .and_then(|l| l.split_once(": ")).map(|(_, t)| t.to_owned())).collect();
    if numbered.len() > 1 { numbered } else { vec![lines.join(" ")] }
}

pub fn items(text: &HashMap<String, String>) -> Vec<Item> {
    let mut out = Vec::new();
    let mut keys: Vec<&String> = text.keys().collect();
    keys.sort();
    let title = |id: &str| {
        let key = TITLES.iter().find(|t| t.0 == id).map_or(id, |t| t.1);
        text.get(&format!("ID_{key}")).cloned().unwrap_or_else(|| id.to_owned())
    };
    for key in keys {
        let Some(base) = key.strip_suffix("_Desc") else { continue };
        let (set, name) = if let Some(id) = base.strip_prefix("Custom_Slot_IDBadge_") {
            (0, title(id))
        } else if let Some(id) = base.strip_prefix("Custom_Slot_SpecialBadge_") {
            (1, title(id))
        } else if let Some(id) = base.strip_prefix("Custom_Slot_PrestigeBadge_").filter(|id| *id != "Intern") {
            (1, title(id))
        } else if let Some(id) = base.strip_prefix("Custom_Slot_Charm_") {
            (3, text.get(&format!("Charm_{id}")).or_else(|| text.get(base)).cloned().unwrap_or_else(|| id.to_owned()))
        } else if base.starts_with("Ach") {
            // The game's table has a typo in one of the keys.
            (2, text.get(base).or_else(|| text.get(&base.replace("Sliver", "Silver"))).cloned().unwrap_or_else(|| base[3..].to_owned()))
        } else {
            continue;
        };
        let parts = split(&text[key]);
        let many = parts.len() > 1;
        for (n, how) in parts.into_iter().enumerate() {
            let when = if set == 2 { When::Always } else { when(&how) };
            out.push(Item { set, key: format!("{base}#{}", n + 1), name: if many { format!("{name} {}", n + 1) } else { name.clone() }, how, when, art: Arts::default() });
        }
    }
    // What can be earned any time comes first, prestige by level.
    let level = |i: &Item| i.how.split("Prestige Level ").nth(1).and_then(|l| l.trim_end_matches('.').parse::<u32>().ok()).unwrap_or(0);
    out.sort_by_key(|i| (i.set, i.when as u8, level(i), i.name.clone()));
    out
}

/// What stands in the lobby. The game gives these no text, so only the object names are known.
/// Also returns every object that can be collected, as achievements have a trophy there.
pub fn lobby(data: &Path, scripts: &HashMap<i64, String>) -> Res<(Vec<Item>, Vec<(String, i64)>)> {
    let mut f = SerializedFile::open(&data.join("level2"))?;
    let mut names = Vec::new();
    for raw in crate::game::objects(&mut f, scripts, "Collectable")? {
        let mut c = Cursor::new(&raw);
        c.i32()?;
        let id = c.i64()?;
        let mut go = f.raw(id)?;
        // Components, layer, then the name.
        let n = i32::from_le_bytes(go.get(..4).ok_or("cut off")?.try_into()?) as usize;
        let rest = go.split_off((8 + 12 * n).min(go.len()));
        names.push((Cursor::new(&rest).string()?, id));
    }
    names.sort();
    let mut out: Vec<Item> = Vec::new();
    for (n, id) in &names {
        let low = n.to_lowercase();
        let has = |words: &[&str]| words.iter().any(|w| low.contains(w));
        let (set, how) = if has(&["trophy", "apoc_"]) {
            (4, "")
        } else if has(&["tarot_card"]) {
            (5, "Tarot cards")
        } else if has(&["bone", "humerus", "jaw", "radius", "scapula", "skull", "spine"]) {
            (5, "Skeleton")
        } else if has(&["mirror", "voodoo", "monkey", "music box", "ouija", "summoning"]) {
            (5, "Cursed items")
        } else {
            continue;
        };
        let clean = tidy(n);
        let same = out.iter().filter(|i| i.set == set && i.how == how && (i.name == clean || i.name.strip_prefix(&clean).is_some_and(|r| r.trim_start_matches(' ').parse::<u32>().is_ok() && r.starts_with(' ')))).count();
        let name = if same > 0 && set == 5 { format!("{clean} {}", same + 1) } else { clean };
        let when = if set == 4 && !low.starts_with("apoc") { When::Event } else { When::Always };
        out.push(Item { set, key: format!("lobby/{set}/{name}"), name, how: how.into(), when, art: Arts { main: Some(Art::Model(*id)), ..Default::default() } });
    }
    Ok((out, names))
}

/// Object names are written by hand, so they need a little cleaning.
fn tidy(name: &str) -> String {
    let base = name.split(" (").next().unwrap_or(name).replace("Tarot_Card ", "Tarot card ").replace("Apoc_", "Apocalypse ").replace("Fubula", "Fibula")
        .replace(" Model", "").replace("Haunted Voodoo", "Voodoo").replace("Monkeys paw", "Monkey Paw");
    let mut c = base.trim().chars();
    let base = c.next().map_or(String::new(), |f| f.to_uppercase().chain(c).collect());
    // The cards are counted from 0 in the file.
    match base.strip_prefix("Tarot card ").and_then(|n| n.parse::<u32>().ok()) {
        Some(n) => format!("Tarot card {}", n + 1),
        None => base,
    }
}

enum Shot {
    Waiting,
    Ready(TextureHandle),
    Failed(String),
}

enum Answer {
    Picture(Picture),
    Model(Arc<Model>),
}

/// What the background thread is asked for: a picture of about this many pixels, or the model itself (0).
type Ask = (Art, usize);

/// Reads pictures in the background, one after the other, so the window never waits.
struct Studio {
    ask: Sender<Ask>,
    got: Receiver<(Ask, Result<Answer, String>)>,
    shots: HashMap<Ask, Shot>,
    models: HashMap<Art, Arc<Model>>,
}

impl Studio {
    fn new(ctx: &egui::Context, data: &Path) -> Self {
        let (ask, asked) = channel::<Ask>();
        let (tx, got) = channel();
        let (ctx, data) = (ctx.clone(), data.to_owned());
        std::thread::spawn(move || {
            let mut reader = Reader::new(&data);
            for (art, size) in asked {
                // A broken file must not take all the other pictures with it.
                let read = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Res<Answer> {
                    Ok(match &art {
                        Art::Sprite(s) => Answer::Picture(reader.sprite(s, size)?),
                        Art::Model(id) if size == 0 => Answer::Model(Arc::new(reader.model(*id)?)),
                        Art::Model(id) => {
                            let m = reader.model(*id)?;
                            Answer::Picture(m.draw(m.view, size))
                        }
                    })
                }));
                let answer = read.map_err(|_| "unexpected data".to_owned()).and_then(|r| r.map_err(|e| e.to_string()));
                if tx.send(((art, size), answer)).is_err() {
                    break;
                }
                ctx.request_repaint();
            }
        });
        Self { ask, got, shots: HashMap::new(), models: HashMap::new() }
    }

    fn collect(&mut self, ctx: &egui::Context) {
        while let Ok((key, answer)) = self.got.try_recv() {
            let shot = match answer {
                Ok(Answer::Picture(p)) => Shot::Ready(texture(ctx, &p)),
                Ok(Answer::Model(m)) => {
                    self.models.insert(key.0.clone(), m);
                    continue;
                }
                Err(e) => Shot::Failed(e),
            };
            self.shots.insert(key, shot);
        }
    }

    fn get(&mut self, art: &Art, size: usize) -> &Shot {
        let key = (art.clone(), size);
        if !self.shots.contains_key(&key) {
            let _ = self.ask.send(key.clone());
            self.shots.insert(key.clone(), Shot::Waiting);
        }
        &self.shots[&key]
    }
}

fn texture(ctx: &egui::Context, p: &Picture) -> TextureHandle {
    ctx.load_texture("collect", egui::ColorImage::from_rgba_unmultiplied(p.size, &p.rgba), egui::TextureOptions::LINEAR)
}

/// The item shown large.
struct Open {
    key: String,
    /// How far the mouse has turned it.
    turned: (f32, f32),
    /// The angle and size the drawn model has.
    drawn: Option<((f32, f32, usize), TextureHandle)>,
}

const THUMB: usize = 256;
const LARGE: usize = 900;

#[derive(Default)]
pub struct CollectTab {
    /// Larger, with the text on how to get each.
    detail: bool,
    set: usize,
    find: String,
    missing: bool,
    always: bool,
    /// Keys of what the user has ticked.
    have: BTreeSet<String>,
    studio: Option<Studio>,
    open: Option<Open>,
}

fn tag(when: When) -> (Color32, &'static str) {
    match when {
        When::Always => (Color32::from_rgb(120, 230, 120), "any time"),
        When::Event => (Color32::from_rgb(250, 170, 90), "event"),
        When::Special => (Color32::GRAY, "special"),
    }
}

/// Largest size with the same shape that fits.
fn fit(size: Vec2, room: Vec2) -> Vec2 {
    size * (room.x / size.x).min(room.y / size.y)
}

impl CollectTab {
    pub fn load(saved: &str) -> Self {
        // 0.9 named most tarot cards "Tarot card 5 2".
        let fix = |l: &str| match l.strip_prefix("lobby/5/Tarot card ").and_then(|r| r.strip_suffix(" 2")) {
            Some(n) => format!("lobby/5/Tarot card {n}"),
            None => l.to_owned(),
        };
        Self { have: saved.lines().filter(|l| !l.is_empty()).map(fix).collect(), ..Default::default() }
    }
    pub fn saved(&self) -> String {
        self.have.iter().cloned().collect::<Vec<_>>().join("\n")
    }

    pub fn jump(&mut self, set: usize, name: String) {
        (self.set, self.find, self.missing, self.always) = (set, name, false, false);
    }

    /// Closes the large picture. Returns whether there was one.
    pub fn close(&mut self) -> bool {
        self.open.take().is_some()
    }

    pub fn show(&mut self, ui: &mut Ui, all: &[Item], data: &Path) {
        self.studio.get_or_insert_with(|| Studio::new(ui.ctx(), data)).collect(ui.ctx());
        let count = |set: usize| {
            let mine: Vec<_> = all.iter().filter(|i| i.set == set).collect();
            (mine.iter().filter(|i| self.have.contains(&i.key)).count(), mine.len())
        };
        let counts: Vec<_> = (0..SETS.len()).map(count).collect();
        ui.horizontal_wrapped(|ui| {
            for (i, name) in SETS.iter().enumerate().filter(|(i, _)| counts[*i].1 > 0) {
                ui.selectable_value(&mut self.set, i, format!("{name} {}/{}", counts[i].0, counts[i].1));
            }
        });
        ui.horizontal(|ui| {
            ui.add(egui::TextEdit::singleline(&mut self.find).hint_text("find").desired_width(150.0));
            ui.checkbox(&mut self.missing, "only what I miss");
            ui.checkbox(&mut self.always, "hide events, streams and staff");
            ui.checkbox(&mut self.detail, "show how to get them").on_hover_text("Larger, with the text. Without it all of them fit on one screen, and the text shows when you point at one.");
        });
        let (have, total) = counts[self.set];
        ui.add(egui::ProgressBar::new(have as f32 / total.max(1) as f32).text(format!("{have} of {total}")).desired_height(16.0));
        ui.weak(match self.set {
            4 | 5 => "Tick what you have. The game has no text on how to get these. Click a picture to see it large.",
            _ => "Tick what you have, the app cannot see your account. The text is the game's own. Click a picture to see it large.",
        });
        ui.separator();
        let find = self.find.to_lowercase();
        let rows: Vec<&Item> = all.iter().filter(|i| i.set == self.set && !(self.missing && self.have.contains(&i.key))
            && !(self.always && i.when != When::Always) && (i.name.to_lowercase().contains(&find) || i.how.to_lowercase().contains(&find))).collect();
        if rows.is_empty() {
            ui.weak("Nothing left here");
        }
        let gap = 8.0;
        // Cards are wide, everything else is about square.
        let (least, picture) = if self.set == 0 { (190.0, 0.56) } else { (170.0, 0.75) };
        let room = ui.available_size() - Vec2::new(12.0, 4.0);
        let fit = |least: f32| ((room.x + gap) / (least + gap)).floor().max(1.0);
        let size = |across: f32, small: bool| {
            let wide = ((room.x + gap) / across - gap).floor();
            Vec2::new(wide, wide * picture + if small { 40.0 } else if self.set > 3 { 46.0 } else { 92.0 })
        };
        let mut across = fit(least);
        if !self.detail {
            // As large as they can be with all of them on the screen.
            let most = fit(92.0);
            while across < most && (rows.len() as f32 / across).ceil() * (size(across, true).y + gap) > room.y {
                across += 1.0;
            }
        }
        let size = size(across, !self.detail);
        let wide = size.x;
        let across = across as usize;
        ui.spacing_mut().item_spacing = Vec2::splat(gap);
        egui::ScrollArea::vertical().id_salt(self.set).auto_shrink(false).show_rows(ui, size.y, rows.len().div_ceil(across), |ui, range| {
            for r in range {
                ui.horizontal(|ui| {
                    for i in rows.iter().skip(r * across).take(across) {
                        self.tile(ui, i, size, wide * picture);
                    }
                });
            }
        });
        self.large(ui, all);
    }

    fn tile(&mut self, ui: &mut Ui, i: &Item, size: Vec2, picture: f32) {
        let (area, _) = ui.allocate_exact_size(size, Sense::hover());
        let mut on = self.have.contains(&i.key);
        let line = if on { Color32::from_rgb(90, 190, 110) } else { ui.visuals().widgets.noninteractive.bg_stroke.color };
        ui.painter().rect(area, 6.0, ui.visuals().faint_bg_color, Stroke::new(if on { 2.0 } else { 1.0 }, line), egui::StrokeKind::Inside);
        let frame = egui::Rect::from_min_size(area.min, Vec2::new(size.x, picture)).shrink(6.0);
        let touch = ui.interact(frame, ui.scope_id().with(&i.key), Sense::click());
        let studio = self.studio.as_mut().unwrap();
        let note = |ui: &Ui, text: &str| {
            ui.painter().with_clip_rect(frame.intersect(ui.clip_rect())).text(frame.center(), Align2::CENTER_CENTER, text, FontId::proportional(12.0), ui.visuals().weak_text_color());
        };
        match i.art.main.as_ref().map(|a| studio.get(a, if self.set == 0 { THUMB * 3 / 2 } else { THUMB })) {
            None => note(ui, "no picture in the game files"),
            Some(Shot::Waiting) => note(ui, "..."),
            Some(Shot::Failed(e)) => {
                note(ui, "picture not readable");
                touch.clone().on_hover_text(e);
            }
            Some(Shot::Ready(t)) => {
                let at = egui::Rect::from_center_size(frame.center(), fit(t.resolution_vec2(), frame.size()));
                ui.painter().image(t.id(), at, egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), Color32::WHITE);
                if i.art.foil.is_some() || i.art.frames.len() > 1 {
                    let text = if i.art.foil.is_some() { "foil" } else { "moves" };
                    let g = ui.painter().layout_no_wrap(text.into(), FontId::proportional(11.0), Color32::WHITE);
                    let b = egui::Rect::from_min_size(frame.right_top() - Vec2::new(g.size().x + 8.0, 0.0), g.size() + Vec2::new(8.0, 2.0));
                    ui.painter().rect_filled(b, 3.0, Color32::from_black_alpha(170));
                    ui.painter().galley(b.min + Vec2::new(4.0, 1.0), g, Color32::WHITE);
                }
                if touch.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(format!("{}\n{}: {}", i.name, tag(i.when).1, i.how)).clicked() {
                    self.open = Some(Open { key: i.key.clone(), turned: (0.0, 0.0), drawn: None });
                }
            }
        }
        let text = egui::Rect::from_min_max(egui::pos2(area.min.x + 8.0, area.min.y + picture), area.max - Vec2::new(8.0, 4.0));
        let mut ui = ui.new_child(egui::UiBuilder::new().id_salt(&i.key).max_rect(text).layout(egui::Layout::top_down(egui::Align::Min)));
        ui.set_clip_rect(text.intersect(ui.clip_rect()));
        ui.spacing_mut().item_spacing.y = 2.0;
        let hint = format!("{}\n{}: {}", i.name, tag(i.when).1, i.how);
        let ticked = ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            let r = ui.checkbox(&mut on, "").on_hover_text(&hint);
            let name = egui::Label::new(RichText::new(&i.name).strong().size(if self.detail { 14.0 } else { 11.0 })).wrap().selectable(false).sense(Sense::click());
            let name = ui.add(name).on_hover_text(&hint);
            if name.clicked() {
                on = !on;
            }
            r.changed() || name.clicked()
        }).inner;
        if ticked {
            if on { self.have.insert(i.key.clone()); } else { self.have.remove(&i.key); }
        }
        if !self.detail {
            return;
        }
        let (colour, word) = tag(i.when);
        let mut job = egui::text::LayoutJob::default();
        job.append(word, 0.0, egui::TextFormat::simple(FontId::proportional(11.5), colour));
        job.append(&i.how, 6.0, egui::TextFormat::simple(FontId::proportional(11.5), ui.visuals().text_color()));
        job.wrap = egui::text::TextWrapping { max_width: text.width(), max_rows: if self.set > 3 { 1 } else { 5 }, ..Default::default() };
        ui.add(egui::Label::new(job).selectable(false)).on_hover_text(&i.how);
    }

    /// The window with one item, large. Trophies can be turned with the mouse.
    fn large(&mut self, ui: &mut Ui, all: &[Item]) {
        let Some(open) = &mut self.open else { return };
        let Some(i) = all.iter().find(|i| i.key == open.key) else { return self.open = None };
        let Some(main) = &i.art.main else { return self.open = None };
        let studio = self.studio.as_mut().unwrap();
        let ctx = ui.ctx().clone();
        let room = ctx.content_rect().size() * Vec2::new(0.8, 0.62);
        let full = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
        let mut stay = true;
        egui::Window::new(&i.name).id(egui::Id::unique("collect large")).open(&mut stay).collapsible(false).resizable(false)
            .anchor(Align2::CENTER_CENTER, Vec2::ZERO).show(&ctx, |ui| {
                ui.set_max_width(room.x);
                if let Art::Model(_) = main {
                    let side = room.x.min(room.y).min(620.0);
                    let (area, drag) = ui.allocate_exact_size(Vec2::splat(side), Sense::drag());
                    open.turned.0 -= drag.drag_delta().x * 0.01;
                    open.turned.1 += drag.drag_delta().y * 0.01;
                    match studio.models.get(main) {
                        None => {
                            studio.get(main, 0);
                            ui.put(area, egui::Spinner::new());
                        }
                        Some(m) => {
                            // Rougher while it turns, so it stays smooth.
                            let dots = (side * ctx.pixels_per_point()) as usize;
                            open.turned.1 = (m.view.1 + open.turned.1).clamp(-1.55, 1.55) - m.view.1;
                            let want = (m.view.0 + open.turned.0, m.view.1 + open.turned.1, if drag.dragged() { dots / 2 } else { dots });
                            if open.drawn.as_ref().is_none_or(|d| d.0 != want) {
                                open.drawn = Some((want, texture(&ctx, &m.draw((want.0, want.1), want.2))));
                            }
                            ui.painter().image(open.drawn.as_ref().unwrap().1.id(), area, full, Color32::WHITE);
                        }
                    }
                    ui.weak("Drag to turn it.");
                } else {
                    let step = (ui.input(|i| i.time) * 24.0) as usize;
                    let ready = i.art.frames.iter().filter(|a| matches!(studio.get(a, LARGE), Shot::Ready(_))).count();
                    let moving = ready > 1 && ready == i.art.frames.len();
                    let now = if moving { &i.art.frames[step % ready] } else { main };
                    if moving {
                        ctx.request_repaint_after(std::time::Duration::from_millis(20));
                    }
                    let room = if i.art.foil.is_some() { Vec2::new(room.x, room.y / 2.0) } else { room };
                    let small = main;
                    let mut shown = |ui: &mut Ui, art: &Art, small: Option<&Art>| {
                        let size = match studio.get(art, LARGE) {
                            Shot::Ready(t) => Some((t.id(), t.resolution_vec2())),
                            Shot::Failed(e) => { ui.weak(format!("not readable: {e}")); return }
                            Shot::Waiting => None,
                        };
                        let size = size.or_else(|| match studio.shots.get(&(small?.clone(), THUMB)) {
                            Some(Shot::Ready(t)) => Some((t.id(), t.resolution_vec2())),
                            _ => None,
                        });
                        match size {
                            Some((id, size)) => ui.add(egui::Image::new((id, fit(size, Vec2::new(room.x.min(size.x * 2.0), room.y.min(size.y * 2.0)))))),
                            None => ui.spinner(),
                        };
                    };
                    shown(ui, now, Some(small));
                    if let Some(f) = &i.art.foil {
                        ui.weak("The layer that shines in the game:");
                        shown(ui, f, None);
                    }
                }
                let (colour, word) = tag(i.when);
                ui.horizontal_wrapped(|ui| {
                    ui.colored_label(colour, word);
                    ui.label(&i.how);
                });
                let mut on = self.have.contains(&i.key);
                if ui.checkbox(&mut on, "I have it").changed() {
                    if on { self.have.insert(i.key.clone()); } else { self.have.remove(&i.key); }
                }
            });
        if !stay {
            self.open = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cards() {
        let text: HashMap<String, String> = [
            ("Custom_Slot_IDBadge_Recruit_Desc", "Card 1: Get promoted to Prestige Level 1.\n\nCard 2: Get promoted to Prestige Level 11."),
            ("ID_Recruit", "Recruit"), ("ID_Keeper", "Lighthouse Keeper"),
            ("Custom_Slot_SpecialBadge_LighthouseKeeper_Desc", "Complete the 'Lighthouse Keeper' challenge on the Event Board."),
            ("Custom_Slot_IDBadge_Officer_Desc", "Become a Phasmophobia Discord Staff Member.\n\nPlease note: at your own risk."),
        ].map(|(a, b)| (a.into(), b.into())).into();
        let all = items(&text);
        assert_eq!(all.len(), 4);
        let r: Vec<_> = all.iter().filter(|i| i.name.starts_with("Recruit")).collect();
        assert_eq!((r[0].name.as_str(), r[1].how.as_str(), r[1].when), ("Recruit 1", "Get promoted to Prestige Level 11.", When::Always));
        assert!(all.iter().any(|i| i.set == 1 && i.name == "Lighthouse Keeper" && i.when == When::Always));
        assert!(all.iter().any(|i| i.when == When::Special && !i.how.contains("note")));
    }

    #[test]
    fn ticks_are_kept() {
        let t = CollectTab::load("a#1\nb#2\n");
        assert_eq!(t.saved(), "a#1\nb#2");
        assert_eq!(CollectTab::load("lobby/5/Tarot card 5 2\nlobby/5/Hand bone 2").saved(), "lobby/5/Hand bone 2\nlobby/5/Tarot card 5");
    }
}
