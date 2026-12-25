//! One search for everything in the app. Every typed word has to fit an entry: in its name, its own words or its text.
//! Words that mean the same count too ("silent" and "quiet"). Typos are guessed only when nothing fits as typed.
// ctrl+f for the afterlife
use crate::ask::{self, KINDS};
use crate::find::{self, distance, slips, squash};
use crate::game::{Evidence, Game};
use crate::{collect, items, myth, plain, rules, speech, tabs};
use eframe::egui::{self, text::LayoutJob, Color32, FontId, Id, Key, RichText, Sense, TextFormat, Ui, Vec2};
use rules::id;

/// Where a result leads.
#[derive(Clone, Debug, PartialEq)]
pub enum Go {
    Ghost(i32),
    Evidence(Evidence),
    Item(usize),
    Objective,
    Map(usize),
    Difficulty(usize),
    /// Page, team size and the line to point at.
    Guide(usize, Option<usize>, String),
    /// Position in the list, and photos, videos or sounds.
    Media(usize, usize),
    Phrase(usize),
    Collect(usize, String),
    Tab(usize),
    Keys,
}

const GROUPS: [&str; 10] = ["Ghosts", "Evidence", "Store", "Objectives", "Maps", "Team guide", "True or false?", "Speech", "Media and collection", "App"];

struct Line {
    text: String,
    words: Vec<String>,
    weight: f32,
}

struct Entry {
    go: Go,
    group: usize,
    title: String,
    words: Vec<String>,
    /// Other words for it, never shown.
    tags: Vec<String>,
    lines: Vec<Line>,
}

/// Lower case words. A point inside a number stays: "7.5".
fn words(s: &str) -> Vec<String> {
    let s: Vec<char> = s.to_lowercase().replace("d.o.t.s", "dots").replace(['\'', '\u{2019}'], "").chars().collect();
    let digit = |i: usize| s.get(i).is_some_and(|c| c.is_ascii_digit());
    let mut out = vec![String::new()];
    for (i, c) in s.iter().enumerate() {
        if c.is_alphanumeric() {
            out.last_mut().unwrap().push(*c);
        } else if matches!(c, '.' | ',') && i > 0 && digit(i - 1) && digit(i + 1) {
            out.last_mut().unwrap().push('.');
        } else {
            out.push(String::new());
        }
    }
    out.retain(|w| !w.is_empty());
    out
}

/// Words players use for the same thing.
const SAME: &[&[&str]] = &[
    &["silent", "quiet", "silence", "stealth", "sneaky", "muffled"],
    &["loud", "noisy", "noise", "noises", "sound", "sounds"],
    &["scream", "shout", "yell", "shriek"],
    &["incense", "smudge", "smudging", "smudged", "sage"],
    &["invisible", "unseen", "vanish", "disappear"],
    &["blink", "blinks", "blinking", "flash"],
    &["flicker", "flickers", "interference", "disrupts"],
    &["breaker", "fuse", "fusebox", "power", "electricity"],
    &["candle", "candles", "flame", "fire", "firelight", "igniter", "lighter", "matches"],
    &["kill", "kills", "die", "dies", "death", "dead"],
    &["fast", "faster", "quick", "speed", "run", "runs", "sprint", "chase"],
    &["slow", "slower", "slowly"],
    &["hide", "hiding", "closet", "locker"],
    &["throw", "throws", "toss"],
    &["photo", "picture", "camera"],
    &["money", "cash", "reward", "price", "cost"],
    &["mic", "microphone", "parabolic"],
    &["pill", "pills", "medication", "medicine"],
    &["print", "prints", "fingerprint", "fingerprints", "handprint", "fingers", "ultraviolet", "uv"],
    &["breath", "breathing"],
    &["age", "ages", "old", "older"],
    &["angry", "rage", "enraged", "aggressive", "mad"],
    &["teleport", "teleports", "teleporting"],
    &["van", "truck"],
    &["thermometer", "temperature", "freezing", "cold"],
    &["talk", "speak", "voice", "say"],
    &["copy", "copies", "imitate"],
    &["change", "changes", "shapeshift", "shape"],
    &["steps", "step", "footsteps", "footstep"],
    &["event", "events", "manifest", "manifestation"],
    &["shy", "passive", "inactive"],
    &["active", "busy", "activity"],
    &["room", "wander", "roam", "roams"],
];

