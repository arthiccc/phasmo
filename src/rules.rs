//! Rules compiled into the game's code instead of stored as data.
//! Read from GameAssembly.dll of the version below. They need checking again after a game update.
use crate::game::{Difficulty, Evidence, Ghost, Level};

pub const VERSION: &str = "0.21.1.0";

/// Ghost ids in the game's own enum.
pub mod id {
    pub const SPIRIT: i32 = 0; // the default ghost. the sims 1 of ghosts
    pub const WRAITH: i32 = 1; // scared of salt. grown dead man btw
    pub const PHANTOM: i32 = 2; // now u see me. no u dont
    pub const POLTERGEIST: i32 = 3; // me looking for my keys
    pub const BANSHEE: i32 = 4; // picks one friend and makes it everybodys problem
    pub const JINN: i32 = 5; // pays the electricity bill, will NOT turn it off
    pub const MARE: i32 = 6; // your dad when u leave the lights on
    pub const REVENANT: i32 = 7; // walks like monday, runs like the last bus
    pub const SHADE: i32 = 8; // introvert. leave them alone
    pub const DEMON: i32 = 9; // woke up and chose violence at 100% sanity
    pub const YUREI: i32 = 10; // SLAMS DOOR. thats it thats the ghost
    pub const ONI: i32 = 11; // main character syndrome
    pub const YOKAI: i32 = 12; // hates ur discord calls
    pub const HANTU: i32 = 13; // lives in the freezer section of indomaret
    pub const GORYO: i32 = 14; // only does it on camera. influencer
    pub const MYLING: i32 = 15; // wears socks during hunts
    pub const ONRYO: i32 = 16; // happy birthday to u (blows out 3 candles) (kills u)
    pub const TWINS: i32 = 17; // two for the price of ur one life
    pub const RAIJU: i32 = 18; // powered by ur flashlight
    pub const OBAKE: i32 = 19; // six fingers. made by an ai image generator
    pub const MIMIC: i32 = 20; // copies everyones homework and still gets orbs wrong
    pub const MOROI: i32 = 21; // mf cursed me for asking a question
    pub const DEOGEN: i32 = 22; // knows where u live, too tired to do anything about it
    pub const THAYE: i32 = 23; // aging in real time like me debugging this
    pub const GALLU: i32 = 25; // gets mad at SEASONING
    pub const DAYAN: i32 = 26; // red light green light
    pub const OBAMBO: i32 = 27; // mood swings on a 2 minute timer
    pub const KORMOS: i32 = 28; // heard u breathe in another postcode
    pub const ASWANG: i32 = 29; // u hid? cute
    pub const DEILDEGAST: i32 = 30; // dont touch my stuff. ok touch my stuff
}

/// Speed of a normal ghost in m/s.
// 1.7 m/s. faster than me on the way to a 9am class
pub const BASE_SPEED: f32 = 1.7;
/// Speed gained while chasing a player in sight: +5% of base per second, up to x1.65.
pub const SIGHT_MAX: f32 = 1.65;
// the devs looked at a killer ghost and said "what if +15%"
pub const BLOOD_MOON: f32 = 1.15;
/// Added to a hunt started by a cursed item. Those also skip the grace period.
pub const CURSED_EXTRA: f32 = 20.0;

pub struct Speed {
    pub min: f32,
    pub max: f32,
    /// Whether it also speeds up while it sees a player.
    pub sight: bool,
    pub note: &'static str,
}

/// The game waits 1 / speed seconds between two steps of the ghost, less 0.05 to 0.1 s by chance. On average that is 0.075,
/// and a step can only sound on the next picture, which gives a few thousandths back.
const EARLY: f32 = 0.07;
/// Seconds between a player's own steps, walking and sprinting.
pub const OWN_STEPS: [f32; 2] = [0.55, 0.4];

/// Speed in m/s of a ghost that takes so many steps a minute.
// no wiki. no stopwatch. it was in the game the whole time
pub fn speed_of_steps(per_minute: f32) -> f32 {
    1.0 / (60.0 / per_minute + EARLY)
}
/// Steps a minute of a ghost at so many m/s.
pub fn steps_of_speed(speed: f32) -> f32 {
    60.0 / (1.0 / speed - EARLY)
}

