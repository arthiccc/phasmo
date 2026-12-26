//! Small moving drawings that show what an item does. Drawn in code, so they take no space and are not game pictures.
use crate::place;
use eframe::egui::{self, Align2, Color32, FontId, Painter, Pos2, Rect, Sense, Shape, Stroke, Ui, Vec2};
use std::f32::consts::PI;

pub const WALL: Color32 = Color32::from_rgb(34, 38, 48);
pub const LINE: Color32 = Color32::from_rgb(78, 86, 104);
pub const GHOST: Color32 = Color32::from_rgb(205, 215, 235);
pub const GREEN: Color32 = Color32::from_rgb(90, 225, 120);
pub const RED: Color32 = Color32::from_rgb(235, 80, 70);
pub const AMBER: Color32 = Color32::from_rgb(240, 185, 80);
pub const LIGHT: Color32 = Color32::from_rgb(255, 244, 205);

/// What the drawings need besides the tier.
pub struct Look {
    pub emf: usize,
    /// Sanity one pill gives on the picked difficulty.
    pub pill: i32,
}

pub struct Stage<'a> {
    pub p: &'a Painter,
    pub r: Rect,
    pub t: f32,
}

impl Stage<'_> {
    /// Both from 0 to 1.
    pub fn at(&self, x: f32, y: f32) -> Pos2 {
        self.r.min + Vec2::new(x * self.r.width(), y * self.r.height())
    }
    /// Runs from 0 to 1 every so many seconds.
    pub fn run(&self, seconds: f32) -> f32 {
        (self.t / seconds).fract()
    }
    /// There and back.
    pub fn swing(&self, seconds: f32) -> f32 {
        let v = self.run(seconds) * 2.0;
        if v < 1.0 { v } else { 2.0 - v }
    }
    pub fn say(&self, at: Pos2, text: impl ToString, size: f32, c: Color32) {
        self.p.text(at, Align2::CENTER_CENTER, text, FontId::proportional(size), c);
    }
    /// Seen from the side, standing on `foot`.
    // casper if he paid rent
    pub fn ghost(&self, foot: Pos2, tall: f32, c: Color32) {
        let wide = tall * 0.2;
        self.p.circle_filled(foot - Vec2::new(0.0, tall * 0.88), tall * 0.12, c);
        let mut edge = vec![foot + Vec2::new(-wide * 0.55, -tall * 0.78), foot + Vec2::new(wide * 0.55, -tall * 0.78)];
        for i in 0..=6 {
            let x = wide - 2.0 * wide * i as f32 / 6.0;
            edge.push(foot + Vec2::new(x, if i % 2 == 0 { 0.0 } else { -tall * 0.06 } + (self.t * 4.0 + i as f32).sin() * tall * 0.012));
        }
        self.p.add(Shape::convex_polygon(edge, c, Stroke::NONE));
    }
    /// Seen from above.
    pub fn head(&self, at: Pos2, c: Color32) {
        self.p.circle_filled(at, self.r.height() * 0.05, c);
        self.p.circle_stroke(at, self.r.height() * 0.05 + 3.0, Stroke::new(1.0, c.gamma_multiply(0.5)));
    }
    /// A slice of light. Angles in radians, 0 is to the right.
    pub fn cone(&self, from: Pos2, turn: f32, half: f32, far: f32, c: Color32) {
        let steps = 28;
        let mut m = egui::Mesh::default();
        m.colored_vertex(from, c);
        for i in 0..=steps {
            m.colored_vertex(from + Vec2::angled(turn - half + 2.0 * half * i as f32 / steps as f32) * far, c);
        }
        (1..=steps).for_each(|i| m.add_triangle(0, i, i + 1));
        self.p.add(m);
    }
    /// A player, from the side.
    // u. the snack
    pub fn person(&self, foot: Pos2, tall: f32, c: Color32) {
        let part = |x: f32, top: f32, w: f32, h: f32| {
            self.p.rect_filled(Rect::from_min_size(foot + Vec2::new((x - w / 2.0) * tall, -top * tall), Vec2::new(w, h) * tall), tall * 0.05, c);
        };
        self.p.circle_filled(foot - Vec2::new(0.0, tall * 0.88), tall * 0.11, c);
        part(0.0, 0.76, 0.26, 0.42);
        part(-0.07, 0.38, 0.11, 0.38);
        part(0.07, 0.38, 0.11, 0.38);
    }
    // floor
    pub fn floor(&self) {
        self.p.line_segment([self.at(0.0, 0.9), self.at(1.0, 0.9)], Stroke::new(2.0, LINE));
    }
    pub fn bar(&self, area: Rect, part: f32, c: Color32) {
        self.p.rect_filled(area, 4.0, Color32::from_gray(45));
        self.p.rect_filled(Rect::from_min_size(area.min, Vec2::new(area.width() * part.clamp(0.0, 1.0), area.height())), 4.0, c);
    }
}

