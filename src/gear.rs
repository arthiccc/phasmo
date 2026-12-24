//! The objectives on the van's board and the equipment store.
use std::collections::HashMap;
use std::path::Path;

use eframe::egui::{self, Align2, Color32, FontId, Rect, RichText, Sense, Ui, Vec2};

use crate::game::{fields, objects, Game, Map, Res};
use crate::level::{ptrs, Sprite};
use crate::photo::{Album, Key};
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
fn together(picked: &[i32]) -> Vec<&'static str> {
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

    pub fn show(&mut self, ui: &mut Ui, board: &Board, map: &Map, level: &mut i32) {
        if board.side.is_empty() {
            ui.label("The objectives could not be read from this game version.");
            return;
        }
        ui.horizontal_wrapped(|ui| {
            ui.heading(format!("{} of {DRAWN} picked", self.picked.len()));
            ui.label("Click what the board in the van says.");
            if !self.picked.is_empty() && ui.button("Clear").clicked() {
                self.clear();
            }
        });
        my_level(ui, level);
        ui.add_space(4.0);
        let height = ui.available_height();
        let half = if ui.available_width() > 760.0 { ui.available_width() * 0.5 } else { ui.available_width() };
        ui.horizontal_top(|ui| {
            ui.allocate_ui_with_layout(Vec2::new(half, height), egui::Layout::top_down(egui::Align::Min), |ui| {
                ui.set_width(half - 8.0);
                egui::ScrollArea::vertical().id_salt("board").auto_shrink(false).show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    for o in &board.side {
                        self.row(ui, o, *level);
                    }
                    ui.add_space(8.0);
                    if half + 40.0 > ui.ctx().content_rect().width() - 320.0 {
                        self.plan(ui, board, map);
                    }
                });
            });
            if ui.available_width() > 200.0 {
                ui.separator();
                ui.vertical(|ui| {
                    egui::ScrollArea::vertical().id_salt("plan").auto_shrink(false).show(ui, |ui| self.plan(ui, board, map));
                });
            }
        });
    }

    fn row(&mut self, ui: &mut Ui, o: &Objective, level: i32) {
        let on = self.picked.iter().position(|p| p.0 == o.kind);
        let locked = level > 0 && o.level > level;
        let (area, touch) = ui.allocate_exact_size(Vec2::new(ui.available_width() - 8.0, 28.0), Sense::click());
        let v = ui.visuals();
        let fill = if on.is_some() { v.selection.bg_fill } else if touch.hovered() { v.widgets.hovered.weak_bg_fill } else { v.faint_bg_color };
        let ink = if on.is_some() { Color32::WHITE } else if locked { v.weak_text_color() } else { v.text_color() };
        let paint = ui.painter().with_clip_rect(area.intersect(ui.clip_rect()));
        paint.rect_filled(area, 4.0, fill);
        let room = area.width() - if locked { 110.0 } else { 60.0 };
        let line = paint.layout_no_wrap(o.text.clone(), FontId::proportional(14.5), ink);
        // Smaller letters rather than running into the price.
        let line = if line.size().x > room { paint.layout_no_wrap(o.text.clone(), FontId::proportional((14.5 * room / line.size().x).max(10.0)), ink) } else { line };
        paint.galley(egui::pos2(area.min.x + 10.0, area.center().y - line.size().y / 2.0), line, ink);
        let right = if locked { format!("from level {}", o.level) } else { format!("${}", o.reward) };
        paint.text(egui::pos2(area.max.x - 10.0, area.center().y), Align2::RIGHT_CENTER, right, FontId::proportional(13.0), if on.is_some() { Color32::WHITE } else { v.weak_text_color() });
        if touch.on_hover_text(how(o.kind).1).clicked() {
            match on {
                Some(i) => { self.picked.remove(i); }
                None => {
                    // The board never has more, so a new one replaces the oldest.
                    if self.picked.len() == DRAWN {
                        self.picked.remove(0);
                    }
                    self.picked.push((o.kind, false));
                }
            }
        }
    }

    fn plan(&mut self, ui: &mut Ui, board: &Board, map: &Map) {
        let size = map.size.clamp(0, 2) as usize;
        let mut picked: Vec<(i32, bool)> = self.picked.clone();
        picked.sort_by_key(|p| how(p.0).2);
        if picked.is_empty() {
            ui.label(RichText::new("What they mean").strong().size(16.0));
            ui.label("The game draws 3 of these at random for every contract. Pick yours on the left, and the plan for them shows up here.");
        } else {
            let mut bring: Vec<&str> = Vec::new();
            for (kind, _) in &picked {
                for item in how(*kind).0 {
                    if !bring.contains(item) {
                        bring.push(item);
                    }
                }
            }
            if !bring.is_empty() {
                ui.label(RichText::new("Bring").strong().size(16.0));
                ui.colored_label(AMBER, bring.join(", "));
                ui.add_space(8.0);
            }
            ui.label(RichText::new("In this order").strong().size(16.0));
            for (n, (kind, done)) in picked.iter().enumerate() {
                let Some(o) = board.side.iter().find(|o| o.kind == *kind) else { continue };
                ui.add_space(4.0);
                let mut now = *done;
                let title = RichText::new(format!("{}. {}", n + 1, o.text)).strong();
                let title = if now { title.strikethrough() } else { title };
                if ui.checkbox(&mut now, title).changed() {
                    if let Some(p) = self.picked.iter_mut().find(|p| p.0 == *kind) {
                        p.1 = now;
                    }
                }
                if !now {
                    ui.indent(kind, |ui| {
                        ui.label(how(*kind).1);
                    });
                }
            }
            let kinds: Vec<i32> = picked.iter().map(|p| p.0).collect();
            let pairs = together(&kinds);
            if !pairs.is_empty() {
                ui.add_space(10.0);
                ui.label(RichText::new("Save time").strong().size(16.0));
                for p in pairs {
                    ui.colored_label(GREEN, format!("\u{2022} {p}"));
                }
            }
        }
        ui.add_space(12.0);
        ui.label(RichText::new("Pay").strong().size(16.0));
        let side: i32 = picked.iter().filter_map(|p| board.side.iter().find(|o| o.kind == p.0)).map(|o| o.reward).sum();
        ui.label(format!("Name the ghost: ${} on this {} map", board.ghost[size], ["small", "medium", "large"][size]));
        ui.label(format!("Bone: ${}", board.bone[size]));
        if side > 0 {
            ui.label(format!("Your objectives: ${side}"));
        }
        ui.weak("Base amounts from the game files.");
        ui.add_space(8.0);
        ui.weak("What the objectives are and pay is from the game files. How to do them is advice.");
    }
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
    let tier = c.i32()?;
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

