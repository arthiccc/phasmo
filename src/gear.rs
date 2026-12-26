//! The objectives on the van's board and the equipment store.
use std::collections::HashMap;
use std::path::Path;

use eframe::egui::{self, Align2, Color32, FontId, Rect, RichText, Sense, Ui, Vec2};

use crate::game::{fields, objects, Game, Map, Res};
use crate::level::{ptrs, Sprite};
use crate::demo::{self, Look};
use crate::items;
use crate::flow;
use crate::kit::{self, Kits};
use crate::photo::{Album, Key};
use crate::voice::Voices;
use crate::unity::SerializedFile;

const GREEN: Color32 = Color32::from_rgb(120, 200, 130);
const AMBER: Color32 = Color32::from_rgb(230, 180, 90);
/// How many side objectives the game draws for a contract.
pub const DRAWN: usize = 3;

#[derive(Clone, Debug, PartialEq)]
pub struct Objective {
    /// The game's own number for what completes it.
    pub kind: i32,
    pub text: String,
    pub level: i32,
    pub reward: i32,
}

#[derive(Clone, Debug, Default)]
pub struct Board {
    /// Naming the ghost, by map size.
    pub ghost: [i32; 3],
    /// Finding the bone, by map size.
    pub bone: [i32; 3],
    pub side: Vec<Objective>,
}

fn objective(raw: &[u8], text: &HashMap<String, String>) -> Res<Objective> {
    let (mut c, name) = fields(raw)?;
    let kind = c.i32()?;
    let key = c.string()?;
    c.i32()?; // needs more than one player: no objective uses it
    let (level, reward) = (c.i32()?, c.i32()?);
    Ok(Objective { kind, text: text.get(&key).cloned().unwrap_or(name), level, reward })
}

/// The handwriting font of the game's board.
// stole the ghost hunters handwriting. it was already on ur disk so its fine
pub fn handwriting(data: &Path) -> Res<Vec<u8>> {
    const FONT: i32 = 128;
    let mut f = SerializedFile::open(&data.join("sharedassets0.assets"))?;
    let ids: Vec<i64> = f.objects.iter().filter(|o| o.class_id == FONT).map(|o| o.path_id).collect();
    for id in ids {
        let raw = f.raw(id)?;
        if !crate::unity::Cursor::new(&raw).string()?.starts_with("Caveat") {
            continue;
        }
        // The font file sits inside with its length in front.
        for at in (4..raw.len().saturating_sub(4)).step_by(4) {
            let size = u32::from_le_bytes(raw[at - 4..at].try_into()?) as usize;
            if (raw[at..].starts_with(&[0, 1, 0, 0]) || raw[at..].starts_with(b"OTTO")) && size > 10_000 && at + size <= raw.len() {
                return Ok(raw[at..at + size].to_vec());
            }
        }
    }
    Err("the game has no handwriting font".into())
}

/// Reads the board of the first map that has one. They all use the same list.
pub fn board(data: &Path, names: &HashMap<i64, String>, maps: &[Map], text: &HashMap<String, String>) -> Res<Board> {
    for level in maps.iter().filter_map(|m| m.level) {
        let Ok(mut f) = SerializedFile::open(&data.join(format!("level{level}"))) else { continue };
        let Some(raw) = objects(&mut f, names, "ObjectiveManager")?.into_iter().next() else { continue };
        let (mut c, _) = fields(&raw)?;
        let mut list = (0..6).map(|_| c.ptr()).collect::<Result<Vec<_>, _>>()?;
        list.extend(ptrs(&mut c)?);
        let mut files: HashMap<i32, SerializedFile> = HashMap::new();
        let mut out = Vec::new();
        for (file, id) in list {
            if !files.contains_key(&file) {
                let name = f.externals.get((file as usize).wrapping_sub(1)).ok_or("bad file number")?;
                files.insert(file, SerializedFile::open(&data.join(name))?);
            }
            out.push(objective(&files.get_mut(&file).unwrap().raw(id)?, text)?);
        }
        let of = |from: usize| [out[from].reward, out[from + 1].reward, out[from + 2].reward];
        let (ghost, bone) = (of(0), of(3));
        let mut side = out.split_off(6);
        side.sort_by_key(|o| (o.level, o.text.clone()));
        return Ok(Board { ghost, bone, side });
    }
    Err("no map with an objective board".into())
}

/// What to bring, what to do, and when in the contract: 0 at once, 1 before the first hunt, 2 in a hunt, 3 late.
fn how(kind: i32) -> (&'static [&'static str], &'static str, u8) {
    match kind {
        0 => (&["Firelight", "Igniter"], "Light a Firelight in the ghost's room and leave it on the floor. Wait until the ghost blows it out. A lit lighter in your hand counts too.", 1),
        1 => (&["Parabolic Microphone"], "Point it at the ghost's room from the hallway and wait for a ghost sound. It also helps to find the room.", 0),
        2 => (&["EMF Reader", "Photo Camera"], "Put the EMF Reader on the floor in its room. When it lights up, take a photo of the reader.", 1),
        3 => (&["Incense"], "Someone has to be chased and live. Know your hiding spot, let the ghost see you, then hide until the hunt ends.", 2),
        4 => (&["Photo Camera"], "Take a photo while you can see the ghost: in a ghost event, or in a hunt from a safe spot.", 1),
        6 => (&["Motion Sensor"], "Put it in the doorway of the ghost's room. The ghost has to walk through it, not you.", 0),
        7 => (&["Crucifix"], "Put it on the floor in the middle of the ghost's room before sanity gets low. It counts when it burns, so when it stops a hunt.", 1),
        8 => (&[], "Do this last. Stay in the dark without pills until the team average is below 25%. The ghost can hunt by then.", 3),
        9 => (&["Incense", "Igniter"], "Burn incense in the ghost's room, close to the ghost.", 1),
        10 => (&["Incense", "Igniter"], "Burn it in a hunt while the ghost is chasing someone. Outside a hunt, or while it only searches, it does not count.", 2),
        11 => (&[], "Be near the ghost when it shows itself. Stay close to its room.", 1),
        14 => (&["Video Camera"], "Film while you can see the ghost, in a ghost event or in a hunt from a safe spot.", 1),
        15 => (&["Photo Camera"], "3 different things, not the same thing 3 times. Easy ones: a fingerprint, dirty water, a thrown object, the bone.", 1),
        16 => (&["Video Camera"], "3 different things on video, not the same thing 3 times. Orbs, D.O.T.S and moving items are easy ones.", 1),
        17 => (&["Sound Recorder"], "2 different ghost sounds, not the same sound twice. Leave it near its room and record when it hears something.", 1),
        _ => (&[], "Follow the text on the board.", 1),
    }
}