/// Whether there is a drawing for this item.
pub fn has(item: &str) -> bool {
    matches!(item, "EMF Reader" | "Motion Sensor" | "Video Camera" | "D.O.T.S. Projector" | "Sound Sensor" | "Thermometer" | "Crucifix" | "Incense" | "Salt"
        | "Sanity Medication" | "Spirit Box" | "Parabolic Microphone" | "Firelight" | "Dowsing Rods" | "Flashlight")
}

/// Draws it and returns a line that says what is going on.
pub fn show(ui: &mut Ui, item: &str, tier: usize, look: &Look, size: Vec2) -> String {
    let (area, _) = ui.allocate_exact_size(size, Sense::hover());
    if !ui.is_rect_visible(area) {
        return String::new();
    }
    ui.ctx().request_repaint_after(std::time::Duration::from_millis(33));
    let p = ui.painter().with_clip_rect(area.intersect(ui.clip_rect()));
    p.rect_filled(area, 6.0, WALL);
    let s = Stage { p: &p, r: area, t: ui.input(|i| i.time % 3600.0) as f32 };
    let tier = tier.min(2);
    match item {
        "EMF Reader" => emf(&s, tier, look.emf),
        "Motion Sensor" => motion(&s, tier),
        "Video Camera" => camera(&s),
        "D.O.T.S. Projector" => dots(&s, tier),
        "Sound Sensor" => sound(&s, tier),
        "Thermometer" => cold(&s, tier),
        "Crucifix" => crucifix(&s, tier),
        "Incense" => incense(&s, tier),
        "Salt" => salt(&s, tier),
        "Sanity Medication" => pills(&s, tier, look.pill),
        "Spirit Box" => radio(&s, tier),
        "Parabolic Microphone" => parabolic(&s, tier),
        "Firelight" => candle(&s, tier),
        "Dowsing Rods" => rods(&s),
        _ => torch(&s, tier),
    }
}

/// What the ghost does in each scene of the EMF Reader: nothing, touch, throw, event, touch.
pub fn activity(ui: &mut Ui, scene: usize, run: f32, size: Vec2) {
    let (area, _) = ui.allocate_exact_size(size, Sense::hover());
    ui.ctx().request_repaint_after(std::time::Duration::from_millis(33));
    let p = ui.painter().with_clip_rect(area.intersect(ui.clip_rect()));
    p.rect_filled(area, 6.0, WALL);
    let s = Stage { p: &p, r: area, t: ui.input(|i| i.time % 3600.0) as f32 };
    s.floor();
    let tall = area.height() * 0.62;
    // It shakes hands with the door for a moment, then the reading stays.
    let act = ((run - 0.05) / 0.2).clamp(0.0, 1.0);
    let ghost = |x: f32, a: f32| s.ghost(s.at(x, 0.9), tall, GHOST.gamma_multiply(a));
    let mark = |at: Pos2, level: usize| {
        if run > 0.12 {
            let c = if level == 5 { RED } else { AMBER };
            for i in 0..3 {
                let v = (s.t * 0.7 + i as f32 / 3.0).fract();
                s.p.circle_stroke(at, 8.0 + v * area.height() * 0.24, Stroke::new(2.0, c.gamma_multiply(1.0 - v)));
            }
            s.say(at, level, 22.0, c);
        }
    };
    match scene {
        1 | 4 => {
            let hinge = s.at(0.42, 0.9);
            let open = act * 0.16;
            let far = hinge + Vec2::new(area.width() * (0.24 - open), 0.0);
            let up = Vec2::new(0.0, -area.height() * 0.66);
            s.p.add(Shape::convex_polygon(vec![hinge, far, far + up, hinge + up], Color32::from_rgb(96, 70, 48), Stroke::new(2.0, LINE)));
            s.p.circle_filled(far + up * 0.45 - Vec2::new(6.0, 0.0), 3.0, AMBER);
            ghost(0.84, 0.35);
            mark(far + up * 0.45, scene + 1);
        }
        2 => {
            let v = act;
            let at = s.at(0.72 - 0.5 * v, 0.5 - 1.1 * v * (1.0 - v) + 0.36 * v);
            s.p.rect_filled(Rect::from_center_size(at, Vec2::new(15.0, 17.0)), 3.0, LIGHT);
            s.p.circle_stroke(at + Vec2::new(10.0, 0.0), 4.5, Stroke::new(2.5, LIGHT));
            ghost(0.84, 0.35);
            mark(s.at(0.72, 0.5), 3);
        }
        3 => {
            // Now it can be seen.
            ghost(0.5, 0.35 + 0.65 * act);
            mark(s.at(0.76, 0.35), 4);
        }
        _ => ghost(0.84, 0.2),
    }
    s.say(s.at(0.5, 0.1), crate::kit::SCENES[scene].1, 14.0, GHOST);
}