/// Too common to mean anything next to other words.
const FILLER: &[&str] = &["the", "a", "an", "and", "or", "with", "has", "have", "is", "it", "its", "in", "on", "at", "of", "that", "can", "which", "to", "for", "how", "do", "does", "what", "who", "why", "when",
    "ghost", "ghosts", "unique", "behaviour", "behavior", "behaviours", "ability", "abilities", "trait", "clue"];

/// What players call a ghost or search it by, where its own texts use other words.
fn nick(ghost: i32) -> &'static str {
    match ghost {
        id::SPIRIT => "incense smudge basic default",
        id::WRAITH => "salt teleport flying floating footprints",
        id::PHANTOM => "invisible blink photo teleport",
        id::POLTERGEIST => "throw pile items",
        id::BANSHEE => "scream target one player singing",
        id::JINN => "breaker power electricity",
        id::MARE => "dark lights lamp switch",
        id::REVENANT => "slow fast hide",
        id::SHADE => "shy passive inactive room",
        id::DEMON => "early aggressive crucifix",
        id::YUREI => "door doors slam",
        id::ONI => "visible active event",
        id::YOKAI => "talk voice deaf music box",
        id::HANTU => "cold breath freezing temperature",
        id::GORYO => "camera dots room",
        id::MYLING => "silent quiet stealth sneaky footsteps hear",
        id::ONRYO => "candle flame fire firelight",
        id::TWINS => "two double",
        id::RAIJU => "electronics electric lightning flicker",
        id::OBAKE => "six fingers shapeshift change model",
        id::MIMIC => "copy fake orb fourth evidence",
        id::MOROI => "curse sanity low",
        id::DEOGEN => "breathing hide finds spirit box",
        id::THAYE => "age old aging",
        id::GALLU => "angry enraged salt",
        id::DAYAN => "stand still move moving",
        id::OBAMBO => "calm aggressive swap mood",
        id::KORMOS => "hearing sound sprint noise",
        id::ASWANG => "hiding spot closet locker",
        id::DEILDEGAST => "touch items slower",
        _ => "",
    }
}

fn entry(group: usize, go: Go, title: &str, tags: &str, lines: impl IntoIterator<Item = (String, f32)>) -> Entry {
    let lines = lines.into_iter().filter(|l| !l.0.trim().is_empty()).map(|(text, weight)| Line { words: words(&text), text, weight }).collect();
    Entry { go, group, title: title.to_owned(), words: words(title), tags: words(tags), lines }
}

