//! Everything the game listens for, how to say it, and Windows' own voice and speech recognition to practise with.
use crate::game::Phrase;
use eframe::egui::{self, Color32, RichText, Ui};
use std::io::Write;
use std::process::{Command, Stdio};
use std::sync::mpsc::{channel, Receiver};

/// Word, IPA (American), and how an Indonesian would spell the sound. Capitals carry the stress, ê is the e in "emas".
/// th = tongue between the teeth without voice, dh = the same with voice.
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

#[derive(Debug, Clone, PartialEq)]
pub enum Heard {
    Said,
    /// What was understood, how sure Windows is, and the same for each word.
    Phrase(String, f32, Vec<(String, f32)>),
    Nothing,
    NoVoice,
    NoRecogniser,
    Failed(String),
}

/// Reads one line, says it with an installed English voice.
const SAY: &str = r#"$ErrorActionPreference='Stop'
[Console]::InputEncoding=[Text.Encoding]::UTF8
Add-Type -AssemblyName System.Speech
$rate=[int][Console]::In.ReadLine(); $text=[Console]::In.ReadLine()
$s=New-Object System.Speech.Synthesis.SpeechSynthesizer
$v=$s.GetInstalledVoices() | ? { $_.Enabled -and $_.VoiceInfo.Culture.Name -like 'en*' } | sort { $_.VoiceInfo.Culture.Name -ne 'en-US' } | select -First 1
if(!$v){ 'NOVOICE'; exit }
$s.SelectVoice($v.VoiceInfo.Name); $s.Rate=$rate
if($env:PHASMO_WAV){ $s.SetOutputToWaveFile($env:PHASMO_WAV) }
$s.Speak($text); $s.Dispose(); 'SAID'"#;

/// Reads the phrases, one per line, and listens once for any of them.
const LISTEN: &str = r#"$ErrorActionPreference='Stop'
[Console]::InputEncoding=[Text.Encoding]::UTF8
Add-Type -AssemblyName System.Speech
$r=[System.Speech.Recognition.SpeechRecognitionEngine]::InstalledRecognizers() | ? { $_.Culture.Name -like 'en*' } | sort { $_.Culture.Name -ne 'en-US' } | select -First 1
if(!$r){ 'NORECOGNISER'; exit }
$e=New-Object System.Speech.Recognition.SpeechRecognitionEngine($r)
$c=New-Object System.Speech.Recognition.Choices
while($null -ne ($l=[Console]::In.ReadLine())){ if($l){ $c.Add([string[]]@($l)) } }
$b=New-Object System.Speech.Recognition.GrammarBuilder; $b.Culture=$r.Culture; $b.Append($c)
$e.LoadGrammar((New-Object System.Speech.Recognition.Grammar($b)))
if($env:PHASMO_WAV){ $e.SetInputToWaveFile($env:PHASMO_WAV) } else { $e.SetInputToDefaultAudioDevice() }
$x=$e.Recognize([TimeSpan]::FromSeconds(7))
if(!$x){ 'NOTHING'; exit }
$i=[Globalization.CultureInfo]::InvariantCulture
'HEARD'; $x.Text; $x.Confidence.ToString($i)
foreach($w in $x.Words){ $w.Text+' '+$w.Confidence.ToString($i) }"#;

fn run(script: &str, input: &str) -> Heard {
    let mut c = Command::new("powershell");
    c.args(["-NoProfile", "-NonInteractive", "-Command", script]).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const NO_WINDOW: u32 = 0x0800_0000;
        c.creation_flags(NO_WINDOW);
    }
    let out = c.spawn().and_then(|mut p| {
        if let Some(mut i) = p.stdin.take() {
            i.write_all(input.as_bytes())?;
        }
        p.wait_with_output()
    });
    match out {
        Ok(o) => parse(&String::from_utf8_lossy(&o.stdout), &String::from_utf8_lossy(&o.stderr)),
        Err(e) => Heard::Failed(e.to_string()),
    }
}

fn parse(out: &str, err: &str) -> Heard {
    let mut l = out.lines().map(str::trim).filter(|l| !l.is_empty());
    match l.next() {
        Some("SAID") => Heard::Said,
        Some("NOVOICE") => Heard::NoVoice,
        Some("NORECOGNISER") => Heard::NoRecogniser,
        Some("NOTHING") => Heard::Nothing,
        Some("HEARD") => {
            let text = l.next().unwrap_or_default().to_owned();
            let sure = l.next().and_then(|x| x.parse().ok()).unwrap_or(0.0);
            Heard::Phrase(text, sure, l.filter_map(|w| w.rsplit_once(' ').and_then(|(w, c)| Some((w.to_owned(), c.parse().ok()?)))).collect())
        }
        _ => Heard::Failed(err.lines().find(|l| !l.trim().is_empty()).unwrap_or("Windows speech did not start").to_owned()),
    }
}

#[derive(Default)]
pub struct SpeechTab {
    group: Option<usize>,
    find: String,
    pick: usize,
    job: Option<(Receiver<Heard>, bool)>,
    last: Option<(usize, Heard)>,
}

pub const GROUPS: [(&str, &str); 4] = [
    ("Ghost commands", "Say these near the ghost, no item needed."),
    ("Spirit Box", "Within 5 m of a box that is on, in the ghost's room, lights off."),
    ("Ouija Board", "While the board is in use. End with Goodbye."),
    ("Monkey Paw", "While holding the paw. Each wish has a price."),
];

