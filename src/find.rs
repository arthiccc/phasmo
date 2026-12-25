//! Ghost search that takes whatever people type: names with typos, a speed, a sanity, evidence, or a clue like "salt".
//! Every typed word is taken in its plainest meaning that fits any ghost. Typos are guessed only when nothing fits as typed.
use crate::game::{Evidence, Ghost};
use crate::{plain, rules};

/// Lower case, letters and digits only.
pub fn squash(s: &str) -> String {
    s.chars().flat_map(char::to_lowercase).filter(|c| c.is_alphanumeric()).collect()
}

/// How well a name fits: lower is better, 5 and up are typo guesses.
fn score(q: &str, name: &str) -> Option<u32> {
    let n = squash(name);
    if q.is_empty() || n == q {
        return Some(0);
    }
    if n.starts_with(q) {
        return Some(1);
    }
    if name.split_whitespace().skip(1).any(|w| squash(w).starts_with(q)) {
        return Some(2);
    }
    if n.contains(q) {
        return Some(3);
    }
    let len = q.chars().count();
    // Short forms: "rvnt" for Revenant, letters in order from the first one.
    if len >= 4 && n.chars().next() == q.chars().next() {
        let mut rest = n.chars();
        if q.chars().all(|c| rest.any(|x| x == c)) {
            return Some(5);
        }
    }
    // The whole name, or one word of it: "mimick" for The Mimic.
    let d = name.split_whitespace().map(squash).filter(|w| w.len() > 3).map(|w| distance(q, &w)).chain([distance(q, &n)]).min()?;
    (len >= 4 && d <= slips(len)).then_some(5 + d)
}

/// Typos that are let through.
// how drunk is this typo allowed to be
pub fn slips(len: usize) -> u32 {
    if len >= 8 { 2 } else { 1 }
}

/// Fewest edits between two words. A swapped pair counts as one.
// levenshtein died so u could type "bnashee"
pub fn distance(a: &str, b: &str) -> u32 {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let mut before = vec![];
    let mut prev: Vec<u32> = (0..=b.len() as u32).collect();
    for i in 1..=a.len() {
        let mut cur = vec![i as u32; b.len() + 1];
        for j in 1..=b.len() {
            cur[j] = (prev[j - 1] + (a[i - 1] != b[j - 1]) as u32).min(prev[j] + 1).min(cur[j - 1] + 1);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                let swap: &Vec<u32> = &before;
                cur[j] = cur[j].min(swap[j - 2] + 1);
            }
        }
        before = std::mem::replace(&mut prev, cur);
    }
    prev[b.len()]
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Ask {
    /// Between these m/s.
    Speed(f32, f32),
    /// Can hunt at this sanity.
    Sanity(i32),
    Has(Evidence),
    Not(Evidence),
    Fast,
    Slow,
    Steady,
    Early,
    Late,
}

const WORDS: &[(&str, Ask)] = &[
    ("emf", Ask::Has(Evidence::Emf)), ("emf5", Ask::Has(Evidence::Emf)),
    ("spiritbox", Ask::Has(Evidence::SpiritBox)), ("box", Ask::Has(Evidence::SpiritBox)), ("radio", Ask::Has(Evidence::SpiritBox)),
    ("uv", Ask::Has(Evidence::Ultraviolet)), ("ultraviolet", Ask::Has(Evidence::Ultraviolet)),
    ("fingerprint", Ask::Has(Evidence::Ultraviolet)), ("fingerprints", Ask::Has(Evidence::Ultraviolet)), ("handprint", Ask::Has(Evidence::Ultraviolet)),
    ("orb", Ask::Has(Evidence::Orb)), ("orbs", Ask::Has(Evidence::Orb)), ("ghostorb", Ask::Has(Evidence::Orb)),
    ("writing", Ask::Has(Evidence::Writing)), ("book", Ask::Has(Evidence::Writing)), ("ghostwriting", Ask::Has(Evidence::Writing)),
    ("freezing", Ask::Has(Evidence::Freezing)), ("cold", Ask::Has(Evidence::Freezing)), ("thermometer", Ask::Has(Evidence::Freezing)),
    ("dots", Ask::Has(Evidence::Dots)), ("projector", Ask::Has(Evidence::Dots)),
    ("fast", Ask::Fast), ("faster", Ask::Fast), ("quick", Ask::Fast), ("slow", Ask::Slow), ("slower", Ask::Slow), ("normal", Ask::Steady),
    ("early", Ask::Early), ("late", Ask::Late),
];

