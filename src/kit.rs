//! The equipment as the game's own 3D models, with the parts that react: needle, lights, screens and lamps.
//! What each one shows at which reading is read from the game's code.
use crate::art::{Model, Pose, Reader};
use eframe::egui::{self, Align2, Color32, FontId, Pos2, Rect, Sense, Shape, Stroke, TextureHandle, Ui, Vec2};
use std::collections::HashMap;
use std::path::Path;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;

/// The angles between which the needle of a Tier I EMF Reader stands.
const DIAL: [f32; 6] = [-39.0, -32.0, -22.0, 13.0, 30.0, 48.0];
/// Where it stands when nothing is near.
const REST: f32 = -43.0;

/// The middle of where the game puts the needle for a level from 1 to 5.
fn needle(level: usize) -> f32 {
    let half = |a: usize| (DIAL[a] + DIAL[a + 1]) / 2.0;
    let (low, high) = match level {
        0 | 1 => (REST, DIAL[0]),
        5 => (half(3), DIAL[5]),
        n => (half(n - 2), half(n - 1)),
    };
    (low + high) / 2.0
}

/// What an item is doing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Act {
    Still,
    /// Level from 1 to 5, and the one before.
    Emf(usize, usize),
    /// Degrees Celsius, and how far the view is zoomed in on the reading, from 0 to 1.
    Cold(f32, f32),
    /// Spirit Box: listening, heard without an answer, answered.
    Talk(Option<bool>),
}

type Name = (String, usize);
type Look = (Name, [i32; 2], [i32; 5], usize);

/// Every model asked for so far, and how it was last drawn.
#[derive(Default)]
// the armory. nothing in here can hurt a ghost
pub struct Kits {
    got: HashMap<Name, Option<Result<Arc<Model>, String>>>,
    line: Option<(Sender<Name>, Receiver<(Name, Result<Model, String>)>)>,
    drawn: HashMap<Look, TextureHandle>,
    turned: HashMap<Name, (f32, f32)>,
}

impl Kits {
    fn get(&mut self, ctx: &egui::Context, data: &Path, name: &Name) -> Option<Result<Arc<Model>, String>> {
        let (ask, answers) = self.line.get_or_insert_with(|| {
            let (ask, asked) = channel::<Name>();
            let (tell, told) = channel();
            let (ctx, data) = (ctx.clone(), data.to_owned());
            std::thread::spawn(move || {
                let mut reader = Reader::new(&data);
                for name in asked {
                    let m = reader.kit(&name.0, name.1).map_err(|e| e.to_string());
                    if tell.send((name, m)).is_err() {
                        return;
                    }
                    ctx.request_repaint();
                }
            });
            (ask, told)
        });
        while let Ok((name, m)) = answers.try_recv() {
            self.got.insert(name, Some(m.map(Arc::new)));
        }
        if !self.got.contains_key(name) {
            self.got.insert(name.clone(), None);
            let _ = ask.send(name.clone());
        }
        self.got[name].clone()
    }

    /// Whether the model could not be read, so that something else has to be shown.
    pub fn failed(&mut self, ctx: &egui::Context, data: &Path, item: &str, tier: usize) -> bool {
        matches!(self.get(ctx, data, &(item.to_owned(), tier)), Some(Err(_)))
    }

