//! The overlay: a see-through window that lies on top of the game.
//! It is a normal window of this app. Nothing is put into the game and nothing is read from it, so it only knows what
//! you tell it. Clicks go through it and it never takes the focus, so all of it works by key.
// a sticky note on ur monitor, but haunted
use crate::rules::Mark;
use crate::tabs::Mini;
use eframe::egui::{self, Align2, Color32, FontId, Pos2, Rect, RichText, Stroke, Ui, Vec2, ViewportBuilder, ViewportCommand, ViewportId};
use std::sync::{Arc, Mutex};

const GREEN: Color32 = Color32::from_rgb(120, 200, 130);
const AMBER: Color32 = Color32::from_rgb(230, 180, 90);
const RED: Color32 = Color32::from_rgb(225, 110, 100);
const PURPLE: Color32 = Color32::from_rgb(200, 150, 255);
const WIDE: f32 = 330.0;
/// Its height until it is known how much there is to say.
const TALL: f32 = 210.0;
/// Space to the edge of the screen.
const EDGE: f32 = 16.0;

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Mode {
    #[default]
    Off,
    Full,
    Small,
}

impl Mode {
    /// The order the key goes through.
    pub fn next(self) -> Self {
        match self {
            Self::Off => Self::Full,
            Self::Full => Self::Small,
            Self::Small => Self::Off,
        }
    }
}

pub const CORNERS: [&str; 4] = ["top left", "top right", "bottom left", "bottom right"];

/// What the player chose. Kept between starts, except whether it is on.
#[derive(Clone, PartialEq, Debug)]
pub struct Look {
    pub mode: Mode,
    pub corner: usize,
    /// How dark the paper behind the text is, 0 to 1.
    pub dark: f32,
    pub keys: bool,
    pub map: bool,
    /// Listen for footsteps during a hunt.
    pub ear: bool,
}

impl Default for Look {
    fn default() -> Self {
        Self { mode: Mode::Off, corner: 0, dark: 0.72, keys: true, map: true, ear: true }
    }
}

impl Look {
    pub fn load(s: &str) -> Self {
        let mut p = s.split(' ');
        let new = Self::default();
        Self {
            mode: Mode::Off,
            corner: p.next().and_then(|v| v.parse().ok()).filter(|c| *c < CORNERS.len()).unwrap_or(new.corner),
            dark: p.next().and_then(|v| v.parse().ok()).filter(|d| (0.0..=1.0).contains(d)).unwrap_or(new.dark),
            keys: p.next().is_none_or(|v| v != "false"),
            map: p.next().is_none_or(|v| v != "false"),
            ear: p.next().is_none_or(|v| v != "false"),
        }
    }
    pub fn saved(&self) -> String {
        format!("{} {:.2} {} {} {}", self.corner, self.dark, self.keys, self.map, self.ear)
    }
}

#[derive(Clone, PartialEq, Debug, Default)]
pub struct Timer {
    pub name: &'static str,
    /// Whole seconds, so that it is only drawn again once a second.
    pub seconds: i32,
    /// What happens at zero. Without it everything has passed and the seconds count up.
    pub until: Option<&'static str>,
    pub part: f32,
}

#[derive(Clone, PartialEq, Debug, Default)]
pub struct Picked {
    pub name: String,
    pub speed: String,
    pub hunts: String,
    pub tell: String,
    pub looping: Option<String>,
}

/// One ghost in the journal.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Entry {
    pub name: String,
    /// Short name, colour, and whether it was found.
    pub clues: Vec<(&'static str, Color32, bool)>,
    pub speed: String,
    pub hunts: String,
    pub picked: bool,
}

/// The page that opens over the rest.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Journal {
    pub ghosts: Vec<Entry>,
    /// The clue that tells the most, and how many ghosts are left with and without it.
    pub next: Option<(&'static str, Color32, usize, usize)>,
    pub tells: Vec<String>,
}

