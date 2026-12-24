//! The map, media and random pick pages.
use crate::game::{Game, Map};
use crate::level::{self, Kind, Picture, Sprite, View};
use eframe::egui::{self, Align2, Color32, FontId, Pos2, Rect, RichText, Sense, Stroke, Ui, Vec2};
use std::collections::HashMap;
use std::hash::{BuildHasher, Hasher};
use std::sync::mpsc::{channel, Receiver};

const RED: Color32 = Color32::from_rgb(225, 110, 100);

enum Slot<T> {
    Waiting(Receiver<Result<T, String>>),
    Done(Result<T, String>),
}

impl<T: Send + 'static> Slot<T> {
    fn start(ctx: &egui::Context, work: impl FnOnce() -> Result<T, String> + Send + 'static) -> Self {
        let (tx, rx) = channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(work());
            ctx.request_repaint();
        });
        Self::Waiting(rx)
    }
    fn poll(&mut self) -> Option<&Result<T, String>> {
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

pub struct MapTab {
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
        Self { level: None, pictures: HashMap::new(), textures: HashMap::new(), view: 0, floor: 0, floors: 1, shown, zoom: 1.0, shift: Vec2::ZERO }
    }
}

fn floor_name(n: i32) -> String {
    if n == 0 { "Basement".into() } else { format!("Floor {n}") }
}

impl MapTab {
    /// Goes up or down. Floors are stored from the lowest.
    pub fn floor(&mut self, by: isize) {
        self.floor = self.floor.saturating_add_signed(by).min(self.floors.saturating_sub(1));
        (self.zoom, self.shift) = (1.0, Vec2::ZERO);
    }

    pub fn show(&mut self, ui: &mut Ui, g: &Game, map: &Map) {
        let Some(number) = map.level else {
            ui.colored_label(RED, "This map's level file was not found.");
            return;
        };
        if self.level.as_ref().is_none_or(|l| l.0 != number) {
            let (data, scripts) = (g.data.clone(), g.scripts.clone());
            let slot = Slot::start(ui.ctx(), move || level::load(&data, number, &scripts).map_err(|e| e.to_string()));
            self.level = Some((number, slot));
            self.pictures.clear();
            self.textures.clear();
            (self.view, self.floor, self.zoom, self.shift) = (0, 0, 1.0, Vec2::ZERO);
        }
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
            self.floor = 0;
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

        let (data, key) = (g.data.clone(), floor.sprite.clone());
        let slot = self.pictures.entry(key.clone()).or_insert_with(|| {
            let sprite = key.clone();
            Slot::start(ui.ctx(), move || level::picture(&data, &sprite).map_err(|e| e.to_string()))
        });
        let mut note = None;
        if !self.textures.contains_key(&key) {
            match slot.poll() {
                None => note = Some("loading the picture...".to_owned()),
                Some(Err(e)) => note = Some(format!("The picture could not be read ({e}). Positions are still right.")),
                Some(Ok(p)) => {
                    let image = egui::ColorImage::from_rgba_unmultiplied(p.size, &p.rgba);
                    self.textures.insert(key.clone(), ui.ctx().load_texture("map", image, egui::TextureOptions::LINEAR));
                }
            }
        }
        if let Some(n) = note {
            ui.weak(n);
        }

        let texture = self.textures.get(&key);
        // Every map screen in the game is 16 by 9.
        let shape = texture.map_or(Vec2::new(16.0, 9.0), |t| t.resolution_vec2());
        let (area, touch) = ui.allocate_exact_size(ui.available_size().max(Vec2::splat(200.0)), Sense::click_and_drag());
        let fit = (area.width() / shape.x).min(area.height() / shape.y);
        self.shift += touch.drag_delta();
        if let Some(mouse) = touch.hover_pos() {
            let by = ui.input(|i| (i.smooth_scroll_delta().y / 300.0).exp() * i.zoom_delta());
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
pub fn reward(unique: i32, duplicate: i32, shots: i32, tier: i32) -> i32 {
    if shots <= 0 { 0 } else { unique + tier + (shots - 1) * (duplicate + tier) }
}

impl MediaTab {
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
            egui::Grid::new("media").striped(true).num_columns(4).spacing([18.0, 6.0]).show(ui, |ui| {
                ui.strong("What");
                ui.strong("First");
                ui.strong("Repeat");
                ui.strong("Taken");
                ui.end_row();
                for (i, m) in g.media.iter().enumerate().filter(|(_, m)| m.kinds & bit != 0) {
                    let n = self.taken.entry((i, bit)).or_insert(0);
                    ui.label(&m.name);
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
        });
    }
}

/// A random number below `n`. The hasher is seeded by the system.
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
    pub fn show(&mut self, ui: &mut Ui, g: &Game) -> Option<usize> {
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
        for i in &self.items {
            ui.label(format!("\u{2022} {i}"));
        }
        use_it
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
}