    /// Draws an item into a square. With `turn` it can be turned with the mouse.
    pub fn show(&mut self, ui: &mut Ui, data: &Path, item: &str, tier: usize, act: Act, side: f32, turn: bool) {
        let name = (item.to_owned(), tier);
        let (area, touch) = ui.allocate_exact_size(Vec2::splat(side), if turn { Sense::drag() } else { Sense::hover() });
        if !ui.is_rect_visible(area) {
            return;
        }
        let model = match self.get(ui.ctx(), data, &name) {
            None => {
                ui.put(Rect::from_center_size(area.center(), Vec2::splat(20.0)), egui::Spinner::new());
                return;
            }
            Some(Err(e)) => {
                ui.painter().text(area.center(), Align2::CENTER_CENTER, "?", FontId::proportional(18.0), ui.visuals().weak_text_color());
                touch.on_hover_text(format!("No model: {e}"));
                return;
            }
            Some(Ok(m)) => m,
        };
        let turned = self.turned.entry(name.clone()).or_default();
        if turn && touch.dragged() {
            turned.0 -= touch.drag_delta().x * 0.012;
            turned.1 = (turned.1 + touch.drag_delta().y * 0.012).clamp(-1.4, 1.4);
        }
        if turn && touch.double_clicked() {
            *turned = (0.0, 0.0);
        }
        let turned = if turn { *turned } else { (0.0, 0.0) };
        let view = (model.view.0 + turned.0, model.view.1 + turned.1);
        let now = ui.input(|i| i.time);
        let mut pose = pose(item, tier, act, now);
        pose.near = near(&model, view, tier, act);
        // Rougher while it turns, so that it stays smooth.
        let dots = (side * ui.ctx().pixels_per_point()) as usize / if touch.dragged() { 2 } else { 1 };
        let fine = |v: f32| (v * 200.0).round() as i32;
        let lamp = pose.lamp.map_or(-1, |c| fine(c[0]) * 1000 + fine(c[1]));
        let look = (name, [fine(view.0), fine(view.1)], [pose.needle.map_or(999, |v| v.round() as i32), pose.part.map_or(999, fine), lamp, pose.near.map_or(0, |n| fine(n.1)), pose.near.map_or(0, |n| fine(n.0[1]))], dots.max(8));
        if self.drawn.len() > 400 {
            self.drawn.clear();
        }
        let picture = self.drawn.entry(look).or_insert_with_key(|k| {
            let p = model.draw_as(view, k.3, pose);
            ui.ctx().load_texture("kit", egui::ColorImage::from_rgba_unmultiplied(p.size, &p.rgba), egui::TextureOptions::LINEAR)
        });
        ui.painter().image(picture.id(), area, Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), Color32::WHITE);
        let paint = ui.painter().with_clip_rect(area.intersect(ui.clip_rect()));
        let (aim, close) = pose.near.unwrap_or(([0.0; 2], 1.0));
        let place = |p: [f32; 2]| area.center() + Vec2::new(p[0] - aim[0], p[1] - aim[1]) * close * side / 2.0;
        // Seen from behind there is no screen.
        if (turned.0.cos() * turned.1.cos()) > 0.1 {
            screen(&paint, &model, view, item, tier, act, now, &place);
        }
        if let Some([a, b]) = pose.needle.and_then(|n| model.needle(view, n)) {
            if turned.0.cos() * turned.1.cos() > 0.1 {
                // The real one is as thin as a hair at this size.
                paint.line_segment([place(a), place(b)], Stroke::new((side / 90.0).clamp(1.5, 4.0), Color32::from_rgb(205, 40, 35)));
            }
        }
        // The hair of a line next to the tube says nothing without a number.
        if let (0, Act::Cold(t, z), Some(at)) = (tier, act, pose.part.and_then(|p| model.tube_at(view, p))) {
            if z > 0.9 {
                let (at, c) = (place(at), if t < 1.0 { COLD } else { Color32::WHITE });
                paint.line_segment([at + Vec2::new(side * 0.07, 0.0), at + Vec2::new(side * 0.2, 0.0)], Stroke::new(2.0, c));
                let text = paint.layout_no_wrap(format!("{t:.1}"), FontId::proportional(side * 0.13), c);
                let from = at + Vec2::new(side * 0.22, -text.size().y / 2.0);
                paint.rect_filled(Rect::from_min_size(from, text.size()).expand(2.0), 3.0, Color32::from_black_alpha(190));
                paint.galley(from, text, c);
            }
        }
        if turn {
            touch.on_hover_cursor(egui::CursorIcon::Grab);
        }
        if act != Act::Still {
            // Zooming has to be smooth, the rest only has to move.
            let wait = if matches!(act, Act::Cold(_, z) if z > 0.0 && z < 1.0) { 8 } else { 40 };
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(wait));
        }
    }
}

const COLD: Color32 = Color32::from_rgb(120, 215, 235);

/// How full the tube of the Tier I Thermometer is, from the game's own shader: -10 to 45 degrees between two heights.
// i disassembled a shader for a thermometer. a THERMOMETER
fn tube(t: f32) -> f32 {
    const RANGE: [f32; 2] = [-0.07, 0.075];
    const GLASS: [f32; 2] = [-0.11418, 0.1052];
    let high = RANGE[0] + (t + 10.0) / 55.0 * (RANGE[1] - RANGE[0]);
    ((high - GLASS[0]) / (GLASS[1] - GLASS[0])).clamp(0.05, 1.0)
}

/// A closer look at the reading: the screen, or the end of the red line.
fn near(m: &Model, view: (f32, f32), tier: usize, act: Act) -> Option<([f32; 2], f32)> {
    let Act::Cold(t, z) = act else { return None };
    if z <= 0.0 {
        return None;
    }
    let (at, close) = if tier == 0 {
        (m.tube_at(view, tube(t))?, 4.2)
    } else {
        let q = m.corners_of(view, m.spots.iter().find(|s| s.name.ends_with("Temperature Value"))?);
        let wide = (0..4).map(|i| (q[i][0] - q[0][0]).hypot(q[i][1] - q[0][1])).fold(0.05, f32::max);
        ([0, 1].map(|i| (q[0][i] + q[2][i]) / 2.0), (1.3 / wide).clamp(1.0, 9.0))
    };
    let z = z * z * (3.0 - 2.0 * z);
    Some((at.map(|v| v * z), 1.0 + (close - 1.0) * z))
}

