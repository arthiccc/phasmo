//! Checklist of everything that can be collected: ID cards, badges, achievements, charms and what stands in the lobby.
use crate::game::Res;
use crate::unity::{Cursor, SerializedFile};
use eframe::egui::{self, Color32, RichText, Ui};
use std::collections::{BTreeSet, HashMap};
use std::path::Path;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum When {
    /// Nothing in its text ties it to a date.
    Always,
    Event,
    /// Staff, partners, translators and contest winners.
    Special,
}

#[derive(Clone, Debug)]
pub struct Item {
    pub set: usize,
    pub key: String,
    pub name: String,
    pub how: String,
    pub when: When,
}

pub const SETS: [&str; 6] = ["ID cards", "Badges", "Achievements", "Charms", "Event trophies", "Lobby pieces"];

/// Titles that have another key than the card itself.
const TITLES: &[(&str, &str)] = &[
    ("PvtInvestigator", "PrivateInvestigator"), ("HolidayHaunter", "Holiday22"), ("EggHunter", "Easter23"), ("WitchOfTheLodge", "Halloween23"),
    ("SnowmanSlayer", "Holiday23"), ("ForestSpirit", "Easter24"), ("LighthouseKeeper", "Keeper"), ("FerrymanOfTheDrowned", "Ferryman"),
    ("ApocalypseAdept", "Apoc1"), ("ApocalypseMaster", "Apoc2"), ("ApocalypseLegend", "Apoc3"), ("Ranger", "Campsites"), ("Inmate", "Asylum"),
    ("Completionist", "Achievement"), ("Summoner", "Halloween24"), ("WintersPatron", "Holiday24"), ("HeroOfTheHollow", "Easter25"),
    ("StreamSentinel", "TwitchChronicle"), ("AHAAdvocate", "AmericanHeartAssociation"), ("Reaper", "TwitchGrafton"), ("Farmhand", "Farmhouse"),
    ("Veteran", "Anniversary25"), ("Subscriber", "TwitchCon"), ("ChildOfTheCult", "Halloween25"), ("Nomad", "NellsDiner"),
    ("GhostInTheMachine", "GhostinMachine"), ("MoneyBags", "Moneybags"), ("ToySoldier", "Holiday25"), ("Suburbanite", "Tanglewood"),
    ("TheHunted", "TwitchTanglewood"), ("CrimsonEye26", "Halloween26"),
];

fn when(how: &str) -> When {
    let has = |words: &[&str]| words.iter().any(|w| how.contains(w));
    if has(&["Become a", "Win the", "Win a ", "fundraising"]) {
        When::Special
    } else if has(&["Community Goal", "Personal Goal", "Twitch", "Complete all objectives from", "Log into", "event."]) {
        When::Event
    } else {
        When::Always
    }
}

/// Splits "Card 1: ... Card 2: ..." and drops the small print.
fn split(how: &str) -> Vec<String> {
    let lines: Vec<&str> = how.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with("Please note")).collect();
    let numbered: Vec<String> = lines.iter().filter_map(|l| l.strip_prefix("Card ").or(l.strip_prefix("Badge "))
        .and_then(|l| l.split_once(": ")).map(|(_, t)| t.to_owned())).collect();
    if numbered.len() > 1 { numbered } else { vec![lines.join(" ")] }
}

