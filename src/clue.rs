//! What each evidence looks and sounds like, on every tier.
use eframe::egui::{Ui, Vec2};

use crate::demo::{self, Look};
use crate::game::{Evidence, Game};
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
        Evidence::Freezing => vec![(Key::Photo("Freezing 1"), "below 0"), (Key::Photo("Freezing 2"), "below 0")],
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

/// One drawing that shows the three tiers in turn.
fn tiers(ui: &mut Ui, item: &str, about: [&str; 3]) {
    let t = (ui.input(|i| i.time) / 2.6) as usize % 3;
    ui.vertical(|ui| {
        let wide = ui.available_width().min(190.0);
        ui.set_width(wide);
        demo::show(ui, item, t, &Look { emf: 5, pill: 0 }, Vec2::new(wide, 108.0));
        ui.label(eframe::egui::RichText::new(format!("{}: {}", TIERS[t], about[t])).size(12.0));
    });
}

pub fn show(ui: &mut Ui, g: &Game, album: &mut Album, voices: &mut Voices, e: Evidence) {
    ui.add_space(2.0);
    let mut list = pictures(e);
    match e {
        Evidence::Emf | Evidence::SpiritBox => {
            ui.horizontal_top(|ui| {
                album.show(ui, &g.data, &list[0].0, list[0].1, 108.0);
                if e == Evidence::Emf {
                    tiers(ui, "EMF Reader", ["needle on 5", "all 5 lights", "says 5"]);
                } else {
                    tiers(ui, "Spirit Box", ["white light", "ghost sign", "white lights"]);
                }
            });
            if e == Evidence::SpiritBox {
                voices.buttons(ui, &[(Kind::Where, "Where are you"), (Kind::Age, "How old are you")], &g.data, &g.scripts);
            }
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
                ui.label(eframe::egui::RichText::new(l).size(12.5));
            }
        }
        _ => album.rows(ui, &g.data, &list, 92.0),
    }
}
