//! What every item is for, in plain words. The numbers next to it in the store come from the game files.
use crate::clue;
use crate::game::Evidence;
use crate::photo::Key;
use crate::voice::Kind;

pub struct Info {
    /// Why you would take it.
    pub what: &'static str,
    /// What to do, step by step.
    pub how: &'static [&'static str],
    /// What each tier changes.
    pub tiers: [&'static str; 3],
}

const fn info(what: &'static str, how: &'static [&'static str], tiers: [&'static str; 3]) -> Info {
    Info { what, how, tiers }
}

// ikea manual for exorcists
pub fn about(name: &str) -> Option<Info> {
    Some(match name {
        "Crucifix" => info("Stops the ghost from starting a hunt. Your best protection.",
            &["Find the ghost's room.", "Put it on the floor in the middle of that room. It also works in your hand.", "When it burns, it just saved you.", "It does not stop a hunt that already started."],
            ["Works 1 time, up to 3 m.", "Works 2 times, up to 4 m.", "Works 2 times, up to 5 m. If it is unused it can also stop 1 cursed hunt, and that uses it up."]),
        "D.O.T.S. Projector" => info("Throws green dots. Some ghosts show up in them as a walking figure. That is an evidence.",
            &["Put it in the ghost's room.", "Turn the light off and watch, or watch with a camera from the van.", "You see a figure made of dots: mark D.O.T.S."],
            ["You hold it like a flashlight. It can also lie on furniture.", "Put it on the floor. It shines all around, but only about 2.4 m. Good for small rooms.", "Put it on a wall. It turns left and right and covers a big room. The best one."]),
        "Dowsing Rods" => info("Two metal rods that show you where the bone is.",
            &["Hold them and turn slowly.", "When the rods cross, the bone is in that direction.", "Walk that way and try again."],
            ["Rough direction. Stand still while you use it.", "Also hints if you are on the wrong floor.", "Exact direction, from further away, and it shows up or down."]),
        "EMF Reader" => info("Shows if the ghost just touched something. Level 5 is an evidence.",
            &["Turn it on and walk through the house. It reacts near things the ghost touched.", "Level 2, 3 or 4: the ghost was here. Good to find its room.", "Level 5: mark EMF 5."],
            ["A needle. You must read the number yourself, and the reach is short.", "5 lights and a beep. 5 lights on means EMF 5. Easy to read.", "A screen with number, distance and direction, for up to 3 spots at once."]),
        "Firelight" => info("A candle. Close to the light your sanity drops slower.",
            &["Light it with an igniter.", "Stay close to the flame in dark rooms.", "The ghost can blow it out. Then light it again."],
            ["One small candle. You must hold it, and it burns down fast.", "Three candles. You can put it down and stand next to it.", "A lantern. It burns the whole game and also works in rain."]),
        "Flashlight" => info("Light, so you can see where you go.",
            &["Turn it on when you go in.", "Turn it off in a hunt. The ghost notices it."],
            ["Weak and narrow.", "Much brighter.", "Bright and wide. Good for big rooms."]),
        "Ghost Writing Book" => info("Some ghosts draw in this book. That is an evidence.",
            &["Put it on the floor in the ghost's room, where it stands most.", "Do not hold it. The ghost only writes when it lies down.", "Come back later. Something drawn in it: mark Writing."],
            ["A notepad. The ghost ignores it often, so wait longer.", "The ghost writes in it more often.", "The ghost writes in it the most, and from further away."]),
        "Head Gear" => info("You wear it on your head, so it takes no slot in your hands.",
            &["Take it from the van. You wear it at once.", "Hold the special key to turn it on or off."],
            ["A camera. Your team sees what you see on the van's screen.", "A small light. Saves you the flashlight slot. The best one for most players.", "Night vision. You see in the dark, but it flickers when the ghost is near."]),
        "Igniter" => info("Fire. You need it for incense and Firelights.",
            &["Hold it in one slot and the incense or Firelight in another.", "Light it with the use key."],
            ["Matches. Only 10, then they are gone.", "A lighter. Lasts much longer.", "A better lighter. Lasts the whole game and gives more light."]),
        "Incense" => info("Smoke that blinds the ghost in a hunt. Before a hunt it stops new hunts for 90 seconds.",
            &["Bring an igniter too.", "In a hunt: light it when the ghost is close, then run and hide.", "Before a hunt: light it next to the ghost. No hunt for 90 seconds, so work fast."],
            ["Works up to 3 m.", "Burns longer, up to 4 m, and the ghost gets slower.", "Burns the longest, up to 5 m, and the ghost stops for a moment first."]),
        "Motion Sensor" => info("Lights up when something walks past it. It also sees the ghost when you cannot.",
            &["Put it in a doorway or hallway.", "Leave, and watch if it lights up.", "It lights up and no player was there: that was the ghost."],
            ["A thin laser line. Best across a doorway.", "Line or wide cone, your choice, and it beeps.", "Lies on the floor and sees all around it."]),
        "Parabolic Microphone" => info("Lets you hear far away sounds, even through walls. Good to find the ghost in big houses.",
            &["Turn it on and point it down a hallway.", "Turn slowly until you hear steps, doors or a voice.", "The ghost's room is that way.", "A Banshee sometimes screams in it. No other ghost does that."],
            ["You only hear it.", "A screen also shows how loud it is.", "A screen shows distance, and if it is a floor up or down."]),
        "Photo Camera" => info("Photos give you money. Some objectives need them too.",
            &["Take photos of the ghost, prints, dirty water, thrown things and used crucifixes.", "Different things pay more than the same thing again.", "In your journal you see if the photo counts."],
            ["Slow. You wait a while between photos.", "Faster, and each photo pays $1 more.", "Fastest, less trouble near the ghost, and each photo pays $2 more."]),
        "Salt" => info("The ghost steps in it when it walks past. That shows you where it goes. If it has Ultraviolet, its next steps glow under UV light.",
            &["Put it in the doorway of the ghost's room.", "Look at the steps with the UV light.", "A Wraith never steps in it. So steps mean: not a Wraith."],
            ["Small piles.", "Long lines, so it can fill a whole doorway.", "A calm ghost turns around at the line. In a hunt it gets slower when it steps in it."]),
        "Sanity Medication" => info("Gives you sanity back. Low sanity means the ghost hunts you, so this keeps you safe.",
            &["Sanity is how calm you are, from 100% to 0%. It drops in the dark and when the ghost scares you.", "Most ghosts can hunt when your team is at 50% or lower.", "Take one at about 60%. Do not wait until it is almost empty.", "It is used up after one time."],
            ["Works, but slowly.", "Fills your sanity faster. You can take several.", "Fills it the fastest, and you can sprint without getting tired while it works."]),
        "Sound Recorder" => info("Records ghost sounds for money. Some objectives need it.",
            &["Turn it on near the ghost's room.", "Follow it until it finds a sound, then hold use to record.", "Two different sounds pay more than the same one twice."],
            ["Short reach, about 5 m.", "Reach about 6.5 m, and each sound pays $1 more.", "Reach about 7.5 m, shows direction and distance, and each sound pays $2 more."]),
        "Sound Sensor" => info("A microphone you leave behind. In the van you see where it hears something.",
            &["Put it in a room or hallway far from the van.", "Go to the van and look at the map. A blinking spot is a sound.", "Good to find the ghost's room on big maps."],
            ["One size.", "Three sizes. You change them in the van.", "You turn its microphones: in front, to both sides, or all around."]),
        "Spirit Box" => info("A radio the ghost can talk through. An answer is an evidence.",
            &["Go in the ghost's room and turn all lights off there.", "Turn it on and stand close to the ghost.", "Ask \"Where are you\". Wait 2 seconds, then ask again.", "You hear a voice: mark Spirit Box.", "No answer after many tries? Send everyone else out. Some ghosts only talk to one person."],
            ["Works up to 3 m. 60% chance per question.", "Works up to 4 m. 70% chance per question, and the voice is clearer.", "Works up to 5 m. 80% chance per question, and less noise."]),
        "Thermometer" => info("Shows how cold a room is. The ghost makes its room cold.",
            &["Hold it in a room and wait for the number.", "A colder room than the others is probably the ghost's room.", "Below 1.0 (33.8 F) is an evidence: mark Freezing. No other ghost makes a room that cold."],
            ["Slow. You wait for the red line to stop. Shows up to 3 degrees too warm.", "Faster, with a number. Also up to 3 degrees too warm.", "The fastest, and only up to 2 degrees too warm."]),
        "Tripod" => info("A stand for the video camera, so it sees over furniture.",
            &["Put a video camera on it in the van. Then you carry both as one item.", "Put it where it sees the whole room.", "Watch it on the screen in the van."],
            ["The ghost knocks it over often.", "You can turn it from the van.", "Hard to knock over."]),
        "UV Light" => info("Makes hand prints and footprints glow. Prints are an evidence.",
            &["Shine it on doors, light switches and windows the ghost just touched.", "A green hand glows: mark Ultraviolet.", "Six fingers? Only an Obake does that.", "Be quick. Prints disappear after about 2 minutes, sooner on hard difficulties."],
            ["A glowstick. Weak, but it lights all around.", "A narrow light that reaches far.", "A wide, strong light. The fastest one."]),
        "Video Camera" => info("Shows Ghost Orbs, which you cannot see with your own eyes. An orb is an evidence.",
            &["Turn the room's lights off.", "Look through the camera with night vision on.", "A small white dot floats around: mark Ghost Orb.", "Or put it on a tripod and watch from the van."],
            ["Old and grainy, but it works.", "Sharper, with better night vision.", "The clearest picture."]),
        _ => return None,
    })
}