// beep beep beep BEEP BEEP. ok im leaving
fn emf(s: &Stage, tier: usize, level: usize) -> String {
    let level = level.clamp(1, 5);
    let shake = (s.t * 23.0).sin() * 0.02 + (s.t * 41.0).sin() * 0.012;
    let body = Rect::from_center_size(s.r.center(), Vec2::new(s.r.height() * 1.25, s.r.height() * 0.84));
    s.p.rect_filled(body, 10.0, Color32::from_rgb(58, 60, 66));
    match tier {
        0 => {
            // A needle over a scale.
            let dial = body.shrink(12.0);
            s.p.rect_filled(dial, 6.0, Color32::from_rgb(236, 230, 208));
            let hub = egui::pos2(dial.center().x, dial.max.y - 10.0);
            let long = dial.height() * 0.78;
            let angle = |v: f32| PI * (1.16 + 0.68 * (v - 1.0) / 4.0);
            for v in 1..=5 {
                let d = Vec2::angled(angle(v as f32));
                s.p.line_segment([hub + d * long * 0.84, hub + d * long * 0.95], Stroke::new(2.5, if v == 5 { RED } else { Color32::from_gray(40) }));
                s.say(hub + d * long * 1.08, v, 14.0, if v == 5 { RED } else { Color32::from_gray(40) });
            }
            let d = Vec2::angled(angle(level as f32) + if level > 1 { shake } else { 0.0 });
            s.p.line_segment([hub, hub + d * long * 0.9], Stroke::new(3.0, Color32::from_rgb(190, 40, 35)));
            s.p.circle_filled(hub, 6.0, Color32::from_gray(40));
        }
        1 => {
            // Five lights.
            let colours = [GREEN, Color32::from_rgb(170, 225, 90), Color32::from_rgb(240, 220, 80), Color32::from_rgb(245, 150, 60), RED];
            for (i, c) in colours.into_iter().enumerate() {
                let at = egui::pos2(body.min.x + body.width() * (0.14 + 0.18 * i as f32), body.center().y);
                let on = i < level;
                if on {
                    s.p.circle_filled(at, 17.0, c.gamma_multiply(0.25));
                }
                s.p.circle_filled(at, 10.0, if on { c } else { Color32::from_gray(35) });
                s.say(at + Vec2::new(0.0, 28.0), i + 1, 12.0, Color32::from_gray(190));
            }
        }
        _ => {
            // A screen with a line for each reading.
            let screen = body.shrink(12.0);
            s.p.rect_filled(screen, 4.0, Color32::from_rgb(12, 26, 22));
            let c = if level == 5 { RED } else { GREEN };
            let row = Rect::from_min_size(screen.min + Vec2::new(12.0, 14.0), Vec2::new(screen.width() - 24.0, 24.0));
            s.p.text(row.left_center(), Align2::LEFT_CENTER, format!("EMF {level}"), FontId::monospace(18.0), c);
            if row.width() > 150.0 {
                s.p.text(row.right_center(), Align2::RIGHT_CENTER, "1.4 m", FontId::monospace(16.0), c);
            }
            let tip = egui::pos2(screen.center().x, screen.center().y + 22.0);
            let d = Vec2::angled(-PI / 2.0 + (s.t * 0.8).sin() * 0.5);
            s.p.arrow(tip - d * 22.0, d * 44.0, Stroke::new(4.0, c));
        }
    }
    match level {
        1 => "1: switched on, nothing near it".into(),
        5 => "5: this is the evidence. Mark EMF 5".into(),
        n => format!("{n}: the ghost touched something here. Good to know, but not evidence"),
    }
}

