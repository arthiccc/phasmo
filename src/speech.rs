//! Everything the game listens for, how to say it, and Windows' own voice and speech recognition to practise with.
use crate::ask::{self, KINDS};
use crate::flow;
use crate::game::Phrase;
use crate::tally::Tally;
use eframe::egui::{self, Align2, Color32, FontId, Key, RichText, Sense, Stroke, Ui, Vec2};
use std::collections::{BTreeMap, BTreeSet};
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{channel, Receiver};
use std::time::{Duration, Instant};

/// Word, IPA (American), and how an Indonesian would spell the sound. Capitals carry the stress, ê is the e in "emas".
/// th = tongue between the teeth without voice, dh = the same with voice.
// logat boss fight
const WORDS: &[(&str, &str, &str)] = &[
    ("a", "ə", "ê"), ("activity", "ækˈtɪvəti", "ekTIvêti"), ("age", "eɪdʒ", "eij"), ("ago", "əˈɡoʊ", "êGOU"), ("alone", "əˈloʊn", "êLOUN"),
    ("alright", "ɔlˈraɪt", "olRAIT"), ("am", "æm", "em"), ("angry", "ˈæŋɡri", "ENG-gri"), ("anybody", "ˈɛniˌbɑdi", "Énibadi"),
    ("anyone", "ˈɛniˌwʌn", "Éniwan"), ("are", "ɑr", "ar"), ("be", "bi", "bii"), ("been", "bɪn", "bin"), ("body", "ˈbɑdi", "BAdi"),
    ("bone", "boʊn", "boun"), ("born", "bɔrn", "born"), ("boy", "bɔɪ", "boi"), ("can", "kæn", "kén"), ("cause", "kɔz", "koz"),
    ("child", "tʃaɪld", "caild"), ("clear", "klɪr", "klir"), ("close", "kloʊs", "klous"), ("crazy", "ˈkreɪzi", "KREIzi"),
    ("crowds", "kraʊdz", "kraudz"), ("dead", "dɛd", "déd"), ("death", "dɛθ", "déth"), ("did", "dɪd", "did"), ("die", "daɪ", "dai"),
    ("do", "du", "du"), ("doing", "ˈduɪŋ", "DU-ing"), ("door", "dɔr", "dor"), ("everyone", "ˈɛvriˌwʌn", "ÉVriwan"),
    ("favourite", "ˈfeɪvrɪt", "FEIVrit"), ("feel", "fil", "fiil"), ("female", "ˈfimeɪl", "FIImeil"), ("fog", "fɔɡ", "fog"), ("for", "fɔr", "for"),
    ("friend", "frɛnd", "frénd"), ("friendly", "ˈfrɛndli", "FRÉNDli"), ("gender", "ˈdʒɛndər", "JÉNdêr"), ("ghost", "ɡoʊst", "goust"),
    ("ghosts", "ɡoʊsts", "gousts"), ("girl", "ɡɜrl", "gêrl"), ("give", "ɡɪv", "giv"), ("goodbye", "ˌɡʊdˈbaɪ", "gudBAI"), ("groups", "ɡrups", "grups"),
    ("have", "hæv", "hév"), ("hello", "həˈloʊ", "hêLOU"), ("help", "hɛlp", "hélp"), ("here", "hɪr", "hir"), ("hide", "haɪd", "haid"),
    ("how", "haʊ", "hau"), ("hurt", "hɜrt", "hêrt"), ("i", "aɪ", "ai"), ("in", "ɪn", "in"), ("insane", "ɪnˈseɪn", "inSEIN"), ("is", "ɪz", "iz"),
    ("it", "ɪt", "it"), ("killed", "kɪld", "kild"), ("knock", "nɑk", "nak"), ("know", "noʊ", "nou"), ("knowledge", "ˈnɑlɪdʒ", "NAlij"),
    ("leave", "liv", "liiv"), ("let", "lɛt", "lét"), ("like", "laɪk", "laik"), ("location", "loʊˈkeɪʃən", "louKEIsyên"), ("long", "lɔŋ", "long"),
    ("male", "meɪl", "meil"), ("man", "mæn", "mén"), ("many", "ˈmɛni", "MÉni"), ("marco", "ˈmɑrkoʊ", "MARkou"), ("me", "mi", "mii"), ("my", "maɪ", "mai"),
    ("name", "neɪm", "neim"), ("off", "ɔf", "of"), ("ok", "ˌoʊˈkeɪ", "ouKEI"), ("old", "oʊld", "ould"), ("on", "ɑn", "an"), ("open", "ˈoʊpən", "OUpên"),
    ("or", "ɔr", "or"), ("people", "ˈpipəl", "PIIpêl"), ("presence", "ˈprɛzəns", "PRÉzêns"), ("purpose", "ˈpɜrpəs", "PÊRpês"), ("rain", "reɪn", "rein"),
    ("revive", "rɪˈvaɪv", "riVAIV"), ("room", "rum", "ruum"), ("safe", "seɪf", "seif"), ("sane", "seɪn", "sein"), ("sanity", "ˈsænəti", "SÉnêti"),
    ("see", "si", "sii"), ("seek", "sik", "siik"), ("shall", "ʃæl", "syél"), ("should", "ʃʊd", "syud"), ("show", "ʃoʊ", "syou"), ("sign", "saɪn", "sain"),
    ("sky", "skaɪ", "skai"), ("snow", "snoʊ", "snou"), ("something", "ˈsʌmθɪŋ", "SAMthing"), ("speak", "spik", "spiik"), ("spirit", "ˈspɪrɪt", "SPIrit"),
    ("sun", "sʌn", "san"), ("talk", "tɔk", "tok"), ("talking", "ˈtɔkɪŋ", "TOking"), ("the", "ðə", "dhê"), ("there", "ðɛr", "dhér"), ("this", "ðɪs", "dhis"),
    ("throw", "θroʊ", "throu"), ("to", "tu", "tu"), ("trap", "træp", "trép"), ("turn", "tɜrn", "têrn"), ("us", "ʌs", "as"), ("want", "wɑnt", "want"),
    ("was", "wʌz", "waz"), ("we", "wi", "wii"), ("were", "wɜr", "wêr"), ("what", "wʌt", "wat"), ("whats", "wʌts", "wats"), ("when", "wɛn", "wén"),
    ("where", "wɛr", "wér"), ("who", "hu", "hu"), ("why", "waɪ", "wai"), ("wind", "wɪnd", "wind"), ("windy", "ˈwɪndi", "WINdi"), ("wish", "wɪʃ", "wisy"),
    ("with", "wɪθ", "with"), ("woman", "ˈwʊmən", "WUmên"), ("years", "jɪrz", "yirz"), ("you", "ju", "yu"), ("young", "jʌŋ", "yang"), ("your", "jʊr", "yur"),
    ("yourself", "jʊrˈsɛlf", "yurSÉLF"), ("up", "ʌp", "ap"),
    ("alive", "əˈlaɪv", "êLAIV"), ("anything", "ˈɛniˌθɪŋ", "Énithing"), ("could", "kʊd", "kud"), ("escape", "ɪˈskeɪp", "isKEIP"), ("foggy", "ˈfɔɡi", "FOgi"),
    ("life", "laɪf", "laif"), ("raining", "ˈreɪnɪŋ", "REIning"), ("random", "ˈrændəm", "RÉNdêm"), ("safety", "ˈseɪfti", "SEIFti"), ("snowing", "ˈsnoʊɪŋ", "SNOU-ing"),
    ("sunny", "ˈsʌni", "SAni"), ("sunrise", "ˈsʌnˌraɪz", "SANraiz"), ("trapped", "træpt", "trépt"), ("would", "wʊd", "wud"),
];

/// What usually goes wrong for Indonesian speakers. Matched on the IPA.
const TRAPS: &[(&[&str], &str)] = &[
    (&["θ"], "th: put the tongue tip between the teeth and blow. Not t, not s."),
    (&["ð"], "dh (the, this, there): tongue between the teeth, with voice. Not d, not z."),
    (&["v"], "v: top teeth on the bottom lip, with voice. Not f, not p."),
    (&["f"], "f: top teeth on the bottom lip, just air. Not p."),
    (&["z"], "z: like s but with a buzzing throat. Not s, not j."),
    (&["ʃ"], "sy: one sound, lips round. Not s."),
    (&["æ"], "æ: open the mouth wide, between a and é. Man is not men, sane is not sen."),
    (&["ɜr"], "êr: hold the ê and curl the tongue back, no rolled r."),
    (&["oʊ"], "ou: start at o, end at u. Not a flat o."),
    (&["eɪ"], "ei: start at é, end at i. Not a flat é."),
    (&["ʌ"], "a: short, like the end of \"gula\" but stronger."),
];

/// Endings that Indonesian speakers tend to drop.
const ENDS: &[&str] = &["sts", "st", "pt", "ld", "nd", "nt", "dz", "lp", "ts", "rt", "lf", "ps", "k", "d", "t", "dʒ"];