/// A plain meaning for the game's feature names.
pub fn explain(feature: &str) -> &'static str {
    let has = |w: &str| feature.contains(w);
    if has("Electronic") { "It flickers when the ghost is near. In a hunt the ghost notices it, so turn it off." }
    else if has("Placeable") { "You can put it down and it keeps working." }
    else if has("Handheld") { "Works while you hold it." }
    else if has("Consumable") { "Gone after you use it." }
    else if has("Interference") || has("Resistance") || has("resistance") { "How much the ghost disturbs it when it is near." }
    else if has("Range") { "How far it works, in metres." }
    else if has("Duration") { "How long it lasts." }
    else if has("Blinds") { "How long the ghost cannot see you in a hunt." }
    else if has("Slows") { "How long the ghost is slower." }
    else if has("Halts") { "How long the ghost stands still." }
    else if has("Sanity drain") { "How much less sanity you lose near it." }
    else if has("Waterproof") { "Also works in the rain." }
    else if has("Knockdown") { "How easily the ghost pushes it over." }
    else { "" }
}

/// Pictures from the game that show what to look for.
pub fn pictures(name: &str, tier: usize) -> Vec<(Key, &'static str)> {
    match name {
        "Video Camera" => vec![(Key::Photo("Orbs 1"), "a Ghost Orb"), (Key::Photo("Orbs 2"), "a Ghost Orb")],
        "EMF Reader" => clue::pictures(Evidence::Emf),
        "Spirit Box" => clue::pictures(Evidence::SpiritBox),
        "Thermometer" => vec![(Key::Photo("Freezing 1"), "Freezing"), (Key::Photo("Freezing 2"), "Freezing")],
        "UV Light" => clue::pictures(Evidence::Ultraviolet),
        "Salt" => vec![(Key::Print("Foot print 1"), "a step, only with Ultraviolet")],
        "D.O.T.S. Projector" => vec![
            (Key::Print(["DOTS 1 Cookie_NOMIPSTREAMING", "DOTS 2 Cookie_NOMIPSTREAMING", "DOTS 3 Cookie_NOMIPSTREAMING"][tier.min(2)]), "its light pattern"),
            (Key::Photo("Dots 1"), "D.O.T.S"), (Key::Photo("Dots 2"), "D.O.T.S")],
        "Ghost Writing Book" => (0..crate::art::BOOKS[tier.min(2)].1).map(|n| (Key::Book(tier.min(2), n), "a page it can draw")).collect(),
        _ => Vec::new(),
    }
}