fn pose(item: &str, tier: usize, act: Act, now: f64) -> Pose {
    let mut out = Pose::default();
    match (item, act) {
        ("EMF Reader", _) => {
            let (level, before) = if let Act::Emf(l, b) = act { (l, b) } else { (1, 1) };
            match tier {
                0 => {
                    // It swings over in a moment and then trembles a little.
                    let since = (now * 1000.0) as u64 % BEAT_MS;
                    let part = (since as f32 / 250.0).min(1.0);
                    let shake = if level > 1 { ((now * 19.0).sin() * 1.6) as f32 } else { 0.0 };
                    out.needle = Some(needle(before) + (needle(level) - needle(before)) * part + shake);
                }
                // The game's own rule: a fifth of the row for each level.
                1 => out.part = Some(0.2 * level as f32),
                _ => {}
            }
        }
        ("Thermometer", Act::Cold(t, _)) if tier == 0 => out.part = Some(tube(t)),
        ("Spirit Box", Act::Talk(Some(answer))) if tier != 1 => out.lamp = Some(if answer { [1.0; 3] } else { [1.0, 0.08, 0.05] }),
        _ => {}
    }
    out
}

/// Numbers and bars on the screens, where the game has them.
#[allow(clippy::too_many_arguments)]
fn screen(p: &egui::Painter, m: &Model, view: (f32, f32), item: &str, tier: usize, act: Act, now: f64, place: &dyn Fn([f32; 2]) -> Pos2) {
    let ink = Color32::from_rgb(12, 14, 12);
    let find = |end: &str| m.spots.iter().find(|s| s.name.ends_with(end)).map(|s| m.corners_of(view, s).map(place));
    let plate = |end: &str, c: Color32| if let Some(q) = find(end) { p.add(Shape::convex_polygon(q.to_vec(), c, Stroke::NONE)); };
    let text = |end: &str, says: &str, fill: f32| if let Some(q) = find(end) {
        let mid = q[0] + (q[2] - q[0]) / 2.0;
        let (wide, tall) = (q[0].distance(q[1]), q[0].distance(q[3]));
        let size = (tall * fill).min(wide * 1.7 / says.chars().count().max(1) as f32);
        if size > 3.0 {
            p.text(mid, Align2::CENTER_CENTER, says, FontId::monospace(size), ink);
        }
    };
    let back = Color32::from_rgb(168, 186, 150);
    match (item, tier) {
        ("EMF Reader", 2) => {
            let level = if let Act::Emf(l, _) = act { l } else { 1 };
            plate("Canvas", back);
            text("EMF Level", "EMF LEVEL", 0.8);
            for n in 1..=5 {
                plate(&format!("Value Group/{n}"), if n <= level { ink } else { Color32::from_rgb(145, 162, 130) });
            }
            text("Range Value", ["--", "2.1m", "1.6m", "1.2m", "0.9m"][level - 1], 0.55);
            text("Direction", "DIR", 0.8);
            if let Some(q) = find("Compass Circle") {
                let (mid, r) = (q[0] + (q[2] - q[0]) / 2.0, q[0].distance(q[1]) * 0.42);
                p.circle_stroke(mid, r, Stroke::new((r * 0.09).max(1.0), ink));
                let d = Vec2::angled((now * 0.8).sin() as f32 * 0.5 - std::f32::consts::FRAC_PI_2) * r * 0.75;
                p.arrow(mid - d, d * 2.0, Stroke::new((r * 0.16).max(1.0), ink));
            }
        }
        ("Thermometer", 1 | 2) => {
            let t = if let Act::Cold(t, _) = act { t } else { 15.0 };
            plate("Canvas", if t < 1.0 { Color32::from_rgb(150, 195, 220) } else { back });
            text("Temperature Value", &format!("{t:.1}"), 1.0);
            text("CelciusText", "C", 0.9);
        }
        ("Spirit Box", 1) => {
            plate("Canvas", Color32::from_rgb(200, 128, 66));
            text("Numbers", &format!("{:.1}", 87.5 + (now * 9.0).floor() as f32 * 0.1 % 20.0), 0.9);
            if let Act::Talk(Some(answer)) = act {
                if let Some(q) = find(if answer { "Ghost Reply Icon" } else { "Nothing detected" }) {
                    let (mid, r) = (q[0] + (q[2] - q[0]) / 2.0, q[0].distance(q[1]) * 0.42);
                    if answer {
                        // A little ghost: round on top, wavy below.
                        let mut edge: Vec<Pos2> = (0..=10).map(|i| mid + Vec2::angled(std::f32::consts::PI * (1.0 + i as f32 / 10.0)) * r * 0.8).collect();
                        edge.extend([mid + Vec2::new(r * 0.8, r), mid + Vec2::new(-r * 0.8, r)]);
                        p.add(Shape::convex_polygon(edge, ink, Stroke::NONE));
                        for x in [-0.3, 0.3] {
                            p.circle_filled(mid + Vec2::new(x * r, -r * 0.1), r * 0.16, Color32::from_rgb(200, 128, 66));
                        }
                    } else {
                        for y in [-1.0, 1.0] {
                            p.line_segment([mid + Vec2::new(-r, -r * y) * 0.7, mid + Vec2::new(r, r * y) * 0.7], Stroke::new((r * 0.25).max(1.5), ink));
                        }
                    }
                }
            }
        }
        _ => {}
    }
}