fn motion(s: &Stage, tier: usize) -> String {
    let x = s.swing(6.0);
    if tier == 2 {
        // On the floor, seen from above.
        let mid = s.r.center();
        let far = s.r.height() * 0.4;
        let at = s.at(0.08 + 0.84 * x, 0.38);
        let on = at.distance(mid) < far;
        s.p.circle_filled(mid, far, if on { AMBER.gamma_multiply(0.35) } else { AMBER.gamma_multiply(0.08) });
        s.p.circle_stroke(mid, far, Stroke::new(1.5, AMBER.gamma_multiply(0.6)));
        s.p.circle_filled(mid, 8.0, if on && (s.t * 8.0).sin() > 0.0 { LIGHT } else { Color32::from_gray(110) });
        s.head(at, GHOST.gamma_multiply(0.7));
        return if on { "It flashes: something is inside the circle".into() } else { "Seen from above. It covers a full circle on the floor".into() };
    }
    s.floor();
    let sensor = s.at(0.5, 0.16);
    let foot = s.at(0.06 + 0.88 * x, 0.9);
    let half = if tier == 0 { 0.012 } else { 0.38 };
    let on = (foot.x - sensor.x).abs() < if tier == 0 { s.r.height() * 0.13 } else { s.r.height() * 0.36 };
    s.cone(sensor, PI / 2.0, half, s.r.height() * 0.74, if on { RED.gamma_multiply(0.6) } else { RED.gamma_multiply(0.22) });
    s.p.rect_filled(Rect::from_center_size(sensor, Vec2::new(34.0, 18.0)), 4.0, Color32::from_gray(150));
    let lamp = on && (s.t * 8.0).sin() > -0.3;
    if lamp {
        s.p.circle_filled(sensor, 26.0, GREEN.gamma_multiply(0.3));
    }
    s.p.circle_filled(sensor, 6.0, if lamp { GREEN } else { Color32::from_gray(60) });
    s.ghost(foot, s.r.height() * 0.56, GHOST.gamma_multiply(0.45));
    if on && tier == 1 {
        s.say(sensor + Vec2::new(52.0, 0.0), "beep", 15.0, GREEN);
    }
    if on { "It lights up: the ghost, or a player, walked through".into() } else { "Waiting. You cannot see the ghost, but the sensor can".into() }
}

fn camera(s: &Stage) -> String {
    s.p.rect_filled(s.r, 6.0, Color32::from_rgb(14, 44, 22));
    let line = Stroke::new(1.5, Color32::from_rgb(38, 92, 50));
    let (a, b) = (s.at(0.24, 0.2), s.at(0.78, 0.7));
    s.p.rect_stroke(Rect::from_min_max(a, b), 0.0, line, egui::StrokeKind::Inside);
    for (c, d) in [(s.r.left_top(), a), (s.r.right_top(), egui::pos2(b.x, a.y)), (s.r.left_bottom(), egui::pos2(a.x, b.y)), (s.r.right_bottom(), b)] {
        s.p.line_segment([c, d], line);
    }
    // The orb: small, pale, slow, and gone now and then.
    let t = s.t * 0.5;
    let at = s.at(0.5 + 0.3 * (t * 0.9).sin(), 0.45 + 0.22 * (t * 1.7).cos());
    let seen = ((s.t * 0.7).sin() + 0.75).clamp(0.0, 1.0);
    for (size, part) in [(9.0, 0.18), (6.0, 0.35), (3.2, 1.0)] {
        s.p.circle_filled(at, size, Color32::from_rgb(225, 255, 232).gamma_multiply(part * seen));
    }
    if seen > 0.6 {
        s.p.circle_stroke(at, 20.0, Stroke::new(1.5, AMBER.gamma_multiply(0.8)));
    }
    s.p.circle_filled(s.at(0.05, 0.1), 5.0, if s.run(1.0) < 0.6 { RED } else { Color32::from_gray(60) });
    s.p.text(s.at(0.05, 0.1) + Vec2::new(10.0, 0.0), Align2::LEFT_CENTER, "REC", FontId::monospace(14.0), GHOST);
    "Night vision on, lights off. The small floating dot is the Ghost Orb".into()
}

fn dots(s: &Stage, tier: usize) -> String {
    s.floor();
    // A figure is only there for a moment, like in the game.
    let run = s.run(7.0);
    let here = (0.25..0.75).contains(&run);
    let foot = s.at(0.25 + (run - 0.25) * 1.1, 0.9);
    let tall = s.r.height() * 0.68;
    let inside = |at: Pos2| {
        let (dx, up) = ((at.x - foot.x).abs(), foot.y - at.y);
        here && ((up < tall * 0.76 && dx < tall * (0.12 + 0.1 * (1.0 - up / tall))) || at.distance(foot - Vec2::new(0.0, tall * 0.88)) < tall * 0.13)
    };
    let from = match tier {
        0 => s.at(0.06, 0.45),
        1 => s.at(0.5, 0.88),
        _ => s.at(0.97, 0.3),
    };
    let sweep = (s.t * 0.7).sin() * 0.45;
    let step = 12.0;
    let (w, h) = ((s.r.width() / step) as i32, (s.r.height() * 0.9 / step) as i32);
    for i in 0..w {
        for k in 0..h {
            let mut at = s.r.min + Vec2::new((i as f32 + 0.5) * step, (k as f32 + 0.5) * step);
            let d = at - from;
            let lit = match tier {
                0 => (d.angle() - (s.t * 0.6).sin() * 0.12).abs() < 0.42,
                1 => d.length() < s.r.height() * 1.15,
                _ => {
                    let a = (from - at).angle();
                    (a + 0.12 - sweep).abs() < 0.5
                }
            };
            if !lit {
                continue;
            }
            let body = inside(at);
            if body {
                at += Vec2::new((s.t * 6.0 + k as f32).sin() * 2.0, 3.0);
            }
            s.p.circle_filled(at, if body { 2.6 } else { 1.3 }, if body { Color32::from_rgb(190, 255, 200) } else { GREEN.gamma_multiply(0.5) });
        }
    }
    s.p.rect_filled(Rect::from_center_size(from, Vec2::splat(14.0)), 3.0, Color32::from_gray(170));
    if here {
        return "There! A figure made of dots walks by. That is the evidence".into();
    }
    match tier {
        0 => "Tier I: you hold it, and it only covers what you point at".into(),
        1 => "Tier II: put it on the floor, it shines all around".into(),
        _ => "Tier III: put it on a wall, it sweeps the whole room".into(),
    }
}