/// The evidence an item finds.
pub fn finds(name: &str) -> Option<Evidence> {
    Some(match name {
        "EMF Reader" => Evidence::Emf,
        "Spirit Box" => Evidence::SpiritBox,
        "UV Light" => Evidence::Ultraviolet,
        "Video Camera" => Evidence::Orb,
        "Ghost Writing Book" => Evidence::Writing,
        "Thermometer" => Evidence::Freezing,
        "D.O.T.S. Projector" => Evidence::Dots,
        _ => return None,
    })
}

/// Ghosts that react to an item in their own way.
pub fn special(name: &str) -> &'static [(&'static str, &'static str)] {
    match name {
        "Salt" => &[("Wraith", "never steps in it"), ("Gallu", "gets angry, and does not step in it while angry")],
        "Incense" => &[("Spirit", "cannot hunt for 180 s, others 90 s"), ("Demon", "cannot hunt for only 60 s"), ("Moroi", "is blind for 7 s in a hunt, others 5 s"),
            ("Yurei", "stays in its room for 90 s"), ("Gallu", "gets angry")],
        "Crucifix" => &[("Demon", "the crucifix reaches 1.5 times as far"), ("Gallu", "gets angry. It reaches less far then, and further when the Gallu is tired")],
        "Parabolic Microphone" | "Sound Recorder" => &[("Banshee", "1 in 3 of its sounds is a scream"), ("Myling", "makes sounds more often"), ("Moroi", "curses who hears it")],
        "Spirit Box" => &[("Deogen", "heavy breathing, 1 in 3, when you are within 1 m"), ("Moroi", "curses who gets an answer")],
        "Firelight" | "Igniter" => &[("Onryo", "a flame within 4 m stops its hunt. The third one it blows out can start one")],
        "UV Light" => &[("Obake", "1 in 6 of its prints has six fingers, and 1 in 4 times it leaves none")],
        "D.O.T.S. Projector" => &[("Goryo", "only shows with nobody in its room, so film it")],
        "Video Camera" => &[("The Mimic", "always shows Ghost Orb too"), ("Goryo", "you only see its D.O.T.S through a camera")],
        "Thermometer" => &[("Hantu", "faster in cold rooms, slower in warm ones")],
        "EMF Reader" => &[("Wraith", "leaves a reading where it teleports to"), ("Phantom", "leaves a reading where it walks to a player"), ("The Twins", "touch two things at once")],
        "Ghost Writing Book" => &[("Shade", "never writes with someone in its room")],
        "Sanity Medication" => &[("Moroi", "a pill takes its curse away")],
        "Flashlight" | "Head Gear" => &[("Raiju", "it flickers from 15 m away, others 10 m. The Raiju is faster near it in a hunt")],
        _ => &[],
    }
}

