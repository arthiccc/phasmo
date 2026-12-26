//! What each evidence looks and sounds like, on every tier.
use eframe::egui::{Color32, RichText, Ui, Vec2};

use crate::demo::{self, Look};
use crate::game::{Evidence, Game};
use crate::kit::{self, Kits};
use crate::photo::{Album, Key};
use crate::voice::{Kind, Voices};

/// Pictures from the game with a line about each.
// evidence, your honor
pub fn pictures(e: Evidence) -> Vec<(Key, &'static str)> {
    match e {
        Evidence::Emf => vec![(Key::Photo("EMF 5"), "EMF 5")],
        Evidence::SpiritBox => vec![(Key::Photo("Spirit box"), "Spirit Box")],
        Evidence::Ultraviolet => vec![
            (Key::Photo("UV 1"), "UV light"), (Key::Photo("UV 2"), "UV light"),
            (Key::Print("Hand Print 1"), "hand"), (Key::Print("Small Fingerprint"), "finger"),
            (Key::Print("Multi Fingerprints 1"), "row of fingers"), (Key::Print("Foot print 1"), "step"),
        ],
        Evidence::Orb => vec![(Key::Photo("Orbs 1"), "small dot"), (Key::Photo("Orbs 2"), "small dot")],
        Evidence::Writing => vec![(Key::Photo("Writing"), "what it draws")],
        Evidence::Freezing => vec![(Key::Photo("Freezing 1"), "Freezing"), (Key::Photo("Freezing 2"), "Freezing")],
        Evidence::Dots => vec![(Key::Photo("Dots 1"), "green figure"), (Key::Photo("Dots 2"), "green figure")],
    }
}

/// Where to look, read from what has a print in the game's levels.
// csi: tanglewood
const UV: [&str; 4] = [
    "Hand: doors, lockers, fuse box, windows, mirrors, tents, cool boxes",
    "Finger: light switches, lamps, TV remotes",
    "Row: computer keyboards",
    "Step: the floor after it walked through salt",
];

const TIERS: [&str; 3] = ["Tier I", "Tier II", "Tier III"];

/// The three tiers next to each other, doing the same thing at the same time. Clicking one picks whose sound is heard.
fn tiers(ui: &mut Ui, g: &Game, kits: &mut Kits, voices: &mut Voices, item: &str, act: kit::Act) {
    let gap = 6.0;
    let side = ((ui.available_width() - 2.0 * gap) / 3.0).clamp(50.0, 116.0);
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = gap;
        for (t, name) in TIERS.into_iter().enumerate() {
            let r = ui.vertical(|ui| {
                ui.set_width(side);
                ui.spacing_mut().item_spacing.y = 1.0;
                let back = ui.painter().add(eframe::egui::Shape::Noop);
                if kits.failed(ui.ctx(), &g.data, item, t) && demo::has(item) {
                    let emf = if let kit::Act::Emf(l, _) = act { l } else { 5 };
                    demo::show(ui, item, t, &Look { emf, pill: 0 }, Vec2::splat(side));
                } else {
                    kits.show(ui, &g.data, item, t, act, side, false);
                }
                let on = item == "EMF Reader" && voices.loud && voices.tier == t;
                ui.painter().set(back, eframe::egui::Shape::rect_filled(ui.min_rect(), 5.0, if on { Color32::from_rgb(38, 58, 44) } else { Color32::from_gray(46) }));
                ui.vertical_centered(|ui| ui.label(RichText::new(name).size(12.0)));
            }).response;
            if item == "EMF Reader" && r.interact(eframe::egui::Sense::click()).on_hover_text("Click to hear this one").clicked() {
                (voices.loud, voices.tier) = (true, t);
            }
        }
    });
}

pub fn show(ui: &mut Ui, g: &Game, album: &mut Album, kits: &mut Kits, voices: &mut Voices, e: Evidence) {
    ui.add_space(2.0);
    let mut list = pictures(e);
    match e {
        Evidence::Emf => {
            let (n, _) = kit::scene(ui);
            let (level, does, says) = kit::SCENES[n];
            tiers(ui, g, kits, voices, "EMF Reader", kit::emf(n));
            voices.along(ui.ctx(), n + 1, level, &g.data, &g.scripts);
            ui.horizontal(|ui| {
                ui.checkbox(&mut voices.loud, "sound");
                ui.label(RichText::new(format!("{does}: level {level}")).strong().color(if level == 5 { demo::RED } else { demo::AMBER })).on_hover_text(says);
            });
        }
        Evidence::SpiritBox => {
            let (act, says) = kit::talk(ui);
            tiers(ui, g, kits, voices, "Spirit Box", act);
            ui.label(RichText::new(says).size(12.5));
            voices.buttons(ui, &[(Kind::Where, "Where are you"), (Kind::Age, "How old are you"), (Kind::Mood, "What do you want")], &g.data, &g.scripts);
        }
        Evidence::Freezing => {
            let (act, says) = kit::cold(ui);
            tiers(ui, g, kits, voices, "Thermometer", act);
            ui.label(RichText::new(says).size(12.5));
            album.rows(ui, &g.data, &list, 62.0);
        }
        Evidence::Writing => {
            // The ghost picks one of several pages, so they take turns.
            let n = (ui.input(|i| i.time) / 3.0) as usize;
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(500));
            list.extend((0..3).map(|t| (Key::Book(t, n % crate::art::BOOKS[t].1), TIERS[t])));
            album.rows(ui, &g.data, &list, 64.0);
        }
        Evidence::Ultraviolet => {
            album.rows(ui, &g.data, &list, 58.0);
            for l in UV {
                ui.label(RichText::new(l).size(12.5));
            }
        }
        _ => album.rows(ui, &g.data, &list, 92.0),
    }
}
