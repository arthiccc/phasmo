//! The map, media and random pick pages.
use crate::game::{Difficulty, Game, Map};
use crate::rules;
use crate::gear;
use crate::flow::{self, card};
use crate::{demo, haunt};
use crate::photo::{Album, Key};
use crate::level::{self, Floor, Kind, Picture, Room, Sprite, View};
use crate::place::{self, Pick, Shared, Tool};
use eframe::egui::{self, Align2, Color32, FontId, Pos2, Rect, RichText, Sense, Stroke, Ui, Vec2};
use std::collections::HashMap;
use std::hash::{BuildHasher, Hasher};
use std::sync::mpsc::{channel, Receiver};

const RED: Color32 = Color32::from_rgb(225, 110, 100);

pub enum Slot<T> {
    Waiting(Receiver<Result<T, String>>),
    Done(Result<T, String>),
}

impl<T: Send + 'static> Slot<T> {
    pub fn start(ctx: &egui::Context, work: impl FnOnce() -> Result<T, String> + Send + 'static) -> Self {
        let (tx, rx) = channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(work());
            ctx.request_repaint();
        });
        Self::Waiting(rx)
    }
    pub fn poll(&mut self) -> Option<&Result<T, String>> {
        if let Self::Waiting(rx) = self {
            match rx.try_recv() {
                Ok(v) => *self = Self::Done(v),
                Err(std::sync::mpsc::TryRecvError::Disconnected) => *self = Self::Done(Err("reading stopped early".into())),
                Err(_) => {}
            }
        }
        match self {
            Self::Done(v) => Some(v),
            Self::Waiting(_) => None,
        }
    }
}

fn colour(kind: Kind) -> Color32 {
    match kind {
        Kind::FuseBox => Color32::from_rgb(250, 210, 70),
        Kind::Hiding | Kind::Closet => Color32::from_rgb(110, 200, 130),
        Kind::Exit => Color32::from_rgb(235, 235, 235),
        Kind::Key => Color32::from_rgb(240, 160, 70),
        Kind::Water => Color32::from_rgb(90, 170, 235),
        Kind::Switch => Color32::from_rgb(170, 170, 175),
        Kind::Room => Color32::from_rgb(235, 235, 235),
        _ => Color32::from_rgb(200, 130, 235),
    }
}

fn letter(kind: Kind) -> &'static str {
    ["B", "O", "M", "T", "S", "H", "V", "P", "h", "c", "E", "K", "w", "L", ""][kind as usize]
}

/// What the map shows on top of the picture.
#[derive(Clone, Copy, PartialEq)]
enum Help {
    Off,
    Dots,
    Camera,
    Book,
    Crucifix,
    /// Index into `REACH`, drawn at the mouse.
    Reach(usize),
}

const SPOTS: [(Help, &str); 5] = [
    (Help::Off, "off"), (Help::Dots, "D.O.T.S"), (Help::Camera, "Camera"), (Help::Book, "Book"), (Help::Crucifix, "Crucifix, Spirit Box"),
];

/// Range in metres and half angle for tiers 1 to 3, read from the items in the level files.
const REACH: [(&str, [(f32, f32); 3]); 10] = [
    ("D.O.T.S", place::DOTS),
    ("Video camera (recording)", [place::CAMERA; 3]),
    ("Photo camera", [(7.5, 25.0); 3]),
    ("EMF Reader", [(1.7, 180.0), (2.0, 180.0), (3.5, 180.0)]),
    ("Spirit Box", [(3.0, 180.0), (4.0, 180.0), (5.0, 180.0)]),
    ("Crucifix", [(3.0, 180.0), (4.0, 180.0), (5.0, 180.0)]),
    ("Incense", [(3.0, 180.0), (4.0, 180.0), (5.0, 180.0)]),
    ("Parabolic microphone", [(20.0, 55.0), (30.0, 55.0), (30.0, 55.0)]),
    ("Sound recorder", [(5.0, 180.0), (6.5, 180.0), (7.5, 180.0)]),
    ("Ghost hears you in a hunt", [(7.5, 180.0); 3]),
];

/// What is being placed. `flat` is for a tier 3 projector on the floor instead of a wall.
#[derive(Clone, Copy)]
struct Want {
    help: Help,
    tier: usize,
    flat: bool,
}

impl Want {
    fn tool(self) -> Option<Tool> {
        match self.help {
            Help::Dots if self.tier == 2 && self.flat => Some(Tool::DotsFloor),
            Help::Dots => Some(Tool::Dots(self.tier)),
            Help::Camera => Some(Tool::Camera),
            Help::Crucifix => Some(Tool::Crucifix(self.tier)),
            _ => None,
        }
    }
}

/// The best spot that serves this room and another one.
fn both<'a>(room: &Room, pairs: &'a [Shared], want: Want) -> Option<&'a Shared> {
    let sum = |p: &Shared| p.rooms[0].1 + p.rooms[1].1;
    pairs.iter().filter(|p| Some(p.tool) == want.tool() && p.rooms.iter().any(|r| r.0 == room.whole)).max_by(|a, b| sum(a).total_cmp(&sum(b)))
}

fn picks(room: &Room, want: Want) -> &[Pick] {
    let tier = want.tier;
    match want.help {
        Help::Dots if tier == 2 && want.flat => &room.picks.dots_floor,
        Help::Dots => &room.picks.dots[tier],
        Help::Camera => &room.picks.camera,
        Help::Book => &room.picks.book,
        Help::Crucifix => &room.picks.crucifix[tier],
        _ => &[],
    }
}

/// One line on how to place it, for the room under the mouse.
fn advice(room: &Room, floor: &Floor, want: Want) -> String {
    let (all, tier) = (&floor.rooms, want.tier);
    let p = picks(room, want);
    let Some(first) = p.first() else { return format!("{}: no good spot found in this part", room.label) };
    let share = format!("{:.0}%", first.share * 100.0);
    let how = match (want.help, tier) {
        (Help::Dots, 0) => format!("D.O.T.S 1 on the floor by the wall, facing the arrow, catches {share} of its D.O.T.S walks."),
        (Help::Dots, 1) => format!("D.O.T.S 2 on the floor catches {share} of its D.O.T.S walks."),
        (Help::Dots, _) => {
            let place = if want.flat { "flat on the floor, long side along the line," } else { "on the wall at chest height" };
            let two = p.get(1).map_or(String::new(), |two| format!(" With a second one: {:.0}%.", two.share * 100.0));
            let other = picks(room, Want { flat: !want.flat, ..want }).first().map_or(String::new(), |o| format!(" On the {}: {:.0}%.", if want.flat { "wall" } else { "floor" }, o.share * 100.0));
            format!("D.O.T.S 3 {place} catches {share} of its D.O.T.S walks.{two}{other}")
        }
        (Help::Camera, _) => format!("tripod here, facing the arrow, sees {share} of its D.O.T.S walks."),
        (Help::Book, _) => format!("the ghost stands close enough to touch the book {share} of the time."),
        _ => format!("tier {} covers it {share} of the time. Stand here with the Spirit Box too, it has the same range.", tier + 1),
    };
    // One game room can be several real ones. Say so when another part is the better place.
    let better = all.iter().filter(|r| r.whole == room.whole && r.part != room.part)
        .filter_map(|r| picks(r, want).first().map(|p| (p.share, &r.label))).max_by(|a, b| a.0.total_cmp(&b.0)).filter(|b| b.0 > first.share + 0.03);
    let more = match better {
        Some((s, label)) => format!(" Better: {label}, {:.0}%.", s * 100.0),
        None if room.part.1 > 1 => " Best part of this room.".into(),
        None => String::new(),
    };
    let name = |n: usize| all.iter().find(|r| r.whole == n).map_or("?", |r| &r.label);
    let pair = both(room, &floor.pairs, want).map_or(String::new(), |p| {
        let [a, b] = p.rooms;
        format!("\nGreen spot, two rooms with one: {} {:.0}% and {} {:.0}%{}.", name(a.0), a.1 * 100.0, name(b.0), b.1 * 100.0, if want.help == Help::Crucifix { "" } else { ", with the doors open" })
    });
    format!("{}: {how}{more}{pair}", room.label)
}