/// Pairs that go together.
pub fn together(picked: &[i32]) -> Vec<&'static str> {
    let has = |k: &[i32]| k.iter().all(|x| picked.contains(x));
    let mut out = Vec::new();
    if has(&[3, 10]) {
        out.push("One hunt does two: let it chase you, burn incense in its face, then hide until it is over.");
    }
    if has(&[4, 11]) {
        out.push("Take the photo during the ghost event, and both are done.");
    }
    if has(&[14, 11]) {
        out.push("Film the ghost event, and both are done.");
    }
    if has(&[7, 8]) {
        out.push("Low sanity makes it try to hunt more, so the crucifix gets used sooner. Put it down before you go dark.");
    }
    if has(&[7, 3]) || has(&[7, 10]) {
        out.push("A crucifix stops the hunt you need. Do the crucifix first, then pick it up or wait until it is used up.");
    }
    out
}

/// The objectives of this contract.
#[derive(Default)]
pub struct BoardTab {
    /// Kind, and whether it is done.
    pub picked: Vec<(i32, bool)>,
    /// The list stays open although three are picked.
    change: bool,
}

impl BoardTab {
    pub fn clear(&mut self) {
        self.picked.clear();
    }

    /// The short list to tick off, for the side.
    pub fn ticks(&mut self, ui: &mut Ui, board: &Board) {
        for (kind, done) in &mut self.picked {
            let Some(o) = board.side.iter().find(|o| o.kind == *kind) else { continue };
            let text = RichText::new(&o.text);
            ui.checkbox(done, if *done { text.strikethrough().weak() } else { text }).on_hover_text(how(*kind).1);
        }
    }

    /// The board from the van: name and answer on top, the three objectives pinned below it.
    pub fn show(&mut self, ui: &mut Ui, board: &Board, map: &Map, level: &mut i32, name: &mut String, alone: &mut bool) {
        if board.side.is_empty() {
            ui.label("The objectives could not be read from this game version.");
            return;
        }
        egui::ScrollArea::vertical().id_salt("board").auto_shrink(false).show(ui, |ui| {
            ui.set_max_width(ui.available_width().min(1240.0) - 8.0);
            self.cork(ui, board, name, alone);
            ui.add_space(10.0);
            let full = self.picked.len() == DRAWN;
            if !full || self.change {
                self.choose(ui, board, level);
            } else if ui.button("Change the objectives").clicked() {
                self.change = true;
            }
            ui.add_space(10.0);
            self.notes(ui, board, map);
        });
    }