/// Everything that is shown.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Hud {
    pub look: Look,
    /// Key, short name, colour, mark, and whether it can still turn up.
    pub clues: Vec<(&'static str, &'static str, Color32, Mark, bool)>,
    pub left: Vec<String>,
    pub timers: Vec<Timer>,
    /// The measured footsteps, the ghosts they fit, and whether they could be your own.
    pub steps: Option<(String, Vec<String>, bool)>,
    /// What the ear is doing while there is nothing to show.
    pub ear: Option<String>,
    pub tasks: Vec<(String, bool)>,
    /// A word about the last key, such as what was read off the board.
    pub note: Option<String>,
    pub journal: Option<Journal>,
    /// The minimap, or why there is none yet.
    pub map: Option<Result<Arc<Mini>, String>>,
    pub picked: Option<Picked>,
}

pub type Shared = Arc<Mutex<Hud>>;

pub fn id() -> ViewportId {
    ViewportId::from_hash_of("in-game overlay")
}

/// Has to run in every pass of the main window for as long as the overlay is on.
pub fn show(ctx: &egui::Context, hud: &Shared) {
    let hud = hud.clone();
    let window = ViewportBuilder::default().with_title("phasmo overlay").with_position([EDGE, EDGE]).with_inner_size([WIDE, TALL]).with_decorations(false)
        .with_resizable(false).with_transparent(true).with_has_shadow(false).with_always_on_top().with_taskbar(false).with_active(false).with_mouse_passthrough(true);
    ctx.show_viewport_deferred(id(), window, move |ui, _| {
        let Ok(now) = hud.lock().map(|h| h.clone()) else { return };
        if std::env::var_os("PHASMO_OLD").is_none() {
            appear();
        }
        let room = ui.max_rect().height();
        let tall = draw(ui, &now).ceil();
        // As large as what it says, so it hides no more of the game than it has to.
        if (room - tall).abs() > 1.0 {
            ui.ctx().send_viewport_cmd(ViewportCommand::InnerSize(Vec2::new(WIDE, tall)));
        }
        // It opens on the main screen and from there knows how large that is.
        let (screen, seen) = ui.input(|i| (i.viewport().monitor_size, i.viewport().outer_rect));
        if let Some(at) = screen.map(|s| corner(now.look.corner, s, tall)) {
            if seen.is_none_or(|s| s.min.distance(at) > 1.5) {
                ui.ctx().send_viewport_cmd(ViewportCommand::OuterPosition(at));
            }
        }
    });
}

/// Lets clicks through on Windows. Such a window stays invisible there until it is told how solid it is, and the window
/// library does not do that.
#[cfg(windows)]
fn appear() {
    use windows::core::w;
    use windows::Win32::Foundation::COLORREF;
    use windows::Win32::UI::WindowsAndMessaging::{FindWindowW, SetLayeredWindowAttributes, LWA_ALPHA};
    // SAFETY: looks for our own window by its name and changes only that one.
    unsafe {
        if let Ok(own) = FindWindowW(None, w!("phasmo overlay")) {
            let _ = SetLayeredWindowAttributes(own, COLORREF(0), 255, LWA_ALPHA);
        }
    }
}
#[cfg(not(windows))]
fn appear() {}

fn corner(n: usize, screen: Vec2, tall: f32) -> Pos2 {
    Pos2::new(if n % 2 == 0 { EDGE } else { screen.x - WIDE - EDGE }, if n < 2 { EDGE } else { screen.y - tall - EDGE })
}

/// Draws all of it and returns how high it is.
pub fn draw(ui: &mut Ui, h: &Hud) -> f32 {
    let paper = Color32::from_rgba_unmultiplied(12, 12, 18, (h.look.dark * 255.0) as u8);
    let whole = Rect::from_min_size(ui.max_rect().min, Vec2::new(WIDE, 2000.0));
    ui.scope_builder(egui::UiBuilder::new().max_rect(whole), |ui| {
        egui::Frame::new().fill(paper).corner_radius(8.0).inner_margin(10.0).show(ui, |ui| {
            ui.set_width(WIDE - 20.0);
            ui.spacing_mut().item_spacing = Vec2::new(5.0, 5.0);
            body(ui, h);
        }).response.rect.height()
    }).inner
}