impl SpeechTab {
    fn start(&mut self, ctx: &egui::Context, listen: bool, input: String) {
        let (tx, rx) = channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(run(if listen { LISTEN } else { SAY }, &input));
            ctx.request_repaint();
        });
        self.job = Some((rx, listen));
    }

    pub fn show(&mut self, ui: &mut Ui, all: &[Phrase]) {
        if let Some(r) = self.job.as_ref().and_then(|(rx, _)| rx.try_recv().ok()) {
            self.job = None;
            self.last = Some((self.pick, r));
        }
        ui.horizontal_wrapped(|ui| {
            ui.selectable_value(&mut self.group, None, format!("All {}", all.len()));
            for (i, g) in GROUPS.iter().enumerate() {
                ui.selectable_value(&mut self.group, Some(i), g.0);
            }
            ui.add(egui::TextEdit::singleline(&mut self.find).hint_text("find a phrase").desired_width(150.0));
        });
        ui.label(RichText::new(self.group.map_or("The game only matches these exact phrases. Extra words around them make it harder.", |g| GROUPS[g].1)).weak());
        ui.separator();
        let find = self.find.to_lowercase();
        let rows: Vec<usize> = (0..all.len()).filter(|i| self.group.is_none_or(|g| g == all[*i].group) && all[*i].text.to_lowercase().contains(&find)).collect();
        if !rows.contains(&self.pick) {
            self.pick = rows.first().copied().unwrap_or(0);
        }
        let half = ui.available_width() * 0.5;
        ui.horizontal_top(|ui| {
            ui.vertical(|ui| {
                ui.set_width(half);
                egui::ScrollArea::vertical().id_salt("phrases").auto_shrink(false).show(ui, |ui| {
                    let mut group = usize::MAX;
                    for i in &rows {
                        if self.group.is_none() && all[*i].group != group {
                            group = all[*i].group;
                            ui.add_space(4.0);
                            ui.strong(GROUPS[group].0);
                        }
                        if ui.selectable_label(self.pick == *i, &all[*i].text).clicked() {
                            self.pick = *i;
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
                        self.lesson(ui, p, all);
                    }
                });
            });
        });
    }

    fn lesson(&mut self, ui: &mut Ui, p: &Phrase, all: &[Phrase]) {
        ui.heading(&p.text);
        ui.label(RichText::new(spelled(&p.text)).size(18.0).color(Color32::from_rgb(120, 190, 255)));
        let busy = self.job.is_some();
        let ctx = ui.ctx().clone();
        ui.add_space(4.0);
        ui.add_enabled_ui(!busy, |ui| ui.horizontal_wrapped(|ui| {
            if ui.button("Listen").clicked() {
                self.start(&ctx, false, format!("0\n{}\n", p.text));
            }
            if ui.button("Slow").clicked() {
                self.start(&ctx, false, format!("-6\n{}\n", p.text));
            }
            if ui.button("Say it (mic check)").on_hover_text("Windows listens for up to 7 seconds").clicked() {
                self.start(&ctx, true, all.iter().map(|p| format!("{}\n", p.text)).collect());
            }
        }));
        let green = Color32::from_rgb(120, 230, 120);
        let orange = Color32::from_rgb(250, 170, 90);
        match (&self.job, &self.last) {
            (Some((_, true)), _) => { ui.colored_label(green, "Speak now..."); }
            (Some(_), _) => { ui.weak("Playing..."); }
            (None, Some((at, h))) if *at == self.pick => match h {
                Heard::Said => { ui.label(""); }
                Heard::Phrase(text, sure, each) => {
                    let same = words(text) == words(&p.text);
                    let c = if same && *sure >= 0.7 { green } else { orange };
                    ui.colored_label(c, if same { format!("Understood, {:.0}% sure", sure * 100.0) } else { format!("It heard \"{text}\"") });
                    if let Some(w) = each.iter().filter(|_| same).min_by(|a, b| a.1.total_cmp(&b.1)).filter(|w| w.1 < 0.8) {
                        ui.label(format!("Weakest word: {} ({:.0}%)", w.0, w.1 * 100.0));
                    }
                }
                Heard::Nothing => { ui.colored_label(orange, "It did not match any phrase. Speak a bit louder and finish the words."); }
                Heard::NoVoice => { ui.colored_label(orange, "Windows has no English voice. Add English (United States) with speech in Windows' language settings."); }
                Heard::NoRecogniser => { ui.colored_label(orange, "Windows has no English speech recognition. Add English (United States) with speech in Windows' language settings."); }
                Heard::Failed(e) => { ui.colored_label(orange, format!("Windows speech failed: {e}")); }
            },
            _ => { ui.label(""); }
        }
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
                    self.start(&ctx, false, format!("-6\n{w}\n"));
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
        assert_eq!(parse("HEARD\r\nOpen a door\r\n0.91\r\nOpen 0.9\r\na 0.5\r\n", ""), Heard::Phrase("Open a door".into(), 0.91, vec![("Open".into(), 0.9), ("a".into(), 0.5)]));
        assert_eq!(parse("NOTHING\r\n", ""), Heard::Nothing);
        assert_eq!(parse("", "no mic\n"), Heard::Failed("no mic".into()));
    }

    /// Lets Windows talk to itself through a file.
    #[cfg(windows)]
    #[test]
    fn windows_speech() {
        let wav = std::env::temp_dir().join("phasmo-test.wav");
        std::env::set_var("PHASMO_WAV", &wav);
        let said = run(SAY, "0\nWhere are you\n");
        println!("say: {said:?}");
        assert!(matches!(said, Heard::Said | Heard::NoVoice), "{said:?}");
        if said == Heard::Said {
            let heard = run(LISTEN, "Open a door\nWhere are you\nThrow something\n");
            println!("listen: {heard:?}");
            assert!(matches!(&heard, Heard::Phrase(t, ..) if t == "Where are you") || heard == Heard::NoRecogniser, "{heard:?}");
        }
        std::env::remove_var("PHASMO_WAV");
    }
}