    // pepe silvia lives here
    fn cork(&mut self, ui: &mut Ui, board: &Board, name: &mut String, alone: &mut bool) {
        let behind = ui.painter().add(egui::Shape::Noop);
        let area = egui::Frame::new().inner_margin(20.0).show(ui, |ui| {
            let wide = ui.available_width();
            let gap = 16.0;
            // Name and answer, as on the board.
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                let left = (wide - gap) * 0.6;
                strip(ui, left, 44.0, 0, |ui| {
                    ui.label(hand("Ghost:", 24.0));
                    ui.add(egui::TextEdit::singleline(name).font(font(24.0)).text_color(INK).frame(egui::Frame::NONE)
                        .hint_text(hand("type its name", 24.0).color(Color32::from_gray(140))).desired_width(f32::INFINITY));
                });
                strip(ui, wide - gap - left, 44.0, 1, |ui| {
                    if wide > 640.0 {
                        ui.label(hand("Responds to:", 24.0));
                    }
                    let who = if *alone { "People who are alone" } else { "Everyone" };
                    if ui.add(egui::Label::new(hand(who, 24.0).underline()).selectable(false).sense(Sense::click())).on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text("Click to switch").clicked() {
                        *alone = !*alone;
                    }
                });
            });
            ui.add_space(20.0);
            // The three objectives next to each other, or below each other when there is no room.
            let columns = if wide > 620.0 { DRAWN } else { 1 };
            let each = (wide - gap * (columns - 1) as f32) / columns as f32;
            let mut order: Vec<usize> = (0..self.picked.len()).collect();
            order.sort_by_key(|i| how(self.picked[*i].0).2);
            let slots: Vec<Option<usize>> = (0..DRAWN).map(|i| order.get(i).copied()).collect();
            let mut remove = None;
            for line in slots.chunks(columns).enumerate() {
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = gap;
                    for (k, slot) in line.1.iter().enumerate() {
                        ui.vertical(|ui| {
                            ui.set_width(each);
                            let n = line.0 * columns + k;
                            let Some(i) = *slot else {
                                empty(ui, each);
                                return;
                            };
                            if self.pinned(ui, board, i, each, n) {
                                remove = Some(i);
                            }
                        });
                    }
                });
                ui.add_space(8.0);
            }
            if let Some(i) = remove {
                self.picked.remove(i);
            }
        }).response.rect;
        ui.painter().set(behind, board_back(area));
    }

    /// One objective with the note that says how to do it. Returns whether it was taken off.
    fn pinned(&mut self, ui: &mut Ui, board: &Board, i: usize, each: f32, n: usize) -> bool {
        let (kind, done) = self.picked[i];
        let Some(o) = board.side.iter().find(|o| o.kind == kind) else { return false };
        let mut off = false;
        let area = strip(ui, each, 94.0, n + 2, |ui| {
            let room = ui.available_width() - 44.0;
            ui.allocate_ui_with_layout(Vec2::new(room, 78.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                ui.add(egui::Label::new(if done { hand(&o.text, 21.0).color(Color32::from_gray(130)) } else { hand(&o.text, 21.0) }).wrap().selectable(false));
            });
            let (box_, touch) = ui.allocate_exact_size(Vec2::splat(36.0), Sense::click());
            if done {
                // The same red mark for a finished one as in the game.
                let pen = egui::Stroke::new(4.0, MARK);
                ui.painter().line_segment([box_.min + Vec2::new(4.0, 19.0), box_.min + Vec2::new(13.0, 30.0)], pen);
                ui.painter().line_segment([box_.min + Vec2::new(13.0, 30.0), box_.min + Vec2::new(33.0, 3.0)], pen);
            } else {
                ui.painter().rect_stroke(box_.shrink(6.0), 3.0, egui::Stroke::new(if touch.hovered() { 2.5 } else { 1.5 }, Color32::from_gray(if touch.hovered() { 60 } else { 140 })), egui::StrokeKind::Inside);
            }
            if touch.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(if done { "Not done yet" } else { "Done" }).clicked() {
                self.picked[i].1 = !done;
            }
        });
        // Take it off the board again.
        let corner = Rect::from_center_size(area.right_top() + Vec2::new(-10.0, 10.0), Vec2::splat(16.0));
        let touch = ui.interact(corner, ui.scope_id().with(("off", kind)), Sense::click()).on_hover_text("Take it off");
        let c = if touch.hovered() { MARK } else { Color32::from_gray(150) };
        for (a, b) in [((-4.0, -4.0), (4.0, 4.0)), ((-4.0, 4.0), (4.0, -4.0))] {
            ui.painter().line_segment([corner.center() + Vec2::from(a), corner.center() + Vec2::from(b)], egui::Stroke::new(1.5, c));
        }
        if touch.clicked() {
            off = true;
        }
        if !done {
            ui.add_space(4.0);
            let (gear, steps, _) = how(kind);
            egui::Frame::new().fill(STICKY).inner_margin(12.0).shadow(shadow()).show(ui, |ui| {
                ui.set_width(each - 24.0);
                ui.visuals_mut().override_text_color = Some(INK);
                if !gear.is_empty() {
                    ui.label(RichText::new(format!("Bring: {}", gear.join(", "))).strong().color(INK));
                }
                ui.label(steps);
            });
        }
        off
    }

    fn choose(&mut self, ui: &mut Ui, board: &Board, level: &mut i32) {
        ui.horizontal_wrapped(|ui| {
            let left = DRAWN - self.picked.len();
            ui.heading(match left {
                0 => "Change the objectives".to_owned(),
                1 => "Pick the last one from your board".to_owned(),
                n => format!("Pick the {n} from your board"),
            });
            if left == 0 && ui.button("Done").clicked() {
                self.change = false;
            }
            my_level(ui, level);
        });
        ui.add_space(4.0);
        let columns = ((ui.available_width() / 380.0) as usize).clamp(1, 3);
        let each = (ui.available_width() - 10.0 * (columns - 1) as f32) / columns as f32;
        for line in board.side.chunks(columns) {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                for o in line {
                    self.choice(ui, o, *level, each);
                }
            });
        }
    }

    fn choice(&mut self, ui: &mut Ui, o: &Objective, level: i32, width: f32) {
        let on = self.picked.iter().position(|p| p.0 == o.kind);
        let locked = level > 0 && o.level > level;
        let (area, touch) = ui.allocate_exact_size(Vec2::new(width, 38.0), Sense::click());
        let touch = touch.on_hover_cursor(egui::CursorIcon::PointingHand);
        let paint = ui.painter().with_clip_rect(area.expand(2.0).intersect(ui.clip_rect()));
        let faded = on.is_some() || locked;
        paint.rect_filled(area, 1.0, if touch.hovered() { Color32::WHITE } else if faded { Color32::from_gray(120) } else { PAPER });
        let right = if on.is_some() { "on the board".to_owned() } else if locked { format!("level {}", o.level) } else { format!("${}", o.reward) };
        let right = paint.layout_no_wrap(right, FontId::proportional(12.5), Color32::from_gray(if faded { 50 } else { 90 }));
        let room = width - right.size().x - 30.0;
        let mut line = paint.layout_no_wrap(o.text.clone(), font(18.5), INK);
        if line.size().x > room {
            line = paint.layout_no_wrap(o.text.clone(), font(18.5 * room / line.size().x), INK);
        }
        paint.galley(egui::pos2(area.min.x + 10.0, area.center().y - line.size().y / 2.0), line, INK);
        paint.galley(egui::pos2(area.max.x - 10.0 - right.size().x, area.center().y - right.size().y / 2.0), right, INK);
        if touch.clicked() {
            match on {
                Some(i) => { self.picked.remove(i); }
                None => {
                    // The board never has more, so a new one replaces the oldest.
                    if self.picked.len() == DRAWN {
                        self.picked.remove(0);
                    }
                    self.picked.push((o.kind, false));
                    self.change &= self.picked.len() < DRAWN;
                }
            }
        }
    }

    /// Shortcuts and pay.
    fn notes(&mut self, ui: &mut Ui, board: &Board, map: &Map) {
        let kinds: Vec<i32> = self.picked.iter().map(|p| p.0).collect();
        let pairs = together(&kinds);
        if !pairs.is_empty() {
            ui.label(RichText::new("Save time").strong().size(16.0));
            for p in pairs {
                ui.colored_label(GREEN, format!("\u{2022} {p}"));
            }
            ui.add_space(8.0);
        }
        let size = map.size.clamp(0, 2) as usize;
        let side: i32 = self.picked.iter().filter_map(|p| board.side.iter().find(|o| o.kind == p.0)).map(|o| o.reward).sum();
        ui.label(RichText::new("Pay").strong().size(16.0));
        ui.label(format!("Name the ghost ${} on this {} map, bone ${}{}", board.ghost[size], ["small", "medium", "large"][size], board.bone[size],
            if side > 0 { format!(", your objectives ${side}") } else { String::new() }));
        ui.weak("Objectives and pay are from the game files, before any bonus. How to do them is advice.");
    }
}

const PAPER: Color32 = Color32::from_rgb(250, 250, 242);
const STICKY: Color32 = Color32::from_rgb(250, 226, 130);
const INK: Color32 = Color32::from_rgb(35, 33, 38);
/// The colour of the check mark on the game's board.
const MARK: Color32 = Color32::from_rgb(189, 46, 46);

/// The handwriting of the game's board, or the normal font if the game no longer has it.
pub const HAND: &str = "hand";