pub fn speed(ghost: i32) -> Speed {
    let s = |min, max, sight, note| Speed { min, max, sight, note };
    match ghost {
        id::JINN => s(1.7, 2.5, true, "2.5 when chasing someone over 3 m away with the breaker on"),
        id::REVENANT => s(1.0, 3.0, false, "1.0 while searching, 3.0 when it has found someone"),
        id::HANTU => s(1.4, 2.7, false, "by room temperature: 1.4 at 15C or more, 1.75 at 12, 2.1 at 9, 2.3 at 6, 2.4 at 3, 2.5 above 0, 2.7 at 0 or less"),
        id::TWINS => s(1.5, 1.9, true, "either 1.5 or 1.9 for the whole hunt"),
        id::RAIJU => s(1.7, 2.5, true, "2.5 near active electronics"),
        id::MOROI => s(1.5, 2.25, true, "by average sanity: 1.5 at 45% or more, rising in steps to 2.25 below 5%"),
        id::DEOGEN => s(0.4, 3.0, false, "3.0 far from its target, down to 0.4 up close"),
        id::THAYE => s(1.0, 2.75, false, "2.75 when young, 0.175 slower each time it ages"),
        id::GALLU => s(1.36, 1.955, true, "1.955 enraged, 1.7 normal, 1.36 weakened"),
        id::DAYAN => s(1.2, 2.25, true, "within 10 m of a player: 2.25 if they move, 1.2 if they stand still. 1.7 otherwise"),
        id::OBAMBO => s(1.445, 1.955, true, "1.955 aggressive, 1.445 calm"),
        id::KORMOS => s(1.7, 2.21, true, "2.21 when it hears someone it cannot see"),
        id::ASWANG => s(1.53, 1.53, true, "gains speed in sight 1.5 times as fast as others"),
        id::DEILDEGAST => s(0.4, 3.0, false, "3.0, minus 0.1 for each different item players touched"),
        id::MIMIC => s(0.4, 3.0, true, "copies other ghosts"),
        _ => s(BASE_SPEED, BASE_SPEED, true, ""),
    }
}

pub struct Hunt {
    /// Highest average sanity at which it can start a normal hunt.
    pub max: i32,
    pub min: i32,
    /// Whether average sanity alone cannot rule it out.
    pub unsure: bool,
    pub note: &'static str,
}

pub fn hunt(ghost: i32) -> Hunt {
    let h = |min, max, note| Hunt { min, max, unsure: false, note };
    let u = |min, max, note| Hunt { min, max, unsure: true, note };
    match ghost {
        id::BANSHEE => u(50, 50, "uses its target's own sanity, not the average"),
        id::MARE => h(40, 60, "60 with the lights off in its room, 40 with one on"),
        id::SHADE => h(35, 35, ""),
        id::DEMON => u(70, 70, "its ability can also start a hunt at any sanity"),
        id::YOKAI => h(50, 80, "80 when players talk in its room"),
        id::ONRYO => u(40, 60, "60, or 40 near a flame. Every third flame blown out can start a hunt at any sanity"),
        id::RAIJU => h(50, 65, "65 near active electronics"),
        id::MIMIC => u(10, 80, "copies other ghosts"),
        id::DEOGEN => h(40, 40, ""),
        id::THAYE => h(15, 75, "75 when young, 6 lower each time it ages"),
        id::GALLU => h(40, 60, "60 enraged, 50 normal, 40 weakened"),
        id::DAYAN => h(45, 65, "within 10 m of a player: 65 if they move, 45 if they stand still. 50 otherwise"),
        id::OBAMBO => h(10, 65, "65 aggressive, 10 calm"),
        id::KORMOS => h(50, 70, "70 when someone sprints in its room"),
        _ => h(50, 50, ""),
    }
}