pub struct MapTab {
    help: Help,
    tier: usize,
    /// Tier 3 D.O.T.S on the floor instead of a wall.
    flat: bool,
    /// Direction of the shape at the mouse.
    turn: f32,
    level: Option<(usize, Slot<Vec<View>>)>,
    pictures: HashMap<Sprite, Slot<Picture>>,
    textures: HashMap<Sprite, egui::TextureHandle>,
    view: usize,
    floor: usize,
    floors: usize,
    shown: [bool; Kind::ALL.len()],
    zoom: f32,
    shift: Vec2,
}

impl Default for MapTab {
    fn default() -> Self {
        let shown = Kind::ALL.map(|k| !matches!(k, Kind::Water | Kind::Switch));
        Self { help: Help::Off, tier: 2, flat: false, turn: 0.0, level: None, pictures: HashMap::new(), textures: HashMap::new(), view: 0, floor: 0, floors: 1, shown, zoom: 1.0, shift: Vec2::ZERO }
    }
}

/// Gets the picture of a floor ready to draw. Says so when it is not.
fn paint(pictures: &mut HashMap<Sprite, Slot<Picture>>, textures: &mut HashMap<Sprite, egui::TextureHandle>, ctx: &egui::Context, g: &Game, key: &Sprite) -> Option<String> {
    let slot = pictures.entry(key.clone()).or_insert_with(|| {
        let (data, sprite) = (g.data.clone(), key.clone());
        Slot::start(ctx, move || level::picture(&data, &sprite).map_err(|e| e.to_string()))
    });
    if textures.contains_key(key) {
        return None;
    }
    match slot.poll() {
        None => Some("loading the picture...".to_owned()),
        Some(Err(e)) => Some(format!("The picture could not be read ({e}). Showing the rooms from the level instead.")),
        Some(Ok(p)) => {
            let image = egui::ColorImage::from_rgba_unmultiplied(p.size, &p.rgba);
            textures.insert(key.clone(), ctx.load_texture("map", image, egui::TextureOptions::LINEAR));
            None
        }
    }
}

/// A floor made small for the overlay.
pub struct Mini {
    /// Map, open part, floor, and whether it has its picture. The same for the same drawing.
    key: (usize, usize, usize, bool),
    pub name: String,
    pub texture: Option<egui::TextureHandle>,
    /// Width by height of the whole picture.
    pub shape: Vec2,
    /// The part of the picture that has rooms on it.
    pub part: Rect,
    pub rooms: Vec<[[f32; 2]; 4]>,
    pub labels: Vec<([f32; 2], String)>,
    pub marks: Vec<([f32; 2], &'static str, Color32)>,
}

impl std::fmt::Debug for Mini {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "map {:?}", self.key)
    }
}

impl PartialEq for Mini {
    fn eq(&self, o: &Self) -> bool {
        self.key == o.key
    }
}

fn floor_name(n: i32) -> String {
    if n == 0 { "Basement".into() } else { format!("Floor {n}") }
}

impl MapTab {
    /// Starts reading a level, if it is not the one that is open.
    fn open(&mut self, ctx: &egui::Context, g: &Game, number: usize) {
        if self.level.as_ref().is_none_or(|l| l.0 != number) {
            let (data, scripts) = (g.data.clone(), g.scripts.clone());
            let slot = Slot::start(ctx, move || level::load(&data, number, &scripts).map_err(|e| e.to_string()));
            self.level = Some((number, slot));
            self.pictures.clear();
            self.textures.clear();
            (self.view, self.floor, self.zoom, self.shift) = (0, usize::MAX, 1.0, Vec2::ZERO);
        }
    }

    /// One floor up, and from the top to the lowest.
    pub fn next_floor(&mut self) {
        self.floor = if self.floor.saturating_add(1) >= self.floors { 0 } else { self.floor + 1 };
        (self.zoom, self.shift) = (1.0, Vec2::ZERO);
    }