fn font(size: f32) -> FontId {
    FontId::new(size, egui::FontFamily::Name(HAND.into()))
}

fn hand(text: &str, size: f32) -> RichText {
    RichText::new(text).font(font(size)).color(INK)
}

fn shadow() -> egui::Shadow {
    egui::Shadow { offset: [2, 4], blur: 8, spread: 0, color: Color32::from_black_alpha(110) }
}

/// A strip of paper with a pin in it.
fn strip(ui: &mut Ui, width: f32, height: f32, n: usize, add: impl FnOnce(&mut Ui)) -> Rect {
    let area = egui::Frame::new().fill(PAPER).inner_margin(egui::Margin::symmetric(14, 6)).shadow(shadow()).show(ui, |ui| {
        ui.set_width(width - 28.0);
        ui.set_height(height - 12.0);
        ui.horizontal_centered(add);
    }).response.rect;
    let pins = [Color32::from_rgb(200, 50, 45), Color32::from_rgb(60, 110, 200), Color32::from_rgb(225, 180, 40), Color32::from_rgb(60, 150, 80)];
    let at = egui::pos2(area.center().x, area.min.y);
    ui.painter().circle_filled(at + Vec2::new(1.5, 3.0), 6.0, Color32::from_black_alpha(90));
    ui.painter().circle_filled(at, 6.0, pins[n % pins.len()]);
    ui.painter().circle_filled(at + Vec2::new(-2.0, -2.0), 1.8, Color32::from_white_alpha(150));
    area
}

fn empty(ui: &mut Ui, width: f32) {
    let (area, _) = ui.allocate_exact_size(Vec2::new(width, 94.0), Sense::hover());
    let pen = egui::Stroke::new(1.5, Color32::from_black_alpha(110));
    let edge = [area.left_top(), area.right_top(), area.right_bottom(), area.left_bottom(), area.left_top()];
    ui.painter().extend(egui::Shape::dashed_line(&edge, pen, 8.0, 6.0));
    ui.painter().text(area.center(), Align2::CENTER_CENTER, "pick one below", font(22.0), Color32::from_black_alpha(170));
}

/// Cork with a wooden frame, drawn here so it needs no picture.
fn board_back(area: Rect) -> egui::Shape {
    let mut out = vec![
        egui::Shape::rect_filled(area, 6.0, Color32::from_rgb(72, 48, 30)),
        egui::Shape::rect_filled(area.shrink(7.0), 2.0, Color32::from_rgb(176, 130, 84)),
    ];
    let inside = area.shrink(9.0);
    let mut seed = 7u32;
    let mut roll = || {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        (seed >> 8) as f32 / (1u32 << 24) as f32
    };
    let grains = (inside.area() / 260.0).min(3500.0) as usize;
    for _ in 0..grains {
        let at = egui::pos2(inside.min.x + roll() * inside.width(), inside.min.y + roll() * inside.height());
        let dark = roll() > 0.4;
        let size = Vec2::new(1.0 + roll() * 3.0, 1.0 + roll() * 1.8);
        out.push(egui::Shape::rect_filled(Rect::from_min_size(at, size), 1.0, if dark { Color32::from_rgba_unmultiplied(110, 72, 40, 120) } else { Color32::from_rgba_unmultiplied(214, 172, 122, 130) }));
    }
    egui::Shape::Vec(out)
}

fn my_level(ui: &mut Ui, level: &mut i32) {
    ui.horizontal(|ui| {
        ui.label("My level");
        ui.add(egui::DragValue::new(level).range(0..=9999).speed(0.3)).on_hover_text("Type your level, and what you do not have yet turns grey. 0 is off.");
    });
}

#[derive(Clone, Debug)]
pub struct Tier {
    pub name: String,
    pub tier: i32,
    /// Price of one.
    pub cost: i32,
    /// One-time price to unlock this tier.
    pub upgrade: i32,
    pub level: i32,
    pub most: i32,
    pub consumable: bool,
    pub icon: Option<Sprite>,
    /// Good or bad, what, and the value.
    pub features: Vec<(bool, String, String)>,
    pub about: String,
}

/// All tiers of one item.
#[derive(Clone, Debug)]
pub struct Item {
    pub name: String,
    pub tiers: Vec<Tier>,
}

fn tier(raw: &[u8], text: &HashMap<String, String>, own: &str, externals: &[String]) -> Res<Tier> {
    let (mut c, object) = fields(raw)?;
    c.i32()?; // kind of equipment
    // The game counts them from 0.
    let tier = c.i32()? + 1;
    let key = c.string()?;
    let about = c.string()?;
    c.string()?; // story
    let (cost, upgrade, level) = (c.i32()?, c.i32()?, c.i32()?);
    c.i32()?; // free ones in the van
    let most = c.i32()?;
    let consumable = c.i32()? != 0;
    if !(0..=5).contains(&tier) || !(0..1_000_000).contains(&cost) || !(0..1_000_000).contains(&upgrade) || !(0..1000).contains(&level) {
        return Err("the store data looks different in this game version".into());
    }
    let sprite = |(file, id): (i32, i64)| -> Option<Sprite> {
        let name = if file == 0 { own } else { externals.get((file as usize).wrapping_sub(1))? };
        (id != 0).then(|| (name.to_owned(), id))
    };
    let icon = sprite(c.ptr()?);
    c.ptr()?; // blueprint
    c.ptr()?; // unlock picture
    let mut features = Vec::new();
    for _ in 0..c.count()?.min(40) {
        let good = c.i32()? != 0;
        let key = c.string()?;
        c.ptr()?; // icon
        let (kind, number, quality) = (c.i32()?, c.f32()?, c.f32()?);
        let show = |v: f32| format!("{}", (v * 100.0).round() / 100.0);
        let value = match kind {
            1 => show(number),
            2 => show(quality),
            _ => String::new(),
        };
        let name = [key.clone(), format!("EquipmentFeature_{key}")].iter().find_map(|k| text.get(k)).cloned().unwrap_or(key);
        features.push((good, name.trim_end_matches(" (s)").to_owned(), if name.ends_with(" (s)") && !value.is_empty() { format!("{value} s") } else { value }));
    }
    let name = [key.clone(), format!("Equipment_{key}")].iter().find_map(|k| text.get(k)).cloned().unwrap_or(if key.is_empty() { object } else { key });
    Ok(Tier { name, tier, cost, upgrade, level, most, consumable, icon, features, about: text.get(&about).cloned().unwrap_or_default() })
}

