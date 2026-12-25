//! What kind of question each phrase is. Wordings of one kind get the same answer from the ghost, so one of them is enough.
//! The kinds, answers and sanity costs come from the game's code (0.21.1.0), where every kind is one list with one answer.
use crate::game::Phrase;

pub struct Kind {
    /// Same numbers as `Phrase::group`.
    pub group: usize,
    pub name: &'static str,
    pub gives: &'static str,
    /// Sanity it takes.
    pub cost: Option<u8>,
    /// The wording the game's own recogniser understood best, tried with 16 computer voices.
    pub best: &'static str,
    /// Names in the game's table, without the number at the end.
    keys: &'static [&'static str],
}

/// The game sees no difference between the phrases of a kind, except where `best` is empty.
const fn kind(group: usize, name: &'static str, gives: &'static str, cost: Option<u8>, best: &'static str, keys: &'static [&'static str]) -> Kind {
    Kind { group, name, gives, cost, best, keys }
}

/// The ones worth asking come first.
pub const KINDS: &[Kind] = &[
    kind(0, "Doors", "Works about 1 in 10 times, alone 1 in 5. Within 5 m, then wait 60 s", None, "", &["Phrase_2", "Phrase_8"]),
    kind(0, "Lights and things", "Works about 1 in 10 times, alone 1 in 5. Within 5 m, then wait 60 s", None, "", &["Phrase_5", "Phrase_6", "Phrase_7"]),
    kind(0, "Presence", "A sound, a touch or a ghost event. About 1 in 10, alone 1 in 5. Within 5 m, then wait 60 s", None, "", &["Phrase_1", "Phrase_3", "Phrase_4"]),
    kind(1, "Where", "Tells if the ghost is closer than 2 m", None, "Where are you", &[
        "Q_Where are you", "Q_Are you close", "Q_Can you show yourself", "Q_Give us a sign", "Q_Let us know you are here", "Q_Show yourself", "Q_Can you talk",
        "Q_Speak to us", "Q_Are you here", "Q_Are you with us", "Q_Anybody with us", "Q_Is anyone here", "Q_Anybody in the room", "Q_Anybody here",
        "Q_Is there a spirit here", "Q_Is there a Ghost here", "Q_What is your location"]),
    kind(1, "Age", "Old or young. Old starts at 30", None, "How old are you", &[
        "Q_How old are you", "Q_How young are you", "Q_What is your age", "Q_When were you born", "Q_Are you a child", "Q_Are you old", "Q_Are you young"]),
    kind(1, "Mood", "A random line that tells nothing more", None, "Can we help", &[
        "Q_What do you want", "Q_Why are you here", "Q_Do you want to hurt us", "Q_Are you angry", "Q_Do you want us here", "Q_Shall we leave", "Q_Should we leave",
        "Q_Do you want us to leave", "Q_What should we do", "Q_Can we help", "Q_Are you friendly", "Q_What are you"]),
    kind(1, "Who, name, gender", SKIP, None, "Who are you", &[
        "Q_Are you a girl", "Q_Are you a boy", "Q_Are you male", "Q_Are you female", "Q_Who are you", "Q_Who is this", "Q_Who are we talking to",
        "Q_Who am I talking to", "Q_Hello", "Q_What is your name", "Q_Can you give me your name", "Q_What is your gender", "Q_What gender",
        "Q_Are you male or female", "Q_Are you a man", "Q_Are you a woman"]),
    kind(2, "Where", "Spells the ghost's room", Some(50), "Where are you", &["Ouija_Location"]),
    kind(2, "Bone", "Spells the room of the bone", Some(20), "Where is your body", &["Ouija_Bone"]),
    kind(2, "Near", "Yes if the ghost is within 4 m of the board", Some(20), "Are you here", &["Ouija_Close"]),
    kind(2, "Talks to groups", "No means it only answers someone who is alone", Some(20), "Do you like groups", &["Ouija_Everyone"]),
    kind(2, "How many here", "Players in the board's room, plus 1 if it is the ghost's room", Some(20), "Are we alone", &["Ouija_RoomAmount"]),
    kind(2, "Sanity", "Healthy over 80, good over 60, average over 40, bad over 20, then awful", Some(5), "What is my sanity", &["Ouija_SanitySpecificLevel"]),
    kind(2, "How crazy", "Not very over 50, very over 20, then insane. Sanity costs the same and tells more", Some(5), "How crazy am I", &["Ouija_SanityLevel"]),
    kind(2, "Am I crazy", "No over 90, yes at 20 or less, else maybe. Sanity costs the same and tells more", Some(5), "Am I insane", &["Ouija_Sanity"]),
    kind(2, "Age", "Its age as a number", Some(5), "How old are you", &["Ouija_Age"]),
    kind(2, "Dead for", "How many years it has been dead", Some(5), "When did you die", &["Ouija_Dead"]),
    kind(2, "Cause of death", "One word, for the story", Some(5), "How did you die", &["Ouija_Death"]),
    kind(2, "Purpose", "One word, for the story", Some(5), "What are you doing", &["Ouija_Purpose"]),
    kind(2, "Feelings", "One word, for the story", Some(5), "Are you ok", &["Ouija_Feeling"]),
    kind(2, "Marco", "Polo", Some(5), "Marco", &["Ouija_Marco"]),
    kind(2, "Knock knock", "Who's there", Some(5), "Knock knock", &["Ouija_KnockKnock"]),
    kind(2, "Hide and seek", "Counts down from 5, then a hunt", Some(0), "Hide and seek", &["Ouija_HideAndSeek"]),
    kind(2, "End", "Closes the board safely", Some(0), "Goodbye", &["Ouija_End"]),
    kind(3, "See the ghost", "", None, "I wish I could see a ghost", &["Wish_GhostEvent"]),
    kind(3, "Activity", "", None, "I wish for activity", &["Wish_Interaction"]),
    kind(3, "Trap the ghost", "", None, "I wish to trap the ghost", &["Wish_Trap"]),
    kind(3, "Sanity", "", None, "I wish for sanity", &["Wish_Sanity"]),
    kind(3, "Safety", "", None, "I wish to be safe", &["Wish_Safety"]),
    kind(3, "Leave", "", None, "I wish to leave", &["Wish_Leave"]),
    kind(3, "Revive a friend", "", None, "I wish to revive my friend", &["Wish_Revive"]),
    kind(3, "Knowledge", "", None, "I wish for knowledge", &["Wish_Knowledge"]),
    kind(3, "Rain", "", None, "I wish it was raining", &["Wish_Rain"]),
    kind(3, "Snow", "", None, "I wish it was snowing", &["Wish_Snow"]),
    kind(3, "Fog", "", None, "I wish it was foggy", &["Wish_Fog"]),
    kind(3, "Wind", "", None, "I wish it was windy", &["VoiceRecognition_WeatherWind"]),
    kind(3, "Sun", "", None, "I wish for sunrise", &["Wish_Sun"]),
    kind(3, "Clear sky", "", None, "I wish for clear sky", &["Wish_Clear"]),
    kind(3, "Random", "", None, "I wish for a random wish", &["Wish_Anything"]),
];

/// Of a kind the game has phrases for but no answer.
// left on read by a dead guy
pub const SKIP: &str = "The ghost never answers these. Skip them";

impl Kind {
    /// Worth the sanity or the time.
    pub fn useful(&self) -> bool {
        let poor = ["Mood", "Who, name, gender", "How crazy", "Am I crazy", "Cause of death", "Purpose", "Feelings", "Marco", "Knock knock"];
        !poor.contains(&self.name)
    }
}

/// The kind of a phrase. None for what a newer game may have added.
pub fn of(p: &Phrase) -> Option<usize> {
    let stem = if p.group == 2 { p.key.trim_end_matches(|c: char| c.is_ascii_digit()) } else { &p.key };
    KINDS.iter().position(|k| k.group == p.group && k.keys.contains(&stem))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kinds() {
        let p = |group, key: &str| Phrase { group, key: key.into(), text: String::new() };
        let name = |group, key| of(&p(group, key)).map(|k| KINDS[k].name);
        assert_eq!(name(2, "Ouija_Age3"), Some("Age"));
        assert_eq!(name(2, "Ouija_Sanity2"), Some("Am I crazy"));
        assert_eq!(name(2, "Ouija_SanitySpecificLevel1"), Some("Sanity"));
        assert_eq!(name(1, "Q_What are you"), Some("Mood"));
        assert_eq!(name(1, "Q_Something new"), None);
        // No phrase is in two kinds.
        let mut all: Vec<_> = KINDS.iter().flat_map(|k| k.keys).collect();
        let n = all.len();
        all.sort();
        all.dedup();
        assert_eq!(all.len(), n);
    }
}