fn index(g: &Game, keys: &[(&str, &str)], names: &[&str]) -> Vec<Entry> {
    let mut out = Vec::new();
    let own = |s: &str| s.to_owned();
    for x in &g.ghosts {
        let myths = myth::ALL.iter().filter(|m| m.ghosts.contains(&x.id)).map(|m| (m.why, 30.0));
        let lines = [(plain::tell(x.id), 60.0)].into_iter().chain(plain::spot(x.id).iter().map(|l| (*l, 55.0))).chain(rules::abilities(x.id).iter().map(|l| (*l, 52.0)))
            .chain([(rules::speed(x.id).note, 45.0), (rules::hunt(x.id).note, 45.0), (plain::careful(x.id).unwrap_or(""), 35.0), (plain::safe(x.id), 35.0)])
            .chain(plain::zero(x.id).iter().map(|l| (*l, 35.0))).chain(myths).map(|(l, w)| (own(l), w));
        // The journal, one sentence at a time.
        let story = x.text.split_inclusive(['.', '\n']).map(|l| (l.trim().to_owned(), 25.0));
        out.push(entry(0, Go::Ghost(x.id), &x.name, nick(x.id), lines.chain(story)));
    }
    for e in Evidence::ALL {
        out.push(entry(1, Go::Evidence(e), e.name(), "evidence", [(own(plain::how(e)), 45.0)]));
    }
    for (n, i) in g.store.iter().flatten().enumerate() {
        let mut lines = Vec::new();
        if let Some(a) = items::about(&i.name) {
            lines.push((own(a.what), 55.0));
            lines.extend(a.how.iter().map(|l| (own(l), 45.0)));
            lines.extend(a.tiers.iter().enumerate().map(|(t, l)| (format!("Tier {}: {l}", t + 1), 45.0)));
        }
        lines.extend(items::special(&i.name).iter().map(|(who, does)| (format!("{who}: {does}"), 40.0)));
        let mut seen = std::collections::BTreeSet::new();
        for (_, what, _) in i.tiers.iter().flat_map(|t| &t.features) {
            if seen.insert(what.clone()) {
                lines.push((what.clone(), 35.0));
            }
        }
        lines.extend(i.tiers.iter().map(|t| (t.about.clone(), 25.0)));
        out.push(entry(2, Go::Item(n), &i.name, "item equipment gear", lines));
    }
    for o in &g.board.side {
        out.push(entry(3, Go::Objective, &o.text, "objective quest task mission", [(format!("${}{}", o.reward, if o.level > 0 { format!(", from level {}", o.level) } else { String::new() }), 20.0)]));
    }
    for (n, m) in g.maps.iter().enumerate() {
        let size = ["small", "medium", "large"].get(m.size.max(0) as usize).copied().unwrap_or("");
        out.push(entry(4, Go::Map(n), &m.name, "map house location", [(format!("{size} map, {} rooms, {} floors", m.rooms, m.floors), 40.0)]));
    }
    for (n, d) in g.difficulties.iter().enumerate() {
        out.push(entry(4, Go::Difficulty(n), &d.name, "difficulty mode", [(format!("play on this difficulty: {} evidence, setup {} s, starts at {}% sanity", d.evidence, d.setup, d.start_sanity), 30.0)]));
    }
    for (topic, name, about) in tabs::pages() {
        out.push(entry(5, Go::Guide(topic, None, String::new()), name, "guide", [(own(about), 45.0)]));
    }
    for (topic, team, head, line) in tabs::lines() {
        // Such a line is found by what it says. Its page alone is no reason.
        let mut e = entry(5, Go::Guide(topic, team, line.clone()), &head, "", [(line, 45.0)]);
        e.tags = std::mem::take(&mut e.words);
        out.push(e);
    }
    for m in myth::ALL {
        let answer = match m.answer {
            myth::Answer::True => "True",
            myth::Answer::False => "False",
            myth::Answer::Partly => "Partly",
        };
        let mut e = entry(6, Go::Guide(tabs::MYTH_PAGE, None, own(m.claim)), m.claim, "myth", [(own(m.claim), 50.0), (format!("{answer}. {}", m.why), 45.0)]);
        e.words.clear();
        out.push(e);
    }
    for (n, p) in g.phrases.iter().enumerate() {
        let kind = ask::of(p).map(|k| &KINDS[k]);
        let says = kind.map_or(String::new(), |k| if k.gives.is_empty() { format!(": {}", k.name) } else { format!(": {}. {}", k.name, k.gives) });
        out.push(entry(7, Go::Phrase(n), &p.text, "", [(format!("{}{says}", speech::GROUPS[p.group].0), 30.0)]));
    }
    for (n, m) in g.media.iter().enumerate() {
        for (b, kind) in ["Photo", "Video", "Sound"].into_iter().enumerate().filter(|b| m.kinds & (1 << b.0) != 0) {
            out.push(entry(8, Go::Media(n, b), &m.name, "media", [(format!("{kind}, ${} the first time, then ${}", m.unique, m.duplicate), 30.0)]));
        }
    }
    for i in &g.items {
        let set = collect::SETS[i.set];
        out.push(entry(8, Go::Collect(i.set, i.name.clone()), &i.name, "collection", [(if i.how.is_empty() { own(set) } else { format!("{set}: {}", i.how) }, 30.0)]));
    }
    for (n, t) in names.iter().enumerate() {
        out.push(entry(9, Go::Tab(n), t, "tab", [(own("open this tab"), 10.0)]));
    }
    for (k, what) in keys {
        out.push(entry(9, Go::Keys, what, "shortcut key hotkey", [(format!("shortcut: {k}"), 30.0)]));
    }
    out
}