fn body(ui: &mut Ui, h: &Hud) {
    if let Some(j) = &h.journal {
        return journal(ui, h, j);
    }
    let full = h.look.mode != Mode::Small;
    let white = Color32::from_gray(235);
    let dim = Color32::from_gray(165);
    let (title, ink) = match &h.left[..] {
        [] => ("No ghost fits".to_owned(), RED),
        [one] => (format!("It is the {one}"), GREEN),
        many => (format!("{} ghosts left", many.len()), white),
    };
    ui.label(RichText::new(title).size(18.0).strong().color(ink));
    if (2..=if full { 8 } else { 4 }).contains(&h.left.len()) {
        ui.label(RichText::new(h.left.join(", ")).size(13.5).color(white));
    }
    if full {
        clues(ui, h);
    }
    for t in &h.timers {
        timer(ui, t);
    }
    if let Some((speed, fits, own)) = &h.steps {
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(speed).size(17.0).strong().color(AMBER));
            let who = match &fits[..] {
                [] => "fits none, or it sees you".to_owned(),
                f if f.len() <= 5 => f.join(", "),
                f => format!("fits {} ghosts", f.len()),
            };
            ui.label(RichText::new(if *own { format!("{who}. Or your own steps: stand still") } else { who }).size(13.0).color(dim));
        });
    } else if let Some(e) = &h.ear {
        ui.label(RichText::new(e).size(13.0).color(dim));
    }
    if let Some(n) = &h.note {
        ui.label(RichText::new(n).size(13.0).color(AMBER));
    }
    if full {
        for (text, done) in &h.tasks {
            let t = RichText::new(format!("- {text}")).size(13.0);
            ui.label(if *done { t.strikethrough().color(dim) } else { t.color(white) });
        }
    }
    if let (Some(p), true) = (&h.picked, full) {
        let line = ui.allocate_exact_size(Vec2::new(ui.available_width(), 3.0), egui::Sense::hover()).0;
        ui.painter().hline(line.x_range(), line.center().y, Stroke::new(1.0, Color32::from_white_alpha(35)));
        ui.label(RichText::new(&p.name).size(15.5).strong().color(PURPLE));
        ui.label(RichText::new(format!("{} m/s, hunts at {}", p.speed, p.hunts)).size(13.0).color(white));
        ui.label(RichText::new(&p.tell).size(13.0).color(white));
        if let Some(l) = &p.looping {
            ui.label(RichText::new(l).size(13.0).color(GREEN));
        }
    }
    if let Some(m) = &h.map {
        match m {
            Ok(m) => map(ui, m),
            Err(e) => { ui.label(RichText::new(e).size(13.0).color(dim)); }
        }
    }
    if full && h.look.keys {
        ui.add_space(2.0);
        for line in ["F1 hunt   F2 hunt over   F3 incense   F4 step", "Ctrl+Alt:  R size/off   4 next ghost   5 rule out", "Ctrl+Alt:  O read objectives   M map   N next floor", "Ctrl+Alt:  J journal"] {
            ui.label(RichText::new(line).size(11.5).color(Color32::from_gray(140)));
        }
    }
}