fn words(phrase: &str) -> Vec<String> {
    phrase.split_whitespace().map(|w| w.chars().filter(|c| c.is_alphabetic()).collect::<String>().to_lowercase()).filter(|w| !w.is_empty()).collect()
}
fn word(w: &str) -> Option<&'static (&'static str, &'static str, &'static str)> {
    WORDS.iter().find(|x| x.0 == w)
}
/// The whole phrase in Indonesian spelling.
fn spelled(phrase: &str) -> String {
    words(phrase).iter().map(|w| word(w).map_or(w.as_str(), |x| x.2)).collect::<Vec<_>>().join(" ")
}
fn traps(phrase: &str) -> Vec<String> {
    let all: Vec<_> = words(phrase).iter().filter_map(|w| word(w)).collect();
    let mut out: Vec<String> = TRAPS.iter().filter_map(|(marks, tip)| {
        let mut hit: Vec<&str> = all.iter().filter(|w| marks.iter().any(|m| w.1.contains(m))).map(|w| w.0).collect();
        hit.dedup();
        (!hit.is_empty()).then(|| format!("{}   ({})", tip, hit.join(", ")))
    }).collect();
    let mut ends: Vec<&str> = all.iter().filter(|w| ENDS.iter().any(|e| w.1.ends_with(e))).map(|w| w.0).collect();
    ends.dedup();
    if !ends.is_empty() {
        out.push(format!("Finish the last sound, let it be heard: {}", ends.join(", ")));
    }
    out
}

/// What the Windows helper reports, one line each.
#[derive(Debug, Clone, PartialEq)]
enum Msg {
    /// The microphone is open, from here on speaking counts.
    On,
    Off,
    Mic(String),
    /// Every microphone Windows knows.
    Devices(Vec<String>),
    /// 0 to 100.
    Level(u32),
    Problem(String),
    Voice,
    /// What it thinks so far, while the player is still talking.
    Guess(String),
    /// One of the game's phrases, how sure Windows is, and the same for each word.
    Heard(String, f32, Vec<(String, f32)>),
    /// Someone spoke, but it was none of the game's phrases.
    Unsure,
    /// The same recording understood as any English.
    Free(String),
    Clip,
    Said,
    NoVoice,
    NoRecogniser,
    NoMic(String),
    Error(String),
}

fn parse(line: &str) -> Option<Msg> {
    let mut p = line.trim_end().split('\t');
    let kind = p.next()?;
    let mut text = || p.next().unwrap_or_default().to_owned();
    Some(match kind {
        "ON" => Msg::On,
        "OFF" => Msg::Off,
        "MIC" => Msg::Mic(text()),
        "DEVICES" => Msg::Devices(p.map(str::to_owned).collect()),
        "LEVEL" => Msg::Level(text().parse().ok()?),
        "PROBLEM" => Msg::Problem(text()),
        "VOICE" => Msg::Voice,
        "GUESS" => Msg::Guess(text()),
        "HEARD" => {
            let (sure, phrase) = (text().parse().ok()?, text());
            let mut each = Vec::new();
            while let (Some(w), Some(c)) = (p.next(), p.next()) {
                each.push((w.to_owned(), c.parse().ok()?));
            }
            Msg::Heard(phrase, sure, each)
        }
        "UNSURE" => Msg::Unsure,
        "FREE" => Msg::Free(text()),
        "CLIP" => Msg::Clip,
        "SAID" => Msg::Said,
        "NOVOICE" => Msg::NoVoice,
        "NORECOGNISER" => Msg::NoRecogniser,
        "NOMIC" => Msg::NoMic(text()),
        "ERROR" => Msg::Error(text()),
        _ => return None,
    })
}

/// The two ways to be understood, the same two the game offers.
#[derive(Clone, Copy, PartialEq, Default)]
enum Engine {
    /// The game's own Vosk recogniser and model.
    #[default]
    Game,
    Windows,
}

/// The game's recogniser and its English model.
fn game_files(data: &Path) -> [PathBuf; 2] {
    [data.join("Plugins/x86_64/libRecognissimo.dll"), data.join("StreamingAssets/LanguageModels/English")]
}

/// A program that listens or speaks, kept running so that nothing has to start up between two tries.
struct Helper {
    child: Child,
    input: ChildStdin,
    got: Receiver<Msg>,
}

impl Helper {
    /// Windows' voice and speech recognition.
    fn windows() -> Command {
        let mut c = Command::new("powershell");
        c.args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", include_str!("speech.ps1")]);
        c
    }

    /// The game's recogniser, in a second copy of this program.
    fn game(data: &Path) -> std::io::Result<Command> {
        // Only Windows can load the game's library. Elsewhere a stand-in can be put in the path.
        let mut c = if cfg!(windows) { Command::new(std::env::current_exe()?) } else { Command::new("phasmo-listen") };
        c.arg("listen").args(game_files(data));
        Ok(c)
    }

    fn start(mut c: Command, phrases: &[String], wake: impl Fn() + Send + 'static) -> std::io::Result<Self> {
        c.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const NO_WINDOW: u32 = 0x0800_0000;
            c.creation_flags(NO_WINDOW);
        }
        let mut child = c.spawn()?;
        let mut input = child.stdin.take().unwrap();
        let (out, mut err) = (child.stdout.take().unwrap(), child.stderr.take().unwrap());
        let (tx, got) = channel();
        // Read all the time, as the recogniser logs a lot and would stop once the pipe is full.
        let errors = std::thread::spawn(move || {
            let mut all = Vec::new();
            let mut part = [0; 4096];
            while let Ok(n @ 1..) = err.read(&mut part) {
                if all.len() < 1 << 16 {
                    all.extend_from_slice(&part[..n]);
                }
            }
            String::from_utf8_lossy(&all).into_owned()
        });
        std::thread::spawn(move || {
            for line in BufReader::new(out).lines().map_while(Result::ok) {
                if let Some(m) = parse(&line) {
                    if tx.send(m).is_err() {
                        return;
                    }
                    wake();
                }
            }
            // It only ends by itself when something is wrong.
            let why = errors.join().unwrap_or_default();
            let why = why.lines().find(|l| !l.trim().is_empty() && !l.starts_with("LOG")).unwrap_or("it stopped by itself").to_owned();
            let _ = tx.send(Msg::Error(why));
            wake();
        });
        writeln!(input, "{}\n{}", phrases.len(), phrases.join("\n"))?;
        input.flush()?;
        Ok(Self { child, input, got })
    }

    fn send(&mut self, line: &str) -> std::io::Result<()> {
        writeln!(self.input, "{line}")?;
        self.input.flush()
    }
}