/// Reads what the shop in the lobby sells.
pub fn store(data: &Path, names: &HashMap<i64, String>, text: &HashMap<String, String>) -> Res<Vec<Item>> {
    let mut lobby = SerializedFile::open(&data.join("level2"))?;
    let mut files: HashMap<i32, (String, SerializedFile)> = HashMap::new();
    let mut out: Vec<Item> = Vec::new();
    for raw in objects(&mut lobby, names, "StoreEquipment")? {
        let (mut c, _) = fields(&raw)?;
        ptrs(&mut c)?; // the buttons
        let mut tiers = Vec::new();
        for (file, id) in ptrs(&mut c)? {
            if id == 0 {
                continue;
            }
            if !files.contains_key(&file) {
                let name = lobby.externals.get((file as usize).wrapping_sub(1)).ok_or("bad file number")?.clone();
                let f = SerializedFile::open(&data.join(&name))?;
                files.insert(file, (name, f));
            }
            let (own, f) = files.get_mut(&file).unwrap();
            let raw = f.raw(id)?;
            tiers.push(tier(&raw, text, own, &f.externals)?);
        }
        if let Some(name) = tiers.first().map(|t| t.name.clone()) {
            if !out.iter().any(|i| i.name == name) {
                out.push(Item { name, tiers });
            }
        }
    }
    if out.is_empty() {
        return Err("the store is empty".into());
    }
    out.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(out)
}

fn money(v: i32) -> String {
    let s = v.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    format!("${out}")
}

/// The three tiers of an item as pictures to click, for pages that only need to pick one.
pub fn tier_pictures(ui: &mut Ui, g: &Game, album: &mut Album, item: &str, picked: &mut usize) {
    let found = g.store.as_ref().ok().and_then(|s| s.iter().find(|i| i.name == item));
    for n in 0..3 {
        let Some(icon) = found.and_then(|i| i.tiers.get(n)).and_then(|t| t.icon.clone()) else {
            ui.selectable_value(picked, n, format!("Tier {}", roman(n as i32 + 1)));
            continue;
        };
        let (area, touch) = ui.allocate_exact_size(Vec2::new(122.0, 74.0), Sense::click());
        let on = *picked == n;
        ui.painter().rect_filled(area, 5.0, Color32::BLACK);
        album.icon(ui, &g.data, &Key::Icon(icon), Rect::from_min_max(area.min, area.max - Vec2::new(0.0, 14.0)).shrink(2.0));
        ui.painter().text(area.center_bottom() - Vec2::new(0.0, 9.0), Align2::CENTER_CENTER, format!("Tier {}", roman(n as i32 + 1)), FontId::proportional(12.5), if on { Color32::WHITE } else { Color32::from_gray(170) });
        ui.painter().rect_stroke(area, 5.0, egui::Stroke::new(2.0, if on { AMBER } else if touch.hovered() { Color32::from_gray(140) } else { Color32::from_gray(50) }), egui::StrokeKind::Inside);
        let touch = touch.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_ui(|ui| {
            if demo::has(item) {
                demo::show(ui, item, n, &Look { emf: 5, pill: 0 }, Vec2::new(360.0, 170.0));
            }
            if let Some(i) = items::about(item) {
                ui.set_max_width(360.0);
                ui.label(i.tiers[n]);
            }
        });
        if touch.clicked() {
            *picked = n;
        }
    }
}

/// The parts of an item's page.
#[derive(Clone, Copy)]
enum Part {
    See,
    How,
    Hear,
    Look,
    Finds,
    Special,
    Text,
}

pub struct StoreTab {
    picked: usize,
    tier: usize,
    find: String,
    /// The level the EMF Reader shows, or 0 to go through all of them.
    emf: usize,
}

impl Default for StoreTab {
    fn default() -> Self {
        Self { picked: 0, tier: 0, find: String::new(), emf: 0 }
    }
}