/// All ghosts that are left, one in each line.
// the in-game one but it does the thinking
fn journal(ui: &mut Ui, h: &Hud, j: &Journal) {
    let (white, dim) = (Color32::from_gray(235), Color32::from_gray(160));
    ui.label(RichText::new(format!("Journal, {} left", j.ghosts.len())).size(18.0).strong().color(if j.ghosts.is_empty() { RED } else { white }));
    clues(ui, h);
    // A hunt does not wait until the page is closed.
    h.timers.iter().for_each(|t| timer(ui, t));
    if let Some((name, ink, with, without)) = &j.next {
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("look for").size(13.0).color(dim));
            ui.label(RichText::new(*name).size(14.0).strong().color(*ink));
            ui.label(RichText::new(format!("{with} left if found, {without} if not")).size(13.0).color(dim));
        });
    }
    let high = if j.ghosts.len() > 16 { 17.0 } else { 21.0 };
    let size = if j.ghosts.len() > 16 { 11.5 } else { 12.5 };
    ui.spacing_mut().item_spacing.y = 0.0;
    for g in &j.ghosts {
        let b = ui.allocate_exact_size(Vec2::new(ui.available_width(), high), egui::Sense::hover()).0;
        let p = ui.painter();
        if g.picked {
            p.rect_filled(b, 3.0, PURPLE.gamma_multiply(0.2));
        }
        let y = b.center().y;
        p.text(Pos2::new(b.min.x + 4.0, y), Align2::LEFT_CENTER, &g.name, FontId::proportional(size), if g.picked { PURPLE } else { white });
        for (i, (name, ink, found)) in g.clues.iter().enumerate() {
            let c = Rect::from_center_size(Pos2::new(b.min.x + 98.0 + i as f32 * 36.0, y), Vec2::new(34.0, high - 3.0));
            if *found {
                p.rect_filled(c, 3.0, ink.gamma_multiply(0.85));
            }
            p.text(c.center(), Align2::CENTER_CENTER, name, FontId::proportional(size - 1.0), if *found { Color32::BLACK } else { *ink });
        }
        p.text(Pos2::new(b.max.x - 58.0, y), Align2::RIGHT_CENTER, &g.speed, FontId::proportional(size - 1.0), white);
        p.text(Pos2::new(b.max.x - 4.0, y), Align2::RIGHT_CENTER, &g.hunts, FontId::proportional(size - 1.0), dim);
    }
    ui.spacing_mut().item_spacing.y = 5.0;
    ui.add_space(4.0);
    for t in &j.tells {
        ui.label(RichText::new(format!("- {t}")).size(13.0).color(white));
    }
    if h.look.keys {
        ui.label(RichText::new("Ctrl+Alt:  J close   4 next ghost   5 rule out").size(11.5).color(Color32::from_gray(140)));
    }
}

/// The floor plan. It cannot show where you are: only the running game knows that.
fn map(ui: &mut Ui, m: &Mini) {
    let real = m.part.size() * m.shape;
    let wide = ui.available_width();
    let fit = (wide / real.x.max(1e-3)).min(210.0 / real.y.max(1e-3));
    let area = ui.allocate_exact_size(Vec2::new(wide, real.y * fit), egui::Sense::hover()).0;
    let on = Rect::from_center_size(area.center(), real * fit);
    let p = ui.painter_at(area);
    if let Some(t) = &m.texture {
        p.image(t.id(), on, m.part, Color32::WHITE);
    }
    let place = |at: [f32; 2]| on.min + (Pos2::new(at[0], at[1]) - m.part.min) / m.part.size() * on.size();
    if m.texture.is_none() {
        for r in &m.rooms {
            p.add(egui::Shape::convex_polygon(r.map(place).to_vec(), Color32::from_gray(48), Stroke::new(1.0, Color32::from_gray(105))));
        }
    }
    // More names than this only cover each other.
    if m.labels.len() <= 16 {
        for (at, name) in &m.labels {
            let at = place(*at);
            for d in [Vec2::new(1.0, 1.0), Vec2::new(-1.0, -1.0)] {
                p.text(at + d, Align2::CENTER_CENTER, name, FontId::proportional(9.5), Color32::BLACK);
            }
            p.text(at, Align2::CENTER_CENTER, name, FontId::proportional(9.5), Color32::from_gray(215));
        }
    }
    for (at, letter, ink) in &m.marks {
        let at = place(*at);
        p.circle(at, 5.5, *ink, Stroke::new(1.0, Color32::BLACK));
        p.text(at, Align2::CENTER_CENTER, letter, FontId::proportional(8.5), Color32::BLACK);
    }
    p.text(area.min + Vec2::new(3.0, 2.0), Align2::LEFT_TOP, &m.name, FontId::proportional(12.0), Color32::from_gray(200));
}