/// How a typed word fits another. 1 is the word itself.
fn alike(q: &str, w: &str) -> f32 {
    if w == q {
        1.0
    } else if q.starts_with(|c: char| c.is_ascii_digit()) {
        0.0
    } else if q.len() > 3 && (q.strip_suffix('s') == Some(w) || w.strip_suffix('s') == Some(q)) {
        0.97
    } else if q.len() > 2 && w.starts_with(q) {
        0.8
    } else {
        0.0
    }
}

fn typo(q: &str, w: &str) -> f32 {
    let len = q.chars().count();
    if len < 4 || w.len() < 4 || q.starts_with(|c: char| c.is_ascii_digit()) {
        return 0.0;
    }
    let d = distance(q, w);
    if d <= slips(len) { 0.5 - 0.1 * d as f32 } else { 0.0 }
}

fn same(q: &str) -> impl Iterator<Item = &'static str> + '_ {
    SAME.iter().filter(move |s| s.contains(&q)).flat_map(|s| s.iter().copied()).filter(move |w| *w != q)
}

/// The best fit of one typed word, and the line it was found in.
fn fits(e: &Entry, q: &str, guess: bool) -> (f32, Option<usize>) {
    let how = |w: &str| if guess { typo(q, w) } else { alike(q, w).max(same(q).map(|s| if w == s { 0.55 } else { 0.0 }).fold(0.0, f32::max)) };
    let most = |list: &[String]| list.iter().map(|w| how(w)).fold(0.0, f32::max);
    let whole = squash(&e.title);
    let mut best = (most(&e.words) * 100.0).max(most(&e.tags) * 62.0);
    if !e.words.is_empty() {
        let named = if guess {
            // Letters in order from the first one: "rvnt". Or the name written as one word, with a typo.
            let mut rest = whole.chars();
            let inside = q.len() >= 4 && whole.starts_with(&q[..q.chars().next().map_or(0, char::len_utf8)]) && whole.len() <= 24 && q.chars().all(|c| rest.any(|x| x == c));
            if inside { 38.0 } else { typo(q, &whole) * 90.0 }
        } else if whole == q {
            110.0
        } else if whole.starts_with(q) {
            88.0
        } else if e.words.iter().any(|w| w.starts_with(q)) {
            72.0
        } else if q.len() > 1 && e.words.len() > 1 && e.words.iter().filter_map(|w| w.chars().next()).collect::<String>() == q {
            // "gwb" for Ghost Writing Book.
            70.0
        } else if q.len() > 3 && whole.contains(q) {
            45.0
        } else {
            0.0
        };
        best = best.max(named);
    }
    let mut at = None;
    let mut top = 0.0;
    for (n, l) in e.lines.iter().enumerate() {
        let s = most(&l.words) * l.weight;
        if s > top {
            (top, at) = (s, Some(n));
        }
    }
    // Found by its name: then its first line says most.
    (best.max(top), if best >= 70.0 && !e.words.is_empty() { None } else { at })
}

struct Hit {
    entry: usize,
    score: f32,
    line: Option<usize>,
}