impl Drop for Helper {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// Which words of the phrase are in what was heard, in the same order.
fn matched(phrase: &[String], heard: &[String]) -> Vec<bool> {
    let (n, m) = (phrase.len(), heard.len());
    let mut best = vec![vec![0; m + 1]; n + 1];
    for i in (0..n).rev() {
        for j in (0..m).rev() {
            best[i][j] = if phrase[i] == heard[j] { best[i + 1][j + 1] + 1 } else { best[i + 1][j].max(best[i][j + 1]) };
        }
    }
    let (mut i, mut j, mut out) = (0, 0, vec![false; n]);
    while i < n && j < m {
        if phrase[i] == heard[j] {
            out[i] = true;
            (i, j) = (i + 1, j + 1);
        } else if best[i + 1][j] >= best[i][j + 1] {
            i += 1;
        } else {
            j += 1;
        }
    }
    out
}

/// Name under which a choice is saved.
fn slot(kind: usize) -> String {
    format!("{}/{}", KINDS[kind].group, KINDS[kind].name)
}

fn holds(heard: &str, phrase: &str) -> bool {
    let (heard, phrase) = (words(heard).join(" "), words(phrase).join(" "));
    !phrase.is_empty() && heard.contains(&phrase)
}

/// One time the player spoke.
#[derive(Default)]
struct Try {
    engine: Engine,
    /// The phrase that was open.
    pick: usize,
    /// The game phrase it was taken for.
    phrase: Option<(String, f32, Vec<(String, f32)>)>,
    /// Any English. None while Windows still works on it.
    free: Option<String>,
}

impl Try {
    /// The game looks for the phrase anywhere in what it heard.
    // "wer ar yu" -> close enough, welcome back
    fn right(&self, target: &str) -> bool {
        self.phrase.as_ref().is_some_and(|p| holds(&p.0, target))
    }
    /// For every word of the target whether it came across.
    fn marks(&self, target: &str) -> Vec<bool> {
        let want = words(target);
        match &self.phrase {
            Some((_, _, each)) if self.right(target) => {
                let at = each.windows(want.len()).position(|x| x.iter().zip(&want).all(|(a, b)| a.0.to_lowercase() == *b));
                at.map_or(vec![true; want.len()], |at| each[at..at + want.len()].iter().map(|w| w.1 >= 0.5).collect())
            }
            Some((text, ..)) if self.engine == Engine::Game => matched(&want, &words(text)),
            _ => matched(&want, &words(self.free.as_deref().unwrap_or_default())),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Default)]
enum Mic {
    #[default]
    Off,
    Opening,
    On,
}

#[derive(Default)]
pub struct SpeechTab {
    group: usize,
    find: String,
    pick: usize,
    /// Windows, which also does all the talking.
    helper: Option<Helper>,
    /// The game's recogniser.
    ear: Option<Helper>,
    engine: Engine,
    devices: Vec<String>,
    /// The microphone the player picked. Empty for Windows' default.
    pub wanted: String,
    /// The wording the player picked for a kind.
    mine: BTreeMap<String, String>,
    /// Phrases the recogniser has accepted from this player.
    done: BTreeSet<String>,
    /// How every line went, and the state before the last try so that it can be taken back.
    tally: Tally,
    before: Option<(usize, Tally, bool)>,
    /// Leaves the line that works best for this player on its own.
    fixed: bool,
    /// Shows the results instead of a group.
    results: bool,
    sure: bool,
    /// Something new was heard and still has to be judged.
    fresh: bool,
    /// Move on by itself after a phrase was accepted.
    auto: bool,
    next_at: Option<Instant>,
    /// Shows the types that are not worth asking.
    poor: bool,
    scroll: bool,
    /// Kinds that show all their wordings.
    unfolded: BTreeSet<usize>,
    mic: Mic,
    mic_name: String,
    level: f32,
    /// When the microphone opened, until the first sound comes in.
    silent: Option<Instant>,
    problem: Option<(String, Instant)>,
    guess: Option<String>,
    last: Option<Try>,
    clip: bool,
    talking: bool,
    trouble: Option<String>,
}

const BLUE: Color32 = Color32::from_rgb(120, 190, 255);
const GREEN: Color32 = Color32::from_rgb(120, 230, 120);
const ORANGE: Color32 = Color32::from_rgb(250, 170, 90);
const NO_ENGLISH: &str = "In Windows settings open Time & language, Language, and add English (United States) with its speech option.";

pub const GROUPS: [(&str, &str); 4] = [
    ("Ghost commands", "Say these near the ghost, no item needed."),
    ("Spirit Box", "Any answer is the evidence, and every type has the same chance. So say one line again instead of looking for a new one."),
    ("Ouija Board", "Every question takes sanity. If you have no more left than it costs, the board breaks and a hunt starts. End with Goodbye."),
    ("Monkey Paw", "While holding the paw. Each wish has a price."),
];

impl SpeechTab {
    pub fn load(microphone: String, saved: &str) -> Self {
        let mut me = Self { wanted: microphone, group: 1, auto: true, ..Default::default() };
        for l in saved.lines() {
            match l.split_once('\t') {
                Some(("+", t)) => { me.done.insert(t.to_owned()); }
                Some(("auto", v)) => me.auto = v == "true",
                Some(("fixed", v)) => me.fixed = v == "true",
                Some((k @ ("log" | "word"), rest)) => me.tally.read(k, rest),
                Some((k, t)) => { me.mine.insert(k.to_owned(), t.to_owned()); }
                None => {}
            }
        }
        me
    }

    /// Shows one phrase, also when its type is folded away.
    pub fn jump(&mut self, all: &[Phrase], n: usize) {
        self.results = false;
        self.find.clear();
        self.group = all[n].group;
        if let Some(k) = ask::of(&all[n]) {
            self.poor |= !KINDS[k].useful();
            self.unfolded.insert(k);
        }
        self.go(Some(n));
    }

    /// The player's own choices and progress, to be saved.
    pub fn lines(&self) -> String {
        let mine = self.mine.iter().map(|(k, t)| format!("{k}\t{t}"));
        mine.chain(self.done.iter().map(|t| format!("+\t{t}"))).chain([format!("auto\t{}", self.auto)]).chain(self.fixed.then(|| "fixed\ttrue".to_owned())).chain(self.tally.save()).collect::<Vec<_>>().join("\n")
    }

    fn send(&mut self, ctx: &egui::Context, all: &[Phrase], data: &Path, engine: Engine, line: &str) -> bool {
        self.trouble = None;
        let slot = if engine == Engine::Game { &mut self.ear } else { &mut self.helper };
        let mut result = Ok(());
        if slot.is_none() {
            let ctx = ctx.clone();
            let list: Vec<String> = all.iter().map(|p| p.text.clone()).collect();
            let command = if engine == Engine::Game { Helper::game(data) } else { Ok(Helper::windows()) };
            match command.and_then(|c| Helper::start(c, &list, move || ctx.request_repaint())) {
                Ok(h) => *slot = Some(h),
                Err(e) => result = Err(e),
            }
        }
        if let Some(h) = slot {
            result = h.send(line);
        }
        if let Err(e) = result {
            self.stopped(engine);
            self.trouble = Some(format!("Speech did not start: {e}"));
            return false;
        }
        true
    }

    fn stopped(&mut self, engine: Engine) {
        if engine == Engine::Game {
            self.ear = None;
        } else {
            self.helper = None;
        }
        self.talking = false;
        if engine == self.engine {
            self.mic = Mic::Off;
            self.clip = false;
            self.guess = None;
        }
    }

    fn say(&mut self, ctx: &egui::Context, all: &[Phrase], data: &Path, line: String) {
        // The microphone must not take the loudspeaker for the player.
        if self.mic != Mic::Off {
            if let Some(e) = &mut self.ear {
                let _ = e.send("HUSH");
            }
        }
        self.talking = self.send(ctx, all, data, Engine::Windows, &line);
    }

    fn open(&mut self, ctx: &egui::Context, all: &[Phrase], data: &Path) {
        self.last = None;
        self.problem = None;
        self.level = 0.0;
        if self.engine == Engine::Game && !game_files(data).iter().all(|f| f.exists()) {
            self.trouble = Some("The game's recogniser was not found in its folder. Use Windows speech instead.".into());
            return;
        }
        let line = format!("OPEN\t{}", self.wanted);
        if self.send(ctx, all, data, self.engine, &line) {
            self.mic = Mic::Opening;
        }
    }

    /// Closes the microphone when the player looks at something else.
    pub fn leave(&mut self) {
        if self.mic != Mic::Off {
            self.mic = Mic::Off;
            self.guess = None;
            if let Some(h) = if self.engine == Engine::Game { &mut self.ear } else { &mut self.helper } {
                let _ = h.send("CLOSE");
            }
        }
    }

    fn take(&mut self) {
        for engine in [Engine::Windows, Engine::Game] {
            self.take_from(engine);
        }
    }

    fn take_from(&mut self, engine: Engine) {
        let Some(h) = (if engine == Engine::Game { &mut self.ear } else { &mut self.helper }) else { return };
        let mut all = Vec::new();
        let ended = loop {
            match h.got.try_recv() {
                Ok(m) => all.push(m),
                Err(e) => break e == std::sync::mpsc::TryRecvError::Disconnected,
            }
        };
        for m in all {
            match m {
                Msg::On if self.mic == Mic::Opening => {
                    self.mic = Mic::On;
                    self.silent = Some(Instant::now());
                }
                Msg::On | Msg::Off => {
                    // An old "on" can still arrive after the player closed it.
                    if m == Msg::Off && self.mic == Mic::On {
                        self.mic = Mic::Off;
                    }
                }
                Msg::Mic(n) => self.mic_name = n,
                Msg::Devices(d) => self.devices = d,
                Msg::Level(l) => {
                    self.level = l as f32 / 100.0;
                    if l >= 3 {
                        self.silent = None;
                    }
                }
                Msg::Problem(p) => self.problem = Some((p, Instant::now())),
                Msg::Voice => {
                    self.silent = None;
                    self.guess = Some(String::new());
                    self.problem = None;
                }
                Msg::Guess(g) => self.guess = Some(g),
                Msg::Heard(text, sure, each) => {
                    self.guess = None;
                    self.fresh = true;
                    self.last = Some(Try { pick: self.pick, engine, phrase: Some((text, sure, each)), free: (engine == Engine::Game).then(String::new) });
                }
                Msg::Unsure => {
                    self.guess = None;
                    // Windows still tells what it heard.
                    self.fresh |= engine == Engine::Game;
                    self.last = Some(Try { pick: self.pick, engine, phrase: None, free: (engine == Engine::Game).then(String::new) });
                }
                Msg::Free(t) => {
                    if let Some(l) = &mut self.last {
                        self.fresh |= l.phrase.is_none() && l.free.is_none() && !t.is_empty();
                        l.free = Some(t);
                    }
                }
                Msg::Clip => self.clip = true,
                Msg::Said => {
                    self.talking = false;
                    if let Some(e) = self.ear.as_mut().filter(|_| engine == Engine::Windows) {
                        let _ = e.send("WAKE");
                    }
                }
                Msg::NoVoice => self.trouble = Some(format!("Windows has no English voice. {NO_ENGLISH}")),
                Msg::NoRecogniser => {
                    self.mic = Mic::Off;
                    self.trouble = Some(format!("Windows has no English speech recognition. {NO_ENGLISH}"));
                }
                Msg::NoMic(e) => {
                    self.mic = Mic::Off;
                    self.trouble = Some(format!("The microphone could not be opened. Plug one in, or let desktop apps use it under Microphone access. ({e})"));
                }
                Msg::Error(e) => {
                    self.trouble = Some(format!("{}: {e}", if engine == Engine::Game { "The game's recogniser" } else { "Windows speech" }));
                    if self.mic == Mic::Opening {
                        self.mic = Mic::Off;
                    }
                }
            }
        }
        if ended {
            self.stopped(engine);
        }
    }