/// Sounds that belong to an item.
pub fn sounds(name: &str, tier: usize) -> &'static [(Kind, &'static str)] {
    match (name, tier) {
        ("EMF Reader", 0) => &[(Kind::Emf(0, false), "Level 2 to 4"), (Kind::Emf(0, true), "Level 5")],
        ("EMF Reader", 1) => &[(Kind::Emf(1, true), "Its beep")],
        ("EMF Reader", _) => &[(Kind::Emf(2, false), "Normal beep"), (Kind::Emf(2, true), "Level 5")],
        ("Spirit Box", _) => &[(Kind::Where, "\"Where are you\""), (Kind::Age, "\"How old are you\""), (Kind::Mood, "\"What do you want\""), (Kind::DeogenBreath, "Only the Deogen")],
        ("Sound Sensor" | "Sound Recorder", _) => &[(Kind::Man, "Ghost, man"), (Kind::Woman, "Ghost, woman"), (Kind::BansheeScream, "Banshee"), (Kind::Event, "Ghost event"), (Kind::StepWood, "Step on wood"), (Kind::StepCarpet, "Step on carpet")],
        ("Parabolic Microphone", _) => &[(Kind::Man, "Ghost, man"), (Kind::Woman, "Ghost, woman"), (Kind::BansheeScream, "Only the Banshee")],
        _ => &[],
    }
}

/// Every item of the store.
pub const ALL: [&str; 22] = ["Crucifix", "D.O.T.S. Projector", "Dowsing Rods", "EMF Reader", "Firelight", "Flashlight", "Ghost Writing Book", "Head Gear", "Igniter", "Incense",
    "Motion Sensor", "Parabolic Microphone", "Photo Camera", "Salt", "Sanity Medication", "Sound Recorder", "Sound Sensor", "Spirit Box", "Thermometer", "Tripod", "UV Light", "Video Camera"];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_item_is_explained() {
        for i in ALL {
            let x = about(i).unwrap_or_else(|| panic!("{i}"));
            // What it finds or who reacts to it is only named for real ghosts.
            assert!(special(i).iter().all(|g| !g.0.is_empty() && !g.1.is_empty()));
            assert!(!x.what.is_empty() && !x.how.is_empty() && x.tiers.iter().all(|t| !t.is_empty()), "{i}");
        }
        assert!(about("Something new").is_none());
    }
}
