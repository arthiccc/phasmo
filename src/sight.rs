//! What the ghost sees of you: your own body with its points and collider, behind furniture or a wall.
//! The rule is the game's: a line to each point, and it sees you when all four points of the head or of the body are free.
use crate::art::{Pose, Reader};
use crate::body::{self, Body, Shape, EYE, MIDDLE, V3};
use crate::demo::{Stage, AMBER, GHOST, GREEN, LIGHT, LINE, RED, WALL};
use crate::game::Game;
use eframe::egui::{self, Align2, Color32, FontId, Pos2, Rect, RichText, Sense, Shape as Paint, Stroke, StrokeKind, TextureHandle, Ui, Vec2};
use std::collections::HashMap;
use std::sync::mpsc::{channel, Receiver};
use std::sync::Arc;

const BLUE: Color32 = Color32::from_rgb(120, 185, 255);
const DIM: Color32 = Color32::from_gray(150);
/// Where the ghost stands, in metres from the left.
const IT: f32 = 0.6;
/// How deep furniture and walls are.
const DEEP: f32 = 0.6;
const THICK: f32 = 0.2;
/// Heights to pick from. They are examples, every map has its own furniture.
const THINGS: [(&str, f32); 5] = [("nothing", 0.0), ("low table", 0.45), ("table", 0.75), ("counter", 1.0), ("shelf", 1.8)];

#[derive(Clone, Copy, PartialEq, Debug)]
enum Grab {
    You,
    Thing,
    Top,
}

type Look = (bool, usize, i32, usize);

pub struct Sight {
    line: Option<Receiver<Result<Body, String>>>,
    body: Option<Result<Arc<Body>, String>>,
    drawn: HashMap<Look, TextureHandle>,
    crouch: bool,
    /// Seen from above, with a wall instead of furniture.
    above: bool,
    you: f32,
    thing: f32,
    high: f32,
    /// How far you stand out from the wall, and where it ends.
    out: f32,
    end: f32,
    grab: Option<Grab>,
    turned: f32,
    hull: bool,
}

impl Default for Sight {
    fn default() -> Self {
        Self { line: None, body: None, drawn: HashMap::new(), crouch: true, above: false, you: 4.6, thing: 3.2, high: 1.0, out: 0.0, end: 0.05, grab: None, turned: 0.6, hull: true }
    }
}

/// Whether a line from `a` to `b` goes through a box, both flat.
fn cut(a: [f32; 2], b: [f32; 2], low: [f32; 2], high: [f32; 2]) -> Option<f32> {
    let (mut from, mut to) = (0f32, 1f32);
    for i in 0..2 {
        let d = b[i] - a[i];
        if d.abs() < 1e-6 {
            if a[i] < low[i] || a[i] > high[i] {
                return None;
            }
            continue;
        }
        let (p, q) = ((low[i] - a[i]) / d, (high[i] - a[i]) / d);
        from = from.max(p.min(q));
        to = to.min(p.max(q));
    }
    (from <= to).then_some(from)
}

/// How many of the four points are free, and whether that is enough for the ghost.
// 3 out of 4 dentists cant see u
fn verdict(head: usize, chest: usize) -> bool {
    head == 4 || chest == 4
}

impl Sight {
    fn load(&mut self, ctx: &egui::Context, g: &Game) {
        if self.body.is_some() {
            return;
        }
        let line = self.line.get_or_insert_with(|| {
            let (tell, told) = channel();
            let (ctx, data, scripts) = (ctx.clone(), g.data.clone(), g.scripts.clone());
            std::thread::spawn(move || {
                let _ = tell.send(Reader::new(&data).body(&scripts).map_err(|e| e.to_string()));
                ctx.request_repaint();
            });
            told
        });
        if let Ok(b) = line.try_recv() {
            self.body = Some(b.map(Arc::new));
        }
    }

    fn shape(&self, crouch: bool) -> Shape {
        match &self.body {
            Some(Ok(b)) => b.shapes[crouch as usize].clone(),
            _ => body::known(crouch),
        }
    }