/// What sets the ghost apart, most telling first. Speed and hunt sanity have their own notes.
// every line here cost a tiny piece of my soul and a lot of disassembly
pub fn abilities(ghost: i32) -> &'static [&'static str] {
    match ghost {
        id::SPIRIT => &["Smudging stops its hunts for 180 s instead of 90 s"],
        id::WRAITH => &["Never steps in salt", "Teleports to within 3 m of a random player and leaves an EMF reading"],
        id::PHANTOM => &[
            "Blinks once every 1.1 to 2 s in hunts (others 0.3 to 1 s): seen 12% of the time",
            "Looking at it drains an extra 0.5% sanity per second",
            "Can walk to a random player and leave an EMF reading",
        ],
        id::POLTERGEIST => &["Throws every item near it at once", "Throws an item every 0.5 s in hunts, others only half the time"],
        id::BANSHEE => &["Hunts one chosen player", "1 in 3 of its whispers is a special scream, heard on a parabolic or sound recorder"],
        id::JINN => &["Takes 25% sanity from players within 3 m or in its room, only while the breaker is on", "Never turns the breaker off itself"],
        id::MARE => &["Never turns a light on", "Prefers turning lights off"],
        id::REVENANT => &["Very slow until it finds someone, then the fastest steady chaser"],
        id::SHADE => &[
            "Does no abilities or ghost events while a player is in its room",
            "Fewer ghost events at high sanity: none at 100%, normal from 50%",
        ],
        id::DEMON => &["Can start a hunt at any sanity", "Crucifix range is 1.5 times larger", "Smudging stops its hunts for only 60 s", "Only 20 s between hunts"],
        id::YUREI => &["Its power slams a door shut and takes 15% sanity from players within 7.5 m", "Moves doors all the way, and is the only one that does so in hunts", "Incense stops it from wandering for 90 s"],
        id::ONI => &["Blinks every 0.3 to 0.6 s in hunts for 0.24 to 0.5 s: seen 77% of the time (normal 31%)", "Being hit by its ghost event costs 20% sanity instead of 10%", "More active with players near it"],
        id::YOKAI => &["In hunts it only notices voices and electronics within 2.5 m (others 7.5 m)", "Talking in its room makes it more active", "Only sings along with the music box within 2.5 m (others 5 m), which starts a hunt at 0.5 m (others 1 m)"],
        id::HANTU => &["Visible breath in hunts while the breaker is off", "Never turns the breaker on"],
        id::GORYO => &["D.O.T.S only shows when nobody is in its room", "Its D.O.T.S stays inside its favourite room"],
        id::MYLING => &["Its hunt sounds carry 12 m instead of 20 m (its steps 8 m less far than others)", "Makes paranormal sounds more often"],
        id::ONRYO => &["A flame within 4 m is blown out instead of starting a hunt", "Every third flame it blows out can start a hunt", "Never relights a fire by itself"],
        id::TWINS => &["Interacts in two places at once", "The faster twin can start its hunt from the far spot"],
        id::RAIJU => &["Disrupts electronics from 15 m instead of 10 m"],
        id::OBAKE => &["1 in 6 of its fingerprints has six fingers", "Leaves no fingerprint 25% of the time", "Its ability makes all fingerprints fade twice as fast", "Changes shape for a moment in hunts"],
        id::MIMIC => &["Always shows ghost orbs as extra evidence", "Copies another ghost, abilities included, and switches every 30 to 120 s"],
        id::MOROI => &["Curses players who hear it on the Spirit Box, parabolic microphone or sound recorder: sanity drains twice as fast, even in the light", "Smudging it in a hunt blinds it for 7 s instead of 5 s"],
        id::DEOGEN => &["Always knows where players are, so hiding fails", "Blinks every 0.3 to 0.6 s in hunts for 0.21 to 0.3 s: seen 55% of the time (normal 31%)", "When asked something from within 1 m, 1 in 3 chance of a breathing sound on the Spirit Box that no other ghost makes"],
        id::THAYE => &["Gets slower, calmer and hunts later as it ages, up to 10 times", "Tries to age every 1 to 2 minutes, and again after 30 s if nobody is near"],
        id::GALLU => &["Salt, smudges and crucifixes enrage it", "Does not step in salt while enraged", "Crucifix range is smaller when enraged, larger when weakened"],
        id::DAYAN => &["Reacts to players moving within 10 m: moving speeds it up, standing still slows it down"],
        id::OBAMBO => &["Starts calm, turns aggressive after 1 minute, then swaps every 2 minutes", "Hunts that start while aggressive are 20% shorter"],
        id::KORMOS => &["Hunts by hearing: 10 m crouched, 15 m walking, 30 m sprinting"],
        id::ASWANG => &["Its hunt ends if it catches a player in a hiding spot", "Its next hunt heads for that player first"],
        id::DEILDEGAST => &["Slows down for each different item players touch", "Resets to full speed after a hunt"],
        _ => &[],
    }
}

/// Seconds without hunts after smudging.
pub fn smudge(ghost: i32) -> f32 {
    match ghost {
        id::SPIRIT => 180.0,
        id::DEMON => 60.0,
        _ => 90.0,
    }
}

/// Seconds between hunts.
pub fn cooldown(ghost: i32) -> f32 {
    if ghost == id::DEMON { 20.0 } else { 25.0 }
}

/// Seconds a hunt lasts after the grace period.
pub fn hunt_length(map_size: i32, level: Level) -> f32 {
    let row = match map_size {
        0 => [15.0, 20.0, 30.0],
        1 => [30.0, 40.0, 50.0],
        _ => [40.0, 50.0, 60.0],
    };
    row[level as usize - 1]
}