impl StoreTab {
    pub fn jump(&mut self, item: usize) {
        (self.picked, self.find) = (item, String::new());
    }
    pub fn show(&mut self, ui: &mut Ui, g: &Game, level: &mut i32, album: &mut Album, kits: &mut Kits, voices: &mut Voices, pill: i32) {
        if let Err(e) = &g.store {
            ui.label(format!("The store could not be read: {e}"));
            return;
        }
        let list = g.store.as_ref().unwrap();
        ui.horizontal_wrapped(|ui| {
            ui.heading("Store");
            ui.add(egui::TextEdit::singleline(&mut self.find).hint_text("find an item").desired_width(150.0));
            my_level(ui, level);
            // What opens next.
            if *level > 0 {
                let mut next: Vec<(i32, String)> = list.iter().flat_map(|i| i.tiers.iter().filter(|t| t.level > *level).map(|t| (t.level, format!("{} {}", i.name, roman(t.tier))))).collect();
                next.sort();
                if let Some((at, _)) = next.first() {
                    let names: Vec<&str> = next.iter().filter(|n| n.0 == *at).map(|n| n.1.as_str()).collect();
                    ui.colored_label(AMBER, format!("Next, at level {at}: {}", names.join(", ")));
                }
            }
        });
        ui.add_space(4.0);
        // "dots" finds D.O.T.S.
        let plain = |s: &str| s.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect::<String>();
        let find = plain(&self.find);
        let height = ui.available_height();
        // All items at once: two columns when the window is wide.
        let two = ui.available_width() > 1200.0;
        let side = if two { 470.0 } else { (ui.available_width() * 0.34).clamp(230.0, 400.0) };
        ui.horizontal_top(|ui| {
            ui.allocate_ui_with_layout(Vec2::new(side, height), egui::Layout::top_down(egui::Align::Min), |ui| {
                ui.set_width(side);
                egui::ScrollArea::vertical().id_salt("store").auto_shrink(false).show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 4.0;
                    let hits: Vec<usize> = list.iter().enumerate().filter(|(_, i)| plain(&i.name).contains(&find)).map(|(n, _)| n).collect();
                    // The page follows the search.
                    if !hits.is_empty() && !hits.contains(&self.picked) {
                        self.picked = hits[0];
                    }
                    if two {
                        let rows = list.len().div_ceil(2) as f32;
                        let tall = ((height - 6.0) / rows - 4.0).clamp(46.0, 80.0);
                        for pair in hits.chunks(2) {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 4.0;
                                for n in pair {
                                    self.row(ui, *n, &list[*n], *level, &g.data, album, Vec2::new((side - 16.0) / 2.0, tall));
                                }
                            });
                        }
                    } else {
                        for n in hits {
                            let size = Vec2::new(ui.available_width() - 10.0, 64.0);
                            self.row(ui, n, &list[n], *level, &g.data, album, size);
                        }
                    }
                });
            });
            ui.separator();
            ui.vertical(|ui| {
                egui::ScrollArea::vertical().id_salt(("item", self.picked)).auto_shrink(false).show(ui, |ui| {
                    ui.set_max_width(ui.available_width() - 6.0);
                    if let Some(i) = list.get(self.picked) {
                        self.page(ui, g, i, *level, album, kits, voices, pill);
                    }
                });
            });
        });
    }

    #[allow(clippy::too_many_arguments)]
    fn row(&mut self, ui: &mut Ui, n: usize, item: &Item, level: i32, data: &Path, album: &mut Album, size: Vec2) {
        let (area, touch) = ui.allocate_exact_size(size, Sense::click());
        let small = size.x < 260.0;
        let v = ui.visuals().clone();
        let on = self.picked == n;
        ui.painter().rect_filled(area, 5.0, if on { v.selection.bg_fill.gamma_multiply(0.7) } else if touch.hovered() { v.widgets.hovered.weak_bg_fill } else { v.faint_bg_color });
        let picture = Rect::from_min_size(area.min + Vec2::splat(4.0), Vec2::new(if small { 70.0 } else { 100.0 }, size.y - 8.0));
        ui.painter().rect_filled(picture, 4.0, Color32::BLACK);
        // The best one you can have, once your level is known.
        let best = item.tiers.iter().rposition(|t| level > 0 && t.level <= level).unwrap_or(0);
        if let Some(icon) = item.tiers.get(best).and_then(|t| t.icon.clone()) {
            album.icon(ui, data, &Key::Icon(icon), picture.shrink(2.0));
        }
        let paint = ui.painter().with_clip_rect(area.intersect(ui.clip_rect()));
        let x = picture.max.x + if small { 7.0 } else { 10.0 };
        paint.text(egui::pos2(x, area.min.y + size.y * 0.33), Align2::LEFT_CENTER, &item.name, FontId::proportional(if small { 13.5 } else { 15.5 }), v.strong_text_color());
        let mut at = x;
        for t in item.tiers.iter().take(3) {
            let have = level > 0 && t.level <= level;
            let text = match (small, t.level) {
                (true, 0) => roman(t.tier).to_string(),
                (true, l) => format!("{} {l}", roman(t.tier)),
                (_, 0) => format!("{} start", roman(t.tier)),
                (_, l) => format!("{} lvl {l}", roman(t.tier)),
            };
            let drawn = paint.text(egui::pos2(at, area.max.y - size.y * 0.28), Align2::LEFT_CENTER, text, FontId::proportional(12.0), if have { GREEN } else { v.weak_text_color() });
            at = drawn.max.x + 10.0;
        }
        if touch.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
            self.picked = n;
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn page(&mut self, ui: &mut Ui, g: &Game, item: &Item, level: i32, album: &mut Album, kits: &mut Kits, voices: &mut Voices, pill: i32) {
        let info = items::about(&item.name);
        ui.label(RichText::new(&item.name).strong().size(25.0));
        if let Some(i) = &info {
            ui.label(RichText::new(i.what).size(16.5));
        }
        ui.add_space(8.0);
        self.tier = self.tier.min(item.tiers.len().saturating_sub(1));
        self.cards(ui, item, level, &g.data, album);
        let Some(t) = item.tiers.get(self.tier) else { return };
        ui.add_space(6.0);
        if let Some(i) = &info {
            ui.label(RichText::new(format!("Tier {}: {}", roman(t.tier), i.tiers[self.tier.min(2)])).size(15.0).color(AMBER));
        }
        ui.horizontal_wrapped(|ui| {
            for (good, name, value) in &t.features {
                let text = if value.is_empty() { name.clone() } else { format!("{name}: {value}") };
                let c = if *good { GREEN } else { Color32::from_rgb(225, 130, 120) };
                let r = egui::Frame::new().fill(c.gamma_multiply(0.14)).corner_radius(9.0).inner_margin(egui::Margin::symmetric(9, 3)).show(ui, |ui| {
                    ui.add(egui::Label::new(RichText::new(text).size(13.0).color(c)).selectable(false));
                }).response;
                let more = items::explain(name);
                if !more.is_empty() {
                    r.on_hover_text(more);
                }
            }
        });
        ui.add_space(8.0);
        let (sounds, shots, special, finds) = (items::sounds(&item.name, self.tier), items::pictures(&item.name, self.tier), items::special(&item.name), items::finds(&item.name));
        let mut list = Vec::new();
        for (part, on) in [(Part::See, true), (Part::How, info.is_some()), (Part::Hear, !sounds.is_empty()), (Part::Look, !shots.is_empty()),
            (Part::Finds, finds.is_some()), (Part::Special, !special.is_empty()), (Part::Text, !t.about.trim().is_empty())] {
            if on {
                list.push(part);
            }
        }
        let head = |ui: &mut Ui, text: &str| {
            ui.label(RichText::new(text).strong().size(16.0));
        };
        let (tier, emf) = (self.tier, &mut self.emf);
        let cols = flow::columns(ui, 330.0, 3).min(list.len().max(1));
        flow::flow(ui, ("item", &item.name, tier), cols, list.len(), &mut |ui, n| flow::card(ui, |ui| match list[n] {
            Part::See => {
                head(ui, "See it work");
                let wide = ui.available_width();
                let (moving, broken) = (demo::has(&item.name), kits.failed(ui.ctx(), &g.data, &item.name, tier));
                let tall = (wide * 0.46).clamp(150.0, 210.0);
                let (scene, run) = kit::scene(ui);
                let (act, line) = match item.name.as_str() {
                    "EMF Reader" => {
                        let n = if *emf == 0 { scene } else { *emf - 1 };
                        (if *emf == 0 { kit::emf(n) } else { kit::Act::Emf(*emf, *emf) }, Some(kit::SCENES[n].2))
                    }
                    "Spirit Box" => { let t = kit::talk(ui); (t.0, Some(t.1)) }
                    "Thermometer" => { let t = kit::cold(ui); (t.0, Some(t.1)) }
                    _ => (kit::Act::Still, None),
                };
                let mut says = String::new();
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    if !broken {
                        let back = ui.painter().add(egui::Shape::Noop);
                        let at = ui.cursor().min;
                        kits.show(ui, &g.data, &item.name, tier, act, tall, true);
                        ui.painter().set(back, egui::Shape::rect_filled(Rect::from_min_size(at, Vec2::splat(tall)), 6.0, Color32::from_gray(46)));
                    }
                    let size = Vec2::new(ui.available_width(), tall);
                    if item.name == "EMF Reader" && !broken {
                        let n = if *emf == 0 { scene } else { *emf - 1 };
                        demo::activity(ui, n, if *emf == 0 { run } else { (ui.input(|i| i.time) as f32 / 2.6).fract() }, size);
                    } else if let Some(l) = line.filter(|_| !broken) {
                        let (area, _) = ui.allocate_exact_size(size, Sense::hover());
                        ui.painter().rect_filled(area, 6.0, demo::WALL);
                        let text = ui.painter().layout(l.to_owned(), FontId::proportional(18.0), demo::LIGHT, area.width() - 20.0);
                        ui.painter().galley(area.center() - text.size() / 2.0, text, demo::LIGHT);
                    } else if moving {
                        says = demo::show(ui, &item.name, tier, &Look { emf: (*emf).max(1), pill }, size);
                    }
                });
                if item.name == "EMF Reader" {
                    let before = std::mem::replace(&mut voices.tier, tier);
                    if *emf > 0 {
                        // It stays on one level: another tier sounds right away, and the running scene is silent.
                        if before != tier {
                            voices.emf(ui.ctx(), tier, *emf, &g.data, &g.scripts);
                        }
                        voices.hold(ui.ctx(), &g.data, &g.scripts);
                    } else {
                        voices.along(ui.ctx(), scene + 1, kit::SCENES[scene].0, &g.data, &g.scripts);
                    }
                    ui.horizontal(|ui| {
                        ui.selectable_value(emf, 0, RichText::new("Play").size(14.0));
                        for n in 1..=5 {
                            if ui.selectable_value(emf, n, RichText::new(format!(" {n} ")).size(15.0)).on_hover_text("Shows it and plays its sound").clicked() {
                                voices.emf(ui.ctx(), tier, n, &g.data, &g.scripts);
                            }
                        }
                        ui.checkbox(&mut voices.loud, "sound");
                    });
                }
                if let Some(l) = line.filter(|_| !broken && item.name == "EMF Reader") {
                    says = l.into();
                }
                if !says.is_empty() {
                    // Always the same height, so the page does not jump.
                    ui.allocate_ui(Vec2::new(wide, 38.0), |ui| {
                        ui.set_min_height(38.0);
                        ui.label(RichText::new(says).size(14.0));
                    });
                }
                let about = match (broken, moving) {
                    (true, _) => "a drawing, the game's model could not be read",
                    (_, true) if line.is_none() || item.name == "EMF Reader" => "The item is the game's own model: drag to turn it, double click to reset. The scene is a drawing.",
                    _ => "The game's own model: drag to turn it, double click to reset.",
                };
                ui.label(RichText::new(about).size(11.5).weak());
            }
            Part::How => {
                head(ui, "How to use it");
                for (n, line) in info.iter().flat_map(|i| i.how).enumerate() {
                    ui.horizontal_top(|ui| {
                        ui.label(RichText::new(format!("{}.", n + 1)).size(15.0).color(AMBER));
                        ui.add(egui::Label::new(RichText::new(*line).size(15.0)).wrap());
                    });
                }
            }
            Part::Hear => {
                head(ui, "Hear it");
                if item.name == "Spirit Box" {
                    ui.label("What the ghost says back. The words are the same for every ghost, only the Deogen has its own.");
                }
                voices.buttons(ui, sounds, &g.data, &g.scripts);
            }
            Part::Look => {
                head(ui, "What to look for");
                album.rows(ui, &g.data, &shots, if shots.len() > 4 { 74.0 } else { 120.0 });
            }
            Part::Finds => {
                let Some(e) = finds else { return };
                let who: Vec<&str> = g.ghosts.iter().filter(|x| x.evidence.contains(&e)).map(|x| x.name.as_str()).collect();
                head(ui, &format!("Finds {}", e.name()));
                ui.label(format!("{} ghosts have it: {}.", who.len(), who.join(", ")));
            }
            Part::Special => {
                head(ui, "Ghosts to know");
                for (who, does) in special {
                    crate::tabs::bullet(ui, &format!("**{who}**: {does}"));
                }
            }
            Part::Text => {
                head(ui, "The game's own text");
                ui.label(t.about.trim());
            }
        }));
    }

    /// The tiers next to each other, large enough to recognise them.
    fn cards(&mut self, ui: &mut Ui, item: &Item, level: i32, data: &Path, album: &mut Album) {
        let gap = 10.0;
        let n = item.tiers.len().max(1) as f32;
        let each = ((ui.available_width() - gap * (n - 1.0)) / n).min(400.0);
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for (k, t) in item.tiers.iter().enumerate() {
                let tall = (each * 0.56).min(180.0);
                let (area, touch) = ui.allocate_exact_size(Vec2::new(each, tall + 66.0), Sense::click());
                let v = ui.visuals().clone();
                let on = self.tier == k;
                ui.painter().rect_filled(area, 6.0, if touch.hovered() { v.widgets.hovered.weak_bg_fill } else { v.faint_bg_color });
                let picture = Rect::from_min_size(area.min, Vec2::new(each, tall)).shrink(3.0);
                ui.painter().rect_filled(picture, 4.0, Color32::BLACK);
                if let Some(icon) = &t.icon {
                    album.icon(ui, data, &Key::Icon(icon.clone()), picture.shrink(4.0));
                }
                let paint = ui.painter().with_clip_rect(area.intersect(ui.clip_rect()));
                let have = level > 0 && t.level <= level;
                let left = area.min.x + 10.0;
                paint.text(egui::pos2(left, picture.max.y + 14.0), Align2::LEFT_CENTER, format!("Tier {}", roman(t.tier)), FontId::proportional(16.0), v.strong_text_color());
                let gate = if t.level == 0 { "from the start".to_owned() } else { format!("level {}", t.level) };
                paint.text(egui::pos2(area.max.x - 10.0, picture.max.y + 14.0), Align2::RIGHT_CENTER, gate, FontId::proportional(13.0), if have { GREEN } else if level > 0 { AMBER } else { v.text_color() });
                let mut line = if t.upgrade > 1 { format!("unlock {}", money(t.upgrade)) } else { "no unlock price".to_owned() };
                if t.most > 0 {
                    line = format!("{line}, max {}", t.most);
                }
                paint.text(egui::pos2(left, picture.max.y + 34.0), Align2::LEFT_CENTER, line, FontId::proportional(12.5), v.weak_text_color());
                paint.text(egui::pos2(left, picture.max.y + 51.0), Align2::LEFT_CENTER, format!("{} each{}", money(t.cost), if t.consumable { ", used up" } else { "" }), FontId::proportional(12.5), v.weak_text_color());
                if on {
                    ui.painter().rect_stroke(area, 6.0, egui::Stroke::new(2.0, AMBER), egui::StrokeKind::Inside);
                }
                if touch.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                    self.tier = k;
                }
            }
        });
    }
}