#[derive(Default)]
pub struct StoreTab {
    picked: usize,
    find: String,
}

impl StoreTab {
    pub fn show(&mut self, ui: &mut Ui, g: &Game, level: &mut i32, album: &mut Album) {
        if let Err(e) = &g.store {
            ui.label(format!("The store could not be read: {e}"));
            return;
        }
        let items = g.store.as_ref().unwrap();
        ui.horizontal_wrapped(|ui| {
            ui.heading("Store");
            ui.add(egui::TextEdit::singleline(&mut self.find).hint_text("item").desired_width(140.0));
        });
        my_level(ui, level);
        // What opens next.
        if *level > 0 {
            let mut next: Vec<(i32, String)> = items.iter().flat_map(|i| i.tiers.iter().filter(|t| t.level > *level).map(|t| (t.level, format!("{} {}", i.name, roman(t.tier))))).collect();
            next.sort();
            if let Some((at, _)) = next.first() {
                let names: Vec<&str> = next.iter().filter(|n| n.0 == *at).map(|n| n.1.as_str()).collect();
                ui.colored_label(AMBER, format!("Next, at level {at}: {}", names.join(", ")));
            }
        }
        ui.add_space(4.0);
        let find = self.find.trim().to_lowercase();
        let height = ui.available_height();
        let wide = ui.available_width() > 760.0;
        let half = if wide { (ui.available_width() * 0.58).min(860.0) } else { ui.available_width() };
        ui.horizontal_top(|ui| {
            ui.allocate_ui_with_layout(Vec2::new(half, if wide { height } else { height * 0.55 }), egui::Layout::top_down(egui::Align::Min), |ui| {
                ui.set_width(half - 8.0);
                egui::ScrollArea::vertical().id_salt("store").auto_shrink(false).show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    for (n, i) in items.iter().enumerate().filter(|(_, i)| i.name.to_lowercase().contains(&find)) {
                        self.row(ui, n, i, *level, &g.data, album);
                    }
                    if !wide {
                        ui.add_space(10.0);
                        if let Some(i) = items.get(self.picked) {
                            details(ui, i, *level);
                        }
                    }
                });
            });
            if wide {
                ui.separator();
                ui.vertical(|ui| {
                    egui::ScrollArea::vertical().id_salt("item").auto_shrink(false).show(ui, |ui| {
                        if let Some(i) = items.get(self.picked) {
                            details(ui, i, *level);
                        }
                    });
                });
            }
        });
    }

    fn row(&mut self, ui: &mut Ui, n: usize, item: &Item, level: i32, data: &Path, album: &mut Album) {
        let (area, touch) = ui.allocate_exact_size(Vec2::new(ui.available_width() - 8.0, 44.0), Sense::click());
        let v = ui.visuals().clone();
        let on = self.picked == n;
        ui.painter().rect_filled(area, 4.0, if on { v.selection.bg_fill.gamma_multiply(0.6) } else if touch.hovered() { v.widgets.hovered.weak_bg_fill } else { v.faint_bg_color });
        if let Some(icon) = item.tiers.iter().find_map(|t| t.icon.clone()) {
            album.icon(ui, data, &Key::Icon(icon), Rect::from_min_size(area.min + Vec2::new(4.0, 4.0), Vec2::splat(36.0)));
        }
        let paint = ui.painter().with_clip_rect(area.intersect(ui.clip_rect()));
        paint.text(egui::pos2(area.min.x + 48.0, area.center().y), Align2::LEFT_CENTER, &item.name, FontId::proportional(14.5), v.strong_text_color());
        let from = area.min.x + 200.0;
        let each = ((area.max.x - from) / 3.0).max(60.0);
        for (k, t) in item.tiers.iter().take(3).enumerate() {
            let x = from + each * k as f32;
            let have = level == 0 || t.level <= level;
            let (top, low) = (if have { v.strong_text_color() } else { v.weak_text_color() }, v.weak_text_color());
            let gate = if t.level > 0 { format!("{}  level {}", roman(t.tier), t.level) } else { format!("{}  start", roman(t.tier)) };
            paint.text(egui::pos2(x, area.min.y + 13.0), Align2::LEFT_CENTER, gate, FontId::proportional(13.5), if level > 0 && have { GREEN } else { top });
            paint.text(egui::pos2(x, area.max.y - 12.0), Align2::LEFT_CENTER, if t.upgrade > 0 { format!("unlock {}", money(t.upgrade)) } else { format!("{} each", money(t.cost)) }, FontId::proportional(12.0), low);
        }
        if touch.clicked() {
            self.picked = n;
        }
    }
}