    /// Puts the body on the screen. `mid` is where its middle goes and `m` how many points a metre has.
    fn figure(&mut self, ui: &Ui, p: &egui::Painter, crouch: bool, view: usize, yaw: f32, mid: Pos2, m: f32) -> bool {
        let Some(Ok(b)) = self.body.clone() else { return false };
        let model = &b.models[crouch as usize][view];
        let half = model.reach((yaw, 0.0));
        let dots = ((2.0 * half * m * ui.ctx().pixels_per_point()) as usize).clamp(8, 1400);
        if self.drawn.len() > 60 {
            self.drawn.clear();
        }
        let look = (crouch, view, (yaw * 40.0).round() as i32, dots);
        let picture = self.drawn.entry(look).or_insert_with(|| {
            let p = model.draw_as((yaw, 0.0), dots, Pose::default());
            ui.ctx().load_texture("body", egui::ColorImage::from_rgba_unmultiplied(p.size, &p.rgba), egui::TextureOptions::LINEAR)
        });
        p.image(picture.id(), Rect::from_center_size(mid, Vec2::splat(2.0 * half * m)), Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), Color32::WHITE);
        true
    }

    /// The whole tool: both stances to turn around, and the scene.
    pub fn show(&mut self, ui: &mut Ui, g: &Game) {
        self.load(ui.ctx(), g);
        let wide = ui.available_width();
        let tall = (ui.ctx().content_rect().height() * 0.36).clamp(230.0, 400.0);
        if wide > 860.0 {
            let side = (tall * 0.62).min(wide * 0.17);
            ui.horizontal_top(|ui| {
                ui.vertical(|ui| self.scene(ui, Vec2::new(wide - 2.0 * side - 30.0, tall)));
                ui.vertical(|ui| self.stances(ui, side, tall));
            });
        } else {
            self.scene(ui, Vec2::new(wide, tall.min(wide * 0.6)));
            self.stances(ui, (wide / 2.0 - 8.0).min(200.0), 260.0);
        }
    }

    /// Standing and crouching next to each other, with everything that counts drawn on top.
    fn stances(&mut self, ui: &mut Ui, side: f32, tall: f32) {
        ui.horizontal(|ui| {
            for crouch in [false, true] {
                let (area, touch) = ui.allocate_exact_size(Vec2::new(side, tall), Sense::click_and_drag());
                if touch.dragged() {
                    self.turned -= touch.drag_delta().x * 0.012;
                }
                if touch.clicked() {
                    self.crouch = crouch;
                }
                touch.on_hover_text("Drag to turn. Click to use it in the scene").on_hover_cursor(egui::CursorIcon::Grab);
                let p = ui.painter().with_clip_rect(area.intersect(ui.clip_rect()));
                p.rect_filled(area, 6.0, WALL);
                if self.crouch == crouch {
                    p.rect_stroke(area, 6.0, Stroke::new(1.5, BLUE), StrokeKind::Inside);
                }
                let m = ((tall - 52.0) / 1.95).min(side / 1.05);
                let floor = area.max.y - 16.0;
                let at = |v: V3| {
                    // The same turn as the picture: it looks to the left when it is not turned.
                    let (s, c) = self.turned.sin_cos();
                    Pos2::new(area.center().x + (-v[2] * c - v[0] * s) * m, floor - v[1] * m)
                };
                p.line_segment([Pos2::new(area.min.x + 8.0, floor), Pos2::new(area.max.x - 8.0, floor)], Stroke::new(1.0, LINE));
                let yaw = self.turned;
                let shape = self.shape(crouch);
                let places: Vec<(Pos2, Color32)> = shape.head.iter().map(|v| (at(*v), AMBER)).chain(shape.body.iter().map(|v| (at(*v), BLUE))).collect();
                let hull = [at([0.0, shape.hull[0], 0.0]), at([0.0, shape.hull[1], 0.0])];
                if !self.figure(ui, &p, crouch, 0, yaw, Pos2::new(area.center().x, floor - MIDDLE * m), m) {
                    self.waiting(ui, area);
                }
                if self.hull {
                    capsule(&p, hull, shape.hull[2] * m);
                }
                for (q, c) in places {
                    dot(&p, q, c, true);
                }
                p.text(area.center_top() + Vec2::new(0.0, 14.0), Align2::CENTER_CENTER, if crouch { "crouching" } else { "standing" }, FontId::proportional(14.0), LIGHT);
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            ui.colored_label(AMBER, "\u{25CF}");
            ui.label("head points  ");
            ui.colored_label(BLUE, "\u{25CF}");
            ui.label("body points  ");
            ui.checkbox(&mut self.hull, "hitbox").on_hover_text("What bumps into walls: 1.5 m high, 1.0 m crouched. The ghost does not use it to see you");
        });
    }

    fn waiting(&self, ui: &mut Ui, area: Rect) {
        match &self.body {
            None => { ui.put(Rect::from_center_size(area.center(), Vec2::splat(24.0)), egui::Spinner::new()); }
            Some(Err(e)) => { ui.painter().text(area.center_bottom() - Vec2::new(0.0, 30.0), Align2::CENTER_CENTER, format!("no model: {e}"), FontId::proportional(12.0), DIM); }
            _ => {}
        }
    }

    fn scene(&mut self, ui: &mut Ui, size: Vec2) {
        ui.horizontal_wrapped(|ui| {
            for (above, name) in [(false, "Behind furniture"), (true, "Behind a wall")] {
                ui.selectable_value(&mut self.above, above, name);
            }
            ui.separator();
            for (crouch, name) in [(false, "standing"), (true, "crouching")] {
                ui.selectable_value(&mut self.crouch, crouch, name);
            }
            if !self.above {
                ui.separator();
                for (name, high) in THINGS {
                    if ui.selectable_label((self.high - high).abs() < 0.03, name).clicked() {
                        self.high = high;
                    }
                }
            }
        });
        let (area, touch) = ui.allocate_exact_size(size, Sense::click_and_drag());
        let m = if self.above { size.y / 1.9 } else { (size.y - 14.0) / 2.05 };
        let far = size.x / m;
        let floor = if self.above { area.center().y } else { area.max.y - 14.0 };
        let put = |v: [f32; 2]| Pos2::new(area.min.x + v[0] * m, floor - v[1] * m);
        let deep = if self.above { THICK } else { DEEP };
        self.you = self.you.clamp(IT + deep + 0.9, (far - 0.62).max(IT + deep + 0.9));
        self.thing = self.thing.clamp(IT + 0.4, self.you - deep - if self.above { 0.2 } else { 0.3 });

        // Taking hold of something. What is nearest counts.
        let hand = touch.interact_pointer_pos().or(touch.hover_pos()).map(|p| [(p.x - area.min.x) / m, (floor - p.y) / m]);
        let near = hand.map(|h| {
            let mid = self.thing + deep / 2.0;
            let top = if self.above { self.end } else { self.high };
            if (h[0] - mid).abs() < deep / 2.0 + 0.12 && (h[1] - top).abs() < 0.13 { Grab::Top } else if (h[0] - self.you).abs() < (h[0] - mid).abs() { Grab::You } else { Grab::Thing }
        });
        if touch.drag_started() {
            self.grab = near;
        }
        if !touch.is_pointer_button_down_on() {
            self.grab = None;
        }
        if let (Some(grab), true) = (self.grab, touch.dragged()) {
            let d = touch.drag_delta() / m;
            match grab {
                Grab::You => {
                    self.you += d.x;
                    if self.above {
                        self.out = (self.out - d.y).clamp(-0.75, 0.75);
                    }
                }
                Grab::Thing => self.thing += d.x,
                Grab::Top if self.above => self.end = (self.end - d.y).clamp(-0.8, 0.8),
                Grab::Top => self.high = (self.high - d.y).clamp(0.0, 1.95),
            }
            ui.ctx().request_repaint();
        }
        if let Some(n) = self.grab.or(near).filter(|_| touch.hovered() || touch.dragged()) {
            ui.ctx().set_cursor_icon(match n { Grab::Top => egui::CursorIcon::ResizeVertical, _ if self.above && n == Grab::You => egui::CursorIcon::Move, _ => egui::CursorIcon::ResizeHorizontal });
        }

        // The room.
        let p = ui.painter().with_clip_rect(area.intersect(ui.clip_rect()));
        p.rect_filled(area, 6.0, WALL);
        let s = Stage { p: &p, r: area, t: ui.input(|i| i.time % 3600.0) as f32 };
        let shape = self.shape(self.crouch);
        let (low, high) = if self.above { ([self.thing, -9.0], [self.thing + THICK, self.end]) } else { ([self.thing, 0.0], [self.thing + DEEP, self.high]) };
        let eye = if self.above { [IT, 0.0] } else { [IT, EYE] };
        // From the side a point is as far out as it is towards the ghost. From above its other side counts.
        let (above, you, out) = (self.above, self.you, self.out);
        let flat = |v: &V3| if above { [you - v[2], out + v[0]] } else { [you - v[2], v[1]] };
        let free = |v: &V3| if high[1] > low[1] { cut(eye, flat(v), low, high) } else { None };
        let count = |all: &[V3; 4]| all.iter().filter(|v| free(v).is_none()).count();
        let (heads, chests) = (count(&shape.head), count(&shape.body));
        let sees = verdict(heads, chests);

        if !self.above {
            p.line_segment([put([0.0, 0.0]), put([far, 0.0])], Stroke::new(2.0, LINE));
        }
        let mid = if self.above { put([self.you, self.out]) } else { put([self.you, MIDDLE]) };
        if !self.figure(ui, &p, self.crouch, self.above as usize, 0.0, mid, m) {
            self.waiting(ui, area);
        }
        if self.hull {
            if self.above {
                p.circle_stroke(mid, shape.hull[2] * m, Stroke::new(1.5, GREEN.gamma_multiply(0.7)));
            } else {
                capsule(&p, [put([self.you, shape.hull[0]]), put([self.you, shape.hull[1]])], shape.hull[2] * m);
            }
        }
        // What it cannot see lies in the dark.
        if high[1] > low[1] {
            let steep = [low[0], high[0]].map(|x| (high[1] - eye[1]) / (x - eye[0])).into_iter().fold(f32::MIN, f32::max);
            let line = |x: f32| eye[1] + steep * (x - eye[0]);
            let base = if self.above { -3.0 } else { 0.0 };
            let end = if steep < 0.0 && !self.above { far.min(eye[0] - eye[1] / steep) } else { far };
            let dark = vec![put([high[0], base]), put([high[0], line(high[0]).max(high[1])]), put([end, line(end).max(base)]), put([end, base])];
            p.add(Paint::convex_polygon(dark, Color32::from_black_alpha(135), Stroke::NONE));
            let block = Rect::from_two_pos(put(low), put(high));
            p.rect_filled(block, 2.0, Color32::from_rgb(98, 74, 54));
            let edge = if self.above { block.shrink(0.0) } else { Rect::from_min_size(block.min, Vec2::new(block.width(), 5.0)) };
            p.rect_filled(if self.above { Rect::from_min_size(edge.min, Vec2::new(edge.width(), 5.0)) } else { edge }, 1.0, Color32::from_rgb(140, 108, 80));
        }
        // Its looks.
        for (all, c) in [(&shape.head, AMBER), (&shape.body, BLUE)] {
            for v in all {
                let to = flat(v);
                match free(v) {
                    None => {
                        p.line_segment([put(eye), put(to)], Stroke::new(1.2, RED.gamma_multiply(0.7)));
                        dot(&p, put(to), c, true);
                    }
                    Some(t) => {
                        let stop = [eye[0] + (to[0] - eye[0]) * t, eye[1] + (to[1] - eye[1]) * t];
                        p.line_segment([put(eye), put(stop)], Stroke::new(1.0, DIM.gamma_multiply(0.45)));
                        dot(&p, put(to), c, false);
                    }
                }
            }
        }
        if self.above {
            p.circle_filled(put(eye), 0.17 * m, GHOST);
            s.say(put([IT, -0.32]), "ghost", 13.0, DIM);
        } else {
            s.ghost(put([IT, 0.0]), 1.72 * m, GHOST);
            p.circle_filled(put(eye), 4.0, RED);
            p.text(put([IT + 0.06, EYE + 0.33]), Align2::LEFT_CENTER, "eyes at 1.5 m", FontId::proportional(12.0), DIM);
            if self.high > 0.02 {
                s.say(put([self.thing + DEEP / 2.0, self.high + 0.09]), format!("{:.2} m", self.high), 13.0, LIGHT);
            }
        }
        let says = match (sees, heads, chests) {
            (true, 4, 4) => "Both groups are free. One of them is already enough for it.",
            (true, 4, _) => "All 4 head points are free, so it sees you, even with your body hidden.",
            (true, ..) => "All 4 body points are free, so it sees you, even with your head hidden.",
            (_, 0, 0) => "No line gets through.",
            _ => "Some points stick out, but it needs all 4 of one group. You are hidden, just barely.",
        };
        ui.allocate_ui(Vec2::new(size.x, 36.0), |ui| {
            ui.set_min_height(36.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new(if sees { "IT SEES YOU" } else { "HIDDEN" }).strong().size(19.0).color(if sees { RED } else { GREEN }));
                for (name, k, c) in [("head", heads, AMBER), ("body", chests, BLUE)] {
                    ui.label(RichText::new(format!("{name} {k} of 4 free")).color(if k == 4 { RED } else { c }));
                }
                ui.label(RichText::new(says).strong());
            });
            ui.weak(if self.above { "Seen from above. Drag yourself, the wall, or the end of the wall." } else { "Drag yourself, the furniture, or its top edge." });
        });
    }

    /// Said under the picture, where the pose is not the game's.
    pub fn note(&self) -> &'static str {
        match &self.body {
            Some(Ok(b)) if b.crouch_known => "Body, clothes, points and hitbox are the game's. The crouch pose is mine, with the eyes at the game's height.",
            _ => "Body, clothes, points and hitbox are the game's. The crouch pose is mine and only roughly as low as in the game. The points do not depend on it.",
        }
    }
}