/// A number as people type it: "1.7", "1,7", "2.5m/s", ">2", "60%".
fn number(word: &str) -> Option<Ask> {
    let w = word.replace(',', ".");
    let w = w.trim_end_matches("m/s").trim_end_matches("ms").trim_end_matches('/');
    let (sign, w) = match w.strip_prefix(['>', '<']) {
        Some(rest) => (w.chars().next(), rest),
        None => (None, w),
    };
    let (percent, w) = (w.ends_with('%'), w.trim_end_matches('%'));
    let v: f32 = w.parse().ok()?;
    if percent || v >= 10.0 {
        return (0.0..=100.0).contains(&v).then_some(Ask::Sanity(v as i32));
    }
    Some(match sign {
        Some('>') => Ask::Speed(v, f32::MAX),
        Some(_) => Ask::Speed(0.0, v),
        // "2" means around 2, "2.25" means just that.
        None => {
            let near = if w.contains('.') { 0.05 } else { 0.15 };
            Ask::Speed(v - near, v + near)
        }
    })
}

impl Ask {
    fn fits(self, x: &Ghost, factor: f32) -> bool {
        let (s, h) = (rules::speed(x.id), rules::hunt(x.id));
        let has = |e: Evidence| x.evidence.contains(&e) || (x.id == rules::id::MIMIC && e == Evidence::Orb);
        match self {
            Self::Speed(from, to) => s.min * factor <= to && s.max * factor >= from,
            Self::Sanity(v) => h.max >= v,
            Self::Has(e) => has(e),
            Self::Not(e) => !has(e),
            Self::Fast => s.max > 1.8,
            Self::Slow => s.min < 1.6,
            Self::Steady => s.min >= 1.6 && s.max <= 1.8,
            Self::Early => h.max > 50,
            Self::Late => h.max < 50,
        }
    }
    /// What the app understood.
    fn text(self) -> String {
        match self {
            Self::Speed(from, f32::MAX) => format!("faster than {from} m/s"),
            Self::Speed(from, to) if from <= 0.0 => format!("slower than {to} m/s"),
            Self::Speed(from, to) => format!("can be {} m/s", (((from + to) / 2.0) * 100.0).round() / 100.0),
            Self::Sanity(v) => format!("can hunt at {v}% sanity"),
            Self::Has(e) => format!("has {}", e.name()),
            Self::Not(e) => format!("no {}", e.name()),
            Self::Fast => "can be fast".into(),
            Self::Slow => "can be slow".into(),
            Self::Steady => "normal speed".into(),
            Self::Early => "can hunt early".into(),
            Self::Late => "hunts late".into(),
        }
    }
}

fn known(word: &str) -> Option<Ask> {
    let q = squash(word);
    number(word).or_else(|| WORDS.iter().find(|w| w.0 == q).map(|w| w.1))
}

/// Whether it asks for a speed, a sanity or an evidence.
pub fn asks(query: &str) -> bool {
    query.contains(['>', '<']) || known(query.trim()).is_some() || query.split_whitespace().any(|w| known(w).is_some())
}

/// Everything written about a ghost, as words.
fn clues(ghost: i32) -> impl Iterator<Item = String> {
    let lines = rules::abilities(ghost).iter().chain(plain::spot(ghost)).copied().chain([plain::safe(ghost), plain::tell(ghost), rules::speed(ghost).note, rules::hunt(ghost).note]);
    lines.flat_map(|l| l.split(|c: char| !c.is_alphanumeric()).map(squash).filter(|w| w.len() > 2).collect::<Vec<_>>())
}

