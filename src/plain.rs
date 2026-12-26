//! The ghosts in plain words, for players who do not know the numbers. Says the same as `rules`, only simpler.
use crate::game::Evidence;
use crate::rules::{self, id};

/// How to check for an evidence.
// explained like ur 5 and being chased
pub fn how(e: Evidence) -> &'static str {
    match e {
        Evidence::Emf => "Hold the EMF Reader near things the ghost just touched. It counts only if it shows 5.",
        Evidence::SpiritBox => "Go in the ghost's room, turn the lights off, turn on the Spirit Box and ask \"Where are you\". It counts if a voice answers.",
        Evidence::Ultraviolet => "Shine the UV light on doors, windows, light switches and lamps the ghost used. It counts if you see a glowing print.",
        Evidence::Orb => "Look at the ghost's room through a video camera with the lights off. It counts if you see a small white dot floating.",
        Evidence::Writing => "Put the writing book in the ghost's room and wait. It counts if the ghost draws in it.",
        Evidence::Freezing => "Hold the thermometer in the ghost's room and wait. It counts if it shows less than 1.0 degrees.",
        Evidence::Dots => "Put the D.O.T.S projector in the ghost's room. It counts if a green figure walks through the dots.",
    }
}

/// What a player can see or hear, easiest first.
pub fn spot(ghost: i32) -> &'static [&'static str] {
    match ghost {
        id::SPIRIT => &["Burn incense next to it. If no hunt comes for 3 minutes, it is likely a Spirit. Others wait only half as long."],
        id::WRAITH => &["Put salt on the floor where it walks. A Wraith never steps in it, so the pile stays as it is.", "It can suddenly show up next to a player."],
        id::PHANTOM => &["When it hunts, it stays invisible longer than other ghosts. You only see it for short moments."],
        id::POLTERGEIST => &["It can throw a whole pile of things at once.", "When it hunts, it keeps throwing everything it passes."],
        id::BANSHEE => &["Listen with the parabolic microphone or the sound recorder. Now and then a Banshee makes a special scream."],
        id::JINN => &["It never turns the breaker off. If the ghost turned the power off, it is not a Jinn.", "With the power on, it runs fast at players it sees far away."],
        id::MARE => &["It never turns a light on. If the ghost turned one on, it is not a Mare.", "It likes to turn lights off."],
        id::REVENANT => &["When it hunts, it walks very slowly while it searches. When it finds you it is suddenly very fast."],
        id::SHADE => &["It is shy. It does almost nothing while someone is in its room.", "Leave the room and things start to happen."],
        id::DEMON => &["It hunts early and often, even when everyone is still calm."],
        id::YUREI => &["Its power slams a door shut. Everyone within 7.5 m loses 15% sanity at that moment.", "When it touches a door, it opens or shuts it all the way. Others mostly leave it half open.", "In a hunt it can shut doors behind it. No other ghost does that.", "Burn incense next to it and it stays in its room for 90 seconds."],
        id::ONI => &["When it hunts, you see it more than other ghosts. It blinks fast.", "It is busier when people are near it."],
        id::YOKAI => &["It gets busier and hunts earlier when people talk in its room.", "When it hunts, it only hears you from very close.", "Play the music box. It sings along only when it is very close to it."],
        id::HANTU => &["It is fast in cold rooms and slow in warm rooms.", "With the power off, you can see its breath when it hunts.", "It never turns the breaker on."],
        id::GORYO => &["You only see it in the D.O.T.S when nobody is in the room. Put a video camera there and watch from the truck.", "Its D.O.T.S figure never leaves its own room."],
        id::MYLING => &["When it hunts, you hear it only when it is closer than 12 m, about two or three rooms. Other ghosts you hear from 20 m.", "It makes more strange sounds than others."],
        id::ONRYO => &["It blows out candles and lighters. After the third one it can hunt right away.", "A burning candle next to you stops its hunt once."],
        id::TWINS => &["Things happen in two places at almost the same time.", "Some hunts are a bit slow, others a bit fast."],
        id::RAIJU => &["When it hunts, it is fast near switched on electronics.", "Flashlights and gear flicker from 15 m away. With other ghosts from 10 m."],
        id::OBAKE => &["Look at its hand prints with the UV light. Some have six fingers. No other ghost does that.", "When it hunts, it can change its look for a moment."],
        id::MIMIC => &["It copies other ghosts, so its behaviour keeps changing.", "You always find Ghost Orb too, as a fourth evidence."],
        id::MOROI => &["It can curse you when you hear it on the Spirit Box, parabolic microphone or sound recorder. Then your sanity drops fast, even with the lights on. Pills take the curse away.", "The lower the sanity, the faster it is when it hunts."],
        id::DEOGEN => &["When it hunts, it always knows where you are. It is very fast from far away and very slow when it is near you.", "You see it more than a normal ghost: about half of the time. An Oni even more.", "Ask it something on the Spirit Box while you stand right next to it. Now and then it answers with heavy breathing."],
        id::THAYE => &["At the start it is very busy and fast. Over time it gets old, slow and calm."],
        id::GALLU => &["Salt, incense and crucifixes make it angry. Then it is faster and hunts earlier.", "While it is angry, it does not step in salt."],
        id::DAYAN => &["Stand still when it is near and it gets slow. Move and it gets fast."],
        id::OBAMBO => &["It changes between calm and angry every 2 minutes. When it is angry, it is faster and hunts earlier."],
        id::KORMOS => &["It hunts by sound. It gets faster when it hears someone it cannot see."],
        id::ASWANG => &["It gets fast very quickly when it sees you.", "When it catches someone in a hiding spot, the hunt ends."],
        id::DEILDEGAST => &["It starts very fast. It gets slower each time players touch a different item."],
        _ => &[],
    }
}