fn search(all: &[Entry], g: &Game, query: &str, factor: f32) -> Vec<Hit> {
    let mut asked = words(query);
    if asked.is_empty() && !query.contains(['<', '>']) {
        return Vec::new();
    }
    if asked.iter().any(|w| !FILLER.contains(&w.as_str())) {
        asked.retain(|w| !FILLER.contains(&w.as_str()));
    }
    let mut sum = vec![(0.0f32, 0usize, None, 0.0f32); all.len()];
    let mut weight = 0.0;
    for q in &asked {
        let mut found: Vec<_> = all.iter().map(|e| fits(e, q, false)).collect();
        if found.iter().all(|f| f.0 == 0.0) {
            found = all.iter().map(|e| fits(e, q, true)).collect();
        }
        let n = found.iter().filter(|f| f.0 > 0.0).count();
        if n == 0 {
            continue;
        }
        // Rare words say more.
        let rare = (1.0 + all.len() as f32 / n as f32).ln();
        weight += rare;
        for (s, f) in sum.iter_mut().zip(found).filter(|x| x.1.0 > 0.0) {
            s.0 += rare * f.0;
            s.1 += 1;
            if let Some(line) = f.1.filter(|_| f.0 * rare > s.3) {
                (s.2, s.3) = (Some(line), f.0 * rare);
            }
        }
    }
    let whole = squash(query);
    let mut out: Vec<Hit> = Vec::new();
    let most = sum.iter().map(|s| s.1).max().unwrap_or(0);
    if most > 0 {
        for (n, (s, count, line, _)) in sum.into_iter().enumerate().filter(|x| x.1.1 == most) {
            // Short names first, and ghosts before the rest.
            let mut score = s / weight - all[n].title.len().min(60) as f32 * 0.05 + if all[n].group == 0 { 4.0 } else { 0.0 };
            let mut line = line;
            if asked.len() > 1 && count > 0 {
                // The words next to each other, as typed.
                if squash(&all[n].title).contains(&whole) {
                    score += 40.0;
                } else if let Some(l) = all[n].lines.iter().position(|l| squash(&l.text).contains(&whole)) {
                    score += 20.0;
                    line = Some(l);
                }
            }
            out.push(Hit { entry: n, score, line });
        }
    }
    // Speeds, sanity and evidence are understood the same way as on the Ghosts tab.
    if find::asks(query) {
        let ghosts: Vec<_> = g.ghosts.iter().collect();
        for (rank, i) in find::search(query, &ghosts, factor).list.into_iter().enumerate() {
            let score = 66.0 - rank as f32 * 0.1;
            match out.iter_mut().find(|h| all[h.entry].go == Go::Ghost(ghosts[i].id)) {
                Some(h) => h.score = h.score.max(score),
                None => out.extend(all.iter().position(|e| e.go == Go::Ghost(ghosts[i].id)).map(|entry| Hit { entry, score, line: None })),
            }
        }
    }
    out.sort_by(|a, b| b.score.total_cmp(&a.score));
    // Far worse than the best is only noise.
    let least = out.first().map_or(0.0, |h| h.score * 0.3);
    out.retain(|h| h.score >= least);
    out
}

const AMBER: Color32 = Color32::from_rgb(230, 180, 90);
const ROW: f32 = 40.0;
const BOX: &str = "search everything";

#[derive(Default)]
pub struct Seek {
    text: String,
    open: bool,
    /// Asked for by the shortcut.
    focus: bool,
    all: Vec<Entry>,
    hits: Vec<Hit>,
    /// What the hits belong to.
    of: (String, f32),
    /// Only this group.
    only: Option<usize>,
    picked: usize,
    under: Option<egui::Rect>,
}

impl Seek {
    /// The game was read again.
    pub fn forget(&mut self) {
        self.all.clear();
        self.of = Default::default();
    }
    pub fn ask(&mut self, text: Option<&str>) {
        if let Some(t) = text {
            self.text = t.to_owned();
        }
        (self.focus, self.open) = (true, true);
    }
    /// Returns whether there was something to close.
    pub fn close(&mut self) -> bool {
        let was = self.open;
        self.open = false;
        self.text.clear();
        was
    }

