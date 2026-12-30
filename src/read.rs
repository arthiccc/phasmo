//! Reads the objectives off the board in the van, from a picture of the screen that is taken when you press the key.
//! The game's own files say which objectives there are, so what was read only has to look like one of them.
// squinting, but as a service
use crate::gear::Board;

/// A piece of text on the screen: left, top, width, height.
#[derive(Clone, Debug, PartialEq)]
pub struct Word {
    pub text: String,
    pub at: [f32; 4],
}

fn plain(s: &str) -> Vec<char> {
    s.to_lowercase().chars().filter(|c| c.is_alphanumeric()).map(|c| match c { '0' => 'o', '1' | '|' => 'l', '5' => 's', c => c }).collect()
}

/// How alike two texts are, 0 to 1, by how many letters have to change.
fn alike(a: &[char], b: &[char]) -> f32 {
    if a.is_empty() || b.is_empty() {
        return 0.0;
    }
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, x) in a.iter().enumerate() {
        let mut corner = row[0];
        row[0] = i + 1;
        for (j, y) in b.iter().enumerate() {
            let next = (corner + usize::from(x != y)).min(row[j] + 1).min(row[j + 1] + 1);
            corner = std::mem::replace(&mut row[j + 1], next);
        }
    }
    1.0 - row[b.len()] as f32 / a.len().max(b.len()) as f32
}

/// Puts words into lines, and lines that go on below each other into blocks. Notes that hang side by side stay apart.
fn blocks(words: &[Word]) -> Vec<Vec<Word>> {
    let mut words = words.to_vec();
    words.sort_by(|a, b| a.at[0].total_cmp(&b.at[0]));
    let mut lines: Vec<Vec<Word>> = Vec::new();
    for w in words {
        let fits = |l: &Vec<Word>| {
            let e = l[l.len() - 1].at;
            let high = e[3].max(w.at[3]);
            let middle = (e[1] + e[3] / 2.0 - w.at[1] - w.at[3] / 2.0).abs();
            middle < high * 0.6 && (-high..high * 1.3).contains(&(w.at[0] - e[0] - e[2]))
        };
        match lines.iter_mut().find(|l| fits(l)) {
            Some(l) => l.push(w),
            None => lines.push(vec![w]),
        }
    }
    lines
}

fn join(lines: &[&Vec<Word>]) -> Vec<char> {
    plain(&lines.iter().flat_map(|l| l.iter()).map(|w| w.text.as_str()).collect::<Vec<_>>().join(" "))
}