    /// The floor that is open, for the overlay. Or what it is waiting for.
    // you are here. (we dont know where here is)
    pub fn mini(&mut self, ctx: &egui::Context, g: &Game, map: &Map) -> Result<Mini, String> {
        let number = map.level.ok_or("no file for this map")?;
        self.open(ctx, g, number);
        let views = match self.level.as_mut().and_then(|l| l.1.poll()) {
            None => return Err("reading the map...".into()),
            Some(Err(e)) => return Err(format!("could not read this map: {e}")),
            Some(Ok(v)) => v,
        };
        let usable: Vec<&View> = views.iter().filter(|v| v.restricted == map.restricted).collect();
        self.view = if self.view < usable.len() { self.view } else { 0 };
        let floors = &usable.get(self.view).ok_or("the game has no map for this")?.floors;
        self.floors = floors.len();
        if self.floor >= floors.len() {
            self.floor = (0..floors.len()).rev().max_by_key(|i| floors[*i].rooms.len()).unwrap_or(0);
        }
        let floor = floors.get(self.floor).ok_or("this map has no floors")?;
        paint(&mut self.pictures, &mut self.textures, ctx, g, &floor.sprite);
        let texture = self.textures.get(&floor.sprite).cloned();
        let rooms: Vec<[[f32; 2]; 4]> = floor.rooms.iter().flat_map(|r| &r.outline).map(|b| b.map(|p| floor.on_picture(p))).collect();
        let labels: Vec<_> = floor.markers.iter().filter(|m| m.kind == Kind::Room).map(|m| (m.at, m.label.clone())).collect();
        let marks: Vec<_> = floor.markers.iter().filter(|m| m.kind != Kind::Room && self.shown[m.kind as usize]).map(|m| (m.at, letter(m.kind), colour(m.kind))).collect();
        let mut part = Rect::NOTHING;
        for p in rooms.iter().flatten().chain(labels.iter().map(|l| &l.0)).chain(marks.iter().map(|m| &m.0)) {
            part.extend_with(Pos2::new(p[0], p[1]));
        }
        let part = part.expand(0.02).intersect(Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)));
        let shape = texture.as_ref().map_or(Vec2::new(16.0, 9.0), |t| t.resolution_vec2());
        Ok(Mini { key: (number, self.view, self.floor, texture.is_some()), name: floor_name(floor.number), texture, shape, part, rooms, labels, marks })
    }

    /// Goes up or down. Floors are stored from the lowest.
    pub fn floor(&mut self, by: isize) {
        self.floor = self.floor.saturating_add_signed(by).min(self.floors.saturating_sub(1));
        (self.zoom, self.shift) = (1.0, Vec2::ZERO);
    }

    /// Steps through the things to place.
    pub fn spot(&mut self, by: isize) {
        let at = SPOTS.iter().position(|s| s.0 == self.help).unwrap_or(0) as isize;
        self.help = SPOTS[(at + by).rem_euclid(SPOTS.len() as isize) as usize].0;
    }

    /// Tier 1, 2, 3 and for D.O.T.S also 3 on the floor.
    pub fn tier(&mut self, by: isize) {
        let dots = self.help == Help::Dots;
        let at = self.tier as isize + isize::from(dots && self.tier == 2 && self.flat);
        let to = (at + by).clamp(0, if dots { 3 } else { 2 });
        if dots {
            self.flat = to == 3;
        }
        self.tier = to.min(2) as usize;
    }

    pub fn show(&mut self, ui: &mut Ui, g: &Game, map: &Map, album: &mut Album) {
        let Some(number) = map.level else {
            ui.colored_label(RED, "This map's level file was not found.");
            return;
        };
        self.open(ui.ctx(), g, number);
        let Some((_, slot)) = &mut self.level else { return };
        let views = match slot.poll() {
            None => {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label("Reading the level from your game files...");
                });
                return;
            }
            Some(Err(e)) => {
                ui.colored_label(RED, format!("Could not read this level: {e}"));
                return;
            }
            Some(Ok(v)) => v,
        };
        // A restricted contract opens one of several parts. The full map has just one view.
        let usable: Vec<&View> = views.iter().filter(|v| v.restricted == map.restricted).collect();
        if usable.is_empty() {
            ui.label("The game has no map for this contract.");
            return;
        }
        if self.view >= usable.len() {
            self.view = 0;
        }
        let before = (self.view, self.floor);
        if usable.len() > 1 {
            ui.horizontal_wrapped(|ui| {
                ui.label("Open part:");
                for (i, v) in usable.iter().enumerate() {
                    ui.selectable_value(&mut self.view, i, &v.name);
                }
            });
        }
        let floors = &usable[self.view].floors;
        self.floors = floors.len();
        if self.floor >= floors.len() {
            // Open on the floor with the most rooms, not on the basement.
            self.floor = (0..floors.len()).rev().max_by_key(|i| floors[*i].rooms.len()).unwrap_or(0);
        }
        ui.horizontal_wrapped(|ui| {
            for (i, f) in floors.iter().enumerate() {
                ui.selectable_value(&mut self.floor, i, floor_name(f.number));
            }
            if ui.button("Reset view").clicked() {
                (self.zoom, self.shift) = (1.0, Vec2::ZERO);
            }
            ui.weak("scroll to zoom, drag to move");
        });
        if before != (self.view, self.floor) {
            (self.zoom, self.shift) = (1.0, Vec2::ZERO);
        }
        let Some(floor) = floors.get(self.floor) else { return };
        ui.horizontal_wrapped(|ui| {
            for k in Kind::ALL {
                let n = floor.markers.iter().filter(|m| m.kind == k).count();
                if n > 0 {
                    let mark = letter(k);
                    let text = if mark.is_empty() { k.name().to_owned() } else { format!("{mark} {}", k.name()) };
                    let text = if k == Kind::Room || n == 1 { text } else { format!("{text} ({n})") };
                    ui.toggle_value(&mut self.shown[k as usize], RichText::new(text).color(colour(k)));
                }
            }
        });

        ui.horizontal_wrapped(|ui| {
            ui.strong("Best spot for");
            for (h, name) in SPOTS {
                ui.selectable_value(&mut self.help, h, name);
            }
            ui.separator();
            ui.strong("Range at the mouse");
            let now = if let Help::Reach(i) = self.help { REACH[i].0 } else { "off" };
            egui::ComboBox::from_id_salt("reach").selected_text(now).show_ui(ui, |ui| {
                for (i, r) in REACH.iter().enumerate() {
                    ui.selectable_value(&mut self.help, Help::Reach(i), r.0);
                }
            });
            if self.help != Help::Off {
                ui.separator();
                if self.help == Help::Dots && self.tier == 2 {
                    ui.separator();
                    ui.selectable_value(&mut self.flat, false, "on a wall");
                    ui.selectable_value(&mut self.flat, true, "on the floor");
                }
            }
        });
        // What the tiers look like, with a small drawing of each when pointed at.
        let item = match self.help {
            Help::Dots | Help::Reach(0) => "D.O.T.S. Projector",
            Help::Camera | Help::Reach(1) => "Video Camera",
            Help::Book => "Ghost Writing Book",
            Help::Reach(2) => "Photo Camera",
            Help::Reach(3) => "EMF Reader",
            Help::Reach(4) => "Spirit Box",
            Help::Crucifix | Help::Reach(5) => "Crucifix",
            Help::Reach(6) => "Incense",
            Help::Reach(7) => "Parabolic Microphone",
            Help::Reach(8) => "Sound Recorder",
            _ => "",
        };
        if !item.is_empty() {
            ui.horizontal_wrapped(|ui| crate::gear::tier_pictures(ui, g, album, item, &mut self.tier));
        }
        // Filled in below, once the mouse position on the map is known.
        let note_at = ui.cursor().min;
        if self.help != Help::Off {
            // Always two lines, so the map does not jump.
            ui.label("\n");
        }

        let key = floor.sprite.clone();
        if let Some(n) = paint(&mut self.pictures, &mut self.textures, ui.ctx(), g, &key) {
            ui.weak(n);
        }

        let texture = self.textures.get(&key);
        // Every map screen in the game is 16 by 9.
        let shape = texture.map_or(Vec2::new(16.0, 9.0), |t| t.resolution_vec2());
        let (area, touch) = ui.allocate_exact_size(ui.available_size().max(Vec2::splat(200.0)), Sense::click_and_drag());
        let fit = (area.width() / shape.x).min(area.height() / shape.y);
        self.shift += touch.drag_delta();
        if let Some(mouse) = touch.hover_pos() {
            let reach = matches!(self.help, Help::Reach(_));
            let by = ui.input(|i| {
                let d = i.smooth_scroll_delta();
                if reach && i.modifiers.shift {
                    self.turn += (d.x + d.y) / 150.0;
                    1.0
                } else {
                    (d.y / 300.0).exp() * i.zoom_delta()
                }
            });
            let zoom = (self.zoom * by).clamp(1.0, 8.0);
            // Keep the point under the mouse where it is.
            let from = mouse - area.center() - self.shift;
            self.shift += from * (1.0 - zoom / self.zoom);
            self.zoom = zoom;
        }
        let limit = shape * fit * self.zoom / 2.0;
        self.shift = self.shift.clamp(-limit, limit);
        let on = Rect::from_center_size(area.center() + self.shift, shape * fit * self.zoom);
        let paint = ui.painter_at(area);
        paint.rect_filled(area, 0.0, Color32::from_gray(18));
        if let Some(t) = texture {
            paint.image(t.id(), on, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
        }
        let place = |at: [f32; 2]| on.min + Vec2::new(at[0] * on.width(), at[1] * on.height());
        let outlined = |at: Pos2, text: &str, size: f32, c: Color32| {
            for d in [Vec2::new(1.0, 1.0), Vec2::new(-1.0, -1.0), Vec2::new(1.0, -1.0), Vec2::new(-1.0, 1.0)] {
                paint.text(at + d, Align2::CENTER_CENTER, text, FontId::proportional(size), Color32::BLACK);
            }
            paint.text(at, Align2::CENTER_CENTER, text, FontId::proportional(size), c);
        };
        // Equipment under the markers.
        let metre = Vec2::new(floor.metres[1][0] * on.width(), floor.metres[1][1] * on.height()).length();
        let fill = |shape: &[Pos2], c: Color32| {
            // Fans from the first point, since views are not always convex.
            let mut mesh = egui::Mesh::default();
            for p in shape {
                mesh.colored_vertex(*p, c.gamma_multiply(0.28));
            }
            for i in 1..shape.len().saturating_sub(1) as u32 {
                mesh.add_triangle(0, i, i + 1);
            }
            paint.add(mesh);
            paint.add(egui::Shape::closed_line(shape.to_vec(), Stroke::new(1.0, c.gamma_multiply(0.8))));
        };
        // Without the picture, the rooms themselves show where everything is.
        if texture.is_none() {
            for b in floor.rooms.iter().flat_map(|r| &r.outline) {
                let shape = b.map(|p| place(floor.on_picture(p))).to_vec();
                paint.add(egui::Shape::convex_polygon(shape, Color32::from_gray(40), Stroke::new(1.0, Color32::from_gray(90))));
            }
        }
        let blue = Color32::from_rgb(90, 200, 250);
        let mut line = String::new();
        if let Help::Reach(i) = self.help {
            let (range, half) = REACH[i].1[self.tier];
            line = format!("{} tier {}: {range} m{}", REACH[i].0, self.tier + 1, if half < 180.0 { format!(", {:.0} degrees wide. Shift + scroll turns it.", half * 2.0) } else { " all around".into() });
            if let Some(mouse) = touch.hover_pos() {
                let mut shape = vec![mouse];
                for k in 0..=48 {
                    let a = self.turn + (k as f32 / 24.0 - 1.0) * half.to_radians();
                    shape.push(mouse + Vec2::new(a.cos(), a.sin()) * range * metre);
                }
                if half >= 180.0 {
                    shape.remove(0);
                }
                fill(&shape, blue);
            }
        } else if self.help != Help::Off {
            let spot = |p: place::P| place(floor.on_picture(p));
            let want = Want { help: self.help, tier: self.tier, flat: self.flat };
            let lying = want.tool() == Some(Tool::DotsFloor);
            // Fills what a device covers and draws the device itself.
            let draw = |p: &Pick, c: Color32, here: bool| {
                let at = spot(p.at);
                if here {
                    let shape: Vec<Pos2> = p.shape.iter().map(|q| spot(*q)).collect();
                    if p.dir.is_none() || lying {
                        // Around a point in the middle, the fan has to start there.
                        let mut all = vec![at];
                        all.extend(&shape);
                        all.extend(shape.first());
                        fill(&all, c);
                    } else {
                        fill(&shape, c);
                    }
                }
                if let Some(d) = p.dir {
                    let tip = spot([p.at[0] + d[0], p.at[1] + d[1]]);
                    let way = (tip - at).normalized() * 16.0;
                    if lying {
                        paint.line_segment([at - way, at + way], Stroke::new(4.0, c));
                    } else {
                        paint.arrow(at, way, Stroke::new(2.0, c));
                    }
                }
                paint.rect(Rect::from_center_size(at, Vec2::splat(9.0)), 2.0, c, Stroke::new(1.0, Color32::BLACK), egui::StrokeKind::Outside);
                at
            };
            // The room under the mouse, or else the one whose name is closest.
            let under = |r: &Room, m: Pos2| r.outline.iter().any(|b| {
                let c = b.map(&spot);
                let side = |k: usize| (c[(k + 1) % 4] - c[k]).rot90().dot(m - c[k]) > 0.0;
                (1..4).all(|k| side(k) == side(0))
            });
            let chosen = touch.hover_pos().and_then(|m| floor.rooms.iter().find(|r| under(r, m))
                .or_else(|| floor.rooms.iter().min_by(|a, b| spot(a.centre).distance(m).total_cmp(&spot(b.centre).distance(m)))));
            line = match chosen {
                Some(room) => advice(room, floor, want),
                None => "Point at a room to see what the spot covers.".into(),
            };
            for room in &floor.rooms {
                let here = chosen.is_some_and(|c| std::ptr::eq(c, room));
                for (n, p) in picks(room, want).iter().enumerate().take(if here { 2 } else { 1 }) {
                    let c = if n == 0 { blue } else { Color32::from_rgb(250, 170, 90) };
                    let at = draw(p, c, here);
                    if here {
                        outlined(at + Vec2::new(0.0, -14.0), &format!("{:.0}%", p.share * 100.0), 13.0, c);
                    }
                }
            }
            if let Some(p) = chosen.and_then(|room| both(room, &floor.pairs, want)) {
                let c = Color32::from_rgb(120, 230, 120);
                let at = draw(&p.pick, c, true);
                outlined(at + Vec2::new(0.0, 16.0), "2 rooms", 13.0, c);
            }
        }
        if !line.is_empty() {
            ui.painter().text(note_at, Align2::LEFT_TOP, line, FontId::proportional(14.0), blue);
        }
        let mut near: Option<(f32, Pos2, &str)> = None;
        for m in floor.markers.iter().filter(|m| self.shown[m.kind as usize]) {
            let at = place(m.at);
            if m.kind == Kind::Room {
                outlined(at, &m.label, 11.0, colour(m.kind));
                continue;
            }
            paint.circle(at, 8.0, colour(m.kind), Stroke::new(1.5, Color32::BLACK));
            paint.text(at, Align2::CENTER_CENTER, letter(m.kind), FontId::proportional(11.0), Color32::BLACK);
            if let Some(d) = touch.hover_pos().map(|p| p.distance(at)).filter(|d| *d < 10.0) {
                if near.is_none_or(|n| d < n.0) {
                    near = Some((d, at, m.kind.name()));
                }
            }
        }
        if let Some((_, at, name)) = near {
            outlined(at - Vec2::new(0.0, 18.0), name, 14.0, Color32::WHITE);
        }
    }
}