fn sound(s: &Stage, tier: usize) -> String {
    let mid = s.r.center();
    let h = s.r.height();
    for k in 1..8 {
        let x = k as f32 / 8.0;
        s.p.line_segment([s.at(x, 0.0), s.at(x, 1.0)], Stroke::new(1.0, LINE.gamma_multiply(0.35)));
    }
    let part = (s.t / 3.0) as usize % 3;
    let c = Color32::from_rgb(90, 170, 240);
    let (far, name) = match (tier, part) {
        (0, _) => (0.4, "one size"),
        (1, k) => ([0.24, 0.34, 0.46][k], ["small", "medium", "large"][k]),
        (_, k) => ([0.62, 0.55, 0.42][k], ["in front", "to the sides", "all around"][k]),
    };
    let far = far * h;
    let shape = if tier == 2 { part } else { 2 };
    match shape {
        0 => s.cone(mid, 0.0, 0.45, far * 1.6, c.gamma_multiply(0.22)),
        1 => {
            s.cone(mid, -PI / 2.0, 0.6, far, c.gamma_multiply(0.22));
            s.cone(mid, PI / 2.0, 0.6, far, c.gamma_multiply(0.22));
        }
        _ => { s.p.circle_filled(mid, far, c.gamma_multiply(0.2)); }
    }
    s.p.circle_filled(mid, 7.0, c);
    // A sound inside shows up on the truck's map.
    let at = match shape {
        0 => mid + Vec2::new(far, 0.0),
        1 => mid - Vec2::new(0.0, far * 0.7),
        _ => mid + Vec2::new(-far * 0.55, -far * 0.3),
    };
    let r = s.run(1.2);
    s.p.circle_stroke(at, 4.0 + r * 18.0, Stroke::new(2.0, AMBER.gamma_multiply(1.0 - r)));
    s.p.circle_filled(at, 4.0, AMBER);
    format!("The map in the van. A sound in the blue area blinks. {}", match tier { 0 => "Tier I has one size".into(), 1 => format!("Tier II, size: {name}"), _ => format!("Tier III, listens {name}") })
}

// its not haunted its just the AC at the warnet
fn cold(s: &Stage, tier: usize) -> String {
    let speed = [14.0, 9.0, 6.0][tier];
    let v = 16.0 - 20.0 * (s.run(speed) * 1.25).min(1.0);
    let cold = v < 1.0;
    let c = if cold { Color32::from_rgb(120, 205, 255) } else if v < 6.0 { Color32::from_rgb(170, 220, 240) } else { AMBER };
    s.p.rect_filled(s.r, 6.0, if cold { Color32::from_rgb(26, 48, 70) } else { WALL });
    let tube = Rect::from_center_size(s.at(0.28, 0.45), Vec2::new(16.0, s.r.height() * 0.66));
    s.p.rect_filled(tube, 8.0, Color32::from_gray(210));
    let full = ((v + 6.0) / 24.0).clamp(0.04, 1.0);
    s.p.rect_filled(Rect::from_min_max(egui::pos2(tube.min.x + 4.0, tube.max.y - tube.height() * full), tube.max - Vec2::new(4.0, 0.0)), 4.0, RED);
    s.p.circle_filled(tube.center_bottom(), 14.0, RED);
    s.say(s.at(0.62, 0.46), format!("{v:.1}\u{b0}C"), 38.0, c);
    if cold {
        for i in 0..18 {
            let x = (i as f32 * 0.618).fract();
            s.p.circle_filled(s.at(x, (s.t * 0.12 + i as f32 * 0.37).fract()), 2.0, GHOST.gamma_multiply(0.7));
        }
    }
    if cold { "Below 1.0: this is the evidence. Mark Freezing".into() } else if v < 6.0 { "Getting cold. The ghost's room is often the coldest, but only below 1.0 counts".into() } else { "Hold it in a room and wait. It needs some seconds".into() }
}