/// The objectives that are on the screen, best match first, at most three.
pub fn objectives(words: &[Word], board: &Board) -> Vec<i32> {
    let lines = blocks(words);
    let edges = |l: &Vec<Word>| {
        let (a, b) = (l[0].at, l[l.len() - 1].at);
        (a[0], b[0] + b[2], a[1].min(b[1]), (a[1] + a[3]).max(b[1] + b[3]))
    };
    // Every line, alone and with up to three that follow below it.
    let mut texts: Vec<(Vec<usize>, Vec<char>)> = Vec::new();
    for i in 0..lines.len() {
        let mut chain = vec![i];
        for _ in 0..4 {
            texts.push((chain.clone(), join(&chain.iter().map(|k| &lines[*k]).collect::<Vec<_>>())));
            let (l, r, top, low) = edges(&lines[chain[chain.len() - 1]]);
            let high = low - top;
            let next = (0..lines.len()).filter(|k| !chain.contains(k)).filter(|k| {
                let e = edges(&lines[*k]);
                e.0 < r && e.1 > l && (-high * 0.4..high * 1.4).contains(&(e.2 - low))
            }).min_by(|a, b| edges(&lines[*a]).2.total_cmp(&edges(&lines[*b]).2));
            match next {
                Some(k) => chain.push(k),
                None => break,
            }
        }
    }
    let mut hits: Vec<(f32, i32, &Vec<usize>)> = Vec::new();
    for o in &board.side {
        let want = plain(&o.text);
        for (chain, text) in &texts {
            // Something small in front, like a tick box or a dash, is read as a letter or two.
            let score = (0..3).filter(|s| s + 4 < text.len()).map(|s| alike(&text[s..], &want)).fold(0.0, f32::max);
            if score > 0.68 {
                hits.push((score, o.kind, chain));
            }
        }
    }
    hits.sort_by(|a, b| b.0.total_cmp(&a.0));
    let (mut used, mut out): (Vec<usize>, Vec<i32>) = (Vec::new(), Vec::new());
    for (_, kind, chain) in hits {
        if out.len() < 3 && !out.contains(&kind) && !chain.iter().any(|k| used.contains(k)) {
            out.push(kind);
            used.extend(chain);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gear::Objective;

    fn board() -> Board {
        let side = ["Get a ghost to blow out a Firelight", "Get a photo of the ghost", "Get a video of the ghost", "Detect a ghost with a Motion Sensor", "Have a member of your team witness a ghost event"];
        Board { side: side.iter().enumerate().map(|(i, t)| Objective { kind: i as i32, text: (*t).into(), level: 0, reward: 0 }).collect(), ..Default::default() }
    }
    /// Words of a line that starts at a place, 10 wide for each letter.
    fn line(text: &str, x: f32, y: f32) -> Vec<Word> {
        let mut at = x;
        text.split(' ').map(|t| {
            let w = Word { text: t.into(), at: [at, y, t.len() as f32 * 10.0, 20.0] };
            at += t.len() as f32 * 10.0 + 8.0;
            w
        }).collect()
    }

    #[test]
    fn reads_a_list_with_mistakes() {
        let words = [line("0bjectives", 50.0, 10.0), line("D Get a ph0to of tne ghost", 50.0, 100.0), line("Detcct a ghost wlth a Moti0n Sensor", 50.0, 160.0), line("Get a ghost to b1ow out a Fireligh", 50.0, 220.0)].concat();
        let mut got = objectives(&words, &board());
        got.sort();
        assert_eq!(got, [0, 1, 3]);
    }

    #[test]
    fn reads_notes_that_hang_side_by_side() {
        let words = [line("Get a ghost to", 50.0, 100.0), line("blow out a Firelight", 50.0, 126.0), line("Have a member of your", 420.0, 100.0), line("team witness a ghost event", 420.0, 126.0), line("Get a video", 900.0, 100.0), line("of the ghost", 900.0, 126.0)].concat();
        let mut got = objectives(&words, &board());
        got.sort();
        assert_eq!(got, [0, 2, 4]);
    }

    #[test]
    fn other_text_is_not_an_objective() {
        assert!(objectives(&line("Tanglewood Drive is a small map", 0.0, 0.0), &board()).is_empty());
        assert!(objectives(&line("Ghost Orb Spirit Box Freezing", 0.0, 0.0), &board()).is_empty());
        assert!(objectives(&[], &board()).is_empty());
    }

    /// Needs the game: PHASMO_GAME=folder. Every real objective, with one letter in ten read wrong.
    #[test]
    fn tells_the_real_objectives_apart() {
        let Ok(dir) = std::env::var("PHASMO_GAME") else { return };
        let board = crate::game::load(std::path::Path::new(&dir)).unwrap().board;
        let mut seed = 5;
        let (mut right, mut wrong, mut missed) = (0, 0, 0);
        for round in 0..200 {
            let n = board.side.len();
            let picked: Vec<usize> = (0..3).map(|k| (round * 7 + k * (1 + round % 4)) % n).collect();
            let mut words = Vec::new();
            for (row, k) in picked.iter().enumerate() {
                let text: String = board.side[*k].text.chars().map(|c| if c != ' ' && crate::steps::tests::noise(&mut seed) > 0.8 { 'x' } else { c }).collect();
                words.extend(line(&text, 60.0, 100.0 + row as f32 * 60.0));
            }
            let got = objectives(&words, &board);
            let want: Vec<i32> = picked.iter().map(|k| board.side[*k].kind).collect();
            right += got.iter().filter(|k| want.contains(k)).count();
            wrong += got.iter().filter(|k| !want.contains(k)).count();
            missed += want.iter().filter(|k| !got.contains(k)).count();
        }
        println!("heard objectives: {right} right, {wrong} wrong, {missed} missed");
        assert!(wrong == 0 && missed < 12);
    }
}