pub fn items(text: &HashMap<String, String>) -> Vec<Item> {
    let mut out = Vec::new();
    let mut keys: Vec<&String> = text.keys().collect();
    keys.sort();
    let title = |id: &str| {
        let key = TITLES.iter().find(|t| t.0 == id).map_or(id, |t| t.1);
        text.get(&format!("ID_{key}")).cloned().unwrap_or_else(|| id.to_owned())
    };
    for key in keys {
        let Some(base) = key.strip_suffix("_Desc") else { continue };
        let (set, name) = if let Some(id) = base.strip_prefix("Custom_Slot_IDBadge_") {
            (0, title(id))
        } else if let Some(id) = base.strip_prefix("Custom_Slot_SpecialBadge_") {
            (1, title(id))
        } else if let Some(id) = base.strip_prefix("Custom_Slot_PrestigeBadge_").filter(|id| *id != "Intern") {
            (1, title(id))
        } else if let Some(id) = base.strip_prefix("Custom_Slot_Charm_") {
            (3, text.get(&format!("Charm_{id}")).or_else(|| text.get(base)).cloned().unwrap_or_else(|| id.to_owned()))
        } else if base.starts_with("Ach") {
            // The game's table has a typo in one of the keys.
            (2, text.get(base).or_else(|| text.get(&base.replace("Sliver", "Silver"))).cloned().unwrap_or_else(|| base[3..].to_owned()))
        } else {
            continue;
        };
        let parts = split(&text[key]);
        let many = parts.len() > 1;
        for (n, how) in parts.into_iter().enumerate() {
            let when = if set == 2 { When::Always } else { when(&how) };
            out.push(Item { set, key: format!("{base}#{}", n + 1), name: if many { format!("{name} {}", n + 1) } else { name.clone() }, how, when });
        }
    }
    // What can be earned any time comes first, prestige by level.
    let level = |i: &Item| i.how.split("Prestige Level ").nth(1).and_then(|l| l.trim_end_matches('.').parse::<u32>().ok()).unwrap_or(0);
    out.sort_by_key(|i| (i.set, i.when as u8, level(i), i.name.clone()));
    out
}

/// What stands in the lobby. The game gives these no text, so only the object names are known.
pub fn lobby(data: &Path, scripts: &HashMap<i64, String>) -> Res<Vec<Item>> {
    let mut f = SerializedFile::open(&data.join("level2"))?;
    let mut names = Vec::new();
    for raw in crate::game::objects(&mut f, scripts, "Collectable")? {
        let mut c = Cursor::new(&raw);
        c.i32()?;
        let mut go = Vec::from(f.raw(c.i64()?)?);
        // Components, layer, then the name.
        let n = i32::from_le_bytes(go.get(..4).ok_or("cut off")?.try_into()?) as usize;
        let rest = go.split_off((8 + 12 * n).min(go.len()));
        names.push(Cursor::new(&rest).string()?);
    }
    names.sort();
    let mut out: Vec<Item> = Vec::new();
    for n in names {
        let low = n.to_lowercase();
        let has = |words: &[&str]| words.iter().any(|w| low.contains(w));
        let (set, how) = if has(&["trophy", "apoc_"]) {
            (4, "")
        } else if has(&["tarot_card"]) {
            (5, "Tarot cards")
        } else if has(&["bone", "humerus", "jaw", "radius", "scapula", "skull", "spine"]) {
            (5, "Skeleton")
        } else if has(&["mirror", "voodoo", "monkey", "music box", "ouija", "summoning"]) {
            (5, "Cursed items")
        } else {
            continue;
        };
        let clean = tidy(&n);
        let same = out.iter().filter(|i| i.set == set && i.how == how && tidy(i.name.trim_end_matches(|c: char| c == ' ' || c == '2')) == clean).count();
        let name = if same > 0 && set == 5 { format!("{clean} {}", same + 1) } else { clean };
        let when = if set == 4 && !low.starts_with("apoc") { When::Event } else { When::Always };
        out.push(Item { set, key: format!("lobby/{set}/{name}"), name, how: how.into(), when });
    }
    Ok(out)
}

/// Object names are written by hand, so they need a little cleaning.
fn tidy(name: &str) -> String {
    let base = name.split(" (").next().unwrap_or(name).replace("Tarot_Card ", "Tarot card ").replace("Apoc_", "Apocalypse ").replace("Fubula", "Fibula")
        .replace(" Model", "").replace("Haunted Voodoo", "Voodoo").replace("Monkeys paw", "Monkey Paw");
    let mut c = base.trim().chars();
    let base = c.next().map_or(String::new(), |f| f.to_uppercase().chain(c).collect());
    // The cards are counted from 0 in the file.
    match base.strip_prefix("Tarot card ").and_then(|n| n.parse::<u32>().ok()) {
        Some(n) => format!("Tarot card {}", n + 1),
        None => base,
    }
}

#[derive(Default)]
pub struct CollectTab {
    set: usize,
    find: String,
    missing: bool,
    always: bool,
    /// Keys of what the user has ticked.
    have: BTreeSet<String>,
}

