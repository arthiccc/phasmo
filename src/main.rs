#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod app;
mod art;
mod ask;
mod body;
mod clue;
mod collect;
mod demo;
mod dump;
#[cfg(windows)]
mod ear;
mod find;
mod seek;
mod sense;
mod flow;
mod game;
mod gear;
mod haunt;
mod items;
mod hud;
mod hunt;
mod kit;
mod level;
mod myth;
mod photo;
mod place;
mod plain;
mod read;
mod ring;
mod rules;
mod sound;
mod sight;
mod speech;
#[cfg_attr(not(windows), allow(dead_code))]
mod steps;
mod tally;
mod tabs;
mod unity;
mod voice;

use std::path::Path;

/// Default window size.
pub const WINDOW: [f32; 2] = [1200.0, 800.0];

// abandon all sanity (100% -> 0%), ye who enter here
fn main() -> eframe::Result {
    let args: Vec<String> = std::env::args().skip(1).collect();
    #[cfg(windows)]
    if let [cmd, dll, model] = &args[..] {
        if cmd == "listen" {
            if let Err(e) = ear::run(Path::new(dll), Path::new(model)) {
                println!("ERROR\t{e}");
            }
            return Ok(());
        }
    }
    if args.len() == 2 {
        talk_back();
    }
    if let [cmd, dir] = &args[..] {
        if cmd == "check" {
            check(Path::new(dir));
            return Ok(());
        }
        if cmd == "player" {
            if let Err(e) = dump::player(Path::new(dir), "resources.assets", "PlayerLOSTarget") {
                eprintln!("failed: {e}");
                std::process::exit(1);
            }
            return Ok(());
        }
        if cmd == "dump" {
            if let Err(e) = dump::run(Path::new(dir)) {
                eprintln!("failed: {e}");
                std::process::exit(1);
            }
            return Ok(());
        }
    }
    let options = eframe::NativeOptions {
        // Only the overlay is see-through, but all windows share what the first one asks the graphics driver for.
        viewport: eframe::egui::ViewportBuilder::default().with_transparent(true).with_title("phasmo").with_icon(icon()).with_inner_size(WINDOW).with_min_inner_size([300.0, 220.0]),
        ..Default::default()
    };
    eframe::run_native("phasmo", options, Box::new(|cc| Ok(Box::new(app::App::new(cc)))))
}

/// A program with a window has no text output on Windows. This borrows the command line it was started from.
// hello? is this thing on
fn talk_back() {
    #[cfg(windows)]
    {
        #[link(name = "kernel32")]
        extern "system" {
            fn GetStdHandle(which: u32) -> isize;
            fn AttachConsole(process: u32) -> i32;
        }
        const OUTPUT: u32 = -11i32 as u32;
        // SAFETY: plain calls without pointers. Output that goes to a file is left alone.
        unsafe {
            if matches!(GetStdHandle(OUTPUT), 0 | -1) {
                AttachConsole(u32::MAX);
            }
        }
    }
}

/// The logo for the title bar and the taskbar. The simple version, since it is shown small.
// he has no name. he is just a little guy
fn icon() -> eframe::egui::IconData {
    eframe::icon_data::from_png_bytes(include_bytes!("../assets/window.png")).unwrap_or_default()
}