fn roman(tier: i32) -> &'static str {
    match tier {
        0 | 1 => "I",
        2 => "II",
        3 => "III",
        _ => "",
    }
}

fn details(ui: &mut Ui, item: &Item, level: i32) {
    ui.label(RichText::new(&item.name).strong().size(22.0));
    for t in &item.tiers {
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.label(RichText::new(format!("Tier {}", roman(t.tier))).strong().size(16.0));
            if level > 0 && t.level > level {
                ui.colored_label(AMBER, format!("{} levels to go", t.level - level));
            }
        });
        let mut line = vec![if t.level > 0 { format!("level {}", t.level) } else { "from the start".into() }];
        if t.upgrade > 0 {
            line.push(format!("unlock once {}", money(t.upgrade)));
        }
        line.push(format!("{} each", money(t.cost)));
        if t.most > 0 {
            line.push(format!("up to {} in the van", t.most));
        }
        if t.consumable {
            line.push("used up".into());
        }
        ui.label(line.join(", "));
        for (good, name, value) in &t.features {
            ui.colored_label(if *good { GREEN } else { ui.visuals().weak_text_color() }, format!("{} {name}{}{value}", if *good { "+" } else { "\u{2212}" }, if value.is_empty() { "" } else { ": " }));
        }
        if !t.about.is_empty() {
            egui::CollapsingHeader::new("How it works").id_salt((&item.name, t.tier)).show(ui, |ui| ui.label(t.about.trim()));
        }
    }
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
    }

    #[test]
    fn store_layout() {
        let mut raw = vec![0; 28];
        string(&mut raw, "Test 2");
        raw.extend([2i32, 2].iter().flat_map(|v| v.to_le_bytes()));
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
