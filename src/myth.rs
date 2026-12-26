//! Things players often say, checked against the game's code.
use eframe::egui::{Color32, RichText, Ui};

use crate::rules::id;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Answer {
    True,
    False,
    Partly,
}

pub struct Myth {
    /// The ghosts whose page shows it.
    pub ghosts: &'static [i32],
    pub claim: &'static str,
    pub answer: Answer,
    pub why: &'static str,
}

use Answer::{False, Partly, True};

const fn m(ghosts: &'static [i32], claim: &'static str, answer: Answer, why: &'static str) -> Myth {
    Myth { ghosts, claim, answer, why }
}

// "trust me bro" vs the actual game code. bro lost
pub const ALL: &[Myth] = &[
    m(&[id::DEOGEN, id::ONI, id::PHANTOM], "The Deogen blinks like a normal ghost.", False, "You see it about 55% of a hunt. A normal ghost 31%, an Oni 77%, a Phantom 12%."),
    m(&[id::YUREI], "A door that clicks is a Yurei.", False, "Every door clicks when it falls shut, also when you close it."),
    m(&[id::YUREI], "Only a Yurei can slam a door.", False, "Others slam doors too, when nobody stands next to them. But only the Yurei takes 15% sanity with it."),
    m(&[id::YUREI], "A door that shuts all the way in a hunt is a Yurei.", True, "In a hunt only the Yurei moves doors all the way."),
    m(&[id::WRAITH], "No glowing step after salt means Wraith.", False, "Only ghosts with Ultraviolet leave glowing steps. Look at the salt pile: stepped flat or not."),
    m(&[id::WRAITH, id::GALLU], "Salt that stays untouched means Wraith.", Partly, "An angry Gallu does not touch it either. Make sure the ghost really walked there."),
    m(&[id::OBAKE], "Only five fingers, so it is not an Obake.", False, "Only 1 in 6 of its prints has six."),
    m(&[id::OBAKE], "No prints, so it does not have Ultraviolet.", Partly, "The Obake leaves nothing 1 in 4 times. On Apocalypse III that goes for every ghost."),
    m(&[id::BANSHEE], "No scream yet, so it is not a Banshee.", False, "Only 1 in 3 of its sounds is the scream."),
    m(&[id::MARE], "A ghost that turns lights off is a Mare.", False, "They all do. Only turning one on says something: then it is not a Mare."),
    m(&[id::JINN], "The ghost turned the breaker off, so it is not a Jinn.", True, "The Jinn never turns it off itself."),
    m(&[id::HANTU], "The ghost turned the breaker on, so it is not a Hantu.", True, "The Hantu never turns it on."),
    m(&[id::DEMON, id::THAYE, id::YOKAI, id::RAIJU, id::DAYAN, id::OBAMBO, id::ONRYO], "An early hunt is always a Demon.", False, "Yokai can hunt at 80%, Thaye at 75%, Raiju, Dayan and Obambo at 65%, and an Onryo at any sanity after its third flame."),
    m(&[id::MYLING], "A Myling is silent.", False, "You hear it, but only up to 12 m. Others up to 20 m."),
    m(&[], "The ghost cannot see behind itself.", False, "Its sight has no limit to the sides. Only walls, closed doors and fixed furniture stop it."),
    m(&[], "Crouching makes you harder to see in the open.", False, "It looks at the same number of points. Crouching only helps behind something."),
    m(&[], "The ghost slows down as soon as it loses sight of you.", False, "It loses only 1% per second. After a long chase it stays fast for up to a minute."),
    m(&[id::MOROI], "The Moroi curse comes from standing close to it.", False, "It comes from hearing it: Spirit Box, parabolic microphone or sound recorder. Pills take the curse away."),
    m(&[id::DEOGEN], "You can hide from a Deogen.", False, "It always knows where you are."),
    m(&[id::MIMIC], "Ghost Orb means the ghost has Ghost Orb as evidence.", Partly, "The Mimic always shows it on top of its real three."),
    m(&[], "Walk around with the writing book in your hand.", False, "The ghost only writes in a book that is put down."),
    m(&[], "Say the ghost's name to get more answers.", False, "The Spirit Box and the voice requests have no phrase with its name."),
    m(&[], "Asking the ghost to do things does nothing.", False, "\"Show us your presence\", \"Throw something\" or \"Open a door\" work about 1 in 10 times, alone 1 in 5. Within 5 m, once a minute."),
    m(&[], "Ghost events need you in the ghost's room.", False, "The same floor and within 15 m is enough."),
    m(&[], "Three small EMF readings, so there is no EMF 5.", False, "Each touch is a 5 only 1 in 3 times. Three misses in a row happen 3 in 10 times."),
    m(&[], "You can ask the Spirit Box \"Who are you\".", False, "Who, name and gender questions never get an answer. Ask \"Where are you\"."),
    m(&[], "Below 3 degrees is Freezing.", False, "Every ghost's room can get down to 1. The thermometer shows up to 3 degrees too warm, so a 3 can be a real 0. Wait for a number below 1.0."),
    m(&[], "Only a minus counts as Freezing.", False, "Anything below 1.0 (33.8 F) is enough. Rooms without Freezing stop at 1, and the thermometer never shows less than the room has."),
    m(&[], "You see your breath, so it is Freezing.", False, "Breath shows from 5 degrees down. Every ghost's room can get there."),
    m(&[], "Walls block a crucifix.", False, "It only looks at the distance: 3, 4 or 5 m by tier."),
    m(&[], "Below 50% sanity it hunts right away.", False, "Each time it decides, it is only a 1 in 10 chance. 25 points lower it is 1 in 6."),
];

/// The lines about this ghost.
// ur friend with 800 hours is about to be very quiet
pub fn show(ui: &mut Ui, ghost: i32) {
    for x in ALL.iter().filter(|x| x.ghosts.contains(&ghost)) {
        line(ui, x);
    }
}

/// The answer in front, then the claim with the reason under it.
pub fn line(ui: &mut Ui, x: &Myth) {
    use eframe::egui::{vec2, Align2, FontId, Sense};
    let (word, c) = match x.answer {
        True => ("TRUE", Color32::from_rgb(90, 225, 120)),
        False => ("FALSE", Color32::from_rgb(235, 90, 80)),
        Partly => ("PARTLY", Color32::from_rgb(240, 185, 80)),
    };
    let r = ui.horizontal_top(|ui| {
        let (tag, _) = ui.allocate_exact_size(vec2(58.0, 20.0), Sense::hover());
        ui.painter().rect_filled(tag, 4.0, c.gamma_multiply(0.18));
        ui.painter().text(tag.center(), Align2::CENTER_CENTER, word, FontId::proportional(12.5), c);
        ui.vertical(|ui| {
            ui.label(RichText::new(x.claim).strong());
            ui.label(x.why);
        });
    }).response;
    crate::seek::glow(ui, x.claim, r.rect);
}

pub fn about(ghost: i32) -> bool {
    ALL.iter().any(|x| x.ghosts.contains(&ghost))
}