/// Tries every map and prints what it found, to see what a game update broke.
fn check(dir: &Path) {
    let g = match game::load(dir) {
        Ok(g) => g,
        Err(e) => return eprintln!("failed: {e}"),
    };
    println!("game {}, {} ghosts, {} media, {} items", g.version, g.ghosts.len(), g.media.len(), g.equipment.len());
    let mut reader = art::Reader::new(&g.data);
    for (n, set) in collect::SETS.iter().enumerate() {
        let (mut good, mut bare, mut bad) = (0, 0, Vec::new());
        for i in g.items.iter().filter(|i| i.set == n) {
            let result = match &i.art.main {
                None => { bare += 1; continue }
                Some(art::Art::Sprite(s)) => reader.sprite(s, 256).map(|_| ()),
                Some(art::Art::Model(id)) => reader.model(*id).and_then(|m| if m.textured() { Ok(()) } else { Err(format!("no texture, {} corners", m.corners()).into()) }),
            };
            match result {
                Ok(()) => good += 1,
                Err(e) => bad.push(format!("{}: {e}", i.name)),
            }
        }
        println!("{set}: {good} pictures, {bare} without{}", bad.iter().map(|b| format!("\n  {b}")).collect::<String>());
    }
    for item in items::ALL {
        for tier in 0..3 {
            match reader.kit(item, tier) {
                Ok(m) => {
                    println!("{item} {}: {} corners, {}{}", tier + 1, m.corners(), if m.textured() { "painted" } else { "no texture" }, if m.spots.is_empty() { "" } else { ", has a screen" });
                    if let Some(dir) = std::env::var_os("PHASMO_KIT") {
                        let p = m.draw_as(m.view, 300, art::Pose { needle: Some(35.0), part: Some(0.7), ..Default::default() });
                        let _ = std::fs::write(Path::new(&dir).join(format!("{item} {tier}.rgba")), p.rgba);
                    }
                }
                Err(e) => println!("{item} {}: failed: {e}", tier + 1),
            }
        }
    }
    match reader.body(&g.scripts) {
        Ok(b) => {
            println!("player: {} corners, {}, crouch {} {:?}", b.models[0][0].corners(), if b.models[0][0].textured() { "painted" } else { "no texture" }, if b.crouch_known { "read" } else { "not found" }, b.shapes);
            if let Some(dir) = std::env::var_os("PHASMO_KIT") {
                for (n, m) in b.models.iter().flatten().enumerate() {
                    let _ = std::fs::write(Path::new(&dir).join(format!("body{n}.rgba")), m.draw_as((0.0, 0.0), 500, art::Pose::default()).rgba);
                }
                let _ = std::fs::write(Path::new(&dir).join("body4.rgba"), b.models[1][0].draw_as((0.6, 0.15), 500, art::Pose::default()).rgba);
                let _ = std::fs::write(Path::new(&dir).join("body5.rgba"), b.models[0][0].draw_as((0.6, 0.15), 500, art::Pose::default()).rgba);
            }
        }
        Err(e) => println!("player: failed: {e}"),
    }
    voice::check(&g.data, &g.scripts);
    photo::check(&g.data);
    println!("board: {} side objectives, ghost {:?}, bone {:?}", g.board.side.len(), g.board.ghost, g.board.bone);
    g.board.side.iter().for_each(|o| println!("  objective {}: {}", o.kind, o.text));
    match &g.store {
        Ok(items) => items.iter().for_each(|i| println!("store: {} {:?}", i.name, i.tiers.iter().map(|t| (t.tier, t.level, t.upgrade, t.cost, t.features.len())).collect::<Vec<_>>())),
        Err(e) => println!("store: failed: {e}"),
    }
    // PHASMO_LOOP=2 lists every ghost on the third spot of every map.
    let number: Option<usize> = std::env::var("PHASMO_LOOP").ok().and_then(|v| v.parse().ok());
    for m in &g.maps {
        println!("{}: level {:?}", m.name, m.level);
        let Some(level) = m.level else { continue };
        match level::load(&g.data, level, &g.scripts) {
            Err(e) => println!("  failed: {e}"),
            Ok(views) => {
                for v in views {
                    if !v.restricted {
                        for (i, r) in ring::all(&v).iter().enumerate().take(if number.is_some() { 99 } else { 8 }) {
                            println!("  loop {i}: floor {} {}: {:.1} m, {:.2} m high{}, a Spirit needs {:.0} s", r.floor, r.room, r.long, r.top, if r.wall { ", walls" } else { "" }, ring::best(r, 0, 0).time);
                            if number == Some(i) {
                                ring::report(r, &g);
                            }
                        }
                    }
                    for f in v.floors {
                        let picture = match level::picture(&g.data, &f.sprite) {
                            Ok(p) => format!("{:?}", p.size),
                            Err(e) => format!("no picture: {e}"),
                        };
                        println!("  {} floor {}: {} markers, {picture}", v.name, f.number, f.markers.len());
                        if std::env::var_os("PHASMO_MARKERS").is_some() {
                            for r in &f.rooms {
                                let show = |p: &[place::Pick]| p.iter().map(|p| format!("{:.0}%", p.share * 100.0)).collect::<Vec<_>>().join("+");
                                println!("    room {}: dots {} | {} | {} (floor {}), camera {}, book {}, crucifix {}", r.label, show(&r.picks.dots[0]), show(&r.picks.dots[1]), show(&r.picks.dots[2]), show(&r.picks.dots_floor), show(&r.picks.camera), show(&r.picks.book), show(&r.picks.crucifix[0]));
                            }
                            let name = |n: usize| f.rooms.iter().find(|r| r.whole == n).map_or("?", |r| &r.label);
                            for p in &f.pairs {
                                let [a, b] = p.rooms;
                                println!("    both {:?}: {} {:.0}% + {} {:.0}% at {:.1?}", p.tool, name(a.0), a.1 * 100.0, name(b.0), b.1 * 100.0, p.pick.at);
                            }
                            for m in &f.markers {
                                println!("    {:?} {:.3} {:.3} {}", m.kind, m.at[0], m.at[1], m.label);
                            }
                        }
                    }
                }
            }
        }
    }
}