    /// The one line to say for a kind.
    fn line(&self, all: &[Phrase], kind: usize) -> Option<usize> {
        let find = |text: &str| all.iter().position(|p| p.group == KINDS[kind].group && ask::of(p) == Some(kind) && p.text.eq_ignore_ascii_case(text));
        if let Some(own) = self.mine.get(&slot(kind)).and_then(|t| find(t)) {
            return Some(own);
        }
        let usual = find(KINDS[kind].best).or_else(|| all.iter().position(|p| ask::of(p) == Some(kind)))?;
        if self.fixed {
            return Some(usual);
        }
        // Another wording has to be proven better by this player.
        let same = (0..all.len()).filter(|i| ask::of(&all[*i]) == Some(kind) && self.worked(&all[*i].text));
        let best = same.max_by(|a, b| self.trust(&all[*a].text).total_cmp(&self.trust(&all[*b].text)).then(b.cmp(a)));
        Some(best.filter(|b| self.trust(&all[*b].text) > self.trust(&all[usual].text)).unwrap_or(usual))
    }

    fn by(&self) -> char {
        if self.engine == Engine::Game { 'g' } else { 'w' }
    }

    fn worked(&self, text: &str) -> bool {
        self.tally.get(self.by(), text).map_or(self.done.contains(text), |l| l.good() > 0)
    }

    /// 0 to 1. A half for what was never tried, a bit more for a tick from before tries were counted.
    fn trust(&self, text: &str) -> f32 {
        self.tally.get(self.by(), text).map_or(if self.done.contains(text) { 0.6 } else { 0.5 }, |l| l.score())
    }

    /// What to say instead of a line that keeps being missed, with the same answer: what worked before, else something new.
    fn instead(&self, all: &[Phrase], i: usize) -> Option<usize> {
        let kind = ask::of(&all[i]).filter(|k| !KINDS[*k].best.is_empty())?;
        let own = self.trust(&all[i].text);
        let rank = |n: usize| {
            let t = &all[n].text;
            // New ones: few hard sounds, and not too short.
            (self.trust(t), -(traps(t).len() as f32) - if words(t).len() < 3 { 2.0 } else { 0.0 })
        };
        (0..all.len()).filter(|n| *n != i && ask::of(&all[*n]) == Some(kind) && !all[*n].text.eq_ignore_ascii_case(&all[i].text) && self.trust(&all[*n].text) > own)
            .max_by(|a, b| { let (a, b) = (rank(*a), rank(*b)); a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)) })
    }

    /// Notes how the last try went.
    fn judge(&mut self, all: &[Phrase]) {
        let (Some(t), Some(p)) = (&self.last, all.get(self.pick)) else { return };
        if t.pick != self.pick {
            return;
        }
        let right = t.right(&p.text);
        let heard = t.phrase.as_ref().map(|x| x.0.clone()).or(t.free.clone()).unwrap_or_default();
        // Breath and noise come in as one of these.
        if !right && ["the", "huh", "a", "uh", "hm", "hmm", "mm"].contains(&heard.trim().to_lowercase().as_str()) {
            return;
        }
        // Another line of the game, said word for word and not close to this one: that one gets it.
        let near = |x: &Phrase| words(&p.text).iter().filter(|w| words(&x.text).contains(w)).count() * 2 >= words(&p.text).len();
        if let Some(other) = all.iter().find(|x| !right && words(&x.text) == words(&heard) && !near(x)) {
            self.before = None;
            self.tally.add(self.by(), &other.text, true, "", []);
            self.done.insert(other.text.clone());
            return;
        }
        let marks: Vec<_> = words(&p.text).into_iter().zip(if right { vec![true; words(&p.text).len()] } else { t.marks(&p.text) }).collect();
        self.before = Some((self.pick, self.tally.clone(), self.done.contains(&p.text)));
        self.tally.add(self.by(), &p.text, right, &heard, marks);
        if right {
            self.done.insert(p.text.clone());
            self.next_at = self.auto.then(|| Instant::now() + Duration::from_millis(1600));
        }
    }

    /// "first try" or "4 of 5", with its colour.
    fn badge(&self, text: &str) -> Option<(String, Color32)> {
        let l = self.tally.get(self.by(), text)?;
        let n = l.tries.len();
        Some(if l.clean() { (if n == 1 { "first try".into() } else { format!("{n} of {n}") }, GREEN) } else { (format!("{} of {n}", l.good()), if l.poor() { ORANGE } else { Color32::GRAY }) })
    }