// ctrl+z for murder
fn crucifix(s: &Stage, tier: usize) -> String {
    let mid = s.at(0.6, 0.5);
    // The height of the drawing is 11 m.
    let far = place::CRUCIFIX[tier] * s.r.height() / 11.0;
    let run = s.run(6.0);
    let at = s.at(0.04, 0.35) + (mid - s.at(0.04, 0.35)) * (run * 1.6).min(1.0) * 0.8;
    let stop = at.distance(mid) < far && run > 0.5;
    s.p.circle_filled(mid, far, if stop { AMBER.gamma_multiply(0.35) } else { AMBER.gamma_multiply(0.1) });
    s.p.circle_stroke(mid, far, Stroke::new(1.5, AMBER.gamma_multiply(0.7)));
    let c = if stop { Color32::from_rgb(255, 140, 50) } else { Color32::from_rgb(190, 150, 100) };
    s.p.line_segment([mid - Vec2::new(0.0, 16.0), mid + Vec2::new(0.0, 20.0)], Stroke::new(6.0, c));
    s.p.line_segment([mid - Vec2::new(11.0, 6.0), mid + Vec2::new(11.0, -6.0)], Stroke::new(6.0, c));
    s.head(at, if stop { GHOST } else { RED });
    if stop {
        return "It burns: the hunt did not start".into();
    }
    format!("Works if the ghost is within {} m when it wants to hunt. {}", place::CRUCIFIX[tier], ["Good for 1 time", "Good for 2 times", "Good for 2 times, or 1 cursed hunt"][tier])
}

fn incense(s: &Stage, tier: usize) -> String {
    s.floor();
    let run = s.run(8.0);
    let you = s.at(0.72, 0.9);
    let tall = s.r.height() * 0.6;
    s.person(you, tall * 0.92, Color32::from_rgb(110, 150, 210));
    let hit = run > 0.3;
    let foot = if !hit { s.at(0.05 + run * 1.3, 0.9) } else { s.at(0.44 + 0.03 * (s.t * 2.0).sin(), 0.9) };
    if hit {
        for i in 0..14 {
            let q = (s.t * 0.25 + i as f32 * 0.17).fract();
            let at = s.at(0.38 + 0.32 * (i as f32 * 0.618).fract(), 0.85 - q * 0.75);
            s.p.circle_filled(at, 10.0 + q * 18.0, Color32::from_gray(210).gamma_multiply(0.16 * (1.0 - q)));
        }
        s.say(foot - Vec2::new(0.0, tall * 1.08), "?", 24.0, AMBER);
    }
    s.ghost(foot, tall, if hit { GHOST } else { RED });
    if hit {
        ["It cannot see you for some seconds. Get away and hide", "It cannot see you, and it is slower. Get away and hide", "It stops, then cannot see you. Get away and hide"][tier].into()
    } else {
        "It hunts you. Light the incense when it is close".into()
    }
}

fn salt(s: &Stage, tier: usize) -> String {
    s.floor();
    let run = s.run(7.0);
    let pile = s.at(0.45, 0.9);
    let wall = tier == 2;
    let x = if wall && run > 0.45 { 0.4 - (run - 0.45) * 0.7 } else { 0.05 + run * 0.78 };
    if tier == 0 {
        s.p.add(Shape::convex_polygon(vec![pile - Vec2::new(18.0, 0.0), pile - Vec2::new(0.0, 8.0), pile + Vec2::new(18.0, 0.0)], GHOST, Stroke::NONE));
    } else {
        s.p.rect_filled(Rect::from_center_size(pile - Vec2::new(0.0, 3.0), Vec2::new(70.0, 6.0)), 3.0, if wall { Color32::from_rgb(120, 110, 130) } else { GHOST });
    }
    let foot = s.at(x, 0.9);
    if !wall {
        for i in 0..5 {
            let at = 0.52 + i as f32 * 0.085;
            if x > at {
                s.p.add(Shape::ellipse_filled(s.at(at, 0.945), Vec2::new(9.0, 3.5), Color32::from_rgb(60, 255, 190)));
            }
        }
    }
    s.ghost(foot, s.r.height() * 0.6, GHOST.gamma_multiply(0.5));
    if wall {
        return if run > 0.45 { "Tier III: a calm ghost turns around at the line".into() } else { "The ghost walks up to the salt".into() };
    }
    if x > 0.52 { "It stepped in the salt. Its steps glow if it has Ultraviolet. A Wraith never steps in it".into() } else { "The ghost walks up to the salt".into() }
}