#[derive(Default)]
pub struct MediaTab {
    /// Unique and repeated shots for each entry.
    taken: HashMap<(usize, i32), i32>,
    kind: usize,
    tier: i32,
}

/// First shot plus repeats, each with the bonus of the camera tier (0, 1 or 2).
// dying for $20
pub fn reward(unique: i32, duplicate: i32, shots: i32, tier: i32) -> i32 {
    if shots <= 0 { 0 } else { unique + tier + (shots - 1) * (duplicate + tier) }
}

impl MediaTab {
    pub fn jump(&mut self, kind: usize) {
        self.kind = kind;
    }
    pub fn clear(&mut self) {
        self.taken.clear();
    }

    pub fn show(&mut self, ui: &mut Ui, g: &Game) {
        ui.horizontal(|ui| {
            for (i, name) in ["Photos", "Videos", "Sounds"].into_iter().enumerate() {
                ui.selectable_value(&mut self.kind, i, name);
            }
            ui.separator();
            ui.label("Equipment tier");
            for t in 0..3 {
                ui.selectable_value(&mut self.tier, t, (t + 1).to_string());
            }
        });
        let bit = 1 << self.kind;
        let total: i32 = g.media.iter().enumerate()
            .map(|(i, m)| reward(m.unique, m.duplicate, self.taken.get(&(i, bit)).copied().unwrap_or(0), self.tier)).sum();
        ui.horizontal(|ui| {
            ui.heading(format!("${total}"));
            ui.weak("before the difficulty multiplier");
            if ui.button("Clear").clicked() {
                self.taken.retain(|k, _| k.1 != bit);
            }
        });
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            let list: Vec<usize> = (0..g.media.len()).filter(|i| g.media[*i].kinds & bit != 0).collect();
            let cols = flow::columns(ui, 390.0, 4);
            let each = list.len().div_ceil(cols).max(1);
            ui.columns(cols, |sides| {
                for (c, (ui, part)) in sides.iter_mut().zip(list.chunks(each)).enumerate() {
                    egui::Grid::new(("media", c)).striped(true).num_columns(4).spacing([14.0, 6.0]).show(ui, |ui| {
                        for head in ["What", "First", "Repeat", "Taken"] {
                            ui.strong(head);
                        }
                        ui.end_row();
                        for i in part {
                            let m = &g.media[*i];
                            let n = self.taken.entry((*i, bit)).or_insert(0);
                            let r = ui.label(&m.name);
                            crate::seek::glow(ui, &m.name, r.rect);
                            ui.label(format!("${}", m.unique + self.tier));
                            ui.label(format!("${}", m.duplicate + self.tier));
                            ui.horizontal(|ui| {
                                if ui.button("-").clicked() {
                                    *n = (*n - 1).max(0);
                                }
                                ui.monospace(n.to_string());
                                if ui.button("+").clicked() {
                                    *n += 1;
                                }
                            });
                            ui.end_row();
                        }
                    });
                }
            });
        });
    }
}