/// How long each part of a scene takes, in milliseconds.
const BEAT_MS: u64 = 2600;

/// What the ghost does, and the reading it leaves. The last one is only for ghosts with EMF 5.
pub const SCENES: [(usize, &str, &str); 5] = [
    (1, "quiet", "Level 1: on, nothing happened here"),
    (2, "it touches a door", "Level 2: it touched something. Not evidence"),
    (3, "it throws a cup", "Level 3: it threw something. Not evidence"),
    (4, "ghost event", "Level 4: a ghost event. Not evidence"),
    (5, "it touches a door", "Level 5: this touch became a 5. That happens 1 in 3 times, only with EMF 5 ghosts. Mark it"),
];

/// Which scene runs now: its number, and how far it is from 0 to 1.
pub fn scene(ui: &Ui) -> (usize, f32) {
    let now = (ui.input(|i| i.time) * 1000.0) as u64;
    ((now / BEAT_MS) as usize % SCENES.len(), (now % BEAT_MS) as f32 / BEAT_MS as f32)
}

pub fn emf(n: usize) -> Act {
    Act::Emf(SCENES[n].0, SCENES[(n + SCENES.len() - 1) % SCENES.len()].0)
}

/// Asking: you speak, nothing, you ask again, an answer.
pub fn talk(ui: &Ui) -> (Act, &'static str) {
    let run = (ui.input(|i| i.time) % 9.0) as f32;
    match run {
        x if x < 2.0 => (Act::Talk(None), "You ask \"Where are you\""),
        x if x < 4.2 => (Act::Talk(Some(false)), "It heard you, but no ghost answered. Ask again"),
        x if x < 6.0 => (Act::Talk(None), "You ask again"),
        _ => (Act::Talk(Some(true)), "An answer. Mark Spirit Box"),
    }
}

/// A room that gets colder. The view goes in on the reading, waits there below 1.0, and goes out again.
// enhance. enhance. ok its freezing
pub fn cold(ui: &Ui) -> (Act, &'static str) {
    let run = (ui.input(|i| i.time) % 11.0) as f32;
    let t = match run {
        x if x < 1.2 => 8.4,
        x if x < 2.0 => 4.6,
        x if x < 3.2 => 2.3,
        x if x < 4.4 => 1.2,
        _ => 0.9,
    };
    let z = ((run - 1.2) / 0.9).clamp(0.0, 1.0).min(((10.6 - run) / 0.7).clamp(0.0, 1.0));
    (Act::Cold(t, z), if t < 1.0 { "0.9 is below 1.0: mark Freezing" } else if t < 6.0 { "Cold, but only below 1.0 counts" } else { "Give it some seconds" })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_red_line_follows_the_shader() {
        assert!((tube(-10.0) - 0.2014).abs() < 0.001 && (tube(45.0) - 0.8623).abs() < 0.001);
        assert!((tube(0.9) - 0.3324).abs() < 0.001);
    }

    #[test]
    fn the_needle_follows_the_games_angles() {
        let all: Vec<f32> = (1..=5).map(needle).collect();
        assert_eq!(all, [-41.0, -31.25, -15.75, 8.5, 34.75]);
        for (n, (level, ..)) in SCENES.iter().enumerate() {
            assert_eq!((*level, emf(n)), (n + 1, Act::Emf(n + 1, if n == 0 { 5 } else { n })));
        }
        assert_eq!(pose("EMF Reader", 1, Act::Emf(5, 4), 0.0).part, Some(1.0));
    }
}
