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
            (Key::Photo("UV 1"), "under UV light"), (Key::Photo("UV 2"), "under UV light"),
            (Key::Print("Hand Print 1"), "hand: doors, windows"), (Key::Print("Small Fingerprint"), "finger: switches"),
            (Key::Print("Multi Fingerprints 1"), "row: keyboards"), (Key::Print("Foot print 1"), "step: after salt"),
        ],
        Evidence::Orb => vec![(Key::Photo("Orbs 1"), "small dot"), (Key::Photo("Orbs 2"), "small dot")],
        Evidence::Writing => vec![(Key::Photo("Writing"), "drawing in the book")],
        Evidence::Freezing => vec![(Key::Photo("Freezing 1"), "below 0"), (Key::Photo("Freezing 2"), "below 0")],
        Evidence::Dots => vec![(Key::Photo("Dots 1"), "green figure"), (Key::Photo("Dots 2"), "green figure")],
    }
}

/// Where to look, read from what has a print in the game's levels.
// csi: tanglewood
const UV: [&str; 4] = [
    "Hand: every kind of door (rooms, closets, lockers, the fuse box), windows, mirrors, tents, cool boxes.",
    "One finger: light switches, lamps, TV remotes.",
    "Row of fingers: computer keyboards.",
    "Glowing step: on the floor after it walked through salt. Only ghosts with Ultraviolet leave these, so they count.",
];

const TIERS: [&str; 3] = ["Tier I", "Tier II", "Tier III"];

/// Small drawings next to each other, one for each tier.
fn tiers(ui: &mut Ui, item: &str, about: [&str; 3]) {
    let look = Look { emf: 5, pill: 0 };
    let gap = ui.spacing().item_spacing.x;
    let wide = ((ui.available_width() - 2.0 * gap) / 3.0).clamp(120.0, 200.0);
    ui.horizontal_top(|ui| {
        for t in 0..3 {
            ui.vertical(|ui| {
                ui.set_width(wide);
                demo::show(ui, item, t, &look, Vec2::new(wide, wide * 0.62));
                ui.label(eframe::egui::RichText::new(format!("{}: {}", TIERS[t], about[t])).size(12.0));
            });
        }
    });
}

pub fn show(ui: &mut Ui, g: &Game, album: &mut Album, voices: &mut Voices, e: Evidence) {
    ui.add_space(2.0);
    let mut list = pictures(e);
    if e == Evidence::Writing {
        // The ghost picks one of several pages, so they take turns.
        let n = (ui.input(|i| i.time) / 3.0) as usize;
        ui.ctx().request_repaint_after(std::time::Duration::from_millis(500));
        list.extend((0..3).map(|t| (Key::Book(t, n % crate::art::BOOKS[t].1), TIERS[t])));
    }
    album.rows(ui, &g.data, &list, 84.0);
    match e {
        Evidence::Emf => tiers(ui, "EMF Reader", ["needle on 5", "all 5 lights", "the screen says 5"]),
        Evidence::SpiritBox => {
            tiers(ui, "Spirit Box", ["white light", "ghost sign", "white lights"]);
            voices.buttons(ui, &[(Kind::Where, "Answer to \"Where are you\""), (Kind::Age, "Answer to \"How old are you\"")], &g.data, &g.scripts);
        }
        Evidence::Ultraviolet => {
            for l in UV {
                ui.label(format!("\u{2022} {l}"));
            }
        }
        _ => {}
    }
    ui.add_space(6.0);
}