/// The evidence that is never removed on difficulties that hide some.
// the ghosts that cant shut up even on insanity
pub fn guaranteed(ghost: i32) -> Option<Evidence> {
    match ghost {
        id::GORYO => Some(Evidence::Dots),
        id::OBAKE => Some(Evidence::Ultraviolet),
        id::HANTU => Some(Evidence::Freezing),
        id::DEOGEN | id::MOROI => Some(Evidence::SpiritBox),
        _ => None,
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Mark {
    #[default]
    Unknown,
    Found,
    RuledOut,
}

/// Whether the marks still allow this ghost when the difficulty shows `shown` evidence.
pub fn possible(ghost: &Ghost, marks: &[Mark; 7], shown: usize) -> bool {
    let mark = |e: Evidence| marks[e as usize - 1];
    let mimic = ghost.id == id::MIMIC;
    // The Mimic always has orbs on top of its real evidence, on every difficulty.
    let extra = |e| mimic && e == Evidence::Orb;
    if mimic && mark(Evidence::Orb) == Mark::RuledOut {
        return false;
    }
    if Evidence::ALL.into_iter().any(|e| mark(e) == Mark::Found && !ghost.evidence.contains(&e) && !extra(e)) {
        return false;
    }
    let kept = guaranteed(ghost.id).filter(|_| shown > 0);
    let needed = ghost.evidence.iter().filter(|e| mark(**e) == Mark::Found || kept == Some(**e)).count();
    let open = ghost.evidence.iter().filter(|e| mark(**e) != Mark::RuledOut).count();
    needed <= shown && shown <= open && !kept.is_some_and(|e| mark(e) == Mark::RuledOut)
}

/// Sanity lost per second in the dark, after the setup phase. Playing alone halves it.
pub fn drain(map_size: i32, d: &Difficulty, blood_moon: bool, solo: bool) -> f32 {
    let base = match map_size {
        0 => 0.12,
        1 => 0.08,
        _ => 0.05,
    };
    base * (d.drain + if blood_moon { 1.0 } else { 0.0 }) * if solo { 0.5 } else { 1.0 }
}

/// Multiplier on every ghost speed.
pub fn speed_factor(d: &Difficulty, blood_moon: bool) -> f32 {
    d.ghost_speed * if blood_moon { BLOOD_MOON } else { 1.0 }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Evidence::*;

    fn ghost(id: i32, evidence: [Evidence; 3]) -> Ghost {
        Ghost { id, name: String::new(), evidence, text: String::new() }
    }
    fn marks(found: &[Evidence], out: &[Evidence]) -> [Mark; 7] {
        let mut m = [Mark::Unknown; 7];
        found.iter().for_each(|e| m[*e as usize - 1] = Mark::Found);
        out.iter().for_each(|e| m[*e as usize - 1] = Mark::RuledOut);
        m
    }

    #[test]
    fn dark_drain() {
        let d = Difficulty {
            name: String::new(), pill: 30, start_sanity: 100, drain: 2.0, player_speed: 1.0, evidence: 3,
            hunt_length: Level::Low, grace: 3, ghost_speed: 1.0, setup: 0,
        };
        assert!((50.0 / drain(0, &d, false, false) - 208.3).abs() < 0.1);
        assert!((50.0 / drain(0, &d, false, true) - 416.7).abs() < 0.1);
        assert!((drain(2, &d, true, false) - 0.15).abs() < 1e-6);
    }

    #[test]
    fn every_ghost_has_an_ability() {
        assert!((0..=30).filter(|i| *i != 24).all(|i| !abilities(i).is_empty()));
    }

    #[test]
    fn full_evidence() {
        let spirit = ghost(id::SPIRIT, [Emf, SpiritBox, Writing]);
        assert!(possible(&spirit, &marks(&[Emf, Writing], &[Orb]), 3));
        assert!(!possible(&spirit, &marks(&[Orb], &[]), 3));
        assert!(!possible(&spirit, &marks(&[], &[Emf]), 3));
    }

    #[test]
    fn hidden_evidence() {
        let spirit = ghost(id::SPIRIT, [Emf, SpiritBox, Writing]);
        assert!(possible(&spirit, &marks(&[], &[Emf]), 2));
        assert!(!possible(&spirit, &marks(&[], &[Emf, SpiritBox]), 2));
        assert!(possible(&spirit, &marks(&[], &[]), 0));
        assert!(!possible(&spirit, &marks(&[Emf], &[]), 0));
    }

    #[test]
    fn guaranteed_evidence() {
        let goryo = ghost(id::GORYO, [Emf, Ultraviolet, Dots]);
        assert!(!possible(&goryo, &marks(&[], &[Dots]), 2));
        assert!(!possible(&goryo, &marks(&[Emf, Ultraviolet], &[]), 2));
        assert!(!possible(&goryo, &marks(&[Emf], &[]), 1));
        assert!(possible(&goryo, &marks(&[Emf, Dots], &[]), 2));
        assert!(possible(&goryo, &marks(&[], &[Dots]), 0));
    }

    #[test]
    // this test exists because of ONE ghost. u know who u are
    fn mimic_orbs() {
        let mimic = ghost(id::MIMIC, [SpiritBox, Ultraviolet, Freezing]);
        assert!(possible(&mimic, &marks(&[SpiritBox, Ultraviolet, Freezing, Orb], &[]), 3));
        assert!(possible(&mimic, &marks(&[Orb], &[]), 0));
        assert!(!possible(&mimic, &marks(&[], &[Orb]), 1));
    }
}