/// A random number below `n`. The hasher is seeded by the system.
// haunted dice
fn random(n: usize) -> usize {
    std::collections::hash_map::RandomState::new().build_hasher().finish() as usize % n.max(1)
}

pub struct RollTab {
    sizes: [bool; 3],
    restricted: bool,
    map: Option<usize>,
    count: usize,
    items: Vec<String>,
}

impl Default for RollTab {
    fn default() -> Self {
        Self { sizes: [true; 3], restricted: false, map: None, count: 5, items: Vec::new() }
    }
}

impl RollTab {
    /// Returns a map when the user wants to use the rolled one.
    pub fn show(&mut self, ui: &mut Ui, g: &Game, album: &mut Album) -> Option<usize> {
        let mut use_it = None;
        ui.heading("Random map");
        ui.horizontal(|ui| {
            for (on, name) in self.sizes.iter_mut().zip(["Small", "Medium", "Large"]) {
                ui.checkbox(on, name);
            }
            ui.checkbox(&mut self.restricted, "Restricted ones too");
        });
        let pool: Vec<usize> = g.maps.iter().enumerate()
            .filter(|(_, m)| self.sizes[m.size.clamp(0, 2) as usize] && (self.restricted || !m.restricted)).map(|(i, _)| i).collect();
        ui.horizontal(|ui| {
            if ui.add_enabled(!pool.is_empty(), egui::Button::new("Roll map")).clicked() {
                self.map = Some(pool[random(pool.len())]);
            }
            if let Some(m) = self.map.filter(|i| *i < g.maps.len()) {
                ui.strong(&g.maps[m].name);
                if ui.button("Use this map").clicked() {
                    use_it = Some(m);
                }
            }
        });
        ui.separator();
        ui.heading("Random items");
        ui.horizontal(|ui| {
            ui.add(egui::Slider::new(&mut self.count, 1..=g.equipment.len().max(1)).text("items"));
            if ui.button("Roll items").clicked() {
                let mut left = g.equipment.clone();
                self.items = (0..self.count.min(left.len())).map(|_| left.swap_remove(random(left.len()))).collect();
            }
        });
        ui.add_space(8.0);
        // Large pictures, so the whole team can read them from a stream.
        let store = g.store.as_ref().ok();
        ui.horizontal_wrapped(|ui| {
            for i in &self.items {
                let (area, _) = ui.allocate_exact_size(Vec2::new(190.0, 132.0), Sense::hover());
                ui.painter().rect_filled(area, 6.0, ui.visuals().faint_bg_color);
                let slot = Rect::from_min_size(area.min + Vec2::splat(6.0), Vec2::new(178.0, 94.0));
                ui.painter().rect_filled(slot, 4.0, Color32::BLACK);
                if let Some(icon) = store.and_then(|s| s.iter().find(|x| x.name == *i)).and_then(|x| x.tiers.first()).and_then(|t| t.icon.clone()) {
                    album.icon(ui, &g.data, &Key::Icon(icon), slot.shrink(3.0));
                }
                ui.painter().text(area.center_bottom() - Vec2::new(0.0, 16.0), Align2::CENTER_CENTER, i, FontId::proportional(14.0), ui.visuals().strong_text_color());
            }
        });
        use_it
    }
}

/// Git on Windows may have changed the line endings.
static GUIDE: std::sync::LazyLock<String> = std::sync::LazyLock::new(|| plain_lines(include_str!("../docs/guide.md")));

fn plain_lines(text: &str) -> String {
    text.replace("\r\n", "\n")
}
/// Guide sections in the order of the team size buttons.
const TEAMS: [&str; 4] = ["Solo", "Duo", "Trio", "Squad"];

/// The text of one "## " section.
fn section(title: &str) -> &'static str {
    find_section(&GUIDE, title)
}

fn find_section<'a>(guide: &'a str, title: &str) -> &'a str {
    guide.split("\n## ").find_map(|s| s.strip_prefix(title)?.strip_prefix('\n')).unwrap_or_default()
}

/// One point of a list. A name in bold at its start stays bold.
pub fn bullet(ui: &mut Ui, text: &str) {
    let r = ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        ui.label("\u{2022}");
        let font = egui::TextStyle::Body.resolve(ui.style());
        let mut job = egui::text::LayoutJob::default();
        let (name, rest) = text.strip_prefix("**").and_then(|s| s.split_once("**")).unwrap_or(("", text));
        job.append(name, 0.0, egui::TextFormat::simple(font.clone(), ui.visuals().strong_text_color()));
        job.append(rest, 0.0, egui::TextFormat::simple(font, ui.visuals().text_color()));
        ui.add(egui::Label::new(job).wrap());
    }).response;
    crate::seek::glow(ui, text, r.rect);
}

/// Draws the bits of markdown the guide uses: bold lines, lists and one kind of table.
// worlds smallest markdown parser. do not feed it real markdown
fn markdown(ui: &mut Ui, text: &str, salt: &str) {
    let rows: Vec<&str> = text.lines().filter(|l| l.starts_with('|') && !l.starts_with("|---")).collect();
    let mut drawn = false;
    for line in text.lines() {
        if line.starts_with('|') {
            if !std::mem::replace(&mut drawn, true) {
                egui::Grid::new(("guide", salt)).striped(true).spacing([16.0, 4.0]).show(ui, |ui| {
                    for (i, row) in rows.iter().enumerate() {
                        for cell in row.trim_matches('|').split('|') {
                            let cell = RichText::new(cell.trim());
                            ui.label(if i == 0 { cell.strong() } else { cell });
                        }
                        ui.end_row();
                    }
                });
            }
        } else if let Some(item) = line.strip_prefix("- ") {
            bullet(ui, item);
        } else if !line.trim().is_empty() {
            ui.label(line);
        }
    }
}

/// What to carry on each walk: a title, then who takes what.
type Walk = (&'static str, &'static [(&'static str, [&'static str; 3])]);
// 3 slots. THREE. they have two hands and pockets and its THREE
const BAGS: [&[Walk]; 4] = [
    &[
        ("Trip 1", &[("You", ["EMF Reader", "D.O.T.S. Projector", "Ghost Writing Book"])]),
        ("Trip 2", &[("You", ["Spirit Box", "UV Light", "Thermometer"])]),
        ("Trip 3, only if you stay", &[("You", ["Incense", "Igniter", "Crucifix"])]),
    ],
    &[
        ("Trip 1", &[("Player 1", ["EMF Reader", "D.O.T.S. Projector", "Ghost Writing Book"]), ("Player 2", ["Spirit Box", "UV Light", "Thermometer"])]),
        ("Trip 2", &[("Player 2", ["Incense", "Igniter", "Crucifix"])]),
    ],
    &[
        ("One trip", &[("Player 1, finder", ["EMF Reader", "Thermometer", "Spirit Box"]), ("Player 2, placer", ["D.O.T.S. Projector", "Ghost Writing Book", "Video Camera"]), ("Player 3, guard", ["UV Light", "Incense", "Igniter"])]),
        ("Trip 2, for money", &[("Player 3", ["Crucifix", "Salt", "Photo Camera"])]),
    ],
    &[
        ("One trip", &[("Player 1, finder", ["EMF Reader", "Thermometer", "Spirit Box"]), ("Player 2, placer", ["D.O.T.S. Projector", "Ghost Writing Book", "Video Camera"]),
            ("Player 3, guard", ["Crucifix", "Incense", "Igniter"]), ("Player 4, extra", ["UV Light", "D.O.T.S. Projector", "Photo Camera"])]),
    ],
];