    /// The box in the top bar.
    pub fn bar(&mut self, ui: &mut Ui) {
        let r = ui.add(egui::TextEdit::singleline(&mut self.text).id(Id::unique(BOX)).hint_text("search everything  (Ctrl+F)").desired_width(300.0));
        if std::mem::take(&mut self.focus) {
            r.request_focus();
            // The old words are replaced by typing.
            if let Some(mut s) = egui::TextEdit::load_state(ui.ctx(), r.id) {
                let all = egui::text::CCursorRange::two(egui::text::CCursor::new(0), egui::text::CCursor::new(self.text.chars().count()));
                s.cursor.set_char_range(Some(all));
                s.store(ui.ctx(), r.id);
            }
        }
        if r.gained_focus() || r.changed() {
            self.open = true;
        }
        if r.changed() {
            (self.picked, self.only) = (0, None);
        }
        self.under = Some(r.rect);
    }

    /// The results over the page. Returns where to go.
    pub fn show(&mut self, ctx: &egui::Context, g: &Game, factor: f32, keys: &[(&str, &str)], names: &[&str]) -> Option<Go> {
        if !self.open || self.text.trim().is_empty() {
            return None;
        }
        if self.all.is_empty() {
            self.all = index(g, keys, names);
        }
        if self.of.0 != self.text || self.of.1 != factor {
            self.hits = search(&self.all, g, &self.text, factor);
            self.of = (self.text.clone(), factor);
        }
        let under = self.under?;
        let screen = ctx.content_rect();
        let width = (screen.width() - 24.0).min(820.0);
        let at = egui::pos2(under.left().min(screen.right() - width - 12.0).max(screen.left() + 8.0), under.bottom() + 6.0);
        let room = screen.bottom() - at.y - 20.0;

        // Groups in the order of their best result, and as many of each as fit on the screen.
        let mut groups: Vec<(usize, Vec<usize>)> = Vec::new();
        for (n, h) in self.hits.iter().enumerate() {
            let of = self.all[h.entry].group;
            match groups.iter_mut().find(|x| x.0 == of) {
                Some(x) => x.1.push(n),
                None => groups.push((of, vec![n])),
            }
        }
        let rows = ((room - 40.0) / ROW).floor().max(4.0) as usize;
        let count = |most: usize| groups.iter().map(|x| x.1.len().min(most)).sum::<usize>();
        let most = (1..=12).rev().find(|m| count(*m) <= rows).unwrap_or(1);
        let shown: Vec<(usize, bool)> = match self.only {
            Some(o) => groups.iter().filter(|x| x.0 == o).flat_map(|x| x.1.iter().enumerate().map(|(i, n)| (*n, i == 0))).collect(),
            None => groups.iter().flat_map(|x| x.1.iter().take(most).enumerate().map(|(i, n)| (*n, i == 0))).collect(),
        };
        let (up, down, enter) = ctx.input(|i| (i.key_pressed(Key::ArrowUp), i.key_pressed(Key::ArrowDown), i.key_pressed(Key::Enter)));
        self.picked = (self.picked + usize::from(down)).saturating_sub(usize::from(up)).min(shown.len().saturating_sub(1));
        let mut go = shown.get(self.picked).filter(|_| enter).map(|h| self.all[self.hits[h.0].entry].go.clone());

        let area = egui::Area::new(Id::unique("everything")).order(egui::Order::Foreground).fixed_pos(at).show(ctx, |ui| {
            egui::Frame::popup(ui.style()).show(ui, |ui| {
                ui.set_width(width - 16.0);
                if shown.is_empty() {
                    ui.colored_label(AMBER, "Nothing found. Try fewer or other words.");
                    ui.weak("It looks through ghosts, evidence, items, objectives, maps, the team guide, speech, media, the collection and the shortcuts.");
                    return;
                }
                ui.horizontal_wrapped(|ui| {
                    if ui.selectable_label(self.only.is_none(), format!("All {}", self.hits.len())).clicked() {
                        (self.only, self.picked) = (None, 0);
                    }
                    for (of, list) in &groups {
                        if ui.selectable_label(self.only == Some(*of), format!("{} {}", GROUPS[*of], list.len())).clicked() {
                            (self.only, self.picked) = (Some(*of), 0);
                        }
                    }
                });
                ui.separator();
                let asked = words(&self.text);
                egui::ScrollArea::vertical().id_salt(self.only).max_height(room - 40.0).min_scrolled_height((shown.len() as f32 * ROW).min(room - 40.0)).show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    for (n, (hit, first)) in shown.iter().enumerate() {
                        let h = &self.hits[*hit];
                        let e = &self.all[h.entry];
                        let (area, touch) = ui.allocate_exact_size(Vec2::new(ui.available_width(), ROW), Sense::click());
                        let on = n == self.picked;
                        if on || touch.hovered() {
                            ui.painter().rect_filled(area, 5.0, if on { ui.visuals().selection.bg_fill } else { ui.visuals().widgets.hovered.weak_bg_fill });
                        }
                        if on && (up || down) {
                            touch.scroll_to_me(None);
                        }
                        if *first {
                            ui.painter().text(area.left_top() + Vec2::new(8.0, 5.0), egui::Align2::LEFT_TOP, GROUPS[e.group], FontId::proportional(12.5), if on { Color32::WHITE } else { AMBER });
                        }
                        let left = 152.0;
                        let says = match (&e.go, h.line) {
                            (_, Some(l)) => e.lines[l].text.as_str(),
                            (Go::Ghost(id), None) => plain::tell(*id),
                            _ => e.lines.first().map_or("", |l| l.text.as_str()),
                        };
                        // A claim is its own title, so its reason goes under it.
                        let says = if e.group == 6 { &e.lines[1].text } else { says };
                        let plain = if on { Color32::from_gray(225) } else { Color32::from_gray(160) };
                        for (y, text, size, colour) in [(3.0, e.title.as_str(), 14.5, Color32::from_gray(240)), (21.0, says, 12.5, plain)] {
                            let mut job = paint(text, &asked, size, colour, on);
                            job.wrap = egui::text::TextWrapping::truncate_at_width(area.width() - left - 8.0);
                            let galley = ui.painter().layout_job(job);
                            ui.painter().galley(area.left_top() + Vec2::new(left, y), galley, colour);
                        }
                        if touch.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                            go = Some(e.go.clone());
                        }
                    }
                });
                if self.only.is_none() && shown.len() < self.hits.len() {
                    ui.add_space(2.0);
                    ui.label(RichText::new("The best of each. Click a group above to see all of it.").size(12.0).weak());
                }
            });
        });
        let outside = ctx.input(|i| i.pointer.any_pressed().then(|| i.pointer.interact_pos()).flatten()).is_some_and(|p| !area.response.rect.contains(p) && !under.contains(p));
        if outside {
            self.open = false;
        }
        if go.is_some() {
            self.close();
            ctx.memory_mut(|m| m.surrender_focus(Id::unique(BOX)));
        }
        go
    }
}