    pub fn show(&mut self, ui: &mut Ui, all: &[Phrase], data: &Path) {
        self.take();
        if std::mem::take(&mut self.fresh) {
            self.judge(all);
        }
        let find = self.find.trim().to_lowercase();
        ui.horizontal_wrapped(|ui| {
            for (i, g) in GROUPS.iter().enumerate() {
                if ui.selectable_label(self.group == i && find.is_empty() && !self.results, RichText::new(g.0).size(15.0)).clicked() {
                    self.results = false;
                    self.group = i;
                    self.find.clear();
                }
            }
            if ui.selectable_label(self.results, RichText::new("My results").size(15.0)).on_hover_text("What works for you, and what to say instead").clicked() {
                (self.results, self.sure) = (true, false);
                self.leave();
            }
            if ui.add(egui::TextEdit::singleline(&mut self.find).hint_text("find in all").desired_width(150.0)).changed() {
                self.results = false;
            }
        });
        if self.results {
            self.summary(ui, all);
            return;
        }
        ui.add(egui::Label::new(RichText::new(if find.is_empty() { GROUPS[self.group].1 } else { "Everything that fits, from all four." }).weak()).wrap());
        ui.separator();
        // (kind, line to say, its phrases), in the order of the table. New phrases of a later game come last.
        let mut kinds: Vec<(Option<usize>, Option<usize>, Vec<usize>)> = Vec::new();
        for g in (0..GROUPS.len()).filter(|g| !find.is_empty() || self.group == *g) {
            let mine: Vec<usize> = (0..all.len()).filter(|i| all[*i].group == g).collect();
            let fits = |i: &usize| all[*i].text.to_lowercase().contains(&find);
            for k in (0..KINDS.len()).filter(|k| KINDS[*k].group == g) {
                let of: Vec<usize> = mine.iter().copied().filter(|i| ask::of(&all[*i]) == Some(k)).filter(fits).collect();
                let line = if KINDS[k].best.is_empty() { None } else { self.line(all, k) };
                if !of.is_empty() {
                    kinds.push((Some(k), line, of));
                }
            }
            let rest: Vec<usize> = mine.iter().copied().filter(|i| ask::of(&all[*i]).is_none()).filter(fits).collect();
            if !rest.is_empty() {
                kinds.push((None, None, rest));
            }
        }
        let worth = |k: &Option<usize>| k.is_none_or(|k| KINDS[k].useful());
        let lines: Vec<usize> = kinds.iter().filter(|k| worth(&k.0)).flat_map(|k| k.1.map_or(k.2.clone(), |l| vec![l])).collect();
        let good = lines.iter().filter(|i| self.done.contains(&all[**i].text)).count();
        // Types that are not worth asking go last, behind one button.
        kinds.sort_by_key(|k| !worth(&k.0));
        let poor = kinds.iter().filter(|k| !worth(&k.0)).count();
        if find.is_empty() && !self.poor {
            kinds.retain(|k| worth(&k.0));
        }
        // While searching everything that fits shows, else the line of each type and what is unfolded.
        for (k, line, of) in &mut kinds {
            if let (Some(k), Some(l), true) = (*k, *line, find.is_empty()) {
                if self.unfolded.contains(&k) {
                    of.retain(|i| *i != l);
                    of.insert(0, l);
                } else {
                    // The one that is open stays, also when another one became the line to say.
                    of.retain(|i| *i == l || *i == self.pick);
                    of.sort_by_key(|i| *i != l);
                }
            }
        }
        let rows: Vec<usize> = kinds.iter().flat_map(|k| k.2.iter().copied()).collect();
        if !rows.contains(&self.pick) {
            // Folding away the picked wording moves on to the line of its type.
            let kind = all.get(self.pick).and_then(ask::of);
            self.pick = kinds.iter().find(|k| kind.is_some() && k.0 == kind).map(|k| k.2[0]).or(rows.first().copied()).unwrap_or(0);
        }
        let at = rows.iter().position(|i| *i == self.pick).unwrap_or(0);
        if !ui.ctx().text_edit_focused() {
            let (up, down, mic, hear) = ui.input(|i| {
                let on = |k| i.modifiers.is_none() && i.key_pressed(k);
                (on(Key::W), on(Key::S), on(Key::F), on(Key::R))
            });
            if up || down {
                self.go(rows.get(if down { at + 1 } else { at.saturating_sub(1) }).copied());
            }
            let ctx = ui.ctx().clone();
            if mic {
                self.switch(&ctx, all, data);
            }
            if let Some(p) = all.get(self.pick).filter(|_| hear && !self.talking) {
                self.say(&ctx, all, data, format!("SAY\t0\t{}", p.text));
            }
        }
        if let Some(t) = self.next_at {
            if t <= Instant::now() {
                self.next_at = None;
                self.go(rows.get(at + 1).copied());
            } else {
                ui.ctx().request_repaint_after(t - Instant::now());
            }
        }
        let half = (ui.available_width() * 0.48).clamp(200.0, 520.0);
        ui.horizontal_top(|ui| {
            ui.vertical(|ui| {
                ui.set_width(half);
                if find.is_empty() {
                    let part = good as f32 / lines.len().max(1) as f32;
                    ui.add(egui::ProgressBar::new(part).text(format!("{good} of {} lines accepted from you", lines.len())).desired_height(16.0));
                }
                egui::ScrollArea::vertical().id_salt("phrases").auto_shrink(false).show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 5.0;
                    let mut told = false;
                    for (kind, line, of) in &kinds {
                        if !worth(kind) && !told && find.is_empty() {
                            told = true;
                            ui.add_space(4.0);
                            if ui.button(format!("Hide {poor} types not worth asking")).clicked() {
                                self.poor = false;
                            }
                        }
                        for i in of {
                            self.card(ui, all, *i, *kind, line.is_none() || *line == Some(*i), find.is_empty());
                        }
                    }
                    if poor > 0 && find.is_empty() && !told {
                        ui.add_space(4.0);
                        if ui.button(format!("Show {poor} types not worth asking")).clicked() {
                            self.poor = true;
                        }
                    }
                    if rows.is_empty() {
                        ui.weak("Nothing found");
                    }
                });
            });
            ui.separator();
            ui.vertical(|ui| {
                egui::ScrollArea::vertical().id_salt("lesson").auto_shrink(false).show(ui, |ui| {
                    if let Some(p) = all.get(self.pick).filter(|_| !rows.is_empty()) {
                        self.lesson(ui, p, all, &rows, data);
                    }
                });
            });
        });
    }

    fn go(&mut self, to: Option<usize>) {
        if let Some(i) = to.filter(|i| *i != self.pick) {
            self.pick = i;
            self.scroll = true;
            self.next_at = None;
        }
    }

    fn switch(&mut self, ctx: &egui::Context, all: &[Phrase], data: &Path) {
        if self.mic == Mic::Off {
            self.open(ctx, all, data);
        } else {
            self.leave();
        }
    }

    /// One phrase in the list. The whole card can be clicked.
    fn card(&mut self, ui: &mut Ui, all: &[Phrase], i: usize, kind: Option<usize>, main: bool, fold: bool) {
        let (p, k) = (&all[i], kind.map(|k| &KINDS[k]));
        let skip = k.is_some_and(|k| k.gives == ask::SKIP);
        let more = kind.filter(|k| main && fold && !KINDS[*k].best.is_empty()).map_or(0, |k| all.iter().filter(|p| ask::of(p) == Some(k)).count() - 1);
        let indent = if main { 0.0 } else { 18.0 };
        let wide = ui.available_width() - 10.0 - indent;
        let picked = self.pick == i;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            ui.add_space(indent);
            let about = k.filter(|_| main).map(|k| {
                let mut job = egui::text::LayoutJob::default();
                job.append(k.name, 0.0, egui::TextFormat::simple(FontId::proportional(12.5), if skip { Color32::GRAY } else { BLUE }));
                job.append(k.gives, 8.0, egui::TextFormat::simple(FontId::proportional(12.5), if skip { ORANGE } else { ui.visuals().text_color() }));
                job.wrap.max_width = wide - 38.0;
                ui.painter().layout_job(job)
            });
            let tall = about.as_ref().map_or(28.0, |g| 37.0 + g.size().y);
            let (area, touch) = ui.allocate_exact_size(Vec2::new(wide, tall), Sense::click());
            if picked && std::mem::take(&mut self.scroll) {
                ui.scroll_to_rect(area.expand(8.0), None);
            }
            let line = if picked { Stroke::new(2.0, BLUE) } else { ui.visuals().widgets.noninteractive.bg_stroke };
            let fill = if touch.hovered() { ui.visuals().widgets.hovered.weak_bg_fill } else { ui.visuals().faint_bg_color };
            ui.painter().rect(area, 6.0, fill, line, egui::StrokeKind::Inside);
            let y = area.min.y + if main { 17.0 } else { 14.0 };
            // A tick, drawn because not every font has one.
            let c = egui::pos2(area.min.x + 16.0, y);
            if self.done.contains(&p.text) {
                ui.painter().line_segment([c + Vec2::new(-5.0, 0.0), c + Vec2::new(-1.0, 4.0)], Stroke::new(2.0, GREEN));
                ui.painter().line_segment([c + Vec2::new(-1.0, 4.0), c + Vec2::new(6.0, -5.0)], Stroke::new(2.0, GREEN));
            } else {
                ui.painter().circle_stroke(c, 4.0, Stroke::new(1.0, Color32::GRAY));
            }
            let colour = if main && !skip { ui.visuals().strong_text_color() } else { ui.visuals().text_color() };
            ui.painter().text(egui::pos2(area.min.x + 30.0, y), Align2::LEFT_CENTER, &p.text, FontId::proportional(if main { 15.5 } else { 13.5 }), colour);
            if let Some(g) = about {
                ui.painter().galley(egui::pos2(area.min.x + 30.0, area.min.y + 29.0), g, Color32::WHITE);
            }
            let mut right = area.max.x - 8.0;
            if let (Some(kind), 1..) = (kind, more) {
                let open = self.unfolded.contains(&kind);
                let text = if open { "less".to_owned() } else { format!("+{more} same") };
                let g = ui.painter().layout_no_wrap(text, FontId::proportional(12.0), ui.visuals().text_color());
                let b = egui::Rect::from_center_size(egui::pos2(right - g.size().x / 2.0 - 6.0, y), g.size() + Vec2::new(12.0, 6.0));
                let hit = ui.interact(b, ui.scope_id().with(("more", i)), Sense::click()).on_hover_text("Other wordings with the same answer");
                ui.painter().rect_filled(b, 4.0, if hit.hovered() { ui.visuals().widgets.hovered.bg_fill } else { ui.visuals().widgets.inactive.bg_fill });
                ui.painter().galley(b.min + Vec2::new(6.0, 3.0), g, Color32::WHITE);
                if hit.clicked() && !self.unfolded.remove(&kind) {
                    self.unfolded.insert(kind);
                }
                right = b.min.x - 8.0;
            }
            if let Some((text, colour)) = self.badge(&p.text) {
                let g = ui.painter().layout_no_wrap(text, FontId::proportional(12.0), colour);
                let at = egui::pos2(right - g.size().x, y - g.size().y / 2.0);
                right = at.x - 10.0;
                ui.painter().galley(at, g, colour);
            }
            if let Some(c) = k.filter(|_| main).and_then(|k| k.cost) {
                let (text, colour) = if c == 0 { ("free".to_owned(), GREEN) } else { (format!("-{c} sanity"), if c >= 20 { ORANGE } else { Color32::GRAY }) };
                ui.painter().text(egui::pos2(right, y), Align2::RIGHT_CENTER, text, FontId::proportional(12.0), colour);
            }
            if touch.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                self.pick = i;
                self.next_at = None;
            }
        });
    }

    fn lesson(&mut self, ui: &mut Ui, p: &Phrase, all: &[Phrase], rows: &[usize], data: &Path) {
        let ctx = ui.ctx().clone();
        // The phrase itself, coloured by how the last try went.
        let marks = self.last.as_ref().filter(|t| t.pick == self.pick && (t.phrase.is_some() || t.free.is_some())).map(|t| t.marks(&p.text));
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 7.0;
            let mut n = 0;
            for w in p.text.split_whitespace() {
                let counts = w.chars().any(|c| c.is_alphabetic());
                let c = match marks.as_ref().filter(|_| counts).and_then(|m| m.get(n)) {
                    Some(true) => GREEN,
                    Some(false) => ORANGE,
                    None => ui.visuals().strong_text_color(),
                };
                n += counts as usize;
                ui.label(RichText::new(w).size(24.0).color(c));
            }
        });
        ui.label(RichText::new(spelled(&p.text)).size(18.0).color(BLUE));
        if let Some(k) = ask::of(p).filter(|k| !KINDS[*k].best.is_empty() && self.line(all, *k) != Some(self.pick)) {
            ui.horizontal_wrapped(|ui| {
                ui.weak(format!("Same answer as \"{}\".", self.line(all, k).map_or("", |i| &all[i].text)));
                if ui.small_button("Make this my line").on_hover_text("For when the game understands you better with this wording").clicked() {
                    self.mine.insert(slot(k), p.text.clone());
                }
            });
        }
        let busy = self.talking;
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            ui.add_enabled_ui(!busy, |ui| {
                if ui.button("Hear it (R)").clicked() {
                    self.say(&ctx, all, data, format!("SAY\t0\t{}", p.text));
                }
                if ui.button("Slow").clicked() {
                    self.say(&ctx, all, data, format!("SAY\t-6\t{}", p.text));
                }
                if ui.add_enabled(self.clip, egui::Button::new("Hear myself")).on_hover_text("Plays what the microphone just recorded").clicked() {
                    self.talking = self.send(&ctx, all, data, self.engine, "MINE");
                }
            });
            let at = rows.iter().position(|i| *i == self.pick).unwrap_or(0);
            if ui.add_enabled(at > 0, egui::Button::new("Back (W)")).clicked() {
                self.go(Some(rows[at - 1]));
            }
            if ui.add_enabled(at + 1 < rows.len(), egui::Button::new("Next (S)")).clicked() {
                self.go(Some(rows[at + 1]));
            }
        });
        ui.add_space(6.0);
        self.mic_box(ui, p, all, data);
        self.advice(ui, p, all);
        self.mic_settings(ui, all, data);
        ui.add_space(6.0);
        egui::Grid::new("words").num_columns(4).spacing([14.0, 4.0]).striped(true).show(ui, |ui| {
            let mut seen = Vec::new();
            for w in words(&p.text) {
                if seen.contains(&w) {
                    continue;
                }
                let x = word(&w);
                ui.strong(&w);
                ui.label(x.map_or("", |x| x.2));
                ui.weak(x.map_or(String::new(), |x| format!("/{}/", x.1)));
                if ui.add_enabled(!busy, egui::Button::new("Slow").small()).clicked() {
                    self.say(&ctx, all, data, format!("SAY\t-6\t{w}"));
                }
                ui.end_row();
                seen.push(w);
            }
        });
        ui.add_space(6.0);
        let tips = traps(&p.text);
        if !tips.is_empty() {
            ui.strong("Watch out for");
            for t in tips {
                ui.label(format!("•  {t}"));
            }
        }
        ui.add_space(6.0);
        ui.label(RichText::new("CAPITALS = louder. ê = e in \"emas\", é = e in \"enak\", ii and uu = longer.").weak());
    }

    fn choice(&mut self, ui: &mut Ui) {
        let mut on = !self.fixed;
        ui.checkbox(&mut on, "Use the wording that works best for me").on_hover_text("Each type shows the line you are understood best with. Off: always the usual line. A line you made yours stays either way.");
        self.fixed = !on;
    }

    /// How this line goes, and something else to say when it does not.
    fn advice(&mut self, ui: &mut Ui, p: &Phrase, all: &[Phrase]) {
        let Some(l) = self.tally.get(self.by(), &p.text).cloned() else { return };
        ui.add_space(4.0);
        let mut back = false;
        ui.horizontal_wrapped(|ui| {
            let (area, _) = ui.allocate_exact_size(Vec2::new(l.tries.len() as f32 * 13.0, 18.0), Sense::hover());
            for (n, ok) in l.tries.iter().enumerate() {
                let c = area.left_center() + Vec2::new(6.0 + n as f32 * 13.0, 0.0);
                if *ok { ui.painter().circle_filled(c, 4.5, GREEN); } else { ui.painter().circle_stroke(c, 4.0, Stroke::new(1.5, ORANGE)); }
            }
            if l.clean() {
                ui.colored_label(GREEN, if l.tries.len() == 1 { "Accepted at the first try. Use this one.".to_owned() } else { format!("Accepted {} times, never missed. Use this one.", l.tries.len()) });
            } else {
                ui.label(format!("Accepted {} of {}", l.good(), l.tries.len()));
            }
            back = self.before.as_ref().is_some_and(|b| b.0 == self.pick) && ui.small_button("Do not count the last one").on_hover_text("For a cough, another voice, or when you said something else").clicked();
        });
        if back {
            if let Some((_, tally, done)) = self.before.take() {
                self.tally = tally;
                if !done {
                    self.done.remove(&p.text);
                }
                (self.last, self.next_at) = (None, None);
            }
            return;
        }
        if !l.poor() {
            return;
        }
        if let Some(i) = self.instead(all, self.pick) {
            let text = &all[i].text;
            let why = match self.badge(text) {
                Some((b, _)) => format!("({b} for you)"),
                None if self.done.contains(text) => "(accepted before)".into(),
                None => "(not tried yet)".into(),
            };
            ui.horizontal_wrapped(|ui| {
                ui.colored_label(ORANGE, "This one keeps missing. Same answer:");
                if ui.button(RichText::new(text).strong()).clicked() {
                    self.go(Some(i));
                }
                ui.weak(why);
            });
        } else if words(&p.text).len() < 3 && self.engine == Engine::Game {
            ui.colored_label(ORANGE, "Short, so there is little to recognise. The game also finds it inside a longer sentence: say something before or after it.");
        }
    }

    /// What works for this player.
    // report card. pls show ur parents
    fn summary(&mut self, ui: &mut Ui, all: &[Phrase]) {
        let by = self.by();
        let (good, tries) = self.tally.all(by).fold((0, 0), |s, l| (s.0 + l.1.good(), s.1 + l.1.tries.len()));
        ui.horizontal_wrapped(|ui| {
            ui.weak(format!("Heard by {}. It counts what you practise here, it cannot see your tries in the game.", if by == 'g' { "the game's recogniser" } else { "Windows speech" }));
        });
        ui.horizontal_wrapped(|ui| {
            self.choice(ui);
            if tries > 0 {
                let text = if self.sure { "Click again to forget all of it" } else { "Start over" };
                if ui.button(text).clicked() {
                    if self.sure {
                        self.tally.forget(by);
                        self.before = None;
                    }
                    self.sure = !self.sure;
                }
            }
        });
        ui.separator();
        if tries == 0 {
            ui.add_space(8.0);
            ui.heading("Nothing counted yet");
            ui.label("Open a group above, turn on the microphone (F) and say the lines. Each try is counted here: what works at the first try, what keeps missing, and what to say instead.");
            return;
        }
        // For each type the line to say, then what is still open.
        let (mut use_, mut drop, mut open) = (Vec::new(), Vec::new(), Vec::new());
        for (k, kind) in KINDS.iter().enumerate().filter(|k| k.1.useful()) {
            let of: Vec<usize> = (0..all.len()).filter(|i| ask::of(&all[*i]) == Some(k)).collect();
            let main: Vec<usize> = if kind.best.is_empty() { of } else { self.line(all, k).into_iter().collect() };
            for i in main {
                match self.tally.get(by, &all[i].text) {
                    Some(l) if l.poor() => {}
                    Some(l) if l.good() > 0 => use_.push((i, l.clean(), l.score())),
                    _ => open.push(i),
                }
            }
        }
        use_.sort_by(|a, b| b.1.cmp(&a.1).then(b.2.total_cmp(&a.2)));
        for (text, l) in self.tally.all(by).filter(|l| l.1.poor()) {
            if let Some(i) = all.iter().position(|p| p.text == text) {
                drop.push((i, l.heard.clone(), self.instead(all, i)));
            }
        }
        let hard: Vec<(String, u32, u32)> = self.tally.hard(by).into_iter().take(12).map(|w| (w.0.to_owned(), w.1, w.2)).collect();
        let length = self.tally.by_length(by);
        let mut to = None;
        let blocks: Vec<u8> = [(0, true), (1, !drop.is_empty()), (2, !hard.is_empty()), (3, length.iter().filter(|l| l.1 > 2).count() > 1), (4, !open.is_empty())].into_iter().filter(|b| b.1).map(|b| b.0).collect();
        egui::ScrollArea::vertical().id_salt("results").auto_shrink(false).show(ui, |ui| {
            let cols = flow::columns(ui, 420.0, 3);
            flow::flow(ui, "results", cols, blocks.len(), &mut |ui, n| flow::card(ui, |ui| {
                let head = |ui: &mut Ui, text: &str, c: Color32| { ui.label(RichText::new(text).strong().size(16.0).color(c)); };
                match blocks[n] {
                    0 => {
                        head(ui, "Say these", GREEN);
                        ui.weak(format!("{good} of {tries} tries accepted"));
                        if use_.is_empty() {
                            ui.label("Nothing accepted yet.");
                        }
                        for (i, ..) in &use_ {
                            self.result(ui, all, *i, &mut to);
                        }
                    }
                    1 => {
                        head(ui, "Say something else", ORANGE);
                        for (i, heard, other) in &drop {
                            self.result(ui, all, *i, &mut to);
                            ui.horizontal_wrapped(|ui| {
                                ui.add_space(14.0);
                                ui.weak(if heard.is_empty() { "heard as nothing".to_owned() } else { format!("heard as \"{heard}\"") });
                                if let Some(o) = other {
                                    ui.label("say");
                                    if ui.small_button(&all[*o].text).on_hover_text("Same answer from the ghost").clicked() {
                                        to = Some(*o);
                                    }
                                    ui.weak(if self.worked(&all[*o].text) { "works for you" } else { "not tried yet" });
                                } else {
                                    ui.weak("no other wording, so practise it");
                                }
                            });
                        }
                    }
                    2 => {
                        head(ui, "Words that get lost", ORANGE);
                        egui::Grid::new("lost words").num_columns(4).spacing([14.0, 4.0]).show(ui, |ui| {
                            for (w, lost, said) in &hard {
                                let x = word(w);
                                ui.strong(w);
                                ui.colored_label(BLUE, x.map_or("", |x| x.2));
                                ui.weak(x.map_or(String::new(), |x| format!("/{}/", x.1)));
                                ui.label(format!("lost {lost} of {said}"));
                                ui.end_row();
                            }
                        });
                    }
                    3 => {
                        head(ui, "Short or long?", BLUE);
                        for (name, (ok, all)) in ["1 or 2 words", "3 or 4 words", "5 words and more"].into_iter().zip(length).filter(|l| l.1.1 > 0) {
                            ui.horizontal(|ui| {
                                ui.add_sized([120.0, 18.0], egui::Label::new(name).halign(egui::Align::Min));
                                ui.add(egui::ProgressBar::new(ok as f32 / all as f32).desired_height(14.0).desired_width((ui.available_width() - 90.0).max(60.0)));
                                ui.label(format!("{ok} of {all}"));
                            });
                        }
                        ui.weak("From your own tries. The game takes a line inside a longer sentence too.");
                    }
                    _ => {
                        head(ui, "Not tried yet", Color32::GRAY);
                        ui.horizontal_wrapped(|ui| {
                            for i in &open {
                                if ui.small_button(&all[*i].text).on_hover_text(GROUPS[all[*i].group].0).clicked() {
                                    to = Some(*i);
                                }
                            }
                        });
                    }
                }
            }));
        });
        if let Some(i) = to {
            self.jump(all, i);
        }
    }

    /// One line of the results: the phrase, what it is for, and how it went.
    fn result(&self, ui: &mut Ui, all: &[Phrase], i: usize, to: &mut Option<usize>) {
        let p = &all[i];
        let (area, touch) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 22.0), Sense::click());
        if touch.hovered() {
            ui.painter().rect_filled(area, 4.0, ui.visuals().widgets.hovered.weak_bg_fill);
        }
        let mut end = area.right() - 4.0;
        if let Some((text, c)) = self.badge(&p.text) {
            end = ui.painter().text(egui::pos2(end, area.center().y), Align2::RIGHT_CENTER, text, FontId::proportional(12.5), c).left() - 12.0;
        }
        let r = ui.painter().text(area.left_center() + Vec2::new(4.0, 0.0), Align2::LEFT_CENTER, &p.text, FontId::proportional(14.5), ui.visuals().strong_text_color());
        let about = format!("{}{}", GROUPS[p.group].0, ask::of(p).map_or(String::new(), |k| format!(": {}", KINDS[k].name)));
        let clip = egui::Rect::from_min_max(egui::pos2(r.right() + 10.0, area.top()), egui::pos2(end, area.bottom()));
        ui.painter().with_clip_rect(clip.intersect(ui.clip_rect())).text(clip.left_center(), Align2::LEFT_CENTER, about, FontId::proportional(12.0), ui.visuals().weak_text_color());
        if touch.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text("Practise it").clicked() {
            *to = Some(i);
        }
    }

    fn mic_settings(&mut self, ui: &mut Ui, all: &[Phrase], data: &Path) {
        let ctx = ui.ctx().clone();
        ui.checkbox(&mut self.auto, "Go to the next line when this one is accepted");
        self.choice(ui);
        egui::CollapsingHeader::new("Microphone settings").id_salt("mic settings").show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.weak("Understood by");
                let before = self.engine;
                ui.selectable_value(&mut self.engine, Engine::Game, "the game's Vosk")
                    .on_hover_text("The recogniser and English model from your game folder, with the game's phrase list and matching. Same as Vosk in the game's voice options.");
                ui.selectable_value(&mut self.engine, Engine::Windows, "Windows speech").on_hover_text("For when you picked Windows in the game's voice options");
                if before != self.engine {
                    let (now, was) = (self.engine, self.mic != Mic::Off);
                    self.engine = before;
                    self.leave();
                    self.engine = now;
                    (self.last, self.clip, self.trouble) = (None, false, None);
                    self.devices.clear();
                    if was {
                        self.open(&ctx, all, data);
                    }
                }
            });
            if self.mic == Mic::On {
                if self.engine == Engine::Game {
                    let mut pick = self.mic_name.clone();
                    egui::ComboBox::from_id_salt("microphone").selected_text(&self.mic_name).width(260.0).show_ui(ui, |ui| {
                        for d in &self.devices {
                            ui.selectable_value(&mut pick, d.clone(), d);
                        }
                    });
                    if pick != self.mic_name {
                        self.mic_name = pick.clone();
                        self.wanted = pick;
                        self.open(&ctx, all, data);
                    }
                } else if !self.mic_name.is_empty() {
                    ui.weak(format!("Microphone: {}", self.mic_name));
                }
            } else {
                ui.weak("Turn the microphone on to pick another one.");
            }
                ui.horizontal(|ui| {
                    if ui.small_button("Sound settings").on_hover_text("Opens Windows' sound settings, to pick the default input or turn it up").clicked() {
                        settings("ms-settings:sound");
                    }
                    if ui.small_button("Microphone access").on_hover_text("Opens Windows' privacy settings").clicked() {
                        settings("ms-settings:privacy-microphone");
                    }
                });
        });
    }

    /// The microphone: always shows whether it is open, whether sound comes in, and what was understood.
    fn mic_box(&mut self, ui: &mut Ui, p: &Phrase, all: &[Phrase], data: &Path) {
        let (green, orange) = (GREEN, ORANGE);
        let ctx = ui.ctx().clone();
        egui::Frame::group(ui.style()).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                let text = if self.mic == Mic::Off { "Turn on microphone (F)" } else { "Turn off microphone (F)" };
                if ui.add(egui::Button::new(RichText::new(text).size(16.0)).min_size(Vec2::new(170.0, 32.0))).clicked() {
                    self.switch(&ctx, all, data);
                }
                match self.mic {
                    Mic::Off => { ui.weak("Then just talk."); }
                    Mic::Opening => {
                        ui.spinner();
                        ui.label("Starting, do not speak yet...");
                    }
                    Mic::On if self.talking => { ui.weak("Paused while the sound plays"); }
                    Mic::On => { ui.colored_label(green, "Listening, just talk"); }
                }
            });
            if self.mic == Mic::On {
                ctx.request_repaint_after(Duration::from_millis(100));
                let (bar, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 10.0), egui::Sense::hover());
                ui.painter().rect_filled(bar, 4.0, ui.visuals().extreme_bg_color);
                let full = egui::Rect::from_min_size(bar.min, Vec2::new(bar.width() * self.level.clamp(0.0, 1.0), bar.height()));
                ui.painter().rect_filled(full, 4.0, green);
                let silent = self.silent.is_some_and(|t| t.elapsed() > Duration::from_secs(4)) && !self.talking;
                let problem = self.problem.as_ref().filter(|p| p.1.elapsed() < Duration::from_secs(4)).and_then(|p| match p.0.as_str() {
                    "TooSoft" => Some("Too quiet. Come closer or turn the microphone up."),
                    "TooLoud" => Some("Too loud. Move back a little."),
                    "TooFast" => Some("Too fast. Slow down a little."),
                    "TooSlow" => Some("Too slow. Say it in one go."),
                    "TooNoisy" => Some("A lot of background noise."),
                    _ => None,
                });
                if silent {
                    ui.colored_label(orange, "No sound is coming in. If you are speaking, pick another one in the settings below, or check that it is not muted.");
                } else if let Some(t) = problem {
                    ui.colored_label(orange, t);
                }
            }
            if let Some(t) = &self.trouble {
                ui.colored_label(orange, t);
            }
            // What it understood. While the player talks this fills in live.
            if let Some(g) = &self.guess {
                ui.separator();
                ui.weak("Hearing you...");
                ui.label(RichText::new(if g.is_empty() { "..." } else { g }).size(18.0));
                return;
            }
            let Some(t) = self.last.as_ref().filter(|t| t.pick == self.pick) else { return };
            ui.separator();
            let right = t.right(&p.text);
            if let (Engine::Game, Some((text, _, each))) = (t.engine, &t.phrase) {
                ui.weak("The game would hear");
                ui.label(RichText::new(text).size(20.0).color(if right { green } else { orange }));
                if right {
                    ui.colored_label(green, "Accepted. The game takes this.");
                } else if let Some(x) = all.iter().filter(|x| holds(text, &x.text)).max_by_key(|x| x.text.len()) {
                    ui.colored_label(orange, format!("Not this phrase. The game would take it as \"{}\".", x.text));
                } else {
                    ui.colored_label(orange, "Not accepted. The orange words above did not come across.");
                }
                let weak = each.iter().filter(|w| w.1 < 0.8 && words(&p.text).contains(&w.0)).min_by(|a, b| a.1.total_cmp(&b.1));
                if let Some(w) = weak {
                    ui.label(format!("Weakest word: {} ({:.0}% sure)", w.0, w.1 * 100.0));
                }
                return;
            }
            match (&t.phrase, &t.free) {
                (Some((_, sure, each)), _) if right => {
                    let good = *sure >= 0.7;
                    ui.label(RichText::new(if good { "Good, it understood you" } else { "Understood, but not clearly" }).size(18.0).color(if good { green } else { orange }));
                    ui.label(format!("{:.0}% sure", sure * 100.0));
                    if let Some(w) = each.iter().min_by(|a, b| a.1.total_cmp(&b.1)).filter(|w| w.1 < 0.8) {
                        ui.label(format!("Weakest word: {} ({:.0}%)", w.0, w.1 * 100.0));
                    }
                }
                (_, None) => { ui.weak("Working out what you said..."); }
                (None, Some(f)) if f.is_empty() => {
                    ui.label(RichText::new("It heard you, but no clear words").size(18.0).color(orange));
                    ui.label("Say the whole phrase a bit louder and finish each word.");
                }
                _ => { ui.label(RichText::new("Not yet, try again").size(18.0).color(orange)); }
            }
            if let Some(f) = t.free.as_ref().filter(|f| !f.is_empty()) {
                ui.label(format!("You said: {f}"));
            }
            if let Some((x, ..)) = t.phrase.as_ref().filter(|_| !right) {
                ui.label(format!("Closest game phrase: {x}"));
            }
        });
    }
}

