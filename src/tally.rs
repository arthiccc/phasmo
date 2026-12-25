//! What the recogniser accepted from this player, line by line, and what that says about which line to use.
// a spreadsheet of every time a ghost ignored u
use std::collections::BTreeMap;

/// Tries that count, newest last. Older ones are forgotten, as people get better.
const KEEP: usize = 12;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Line {
    pub tries: Vec<bool>,
    /// The very first try was accepted.
    pub first: bool,
    /// What was heard the last time it was missed.
    pub heard: String,
}

impl Line {
    pub fn good(&self) -> usize {
        self.tries.iter().filter(|t| **t).count()
    }
    /// Never missed.
    pub fn clean(&self) -> bool {
        self.first && self.tries.iter().all(|t| *t)
    }
    /// Misses in a row, up to now.
    pub fn stuck(&self) -> usize {
        self.tries.iter().rev().take_while(|t| !**t).count()
    }
    /// How far it can be trusted. One lucky try is worth less than five.
    pub fn score(&self) -> f32 {
        (self.good() as f32 + 1.0) / (self.tries.len() as f32 + 2.0)
    }
    /// Often enough missed to use something else.
    pub fn poor(&self) -> bool {
        self.tries.len() > 1 && self.good() * 2 < self.tries.len() || self.stuck() > 1
    }
}

/// All results. The game's recogniser and Windows' hear differently, so each has its own.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tally {
    lines: BTreeMap<(char, String), Line>,
    /// How often a word was lost, and how often it was said.
    words: BTreeMap<(char, String), (u32, u32)>,
}

impl Tally {
    pub fn get(&self, by: char, text: &str) -> Option<&Line> {
        self.lines.get(&(by, text.to_owned()))
    }

    /// Notes one try. `words` tells for each word whether it came across.
    pub fn add(&mut self, by: char, text: &str, right: bool, heard: &str, words: impl IntoIterator<Item = (String, bool)>) {
        let l = self.lines.entry((by, text.to_owned())).or_default();
        l.first |= right && l.tries.is_empty();
        l.tries.push(right);
        if l.tries.len() > KEEP {
            l.tries.remove(0);
        }
        if !right {
            l.heard = heard.replace(['\t', '\n'], " ");
        }
        for (w, came) in words {
            let x = self.words.entry((by, w)).or_default();
            *x = (x.0 + u32::from(!came), x.1 + 1);
        }
    }

    pub fn all(&self, by: char) -> impl Iterator<Item = (&str, &Line)> {
        self.lines.iter().filter(move |l| l.0.0 == by).map(|l| (l.0.1.as_str(), l.1))
    }

    /// Words lost at least twice and in a third of the tries: the worst first, with lost and said.
    pub fn hard(&self, by: char) -> Vec<(&str, u32, u32)> {
        let mut out: Vec<_> = self.words.iter().filter(|w| w.0.0 == by && w.1.0 > 1 && w.1.0 * 3 >= w.1.1).map(|w| (w.0.1.as_str(), w.1.0, w.1.1)).collect();
        out.sort_by(|a, b| (b.1 * a.2).cmp(&(a.1 * b.2)).then(b.1.cmp(&a.1)));
        out
    }

    /// Accepted and all tries of lines with 1 or 2 words, 3 or 4, and more.
    pub fn by_length(&self, by: char) -> [(usize, usize); 3] {
        let mut out = [(0, 0); 3];
        for (text, l) in self.all(by) {
            let at = match text.split_whitespace().count() { 0..=2 => 0, 3 | 4 => 1, _ => 2 };
            out[at] = (out[at].0 + l.good(), out[at].1 + l.tries.len());
        }
        out
    }

    pub fn forget(&mut self, by: char) {
        self.lines.retain(|k, _| k.0 != by);
        self.words.retain(|k, _| k.0 != by);
    }

    pub fn save(&self) -> impl Iterator<Item = String> + '_ {
        let bit = |b: &bool| if *b { '1' } else { '0' };
        let lines = self.lines.iter().map(move |((by, text), l)| format!("log\t{by}\t{}{}\t{}\t{text}", bit(&l.first), l.tries.iter().map(bit).collect::<String>(), l.heard));
        lines.chain(self.words.iter().map(|((by, w), (lost, said))| format!("word\t{by}\t{lost}\t{said}\t{w}")))
    }

    /// Takes a line written by `save`, without its first field.
    pub fn read(&mut self, kind: &str, rest: &str) {
        let f: Vec<&str> = rest.splitn(4, '\t').collect();
        let [by, a, b, text] = f[..] else { return };
        let Some(by) = by.chars().next() else { return };
        if kind == "log" {
            let bits: Vec<bool> = a.chars().map(|c| c == '1').collect();
            if let [first, tries @ ..] = &bits[..] {
                self.lines.insert((by, text.to_owned()), Line { first: *first, tries: tries.to_vec(), heard: b.to_owned() });
            }
        } else if let (Ok(lost), Ok(said)) = (a.parse(), b.parse()) {
            self.words.insert((by, text.to_owned()), (lost, said));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counting() {
        let mut t = Tally::default();
        let said = |s: &str, came: bool| s.split(' ').map(|w| (w.to_owned(), came)).collect::<Vec<_>>();
        t.add('g', "Give us a sign", true, "give us a sign", said("give us a sign", true));
        assert!(t.get('g', "Give us a sign").unwrap().clean());
        for _ in 0..2 {
            t.add('g', "Marco", false, "mark oh", said("marco", false));
        }
        let m = t.get('g', "Marco").unwrap();
        assert!(m.poor() && m.stuck() == 2 && !m.first);
        assert!(t.get('g', "Give us a sign").unwrap().score() > 0.5 && m.score() < 0.5);
        assert_eq!(t.hard('g'), [("marco", 2, 2)]);
        assert_eq!(t.by_length('g'), [(0, 2), (1, 1), (0, 0)]);
        assert!(t.get('w', "Marco").is_none());

        let mut back = Tally::default();
        for l in t.save() {
            let (kind, rest) = l.split_once('\t').unwrap();
            back.read(kind, rest);
        }
        assert_eq!(back, t);
        // Missed first, fine since then: trusted again, but not a first try.
        for _ in 0..20 {
            t.add('g', "Marco", true, "marco", []);
        }
        let m = t.get('g', "Marco").unwrap();
        assert!(!m.poor() && !m.clean() && m.tries.len() == KEEP);
        t.forget('g');
        assert_eq!(t, Tally::default());
    }
}
