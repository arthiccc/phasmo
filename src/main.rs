#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod app;
mod collect;
mod dump;
mod game;
mod level;
mod place;
mod rules;
mod sound;
mod speech;
mod tabs;
mod unity;

use std::path::Path;

/// Default window size.
pub const WINDOW: [f32; 2] = [1200.0, 800.0];

fn main() -> eframe::Result {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let [cmd, dir] = &args[..] {
        if cmd == "check" {
            check(Path::new(dir));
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
        viewport: eframe::egui::ViewportBuilder::default().with_title("phasmo").with_icon(icon()).with_inner_size(WINDOW).with_min_inner_size([300.0, 220.0]),
        ..Default::default()
    };
    eframe::run_native("phasmo", options, Box::new(|cc| Ok(Box::new(app::App::new(cc)))))
}

/// The logo for the title bar and the taskbar. The simple version, since it is shown small.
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
    for m in &g.maps {
        println!("{}: level {:?}", m.name, m.level);
        let Some(level) = m.level else { continue };
        match level::load(&g.data, level, &g.scripts) {
            Err(e) => println!("  failed: {e}"),
            Ok(views) => {
                for v in views {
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