/// Opens a page of Windows' settings.
fn settings(page: &str) {
    let _ = Command::new("explorer.exe").arg(page).spawn();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spelling() {
        assert_eq!(spelled("Where are you?"), "wér ar yu");
        assert_eq!(spelled("Throw something"), "throu SAMthing");
        assert!(traps("Throw something")[0].contains("throw, something"));
        let mut w: Vec<_> = WORDS.iter().map(|w| w.0).collect();
        w.sort();
        w.dedup();
        assert_eq!(w.len(), WORDS.len());
    }

    #[test]
    fn answers() {
        assert_eq!(parse("HEARD\t0.91\tOpen a door\tOpen\t0.9\ta\t0.5\r"), Some(Msg::Heard("Open a door".into(), 0.91, vec![("Open".into(), 0.9), ("a".into(), 0.5)])));
        assert_eq!(parse("FREE\t"), Some(Msg::Free(String::new())));
        assert_eq!(parse("something else"), None);
    }

    #[test]
    fn words_that_came_across() {
        let t = Try { free: Some("were are you".into()), ..Default::default() };
        assert_eq!(t.marks("Where are you?"), [false, true, true]);
        let t = Try { phrase: Some(("Where are you".into(), 0.6, vec![("Where".into(), 0.3), ("are".into(), 0.9), ("you".into(), 0.9)])), ..Default::default() };
        assert!(t.right("Where are you?"));
        assert_eq!(t.marks("Where are you?"), [false, true, true]);
        assert_eq!(matched(&words("give us a sign"), &words("a sign give us a")), [true, true, true, false]);
    }

    #[test]
    fn one_line_per_type() {
        let p = |key: &str, text: &str| Phrase { group: 2, key: key.into(), text: text.into() };
        let all = [p("Ouija_Age1", "How old are you"), p("Ouija_Age2", "What is your age"), p("Ouija_End", "Goodbye")];
        let k = ask::of(&all[1]).unwrap();
        assert_eq!(SpeechTab::default().line(&all, k), Some(0));
        let t = SpeechTab::load(String::new(), "2/Age\tWhat is your age");
        assert_eq!(t.line(&all, k), Some(1));
        assert_eq!(t.lines(), "2/Age\tWhat is your age\nauto\ttrue");
        // What this player is understood with takes over, unless told not to.
        let mut t = SpeechTab::load(String::new(), "log\tg\t11\t\tWhat is your age");
        assert_eq!(t.line(&all, k), Some(1));
        t.fixed = true;
        assert_eq!(t.line(&all, k), Some(0));
        // A line that keeps missing leads to another wording.
        let t = SpeechTab::load(String::new(), "log\tg\t000\thow all are you\tHow old are you");
        assert_eq!(t.instead(&all, 0), Some(1));
        assert_eq!(t.line(&all, k), Some(0));
        let t = SpeechTab::load(String::new(), "+\tGoodbye\nauto\tfalse");
        assert!(t.done.contains("Goodbye") && !t.auto);
    }

    #[test]
    fn who_gets_the_try() {
        let p = |t: &str| Phrase { group: 1, key: format!("Q_{t}"), text: t.into() };
        let all = [p("Where are you"), p("How old are you"), p("Give us a sign"), p("Are you here")];
        let mut t = SpeechTab::default();
        let hear = |t: &mut SpeechTab, text: &str| {
            t.last = Some(Try { phrase: Some((text.into(), 0.9, vec![])), free: Some(String::new()), ..Default::default() });
            t.judge(&all);
        };
        hear(&mut t, "huh");
        assert!(t.tally.get('g', "Where are you").is_none());
        // Meant for another line.
        hear(&mut t, "give us a sign");
        assert!(t.tally.get('g', "Where are you").is_none() && t.tally.get('g', "Give us a sign").unwrap().clean());
        // Misheard.
        hear(&mut t, "are you here");
        hear(&mut t, "where a you");
        assert_eq!(t.tally.get('g', "Where are you").unwrap().tries, [false, false]);
        assert_eq!(t.instead(&all, 0), Some(2));
        assert_eq!(t.line(&all, ask::of(&all[0]).unwrap()), Some(2));
    }

    #[test]
    fn the_games_rule() {
        let heard = |t: &str| Try { phrase: Some((t.into(), 1.0, vec![])), ..Default::default() };
        assert!(heard("can you throw something leave").right("Throw something"));
        assert!(!heard("throw some thing").right("Throw something"));
        assert_eq!(heard("where a you").marks("Where are you"), [true, false, true]);
    }

    /// Lets Windows talk to itself through files, over the same path as the microphone.
    #[cfg(windows)]
    #[test]
    fn windows_speech() {
        let list = ["Open a door", "Where are you", "Throw something"].map(str::to_owned);
        let mut h = Helper::start(Helper::windows(), &list, || ()).unwrap();
        let until = |h: &mut Helper, line: &str, end: fn(&Msg) -> bool| {
            println!("> {line}");
            h.send(line).unwrap();
            let mut all = Vec::new();
            loop {
                let m = h.got.recv_timeout(Duration::from_secs(60)).expect("no answer");
                if !matches!(m, Msg::Level(_)) {
                    println!("{m:?}");
                }
                all.push(m);
                if end(all.last().unwrap()) {
                    return all;
                }
            }
        };
        for (n, (text, known)) in [("Where are you", true), ("Bananas are my breakfast", false), ("Throw something", true)].into_iter().enumerate() {
            let wav = std::env::temp_dir().join(format!("phasmo-test-{n}.wav"));
            let said = until(&mut h, &format!("SAVE\t{}\t{text}", wav.display()), |m| *m == Msg::Said);
            if said.contains(&Msg::NoVoice) {
                return;
            }
            let got = until(&mut h, &format!("FILE\t{}", wav.display()), |m| matches!(m, Msg::Free(_) | Msg::NoRecogniser | Msg::NoMic(_) | Msg::Error(_)));
            if got.contains(&Msg::NoRecogniser) {
                return;
            }
            assert!(got.contains(&Msg::On));
            assert_eq!(got.iter().any(|m| matches!(m, Msg::Heard(t, sure, _) if t == text && *sure > 0.5)), known);
            assert!(matches!(got.last(), Some(Msg::Free(t)) if !t.is_empty()));
            if !got.contains(&Msg::Off) {
                until(&mut h, "", |m| *m == Msg::Off);
            }
        }
    }
}