/// The one thing to remember about each, short enough for a table.
pub fn tell(ghost: i32) -> &'static str {
    match ghost {
        id::SPIRIT => "incense stops its hunts for 3 minutes",
        id::WRAITH => "never steps in salt",
        id::PHANTOM => "stays invisible longer when it hunts",
        id::POLTERGEIST => "throws a whole pile of items at once",
        id::BANSHEE => "special scream on the parabolic mic",
        id::JINN => "never turns the breaker off",
        id::MARE => "never turns a light on",
        id::REVENANT => "very slow, then very fast when it finds you",
        id::SHADE => "does nothing while you are in its room",
        id::DEMON => "can hunt at any sanity",
        id::YUREI => "slams a door shut and takes 15% sanity",
        id::ONI => "easy to see when it hunts",
        id::YOKAI => "hears you only from very close",
        id::HANTU => "visible breath, faster in cold rooms",
        id::GORYO => "D.O.T.S only when nobody is in the room",
        id::MYLING => "you hear its hunt from 12 m, others from 20 m",
        id::ONRYO => "blows out 3 candles, then hunts",
        id::TWINS => "a bit slow or a bit fast, changes per hunt",
        id::RAIJU => "fast near switched on electronics",
        id::OBAKE => "six finger prints, changes shape in hunts",
        id::MIMIC => "always has Ghost Orb as an extra",
        id::MOROI => "faster when your sanity is low",
        id::DEOGEN => "always finds you, but is slow up close",
        id::THAYE => "gets slower and calmer over time",
        id::GALLU => "salt and incense make it angry",
        id::DAYAN => "slow when you stand still",
        id::OBAMBO => "calm or angry, swaps every 2 minutes",
        id::KORMOS => "faster when it hears you",
        id::ASWANG => "hunt ends if it catches you hiding",
        id::DEILDEGAST => "slower for each item you touch",
        _ => "",
    }
}

/// Where its clue can fool you.
// the "well actually" department
pub fn careful(ghost: i32) -> Option<&'static str> {
    Some(match ghost {
        id::OBAKE => "Six fingers is luck, not a sure thing. Only 1 in 6 of its prints has them, the other 5 look normal. Sometimes it leaves no print at all. So normal prints do not rule it out: check many of them.",
        id::BANSHEE => "The scream is luck. Only 1 in 3 of its whispers is the scream, the others sound like any ghost. No scream yet does not rule it out.",
        id::DEOGEN => "The breathing is luck. You must be within 1 m of the ghost when you ask, and even then it is only 1 in 3.",
        id::WRAITH => "No glowing steps does not mean Wraith. Only ghosts with Ultraviolet leave those. Look at the salt pile: stepped flat or not. An angry Gallu does not step in it either.",
        id::GALLU => "Only while it is angry. When calm it steps in salt like any ghost, and a Wraith never does.",
        id::GORYO => "You see nothing while someone is in its room. Leave a camera on the D.O.T.S and watch from outside.",
        id::HANTU => "The breath only shows in a hunt while the breaker is off.",
        id::JINN => "The breaker being on proves nothing. Only a ghost that turns it off itself rules out the Jinn.",
        id::MARE => "A ghost that turns lights off proves nothing, they all do. Only one that turns a light on rules out the Mare.",
        id::MIMIC => "It copies other ghosts, their clues too. Any ghost with Ghost Orb as a fourth evidence is The Mimic.",
        id::YUREI => "A click or a slam alone proves nothing. Every door clicks when it falls shut, and other ghosts can slam one too when nobody stands next to it. Look at your sanity: it must drop by 15% at the same moment.",
        id::DEMON => "The very early hunt is luck. A game without one does not rule it out.",
        _ => return None,
    })
}