fn dot(p: &egui::Painter, at: Pos2, c: Color32, on: bool) {
    p.circle_filled(at, 4.5, Color32::from_gray(15));
    if on {
        p.circle_filled(at, 3.4, c);
    } else {
        p.circle_stroke(at, 3.0, Stroke::new(1.4, c.gamma_multiply(0.8)));
    }
}

/// The collider from the side: a box with round ends.
fn capsule(p: &egui::Painter, [low, high]: [Pos2; 2], r: f32) {
    p.rect_stroke(Rect::from_min_max(Pos2::new(low.x - r, high.y), Pos2::new(low.x + r, low.y)), r, Stroke::new(1.5, GREEN.gamma_multiply(0.7)), StrokeKind::Middle);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seen(crouch: bool, high: f32) -> bool {
        let s = body::known(crouch);
        let free = |all: &[V3; 4]| all.iter().filter(|v| cut([IT, EYE], [4.6 - v[2], v[1]], [3.2, 0.0], [3.8, high]).is_none()).count();
        verdict(free(&s.head), free(&s.body))
    }

    #[test]
    fn furniture_hides_who_crouches() {
        // A table hides nobody, a counter only who crouches, a shelf everyone.
        assert!(seen(false, 0.45) && seen(true, 0.45));
        assert!(seen(false, 1.0) && !seen(true, 1.0));
        assert!(!seen(false, 1.8) && !seen(true, 1.8));
    }

    #[test]
    fn one_blocked_point_is_enough() {
        assert!(verdict(4, 0) && verdict(0, 4) && !verdict(3, 3));
    }

    #[test]
    fn it_draws() {
        let ctx = egui::Context::default();
        let mut s = Sight { body: Some(Err("none".into())), ..Default::default() };
        for n in 0..12 {
            (s.crouch, s.above, s.high) = (n % 2 == 0, n % 3 == 0, n as f32 * 0.17);
            let input = egui::RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::splat(900.0))), ..Default::default() };
            let _ = ctx.run_ui(input, |ui| { s.scene(ui, Vec2::new(700.0, 300.0)); s.stances(ui, 150.0, 300.0) });
        }
    }
}