/// A line with the words that were found in colour. A long start is cut, so that they can be seen.
fn paint(text: &str, asked: &[String], size: f32, colour: Color32, on: bool) -> LayoutJob {
    let text = text.replace("**", "").replace('\n', " ");
    let hit = |w: &str| {
        let list = words(w);
        list.iter().any(|w| asked.iter().filter(|q| !FILLER.contains(&q.as_str())).any(|q| alike(q, w) > 0.0 || w.starts_with(q.as_str()) || typo(q, w) > 0.0 || same(q).any(|s| s == w)))
    };
    let parts: Vec<&str> = text.split_inclusive(' ').collect();
    let first = parts.iter().position(|w| hit(w)).unwrap_or(0);
    let before: usize = parts[..first].iter().map(|w| w.len()).sum();
    let from = if before > 70 { first.saturating_sub(5) } else { 0 };
    let mut job = LayoutJob::default();
    let font = FontId::proportional(size);
    if from > 0 {
        job.append("... ", 0.0, TextFormat::simple(font.clone(), colour));
    }
    for w in &parts[from..] {
        let c = if hit(w) { if on { Color32::from_rgb(255, 215, 130) } else { AMBER } } else { colour };
        job.append(w, 0.0, TextFormat::simple(font.clone(), c));
    }
    job
}