/// The seven clues in one row, with the key that marks each.
fn clues(ui: &mut Ui, h: &Hud) {
    let gap = 4.0;
    let n = h.clues.len().max(1) as f32;
    let row = ui.allocate_exact_size(Vec2::new(ui.available_width(), 34.0), egui::Sense::hover()).0;
    let wide = (row.width() - gap * (n - 1.0)) / n;
    let p = ui.painter();
    for (i, (key, name, ink, mark, open)) in h.clues.iter().enumerate() {
        let b = Rect::from_min_size(row.min + Vec2::new(i as f32 * (wide + gap), 0.0), Vec2::new(wide, row.height()));
        let (fill, text) = match mark {
            Mark::Found => (ink.gamma_multiply(0.85), Color32::BLACK),
            Mark::RuledOut => (Color32::from_white_alpha(8), Color32::from_gray(110)),
            Mark::Unknown if *open => (Color32::from_white_alpha(22), *ink),
            Mark::Unknown => (Color32::TRANSPARENT, Color32::from_gray(90)),
        };
        p.rect_filled(b, 4.0, fill);
        let at = p.text(b.center() - Vec2::new(0.0, 5.0), Align2::CENTER_CENTER, name, FontId::proportional(12.5), text);
        if *mark == Mark::RuledOut {
            p.hline(at.x_range(), at.center().y + 1.0, Stroke::new(1.0, text));
        }
        p.text(b.center() + Vec2::new(0.0, 10.0), Align2::CENTER_CENTER, key, FontId::proportional(10.0), if *mark == Mark::Found { Color32::from_black_alpha(170) } else { Color32::from_gray(130) });
    }
}

fn timer(ui: &mut Ui, t: &Timer) {
    let b = ui.allocate_exact_size(Vec2::new(ui.available_width(), 30.0), egui::Sense::hover()).0;
    let p = ui.painter();
    let ink = match t.until {
        None => GREEN,
        Some(_) if t.seconds <= 5 => RED,
        Some(_) => AMBER,
    };
    p.rect_filled(b, 4.0, Color32::from_white_alpha(14));
    p.rect_filled(Rect::from_min_size(b.min, Vec2::new(b.width() * t.part.clamp(0.0, 1.0), b.height())), 4.0, ink.gamma_multiply(0.22));
    p.text(b.left_center() + Vec2::new(8.0, 0.0), Align2::LEFT_CENTER, t.name, FontId::proportional(14.0), Color32::from_gray(235));
    let time = p.text(b.right_center() - Vec2::new(8.0, 0.0), Align2::RIGHT_CENTER, clock(t.seconds), FontId::monospace(19.0), ink);
    p.text(Pos2::new(time.min.x - 8.0, b.center().y), Align2::RIGHT_CENTER, t.until.unwrap_or("passed"), FontId::proportional(12.0), Color32::from_gray(175));
}

fn clock(s: i32) -> String {
    if s < 100 { s.to_string() } else { format!("{}:{:02}", s / 60, s % 60) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn look_survives_a_restart() {
        let a = Look { mode: Mode::Full, corner: 3, dark: 0.4, keys: false, map: false, ear: true };
        // It never starts switched on.
        assert_eq!(Look::load(&a.saved()), Look { mode: Mode::Off, ..a });
        assert_eq!(Look::load("9 7 what"), Look::default());
        assert_eq!(Look::load(""), Look::default());
    }

    #[test]
    fn every_corner_is_on_the_screen() {
        for n in 0..CORNERS.len() {
            let r = Rect::from_min_size(corner(n, Vec2::new(1280.0, 720.0), 400.0), Vec2::new(WIDE, 400.0));
            assert!(Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, 720.0)).contains_rect(r), "{n}");
        }
    }

    #[test]
    fn times_are_short() {
        assert_eq!((clock(9), clock(99), clock(180)), ("9".into(), "99".into(), "3:00".into()));
    }
}