/// The three things in one player's hands, with the game's pictures.
fn bag(ui: &mut Ui, g: &Game, album: &mut Album, title: &str, who: &str, items: &[&str; 3]) {
    let store = g.store.as_ref().ok();
    ui.horizontal(|ui| {
        ui.label(RichText::new(who).strong().size(15.0));
        ui.label(RichText::new(title).color(GOLD));
    });
    let wide = ((ui.available_width() - 12.0) / 3.0).min(150.0);
    let (area, _) = ui.allocate_exact_size(Vec2::new(wide * 3.0 + 12.0, wide * 0.62 + 20.0), Sense::hover());
    for (i, item) in items.iter().enumerate() {
        let slot = Rect::from_min_size(area.min + Vec2::new((wide + 6.0) * i as f32, 0.0), Vec2::new(wide, wide * 0.62));
        ui.painter().rect_filled(slot, 4.0, Color32::BLACK);
        if let Some(icon) = store.and_then(|s| s.iter().find(|x| x.name == *item)).and_then(|x| x.tiers.first()).and_then(|t| t.icon.clone()) {
            album.icon(ui, &g.data, &Key::Icon(icon), slot.shrink(3.0));
        }
        let short = item.replace(" Projector", "").replace("Ghost ", "").replace(" Reader", "");
        ui.painter().text(slot.center_bottom() + Vec2::new(0.0, 11.0), Align2::CENTER_CENTER, short, FontId::proportional(12.0), ui.visuals().text_color());
    }
}

/// Moving drawings that belong to a section.
fn drawings(title: &str) -> Vec<Drawing> {
    let items: &[(&str, usize)] = match title {
        "Placement" => &[("D.O.T.S. Projector", 0), ("D.O.T.S. Projector", 1), ("D.O.T.S. Projector", 2), ("Crucifix", 1)],
        "Objectives fast" => &[("Motion Sensor", 1), ("Parabolic Microphone", 1), ("Incense", 1)],
        "How the ghost decides" => &[("EMF Reader", 1), ("Spirit Box", 1), ("Thermometer", 1)],
        "Everyone" => &[("Sanity Medication", 0), ("Firelight", 1)],
        _ => &[],
    };
    items.iter().map(|i| Drawing::Item(i.0, i.1)).chain(haunt::for_section(title).iter().map(|g| Drawing::Ghost(*g))).collect()
}

#[derive(Clone, Copy)]
enum Drawing {
    Item(&'static str, usize),
    Ghost(i32),
}

fn draw(ui: &mut Ui, d: Drawing) {
    let wide = ui.available_width();
    let size = Vec2::new(wide, (wide * 0.36).clamp(130.0, 180.0));
    let says = match d {
        Drawing::Item(item, tier) => demo::show(ui, item, tier, &demo::Look { emf: 5, pill: 30 }, size),
        Drawing::Ghost(g) => haunt::show(ui, g, size),
    };
    // Two lines are kept free, so that nothing moves when the text changes.
    ui.allocate_ui(Vec2::new(wide, 32.0), |ui| {
        ui.set_min_height(32.0);
        ui.label(RichText::new(says).size(13.0));
    });
}

/// One page of the guide: its section in the text, its name in the list, and what it answers.
struct Topic {
    group: &'static str,
    section: &'static str,
    name: &'static str,
    about: &'static str,
}

const fn topic(group: &'static str, section: &'static str, name: &'static str, about: &'static str) -> Topic {
    Topic { group, section, name, about }
}

/// The first page follows the team size and the last one is made of checked claims, so those two have no section.
const PLAN: &str = "";
const MYTHS: &str = "?";
const SIGHT: &str = "What it sees";
const LOOP: &str = "Looping";
pub const MYTH_PAGE: usize = 12;
const TOPICS: [Topic; 13] = [
    topic("Your game", PLAN, "My plan", "What to carry and who does what"),
    topic("Your game", "Objectives fast", "Objectives fast", "Finish them in the best order"),
    topic("Your game", "Placement", "Where to put things", "D.O.T.S, camera, book, crucifix"),
    topic("The ghost", "Ghost events", "Ghost events", "When they start, how to ask for one"),
    topic("The ghost", "Running from it", "Running", "Your speed, its speed, sprint"),
    topic("The ghost", LOOP, "Looping", "Run around a counter, every ghost"),
    topic("The ghost", SIGHT, "Can it see me?", "Your hitbox, standing and crouched"),
    topic("The ghost", "How the ghost decides", "How it thinks", "Hunts, evidence chances, cold"),
    topic("The ghost", "Ghosts that change with team size", "Ghosts and team size", "Who is worse in a group"),
    topic("Harder games", "Zero evidence", "Zero evidence", "Find it without any evidence"),
    topic("Harder games", "By difficulty", "By difficulty", "What changes from Amateur up"),
    topic("Good to know", "Everyone", "Sanity and basics", "How fast you lose sanity"),
    topic("Good to know", MYTHS, "True or false?", "What players say, checked"),
];

const BLUE: Color32 = Color32::from_rgb(120, 185, 255);
const GREEN: Color32 = Color32::from_rgb(120, 210, 130);
const GOLD: Color32 = Color32::from_rgb(230, 180, 90);

#[derive(Default)]
pub struct GuideTab {
    team: usize,
    topic: usize,
    find: String,
    /// Which answers the claims page shows.
    answer: Option<crate::myth::Answer>,
    /// The picked page starts at its top.
    fresh: bool,
    sight: crate::sight::Sight,
    pub ring: crate::ring::Looper,
}

/// A page in blocks: what comes before the first bold line, then each bold line with its text.
fn blocks(text: &str) -> Vec<(&str, String)> {
    let mut out: Vec<(&str, String)> = vec![("", String::new())];
    for line in text.lines() {
        match line.strip_prefix("**").and_then(|s| s.strip_suffix("**")) {
            Some(head) => out.push((head, String::new())),
            None => {
                let last = &mut out.last_mut().unwrap().1;
                last.push_str(line);
                last.push('\n');
            }
        }
    }
    out.retain(|b| !b.1.trim().is_empty());
    out
}

fn text_card(ui: &mut Ui, head: &str, body: &str, salt: &str) {
    card(ui, |ui| {
        let c = match head {
            "What the game does" => BLUE,
            "What to do" => GREEN,
            _ => GOLD,
        };
        if !head.is_empty() {
            ui.label(RichText::new(head).strong().size(15.0).color(c));
        }
        markdown(ui, body, salt);
    });
}

/// Every page: its number, name and what it answers.
pub fn pages() -> impl Iterator<Item = (usize, &'static str, &'static str)> {
    TOPICS.iter().enumerate().map(|(n, t)| (n, t.name, t.about))
}

/// Every point of the guide: page, team size if it is about one, where it stands, and the text.
pub fn lines() -> Vec<(usize, Option<usize>, String, String)> {
    let mut out = Vec::new();
    for (n, t) in TOPICS.iter().enumerate().filter(|t| t.1.section != MYTHS) {
        let parts = if t.section == PLAN { TEAMS.iter().enumerate().map(|(i, s)| (Some(i), *s)).collect() } else { vec![(None, t.section)] };
        for (team, name) in parts {
            for (head, body) in blocks(section(name)) {
                let place = if team.is_some() { format!("{}, {name}", t.name) } else { t.name.to_owned() };
                let place = if head.is_empty() { place } else { format!("{place}: {head}") };
                for l in body.lines().filter(|l| !l.trim().is_empty() && !l.starts_with("|--")) {
                    let text = match l.strip_prefix('|') {
                        Some(row) => row.trim_end_matches('|').split('|').map(str::trim).collect::<Vec<_>>().join(", "),
                        None => l.strip_prefix("- ").unwrap_or(l).to_owned(),
                    };
                    out.push((n, team, place.clone(), text));
                }
            }
        }
    }
    out
}

/// The lines with all of these words, and the page they are on.
fn hits(find: &str, team: usize) -> Vec<(usize, &'static str)> {
    let words: Vec<String> = find.to_lowercase().split_whitespace().map(str::to_owned).collect();
    let fits = |l: &str| {
        let l = l.to_lowercase();
        words.iter().all(|w| l.contains(w.as_str()))
    };
    let mut out = Vec::new();
    for (n, t) in TOPICS.iter().enumerate() {
        if t.section == MYTHS {
            out.extend(crate::myth::ALL.iter().filter(|m| fits(&format!("{} {}", m.claim, m.why))).map(|m| (n, m.claim)));
        } else {
            let text = section(if t.section == PLAN { TEAMS[team] } else { t.section });
            out.extend(text.lines().filter(|l| (l.starts_with("- ") || l.starts_with('|') && !l.starts_with("|--")) && fits(l)).map(|l| (n, l)));
        }
    }
    out
}

impl GuideTab {
    /// Moves to another page. Used by the shortcuts too.
    pub fn go(&mut self, by: isize) {
        self.find.clear();
        self.open((self.topic as isize + by).clamp(0, TOPICS.len() as isize - 1) as usize);
    }
    pub fn jump(&mut self, page: usize, team: Option<usize>) {
        (self.find, self.answer) = (String::new(), None);
        self.team = team.unwrap_or(self.team);
        self.open(page);
    }
    pub fn size(&mut self, by: isize) {
        self.team = (self.team as isize + by).rem_euclid(TEAMS.len() as isize) as usize;
    }
    fn open(&mut self, n: usize) {
        self.topic = n;
        self.fresh = true;
    }