/// Points at a line on the page that opens, for some seconds.
pub fn point(ctx: &egui::Context, line: &str) {
    let now = ctx.input(|i| i.time);
    ctx.data_mut(|d| d.insert_temp(Id::unique("pointed at"), (line.to_owned(), now)));
}

/// Draws behind what comes next if a search led here.
pub fn glow(ui: &Ui, line: &str, area: egui::Rect) {
    let now = ui.input(|i| i.time);
    let Some((text, at)) = ui.data(|d| d.get_temp::<(String, f64)>(Id::unique("pointed at"))) else { return };
    if text == line && now - at < 8.0 {
        let fade = ((8.0 - (now - at)) / 2.0).min(1.0) as f32;
        ui.painter().rect(area.expand(3.0), 4.0, AMBER.gamma_multiply(0.12 * fade), egui::Stroke::new(1.5, AMBER.gamma_multiply(fade)), egui::StrokeKind::Outside);
        ui.ctx().request_repaint();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::{Ghost, Phrase};

    fn game() -> Game {
        let ghost = |id, name: &str, evidence| Ghost { id, name: name.into(), evidence, text: String::new() };
        use Evidence::*;
        let item = |name: &str| crate::gear::Item { name: name.into(), tiers: Vec::new() };
        Game {
            version: String::new(),
            ghosts: vec![ghost(id::MYLING, "Myling", [Emf, Ultraviolet, Writing]), ghost(id::WRAITH, "Wraith", [Emf, SpiritBox, Dots]), ghost(id::REVENANT, "Revenant", [Orb, Writing, Freezing]),
                ghost(id::YUREI, "Yurei", [Orb, Freezing, Dots]), ghost(id::MIMIC, "The Mimic", [SpiritBox, Ultraviolet, Freezing]), ghost(id::OBAKE, "Obake", [Emf, Ultraviolet, Orb])],
            difficulties: Vec::new(),
            maps: vec![crate::game::Map { name: "Prison".into(), size: 1, rooms: 29, floors: 2, restricted: false, level: None }],
            media: Vec::new(),
            equipment: Vec::new(),
            phrases: vec![Phrase { group: 1, key: "Q_Where are you".into(), text: "Where are you".into() }],
            items: Vec::new(),
            board: Default::default(),
            store: Ok(["Crucifix", "Ghost Writing Book", "Incense", "Salt", "Sanity Medication"].map(item).into()),
            hand: None,
            data: Default::default(),
            scripts: Default::default(),
        }
    }

    #[test]
    fn everything() {
        let g = game();
        let all = index(&g, &[("F3", "smudged")], &["Ghosts", "Map"]);
        let best = |q: &str| search(&all, &g, q, 1.0).first().map(|h| all[h.entry].title.clone()).unwrap_or_default();
        for (typed, name) in [
            ("silent", "Myling"), ("silent unique behaviour", "Myling"), ("silnt", "Myling"), ("quiet ghost", "Myling"), ("six fingers", "Obake"), ("door slam", "Yurei"),
            ("wrath", "Wraith"), ("rvnt", "Revenant"), ("mimick", "The Mimic"), ("gwb", "Ghost Writing Book"), ("crucfix", "Crucifix"), ("smudge", "smudged"), ("salt", "Salt"),
            ("pills", "Sanity Medication"), ("prisn", "Prison"), ("where are you", "Where are you"), ("spirit box", "Spirit Box"), (">2", "Revenant"), ("m", "Myling"), ("true or false", "True or false?"),
        ] {
            assert_eq!(best(typed), name, "{typed}");
        }
        assert!(search(&all, &g, "zzzzzz", 1.0).is_empty());
        assert!(search(&all, &g, "  ", 1.0).is_empty());
        // Every ghost can be found by its nicknames.
        for x in &g.ghosts {
            assert!(!nick(x.id).is_empty() && best(&x.name) == x.name);
        }
    }
}