fn roman(tier: i32) -> &'static str {
    match tier {
        1 => "I",
        2 => "II",
        3 => "III",
        _ => "?",
    }
}

/// Who does what for the picked objectives, by team size from 0.
// speedrunning trauma any%
pub fn fast_plan(picked: &[(i32, bool)], board: &Board, team: usize) -> Vec<(&'static str, Vec<String>)> {
    let who = [["You", "You", "You", "You"], ["Player 1", "Player 2", "Player 2", "Everyone"], ["Player 2", "Player 1", "Player 3", "Everyone"], ["Player 2", "Player 4", "Player 3", "Everyone"]][team.min(3)];
    let when = ["On the first walk in", "While you test the room", "In the first hunt", "At the very end"];
    (0..4).filter_map(|phase| {
        let lines: Vec<String> = picked.iter().filter(|p| !p.1 && how(p.0).2 as usize == phase).filter_map(|p| {
            let o = board.side.iter().find(|o| o.kind == p.0)?;
            let gear = how(p.0).0;
            Some(format!("{}: {}{}", who[phase], o.text, if gear.is_empty() { String::new() } else { format!(" (bring {})", gear.join(", ")) }))
        }).collect();
        (!lines.is_empty()).then_some((when[phase], lines))
    }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn string(out: &mut Vec<u8>, s: &str) {
        out.extend((s.len() as i32).to_le_bytes());
        out.extend(s.as_bytes());
        out.resize(out.len().next_multiple_of(4), 0);
    }

    #[test]
    fn objective_layout() {
        let mut raw = vec![0; 28];
        string(&mut raw, "Blowout Candle");
        raw.extend(0i32.to_le_bytes());
        string(&mut raw, "Mission_Candle");
        for v in [0, 12, 30i32] {
            raw.extend(v.to_le_bytes());
        }
        let text = HashMap::from([("Mission_Candle".to_owned(), "Get a ghost to blow out a Firelight".to_owned())]);
        assert_eq!(objective(&raw, &text).unwrap(), Objective { kind: 0, text: "Get a ghost to blow out a Firelight".into(), level: 12, reward: 30 });
    }

    #[test]
    fn every_objective_is_explained() {
        for kind in [0, 1, 2, 3, 4, 6, 7, 8, 9, 10, 11, 14, 15, 16, 17] {
            assert_ne!(how(kind).1, how(99).1, "{kind}");
        }
        assert_eq!(together(&[3, 10, 0]).len(), 1);
        assert!(together(&[0, 1, 2]).is_empty());
        let board = Board { side: vec![Objective { kind: 8, text: "Sanity".into(), level: 0, reward: 0 }, Objective { kind: 6, text: "Motion".into(), level: 0, reward: 0 }], ..Default::default() };
        let plan = fast_plan(&[(8, false), (6, false)], &board, 1);
        assert_eq!(plan[0], ("On the first walk in", vec!["Player 1: Motion (bring Motion Sensor)".to_owned()]));
        assert_eq!(plan[1].0, "At the very end");
    }

    #[test]
    fn store_layout() {
        let mut raw = vec![0; 28];
        string(&mut raw, "Test 2");
        raw.extend([2i32, 1].iter().flat_map(|v| v.to_le_bytes()));
        string(&mut raw, "Equipment_EMFReader");
        string(&mut raw, "");
        string(&mut raw, "");
        for v in [45, 1500, 20, 0, 2, 0i32] {
            raw.extend(v.to_le_bytes());
        }
        for (f, i) in [(0i32, 7i64), (0, 0), (0, 0)] {
            raw.extend(f.to_le_bytes());
            raw.extend(i.to_le_bytes());
        }
        raw.extend([1i32, 1].iter().flat_map(|v| v.to_le_bytes()));
        string(&mut raw, "EquipmentFeature_Range");
        raw.extend([0u8; 12]);
        raw.extend(1i32.to_le_bytes());
        raw.extend(3.5f32.to_le_bytes());
        raw.extend(0f32.to_le_bytes());
        let text = HashMap::from([("Equipment_EMFReader".to_owned(), "EMF Reader".to_owned()), ("EquipmentFeature_Range".to_owned(), "Range (m)".to_owned())]);
        let t = tier(&raw, &text, "resources.assets", &[]).unwrap();
        assert_eq!((t.name.as_str(), t.tier, t.cost, t.upgrade, t.level, t.most), ("EMF Reader", 2, 45, 1500, 20, 2));
        assert_eq!(t.icon, Some(("resources.assets".to_owned(), 7)));
        assert_eq!(t.features, [(true, "Range (m)".to_owned(), "3.5".to_owned())]);
        assert_eq!(money(1234567), "$1,234,567");
    }
}