    #[allow(clippy::too_many_arguments)]
    pub fn show(&mut self, ui: &mut Ui, g: &Game, album: &mut Album, map: &Map, d: &Difficulty, blood_moon: bool, picked: &[(i32, bool)]) {
        let wide = ui.available_width() > 760.0;
        if wide {
            egui::Panel::left("guide list").resizable(false).exact_size(232.0).show(ui, |ui| {
                egui::ScrollArea::vertical().id_salt("guide list").auto_shrink(false).show(ui, |ui| self.list(ui));
            });
        } else {
            ui.horizontal_wrapped(|ui| {
                for (n, t) in TOPICS.iter().enumerate() {
                    if ui.selectable_label(self.topic == n && self.find.is_empty(), t.name).clicked() {
                        self.find.clear();
                        self.open(n);
                    }
                }
            });
            ui.add(egui::TextEdit::singleline(&mut self.find).hint_text("find in the guide"));
            ui.separator();
        }
        // Every page has its own place, so nothing moves when another one opens.
        let mut area = egui::ScrollArea::vertical().id_salt(("guide", self.topic, self.find.is_empty())).auto_shrink(false);
        if std::mem::take(&mut self.fresh) {
            area = area.vertical_scroll_offset(0.0);
        }
        area.show(ui, |ui| {
            egui::Frame::new().inner_margin(egui::Margin { left: if wide { 12 } else { 0 }, right: 12, top: 4, bottom: 12 }).show(ui, |ui| {
                if self.find.trim().is_empty() {
                    self.page(ui, g, album, map, d, blood_moon, picked);
                } else {
                    self.found(ui);
                }
            });
        });
    }