/// Too common in the texts to mean anything.
const FILLER: &[&str] = &["the", "a", "an", "and", "or", "with", "has", "have", "is", "it", "in", "on", "at", "of", "ghost", "ghosts", "that", "can", "which", "speed", "ms", "m", "sanity", "hunt", "hunts", "evidence", "find", "to"];

pub struct Found {
    /// Positions in the list that was searched, best first.
    pub list: Vec<usize>,
    /// How the words were understood. Empty for plain names.
    pub meaning: String,
}

pub fn search(query: &str, ghosts: &[&Ghost], factor: f32) -> Found {
    let whole = squash(query);
    let names = |q: &str, guess: bool| -> Vec<(usize, u32)> {
        ghosts.iter().enumerate().filter_map(|(i, x)| Some((i, score(q, &x.name)?))).filter(|x| (x.1 >= 5) == guess).collect()
    };
    let ranked = |mut v: Vec<(usize, u32)>| {
        v.sort_by_key(|x| x.1);
        v.into_iter().map(|x| x.0).collect::<Vec<_>>()
    };
    if whole.is_empty() && !query.contains(['>', '<']) {
        return Found { list: (0..ghosts.len()).collect(), meaning: String::new() };
    }
    // A name wins, unless it is a word with a meaning, like "box".
    if known(query.trim()).is_none() {
        let hit = names(&whole, false);
        if !hit.is_empty() {
            return Found { list: ranked(hit), meaning: String::new() };
        }
    }

    let text = query.to_lowercase().replace("m/s", " ").replace("> ", ">").replace("< ", "<").replace("spirit box", "spiritbox").replace("ghost orb", "orb")
        .replace("ghost writing", "writing").replace("emf 5", "emf").replace("d.o.t.s", "dots");
    let mut words: Vec<&str> = text.split_whitespace().collect();
    let real = |w: &&str| !FILLER.contains(&squash(w).as_str());
    if words.iter().any(real) {
        words.retain(real);
    }
    let mut fit = vec![Some(0u32); ghosts.len()];
    let mut meaning = Vec::new();
    let mut deny = false;
    for w in words {
        if w == "no" || w == "not" || w == "without" {
            deny = true;
            continue;
        }
        let (minus, w) = w.strip_prefix('-').map_or((false, w), |w| (true, w));
        let denied = std::mem::take(&mut deny) || minus;
        let q = squash(w);
        let len = q.chars().count();
        // The first meaning that any ghost fits, from certain to guessed.
        let sure = known(w).or_else(|| (len >= 4).then(|| WORDS.iter().filter(|x| x.0.len() >= 4 && x.0.starts_with(&q)).map(|x| x.1).next()).flatten());
        let by_word = |guess: bool| -> Vec<(usize, u32)> {
            let same = |c: &str| if guess { len >= 4 && c.len() >= 4 && distance(&q, c) <= slips(len) } else { len >= 3 && c.starts_with(&q) };
            ghosts.iter().enumerate().filter(|(_, x)| clues(x.id).any(|c| same(&c))).map(|(i, _)| (i, 0)).collect()
        };
        let asked = |a: Ask| -> Vec<(usize, u32)> {
            let a = match a {
                Ask::Has(e) if denied => Ask::Not(e),
                a => a,
            };
            // Ghosts with just that speed come before those that only pass through it.
            ghosts.iter().enumerate().filter(|(_, x)| a.fits(x, factor)).map(|(i, x)| {
                let s = rules::speed(x.id);
                (i, if matches!(a, Ask::Speed(..)) { ((s.max - s.min) * 100.0) as u32 } else { 0 })
            }).collect()
        };
        let guessed = || (len >= 4).then(|| WORDS.iter().filter(|x| x.0.len() >= 4 && distance(&q, x.0) <= slips(len)).map(|x| x.1).next()).flatten();
        let (hit, says) = if let Some(a) = sure {
            (asked(a), if denied { if let Ask::Has(e) = a { Ask::Not(e).text() } else { a.text() } } else { a.text() })
        } else if let Some(v) = Some(names(&q, false)).filter(|v| !v.is_empty()) {
            (v, format!("named \"{w}\""))
        } else if let Some(v) = Some(by_word(false)).filter(|v| !v.is_empty()) {
            (v, format!("about \"{w}\""))
        } else if let Some(v) = Some(names(&q, true)).filter(|v| !v.is_empty()) {
            (v, String::new())
        } else if let Some(a) = guessed() {
            (asked(a), a.text())
        } else {
            (by_word(true), format!("about something like \"{w}\""))
        };
        for (i, f) in fit.iter_mut().enumerate() {
            *f = f.and_then(|sum| hit.iter().find(|h| h.0 == i).map(|h| sum + h.1));
        }
        if !says.is_empty() {
            meaning.push(says);
        }
    }
    let list = ranked(fit.into_iter().enumerate().filter_map(|(i, f)| Some((i, f?))).collect());
    if list.is_empty() {
        // Two words of one name, with a typo: "the twns".
        let hit = names(&whole, true);
        if !hit.is_empty() {
            return Found { list: ranked(hit), meaning: String::new() };
        }
    }
    Found { list, meaning: meaning.join(", ") }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rules::id;
    use Evidence::*;

    fn find(q: &str) -> Vec<String> {
        let all = [
            (id::SPIRIT, "Spirit", [Emf, SpiritBox, Writing]), (id::WRAITH, "Wraith", [Emf, SpiritBox, Dots]), (id::DEMON, "Demon", [Ultraviolet, Writing, Freezing]),
            (id::REVENANT, "Revenant", [Orb, Writing, Freezing]), (id::ASWANG, "Aswang", [Freezing, Writing, Dots]), (id::YUREI, "Yurei", [Orb, Freezing, Dots]),
            (id::TWINS, "The Twins", [Emf, SpiritBox, Freezing]), (id::MIMIC, "The Mimic", [SpiritBox, Ultraviolet, Freezing]), (id::SHADE, "Shade", [Emf, Writing, Freezing]),
            (id::POLTERGEIST, "Poltergeist", [SpiritBox, Ultraviolet, Writing]), (id::GALLU, "Gallu", [Emf, Ultraviolet, SpiritBox]),
        ].map(|(id, name, evidence)| Ghost { id, name: name.into(), evidence, text: String::new() });
        let refs: Vec<&Ghost> = all.iter().collect();
        search(q, &refs, 1.0).list.into_iter().map(|i| all[i].name.clone()).collect()
    }

    #[test]
    fn names_and_typos() {
        assert_eq!(find("dem"), ["Demon"]);
        assert_eq!(find("twins"), ["The Twins"]);
        for (typed, name) in [("wrath", "Wraith"), ("yuri", "Yurei"), ("revenent", "Revenant"), ("poltrgiest", "Poltergeist"), ("rvnt", "Revenant"), ("dmeon", "Demon"), ("mimick", "The Mimic"), ("the twns", "The Twins")] {
            assert_eq!(find(typed), [name], "{typed}");
        }
        assert!(find("zzzzzz").is_empty());
        assert_eq!(find("").len(), 11);
    }

    #[test]
    fn numbers() {
        assert_eq!(find("1.53")[0], "Aswang");
        assert_eq!(find("1,53"), find("1.53 m/s"));
        assert_eq!(find(">2"), ["Revenant", "The Mimic"]);
        assert_eq!(find("speed 3"), ["Revenant", "The Mimic"]);
        assert_eq!(find("70%"), ["Demon", "The Mimic"]);
        assert_eq!(find("70"), find("70%"));
    }

    #[test]
    fn evidence_and_clues() {
        assert_eq!(find("orb"), ["Revenant", "Yurei", "The Mimic"]);
        assert_eq!(find("orb dots"), ["Yurei"]);
        assert_eq!(find("spirit box no emf"), ["The Mimic", "Poltergeist"]);
        assert_eq!(find("freezng writing fast"), ["Revenant"]);
        assert_eq!(find("salt"), ["Wraith", "Gallu"]);
        assert_eq!(find("slat"), ["Wraith", "Gallu"]);
        assert_eq!(find("late"), ["Shade"]);
    }
}