// breakfast
fn pills(s: &Stage, tier: usize, pill: i32) -> String {
    let area = Rect::from_center_size(s.at(0.5, 0.56), Vec2::new(s.r.width() * 0.8, 30.0));
    let slow = [8.0, 5.0, 3.0][tier];
    let run = (s.t % (slow + 3.0)) / slow;
    let now = 35.0 + pill as f32 * run.min(1.0);
    s.bar(area, now / 100.0, Color32::from_rgb(110, 190, 235));
    s.p.rect_filled(Rect::from_min_size(area.min, Vec2::new(area.width() * 0.35, 30.0)), 4.0, Color32::from_rgb(70, 120, 160));
    s.say(s.at(0.5, 0.26), format!("your sanity: {now:.0}%"), 19.0, GHOST);
    // The line where most ghosts start to hunt.
    let half = area.min.x + area.width() * 0.5;
    s.p.line_segment([egui::pos2(half, area.min.y - 6.0), egui::pos2(half, area.max.y + 6.0)], Stroke::new(2.0, RED));
    s.say(egui::pos2(half, area.max.y + 18.0), "most ghosts hunt below this", 12.0, RED);
    format!("+{pill}% on the difficulty you picked. {}", ["It fills slowly", "It fills faster", "It fills fastest, and you can sprint without getting tired"][tier])
}

// where are u? "BEHIND" cool cool cool cool cool
fn radio(s: &Stage, tier: usize) -> String {
    let body = Rect::from_center_size(s.r.center(), Vec2::new(s.r.height() * 0.95, s.r.height() * 0.84));
    s.p.rect_filled(body, 10.0, Color32::from_rgb(52, 54, 60));
    let screen = Rect::from_min_size(body.min + Vec2::new(14.0, 14.0), Vec2::new(body.width() - 28.0, body.height() * 0.4));
    s.p.rect_filled(screen, 4.0, Color32::from_rgb(196, 122, 60));
    s.say(screen.center(), format!("{:.1} FM", 87.5 + (s.t * 9.0).floor() * 0.1 % 20.0), 20.0, Color32::from_gray(25));
    for i in 0..5 {
        let y = screen.max.y + 16.0 + i as f32 * 9.0;
        s.p.line_segment([egui::pos2(body.min.x + 18.0, y), egui::pos2(body.center().x, y)], Stroke::new(3.0, Color32::from_gray(30)));
    }
    let run = s.run(8.0);
    let (heard, answer) = ((0.25..0.45).contains(&run), (0.7..0.95).contains(&run));
    let lamp = egui::pos2(body.max.x - 34.0, screen.max.y + 34.0);
    let c = if answer { Color32::WHITE } else if heard { if tier == 1 { Color32::BLACK } else { RED } } else { Color32::from_gray(80) };
    if (heard || answer) && s.run(0.4) < 0.7 {
        s.p.circle_filled(lamp, 22.0, c.gamma_multiply(0.25));
    }
    if tier == 1 && heard {
        s.say(lamp, "X", 26.0, Color32::BLACK);
    } else {
        s.p.circle_filled(lamp, 10.0, c);
    }
    let sign = [("the red light", "The white light"), ("a black X", "The ghost sign"), ("red lights", "White lights")][tier];
    if answer {
        format!("{} means it answered. Mark Spirit Box", sign.1)
    } else if heard {
        format!("You asked, and {} means it heard you but gave no answer. Ask again", sign.0)
    } else {
        "On and listening. Stand close to the ghost with the lights off, then ask \"Where are you\"".into()
    }
}

fn parabolic(s: &Stage, tier: usize) -> String {
    let you = s.at(0.1, 0.6);
    let ghost = s.at(0.82, 0.35);
    let turn = (ghost - you).angle() + (s.t * 0.6).sin() * 0.55;
    let on = ((ghost - you).angle() - turn).abs() < 0.24;
    let c = Color32::from_rgb(90, 170, 240);
    s.cone(you, turn, 0.24, s.r.width(), c.gamma_multiply(if on { 0.25 } else { 0.1 }));
    s.p.line_segment([s.at(0.55, 0.0), s.at(0.55, 1.0)], Stroke::new(5.0, LINE));
    for k in 0..3 {
        let r = ((s.t * 0.6) + k as f32 / 3.0).fract();
        s.p.circle_stroke(ghost, 8.0 + r * 44.0, Stroke::new(2.0, AMBER.gamma_multiply((1.0 - r) * if on { 1.0 } else { 0.4 })));
    }
    s.head(ghost, GHOST.gamma_multiply(0.7));
    s.p.circle_filled(you, 9.0, c);
    if on && tier > 0 {
        s.say(s.at(0.24, 0.18), if tier == 1 { "loud: 47" } else { "14 m, same floor" }, 16.0, GREEN);
    }
    if on { "Pointed at it: you hear the ghost, even through walls".into() } else { "Turn slowly until you hear something".into() }
}