    // table of contents, aka the only organised thing in this repo
    fn list(&mut self, ui: &mut Ui) {
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.add(egui::TextEdit::singleline(&mut self.find).hint_text("find in the guide").desired_width(178.0));
            if !self.find.is_empty() && ui.button("x").on_hover_text("clear").clicked() {
                self.find.clear();
            }
        });
        let mut group = "";
        for (n, t) in TOPICS.iter().enumerate() {
            if t.group != group {
                group = t.group;
                ui.add_space(8.0);
                ui.label(RichText::new(group).size(12.0).color(ui.visuals().weak_text_color()));
            }
            let on = self.topic == n && self.find.is_empty();
            let (area, touch) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 42.0), Sense::click());
            let v = ui.style().interact_selectable(&touch, on);
            if on || touch.hovered() {
                ui.painter().rect_filled(area, 6.0, if on { ui.visuals().selection.bg_fill } else { v.weak_bg_fill });
            }
            let strong = if on { Color32::WHITE } else { ui.visuals().strong_text_color() };
            ui.painter().text(area.left_top() + Vec2::new(10.0, 13.0), Align2::LEFT_CENTER, t.name, FontId::proportional(15.0), strong);
            ui.painter().text(area.left_top() + Vec2::new(10.0, 30.0), Align2::LEFT_CENTER, t.about, FontId::proportional(12.0), if on { Color32::from_gray(225) } else { Color32::from_gray(150) });
            if touch.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                self.find.clear();
                self.open(n);
            }
        }
    }

    fn found(&mut self, ui: &mut Ui) {
        let all = hits(&self.find, self.team);
        ui.label(RichText::new(match all.len() {
            0 => "Nothing found. Try one word, like salt or crucifix.".to_owned(),
            1 => "1 line".to_owned(),
            n => format!("{n} lines"),
        }).strong().size(17.0));
        ui.add_space(6.0);
        let mut to = None;
        for (n, t) in TOPICS.iter().enumerate() {
            let lines: Vec<&str> = all.iter().filter(|h| h.0 == n).map(|h| h.1).collect();
            if lines.is_empty() {
                continue;
            }
            ui.add_space(6.0);
            card(ui, |ui| {
                if ui.link(RichText::new(t.name).strong().size(15.0)).on_hover_text("open this page").clicked() {
                    to = Some(n);
                }
                if t.section == MYTHS {
                    // Never without its answer, most of them are false.
                    crate::myth::ALL.iter().filter(|m| lines.contains(&m.claim)).for_each(|m| crate::myth::line(ui, m));
                    return;
                }
                for l in lines {
                    // Rows of a table and claims become ordinary lines here.
                    let l = l.strip_prefix("- ").map_or_else(|| l.trim_matches('|').split('|').map(str::trim).collect::<Vec<_>>().join(", "), str::to_owned);
                    bullet(ui, &l);
                }
            });
        }
        if let Some(n) = to {
            self.find.clear();
            self.open(n);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn page(&mut self, ui: &mut Ui, g: &Game, album: &mut Album, map: &Map, d: &Difficulty, blood_moon: bool, picked: &[(i32, bool)]) {
        let t = &TOPICS[self.topic];
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(t.name).strong().size(23.0));
            ui.add_space(10.0);
            if t.section == PLAN {
                self.players(ui);
            } else if t.section == MYTHS {
                self.answers(ui);
            } else {
                ui.colored_label(BLUE, "Blue");
                ui.weak("is read from the game files,");
                ui.colored_label(GREEN, "green");
                ui.weak("is advice built on it, not tested in matches.");
            }
        });
        ui.add_space(6.0);
        match t.section {
            PLAN => self.plan(ui, g, album, map, d, blood_moon, picked),
            MYTHS => self.claims(ui),
            title => {
                if title == SIGHT {
                    self.sight.show(ui, g);
                    ui.weak(self.sight.note());
                    ui.add_space(6.0);
                }
                if title == LOOP {
                    self.ring.page(ui, g);
                    ui.add_space(6.0);
                }
                let (pictures, texts) = (drawings(title), blocks(section(title)));
                // A table does not fit in a narrow column.
                let most = if section(title).contains("\n|") { 2 } else { 3 };
                let cols = flow::columns(ui, 400.0, most);
                flow::flow(ui, title, cols, pictures.len() + texts.len(), &mut |ui, n| match pictures.get(n) {
                    Some(p) => draw(ui, *p),
                    None => {
                        let (head, body) = &texts[n - pictures.len()];
                        text_card(ui, head, body, &format!("{title}{n}"));
                    }
                });
            }
        }
    }

    fn players(&mut self, ui: &mut Ui) {
        for (i, name) in TEAMS.into_iter().enumerate() {
            ui.selectable_value(&mut self.team, i, RichText::new(format!("  {name}  ")).size(16.0)).on_hover_text("A / D");
        }
    }

    fn answers(&mut self, ui: &mut Ui) {
        use crate::myth::{self, Answer};
        for (which, name) in [(None, "All"), (Some(Answer::True), "True"), (Some(Answer::False), "False"), (Some(Answer::Partly), "Partly")] {
            let n = myth::ALL.iter().filter(|m| which.is_none_or(|w| w == m.answer)).count();
            ui.selectable_value(&mut self.answer, which, format!("{name} ({n})"));
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn plan(&mut self, ui: &mut Ui, g: &Game, album: &mut Album, map: &Map, d: &Difficulty, blood_moon: bool, picked: &[(i32, bool)]) {
        // The numbers for what is picked on the left.
        let rate = rules::drain(map.size, d, blood_moon, self.team == 0);
        let time = if d.start_sanity > 50 && rate > 0.0 {
            let s = ((d.start_sanity - 50) as f32 / rate).round() as i32;
            (format!("{}:{:02}", s / 60, s % 60), "in the dark until 50% sanity")
        } else {
            ("now".to_owned(), "you start low, it can hunt right away")
        };
        let average = (format!("+{:.0}%", d.pill as f32 / (self.team + 1) as f32), "from one pill, on the team average");
        let stats: Vec<_> = [time, (format!("+{}%", d.pill), "from one pill, for one player"), average].into_iter().take(if self.team == 0 { 2 } else { 3 }).collect();
        let place = format!("{}, {}{}. Change them on the left.", map.name, d.name, if blood_moon { ", Blood Moon" } else { "" });
        let team = self.team;
        let bags: Vec<_> = BAGS[team].iter().flat_map(|(title, players)| players.iter().map(move |(who, items)| (*title, *who, items))).collect();
        // What only repeats the pictures is left out.
        let texts: Vec<_> = blocks(section(TEAMS[team])).into_iter().filter(|b| !b.0.starts_with("One trip")).collect();
        let cols = flow::columns(ui, 400.0, 3);
        flow::flow(ui, TEAMS[team], cols, 3 + bags.len() + texts.len(), &mut |ui, n| match n {
            0 => {
                let wide = ui.available_width();
                let says = haunt::plan(ui, team, Vec2::new(wide, (wide * 0.38).clamp(150.0, 210.0)));
                ui.allocate_ui(Vec2::new(wide, 34.0), |ui| {
                    ui.set_min_height(34.0);
                    ui.label(RichText::new(says).strong());
                });
            }
            1 => card(ui, |ui| {
                for (big, small) in &stats {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(big).strong().size(19.0));
                        ui.label(*small);
                    });
                }
                ui.weak(&place);
            }),
            2 => objectives(ui, g, picked, team),
            n if n < 3 + bags.len() => {
                let (title, who, items) = bags[n - 3];
                card(ui, |ui| bag(ui, g, album, title, who, items));
            }
            n => {
                let (head, body) = &texts[n - 3 - bags.len()];
                text_card(ui, head, body, &format!("plan{n}"));
            }
        });
    }

    fn claims(&mut self, ui: &mut Ui) {
        let list: Vec<_> = crate::myth::ALL.iter().filter(|m| self.answer.is_none_or(|w| w == m.answer)).collect();
        let cols = flow::columns(ui, 360.0, 3);
        flow::flow(ui, ("myths", list.len()), cols, list.len(), &mut |ui, n| card(ui, |ui| crate::myth::line(ui, list[n])));
    }
}

/// The objectives of this contract, spread over the team.
fn objectives(ui: &mut Ui, g: &Game, picked: &[(i32, bool)], team: usize) {
    let plan = gear::fast_plan(picked, &g.board, team);
    card(ui, |ui| {
        ui.label(RichText::new("Your objectives, fastest order").strong().size(15.0).color(GOLD));
        if plan.is_empty() {
            ui.label(if picked.is_empty() { "Pick your 3 on the Objectives tab. Then this shows who does what, and when." } else { "All done. Get out alive." });
        }
        for (when, lines) in plan {
            ui.add_space(4.0);
            ui.label(RichText::new(when).strong());
            lines.iter().for_each(|l| bullet(ui, l));
        }
        let open: Vec<i32> = picked.iter().filter(|p| !p.1).map(|p| p.0).collect();
        for t in gear::together(&open) {
            ui.colored_label(GREEN, t);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn guide_sections_exist() {
        for title in TEAMS.into_iter().chain(["Placement", "How the ghost decides", "Zero evidence", "Ghosts that change with team size", "By difficulty", "Everyone"]) {
            assert!(section(title).len() > 100, "{title}");
        }
    }

    #[test]
    fn every_page_has_text() {
        for t in TOPICS.iter().filter(|t| t.section != PLAN && t.section != MYTHS) {
            assert!(section(t.section).len() > 100, "{}", t.name);
        }
        // No section is left out of the list.
        for head in GUIDE.split("\n## ").skip(1).filter_map(|s| s.lines().next()) {
            assert!(TEAMS.contains(&head) || TOPICS.iter().any(|t| t.section == head), "{head}");
        }
        assert_eq!(TOPICS[MYTH_PAGE].section, MYTHS);
        assert!(lines().len() > 100);
        assert_eq!(blocks("before\n**One**\n- a\n**Two**\n- b\n"), [("", "before\n".to_owned()), ("One", "- a\n".to_owned()), ("Two", "- b\n".to_owned())]);
        assert!(hits("Crucifix walls", 0).len() > 1);
        assert!(hits("qqqq", 0).is_empty());
    }

    #[test]
    fn guide_works_with_windows_line_endings() {
        let windows = GUIDE.replace('\n', "\r\n");
        assert!(find_section(&windows, "Solo").is_empty());
        assert_eq!(find_section(&plain_lines(&windows), "Solo"), section("Solo"));
    }

    #[test]
    fn rewards() {
        assert_eq!(reward(10, 2, 0, 2), 0);
        assert_eq!(reward(10, 2, 1, 0), 10);
        assert_eq!(reward(10, 2, 3, 2), 12 + 4 + 4);
    }

    #[test]
    fn random_stays_in_range() {
        assert!((0..200).all(|_| random(3) < 3));
        assert_eq!(random(1), 0);
    }

    #[test]
    fn stepping_through_tiers() {
        let mut m = MapTab::default();
        m.spot(1);
        assert!(m.help == Help::Dots && m.tier == 2 && !m.flat);
        m.tier(1);
        m.tier(1);
        assert!(m.tier == 2 && m.flat);
        m.tier(-1);
        assert!(m.tier == 2 && !m.flat);
        m.tier(-5);
        assert!(m.tier == 0);
        m.spot(-2);
        assert!(m.help == Help::Crucifix);
    }
}