/// How to tell it is this one when the difficulty shows no evidence: what to do, and what it must do then.
// 0 evidence players scare me more than the ghosts
pub fn zero(ghost: i32) -> &'static [&'static str] {
    match ghost {
        id::SPIRIT => &["Burn incense next to it and press F3. No hunt for a full 3 minutes, even at low sanity: likely a Spirit.", "A hunt before the 3 minutes are over: not a Spirit."],
        id::WRAITH => &["Put salt in the doorway of its room. The ghost walks through and the pile stays as it is: likely a Wraith. Only an angry Gallu does that too.", "The pile is stepped flat: not a Wraith."],
        id::PHANTOM => &["Watch it blink in a hunt. It is gone for 1 to 2 seconds each time: Phantom. Others come back in less than a second."],
        id::POLTERGEIST => &["Put many small items on one pile in its room. They all fly at once: Poltergeist.", "In a hunt it throws something about every half second."],
        id::BANSHEE => &["Point the parabolic microphone or sound recorder at it for a while. A special scream: Banshee.", "In a team, all its hunts go after the same player."],
        id::JINN => &["Leave the breaker on. The ghost turns it off itself: not a Jinn.", "In a hunt, let it see you from far away with the breaker on. It runs very fast until it is close: Jinn."],
        id::MARE => &["Turn all lights off in its room and wait. It turns one on: not a Mare.", "First hunt above 60% team sanity: not a Mare."],
        id::REVENANT => &["Listen to its steps in a hunt. Very slow while it searches, very fast once it found someone: Revenant."],
        id::SHADE => &["Stay in its room. A ghost event happens with you in there: not a Shade.", "First hunt above 35% team sanity: not a Shade."],
        id::DEMON => &["A hunt above 80% team sanity, without a cursed item and without blown out candles: almost surely a Demon.", "Burn incense next to it and press F3. A hunt between 60 and 90 seconds later: Demon."],
        id::YUREI => &["Open all doors in its room halfway and stay near them. One slams shut and your sanity drops by 15% at once: Yurei.", "In a hunt, a door shuts all the way and nobody touched it: Yurei."],
        id::ONI => &["Watch it blink in a hunt. You see it nearly all the time: likely an Oni. A Deogen shows about half of the time, and gets very slow up close."],
        id::YOKAI => &["In a hunt, hide a few steps away and talk. It walks past as if it hears nothing: Yokai.", "It hunts early, up to 80% team sanity, but only when people talk in its room."],
        id::HANTU => &["Turn the breaker off and watch a hunt. You see its breath: Hantu.", "Its steps are faster in cold rooms than in warm ones.", "The ghost turns the breaker on: not a Hantu."],
        id::GORYO => &["There is no sure test. It stays close to its room and never walks far. Rule out the others first."],
        id::MYLING => &["Leave a flashlight on, on the floor near its room, and stand 15 m away in a hunt. The light flickers, so the ghost is there, but you hear no steps: Myling. Any other ghost you would hear up to 20 m away."],
        id::ONRYO => &["Light candles in its room. It hunts right after it blew out the third one: Onryo.", "It hunts next to a burning flame without blowing it out: not an Onryo."],
        id::TWINS => &["Tap its steps with F4 in more than one hunt. Sometimes a bit slow, sometimes a bit fast, never in between: The Twins."],
        id::RAIJU => &["Put switched on gear on the floor and lead it past in a hunt. It gets fast there and slow again after: Raiju."],
        id::OBAKE => &["Watch it closely in every hunt. It turns into another model for a moment: Obake."],
        id::MIMIC => &["Look for Ghost Orb first. The Mimic shows it even with 0 evidence, and no other ghost does.", "It acts like one ghost in a hunt and like another in the next one."],
        id::MOROI => &["Burn incense on it in a hunt and count. It walks blind for 7 seconds: Moroi. Others only 5.", "Its steps get faster in each hunt as sanity goes down."],
        id::DEOGEN => &["In a hunt, wait for it in the open with room to walk around. It runs to you and gets very slow when it is close: Deogen."],
        id::THAYE => &["Tap its steps with F4 in each hunt. Fast at first, slower every time: Thaye.", "It is very busy at the start and nearly silent later."],
        id::GALLU => &["Let it walk through salt, then watch the next hunt. It is faster than before: Gallu."],
        id::DAYAN => &["In a hunt, stand still behind something when it is close. It slows down, and gets fast when you move: Dayan."],
        id::OBAMBO => &["Tap its steps with F4 in a few hunts, some minutes apart. It switches between a bit slow and a bit fast: Obambo."],
        id::KORMOS => &["In a hunt, run where it can hear but not see you. It gets faster: Kormos."],
        id::ASWANG => &["Tap its steps with F4 while it does not see you. A bit slower than normal in every hunt: likely an Aswang.", "It catches someone in a hiding spot and the hunt ends there: Aswang."],
        id::DEILDEGAST => &["Tap its steps with F4 in the first hunt, then touch many different items. Much slower in the next one: Deildegast."],
        _ => &[],
    }
}