fn candle(s: &Stage, tier: usize) -> String {
    let run = s.run(10.0);
    let bars = [(0.3, "in the dark", 1.0), (0.72, "next to the light", 0.55)];
    for (y, name, speed) in bars {
        let area = Rect::from_center_size(s.at(0.6, y), Vec2::new(s.r.width() * 0.66, 22.0));
        let now = 100.0 - 60.0 * run * speed;
        s.bar(area, now / 100.0, Color32::from_rgb(110, 190, 235));
        s.say(area.center_top() - Vec2::new(0.0, 11.0), name, 13.0, GHOST);
    }
    let foot = s.at(0.12, 0.88);
    for i in 0..if tier == 1 { 3 } else { 1 } {
        let at = foot + Vec2::new(i as f32 * 14.0 - if tier == 1 { 14.0 } else { 0.0 }, 0.0);
        s.p.rect_filled(Rect::from_min_max(at - Vec2::new(5.0, 34.0), at + Vec2::new(5.0, 0.0)), 2.0, Color32::from_rgb(235, 225, 200));
        s.p.circle_filled(at - Vec2::new(0.0, 42.0), 16.0 + (s.t * 9.0).sin(), AMBER.gamma_multiply(0.2));
        s.p.circle_filled(at - Vec2::new(0.0, 41.0), 5.0 + (s.t * 13.0 + i as f32).sin(), AMBER);
    }
    ["Your sanity drops slower while you hold it", "Your sanity drops slower. You can put it down and stand close", "The same, and it burns the whole game, even in rain"][tier].into()
}

fn rods(s: &Stage) -> String {
    let you = s.at(0.3, 0.75);
    let bone = s.at(0.82, 0.25);
    let off = (s.t * 0.7).sin() * 0.9;
    let turn = (bone - you).angle() + off;
    let cross = (1.0 - off.abs() / 0.35).clamp(0.0, 1.0);
    for side in [-1.0f32, 1.0] {
        let base = you + Vec2::angled(turn + PI / 2.0) * 16.0 * side;
        let d = Vec2::angled(turn - side * (0.75 * cross));
        s.p.line_segment([base, base + d * 64.0], Stroke::new(4.0, if cross > 0.6 { AMBER } else { Color32::from_rgb(180, 140, 90) }));
    }
    s.p.circle_filled(you, 9.0, Color32::from_rgb(90, 170, 240));
    s.p.line_segment([bone - Vec2::new(12.0, 5.0), bone + Vec2::new(12.0, 5.0)], Stroke::new(6.0, GHOST));
    for e in [bone - Vec2::new(12.0, 5.0), bone + Vec2::new(12.0, 5.0)] {
        s.p.circle_filled(e, 6.0, GHOST);
    }
    if cross > 0.6 { "Crossed: the bone is that way".into() } else { "Turn slowly. The rods cross when you face the bone".into() }
}

// tier 1 has the light output of a sad potato
fn torch(s: &Stage, tier: usize) -> String {
    s.p.rect_filled(s.r, 6.0, Color32::from_rgb(12, 13, 18));
    let you = s.at(0.08, 0.5);
    let turn = (s.t * 0.5).sin() * 0.15;
    let (half, power) = [(0.24, 0.3), (0.24, 0.65), (0.5, 0.65)][tier];
    for k in 0..3 {
        s.cone(you, turn, half * (1.0 - 0.22 * k as f32), s.r.width() * [0.6, 0.9, 0.9][tier], LIGHT.gamma_multiply(power * 0.3));
    }
    s.p.circle_filled(you, 9.0, Color32::from_rgb(90, 170, 240));
    ["Weak and narrow", "Same width, but much brighter", "Bright and wide, good for big rooms"][tier].into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_drawing_runs() {
        let ctx = egui::Context::default();
        for item in ["EMF Reader", "Motion Sensor", "Video Camera", "D.O.T.S. Projector", "Sound Sensor", "Thermometer", "Crucifix", "Incense", "Salt",
            "Sanity Medication", "Spirit Box", "Parabolic Microphone", "Firelight", "Dowsing Rods", "Flashlight"] {
            assert!(has(item), "{item}");
            for tier in 0..3 {
                for t in 0..12 {
                    let input = egui::RawInput { time: Some(t as f64 * 0.77), screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::splat(800.0))), ..Default::default() };
                    let _ = ctx.run_ui(input, |ui| {
                        assert!(!show(ui, item, tier, &Look { emf: 1 + t % 5, pill: 30 }, Vec2::new(400.0, 180.0)).is_empty(), "{item}");
                    });
                }
            }
        }
    }
}