impl CollectTab {
    pub fn load(saved: &str) -> Self {
        Self { have: saved.lines().filter(|l| !l.is_empty()).map(str::to_owned).collect(), ..Default::default() }
    }
    pub fn saved(&self) -> String {
        self.have.iter().cloned().collect::<Vec<_>>().join("\n")
    }

    pub fn show(&mut self, ui: &mut Ui, all: &[Item]) {
        let count = |set: usize| {
            let mine: Vec<_> = all.iter().filter(|i| i.set == set).collect();
            (mine.iter().filter(|i| self.have.contains(&i.key)).count(), mine.len())
        };
        let counts: Vec<_> = (0..SETS.len()).map(count).collect();
        ui.horizontal_wrapped(|ui| {
            for (i, name) in SETS.iter().enumerate().filter(|(i, _)| counts[*i].1 > 0) {
                ui.selectable_value(&mut self.set, i, format!("{name} {}/{}", counts[i].0, counts[i].1));
            }
        });
        ui.horizontal(|ui| {
            ui.add(egui::TextEdit::singleline(&mut self.find).hint_text("find").desired_width(150.0));
            ui.checkbox(&mut self.missing, "only what I miss");
            ui.checkbox(&mut self.always, "hide events, streams and staff");
        });
        let (have, total) = counts[self.set];
        ui.add(egui::ProgressBar::new(have as f32 / total.max(1) as f32).text(format!("{have} of {total}")).desired_height(16.0));
        ui.weak(match self.set {
            4 | 5 => "Tick what you have. The game has no text on how to get these, so only the names are listed.",
            _ => "Tick what you have, the app cannot see your account. The text is the game's own.",
        });
        ui.separator();
        let find = self.find.to_lowercase();
        let rows: Vec<&Item> = all.iter().filter(|i| i.set == self.set && !(self.missing && self.have.contains(&i.key))
            && !(self.always && i.when != When::Always) && (i.name.to_lowercase().contains(&find) || i.how.to_lowercase().contains(&find))).collect();
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            egui::Grid::new("collect").num_columns(3).striped(true).spacing([16.0, 5.0]).show(ui, |ui| {
                for i in &rows {
                    let mut on = self.have.contains(&i.key);
                    if ui.checkbox(&mut on, RichText::new(&i.name).strong()).changed() {
                        if on { self.have.insert(i.key.clone()); } else { self.have.remove(&i.key); }
                    }
                    match i.when {
                        When::Always => ui.colored_label(Color32::from_rgb(120, 230, 120), "any time"),
                        When::Event => ui.colored_label(Color32::from_rgb(250, 170, 90), "event"),
                        When::Special => ui.colored_label(Color32::GRAY, "special"),
                    };
                    ui.add(egui::Label::new(&i.how).wrap());
                    ui.end_row();
                }
            });
            if rows.is_empty() {
                ui.weak("Nothing left here");
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cards() {
        let text: HashMap<String, String> = [
            ("Custom_Slot_IDBadge_Recruit_Desc", "Card 1: Get promoted to Prestige Level 1.\n\nCard 2: Get promoted to Prestige Level 11."),
            ("ID_Recruit", "Recruit"), ("ID_Keeper", "Lighthouse Keeper"),
            ("Custom_Slot_SpecialBadge_LighthouseKeeper_Desc", "Complete the 'Lighthouse Keeper' challenge on the Event Board."),
            ("Custom_Slot_IDBadge_Officer_Desc", "Become a Phasmophobia Discord Staff Member.\n\nPlease note: at your own risk."),
        ].map(|(a, b)| (a.into(), b.into())).into();
        let all = items(&text);
        assert_eq!(all.len(), 4);
        let r: Vec<_> = all.iter().filter(|i| i.name.starts_with("Recruit")).collect();
        assert_eq!((r[0].name.as_str(), r[1].how.as_str(), r[1].when), ("Recruit 1", "Get promoted to Prestige Level 11.", When::Always));
        assert!(all.iter().any(|i| i.set == 1 && i.name == "Lighthouse Keeper" && i.when == When::Always));
        assert!(all.iter().any(|i| i.when == When::Special && !i.how.contains("note")));
    }

    #[test]
    fn ticks_are_kept() {
        let t = CollectTab::load("a#1\nb#2\n");
        assert_eq!(t.saved(), "a#1\nb#2");
    }
}