/// How to stay alive with it.
// step 1: dont play phasmophobia
pub fn safe(ghost: i32) -> &'static str {
    match ghost {
        id::SPIRIT => "Bring incense. It works twice as long on this one.",
        id::BANSHEE => "It hunts one player only. That player should stay calm and close to a hiding spot.",
        id::JINN => "Do not stand close to it while the power is on, it takes sanity. Turning the breaker off helps.",
        id::MARE => "Keep the lights on in its room. Then it hunts later.",
        id::REVENANT => "Hide before it sees you. You cannot outrun it.",
        id::SHADE => "One of the safest ghosts. It hunts late.",
        id::DEMON => "Be ready to hide at any time. Put a crucifix down early, it reaches further with this one.",
        id::YOKAI => "Do not talk in its room.",
        id::HANTU => "Keep the breaker on, so rooms stay warm. The warmer the room, the slower it is.",
        id::MYLING => "Hide early. When you hear its steps, it is already close.",
        id::ONRYO => "Keep a candle burning next to you, and light it again when it goes out.",
        id::RAIJU => "Turn off your electronics when it hunts.",
        id::MOROI => "Keep your sanity up with pills.",
        id::DEOGEN => "Do not hide, it finds you. Walk in circles in an open space. Up close it is slower than you.",
        id::THAYE => "Dangerous at the start, harmless later. Stay near it so it gets old faster.",
        id::GALLU => "Use as little salt and incense as you can.",
        id::DAYAN => "Do not run when it is close. Stand still or hide.",
        id::KORMOS => "Do not run. Crouch, it hears that the least.",
        id::ASWANG => "Break its line of sight fast, and do not count on a hiding spot.",
        id::DEILDEGAST => "Touch and pick up as many different things as you can. After a hunt it is fast again.",
        _ => "Know your nearest hiding spot. When it hunts, hide and turn off your light and electronics.",
    }
}

/// How fast it is when it hunts.
pub fn speed(ghost: i32) -> &'static str {
    let s = rules::speed(ghost);
    match (s.min < 1.6, s.max > 1.8) {
        (true, true) => "Its speed changes: sometimes slow, sometimes fast.",
        (true, false) => "A bit slower than most ghosts.",
        (false, true) => "Normal speed, but it can get very fast.",
        _ => "Normal speed, like most ghosts.",
    }
}

/// When it can start to hunt.
pub fn danger(ghost: i32) -> String {
    let h = rules::hunt(ghost);
    match ghost {
        id::DEMON => "It can hunt at any time, even when everyone is calm.".into(),
        id::BANSHEE => "It can hunt when the player it has chosen is below 50% sanity.".into(),
        id::MIMIC => "It copies this too, so be careful from the start.".into(),
        _ if h.max > 50 => format!("Careful, it can hunt early: from {}% team sanity. Most ghosts wait until 50%.", h.max),
        _ if h.max < 50 => format!("It waits longer than most: it hunts below {}% team sanity.", h.max),
        _ => "It can hunt when the team's sanity is below 50%, like most ghosts.".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_ghost_is_described() {
        assert!((0..=30).filter(|i| *i != 24).all(|i| !spot(i).is_empty() && !zero(i).is_empty() && (1..46).contains(&tell(i).len())));
    }

    #[test]
    fn words_for_numbers() {
        assert!(careful(id::OBAKE).unwrap().contains("1 in 6"));
        assert!(speed(id::SPIRIT).starts_with("Normal speed, like"));
        assert!(speed(id::REVENANT).contains("sometimes fast"));
        assert!(speed(id::ASWANG).contains("slower"));
        assert!(danger(id::SHADE).contains("35%") && danger(id::YOKAI).contains("80%") && danger(id::SPIRIT).contains("50%"));
    }
}
