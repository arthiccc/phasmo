//! Pictures of clues and items, read from the game files in the background and kept once shown.
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, Sender};

use eframe::egui::{self, Color32, Rect, RichText, Sense, TextureHandle, Ui, Vec2};

use crate::art::Reader;
use crate::game::{Evidence, Res};
use crate::level::{self, Picture, Sprite};
use crate::rules::id;
use crate::unity::{Cursor, SerializedFile};

const TEXTURE: i32 = 28;
const CUBE: i32 = 89;
/// The files with the prints, the example photos and the light patterns.
const CLUES: [&str; 2] = ["sharedassets3.assets", "sharedassets4.assets"];

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Key {
    /// A print that glows under UV light, by the game's name for it.
    Print(&'static str),
    Photo(&'static str),
    Icon(Sprite),
    /// A writing book the ghost wrote in: tier from 0, and which page.
    Book(usize, usize),
}

/// Pictures that tell a ghost apart, next to the ordinary ones.
pub fn of(ghost: i32) -> &'static [(&'static str, &'static str)] {
    match ghost {
        id::OBAKE => &[
            ("Hand Print 1", "normal hand"), ("Hand Print Obake", "Obake only"),
            ("Small Fingerprint", "normal finger"), ("Small Fingerprint Obake", "Obake only"),
            ("Multi Fingerprints 1", "normal, on keyboards"), ("Multi Fingerprints Obake", "Obake only"),
        ],
        _ => &[],
    }
}

/// Glowing green on nothing, as in the game: the texture only gives the shape.
// green because radioactive hands are scarier
fn glow(mut p: Picture) -> Picture {
    let flat = p.rgba.chunks_exact(4).all(|c| c[3] == p.rgba[3]);
    for c in p.rgba.chunks_exact_mut(4) {
        let shape = if flat { c[0].max(c[1]).max(c[2]) } else { c[3] };
        c.copy_from_slice(&[60, 255, 190, shape]);
    }
    p
}

struct Files {
    data: PathBuf,
    /// Each opened file with the pictures in it by name.
    clues: Vec<(SerializedFile, HashMap<String, i64>)>,
    icons: Reader,
}

impl Files {
    fn named(&mut self, name: &str) -> Res<Picture> {
        while !self.clues.iter().any(|c| c.1.contains_key(name)) {
            // The second file is only opened for what the first one lacks.
            let file = CLUES.get(self.clues.len()).ok_or("the picture is not in the game files")?;
            let mut f = SerializedFile::open(&self.data.join(file))?;
            let ids: Vec<(i64, u64, usize)> = f.objects.iter().filter(|o| matches!(o.class_id, TEXTURE | CUBE)).map(|o| (o.path_id, o.offset, o.size as usize)).collect();
            let mut names = HashMap::new();
            for (id, offset, size) in ids {
                let head = f.read(offset, size.min(120))?;
                if let Ok(n) = Cursor::new(&head).string() {
                    names.insert(n, id);
                }
            }
            self.clues.push((f, names));
        }
        let (f, names) = self.clues.iter_mut().find(|c| c.1.contains_key(name)).unwrap();
        let raw = f.raw(names[name])?;
        // Light patterns are much larger than they are shown.
        level::texture(&self.data, &raw, if name.contains("Cookie") { 2 } else { 0 })
    }
    fn get(&mut self, key: &Key) -> Res<Picture> {
        match key {
            Key::Print(n) => self.named(n).map(glow),
            Key::Photo(n) => self.named(n),
            Key::Icon(s) => self.icons.sprite(s, 420),
            Key::Book(tier, page) => self.icons.book(*tier, *page),
        }
    }
}

/// Room for the line under a picture.
fn least(height: f32) -> f32 {
    if height < 80.0 { 78.0 } else { 96.0 }
}

type Answer = (Key, Result<Picture, String>);

/// Every picture asked for so far.
#[derive(Default)]
// family photos. nobody in them is alive
pub struct Album {
    got: HashMap<Key, Option<Result<TextureHandle, String>>>,
    line: Option<(Sender<Key>, Receiver<Answer>)>,
}

impl Album {
    fn get(&mut self, ctx: &egui::Context, data: &Path, key: &Key) -> Option<Result<TextureHandle, String>> {
        let (ask, answers) = self.line.get_or_insert_with(|| {
            let (ask, asked) = channel::<Key>();
            let (tell, told) = channel();
            let (ctx, data) = (ctx.clone(), data.to_owned());
            std::thread::spawn(move || {
                let mut files = Files { icons: Reader::new(&data), data, clues: Vec::new() };
                for key in asked {
                    let p = files.get(&key).map_err(|e| e.to_string());
                    if tell.send((key, p)).is_err() {
                        return;
                    }
                    ctx.request_repaint();
                }
            });
            (ask, told)
        });
        while let Ok((key, p)) = answers.try_recv() {
            let t = p.map(|p| ctx.load_texture("photo", egui::ColorImage::from_rgba_unmultiplied(p.size, &p.rgba), egui::TextureOptions::LINEAR));
            self.got.insert(key, Some(t));
        }
        if !self.got.contains_key(key) {
            self.got.insert(key.clone(), None);
            let _ = ask.send(key.clone());
        }
        self.got[key].clone()
    }

    /// A framed picture with a line under it. Pointing at it shows it large.
    pub fn show(&mut self, ui: &mut Ui, data: &Path, key: &Key, about: &str, height: f32) {
        let picture = self.get(ui.ctx(), data, key);
        let shape = match &picture {
            Some(Ok(t)) => t.resolution_vec2(),
            _ => Vec2::splat(1.0),
        };
        let size = Vec2::new((height * shape.x / shape.y).clamp(height * 0.6, height * 2.2), height);
        ui.vertical(|ui| {
            ui.set_width(size.x.max(least(height)));
            let (area, touch) = ui.allocate_exact_size(size, Sense::hover());
            ui.painter().rect_filled(area, 5.0, Color32::from_gray(12));
            match picture {
                Some(Ok(t)) => {
                    let fit = shape * (size.x / shape.x).min(size.y / shape.y);
                    let uv = Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
                    ui.painter().image(t.id(), Rect::from_center_size(area.center(), fit), uv, Color32::WHITE);
                    touch.on_hover_ui(|ui| {
                        let large = shape * (420.0 / shape.x).min(420.0 / shape.y);
                        let (area, _) = ui.allocate_exact_size(large, Sense::hover());
                        ui.painter().rect_filled(area, 5.0, Color32::from_gray(12));
                        ui.painter().image(t.id(), area, uv, Color32::WHITE);
                        ui.label(about);
                    });
                }
                Some(Err(e)) => {
                    ui.painter().text(area.center(), egui::Align2::CENTER_CENTER, "?", egui::FontId::proportional(18.0), ui.visuals().weak_text_color());
                    touch.on_hover_text(format!("No picture: {e}"));
                }
                None => {}
            }
            if !about.is_empty() {
                ui.label(RichText::new(about).size(12.0));
            }
        });
    }

    /// Several pictures next to each other, in as many rows as they need.
    pub fn rows(&mut self, ui: &mut Ui, data: &Path, list: &[(Key, &str)], height: f32) {
        let room = ui.available_width();
        let gap = ui.spacing().item_spacing.x;
        let mut lines: Vec<Vec<&(Key, &str)>> = vec![Vec::new()];
        let mut used = 0.0;
        for x in list {
            let shape = match self.get(ui.ctx(), data, &x.0) {
                Some(Ok(t)) => t.resolution_vec2(),
                _ => Vec2::splat(1.0),
            };
            let width = (height * shape.x / shape.y).clamp(height * 0.6, height * 2.2).max(least(height)) + gap;
            if used + width > room && used > 0.0 {
                lines.push(Vec::new());
                used = 0.0;
            }
            used += width;
            lines.last_mut().unwrap().push(x);
        }
        for line in lines {
            ui.horizontal_top(|ui| {
                for (key, about) in line {
                    self.show(ui, data, key, about, height);
                }
            });
        }
    }

    /// Only the picture, for lists.
    pub fn icon(&mut self, ui: &mut Ui, data: &Path, key: &Key, area: Rect) {
        if let Some(Ok(t)) = self.get(ui.ctx(), data, key) {
            let shape = t.resolution_vec2();
            let fit = shape * (area.width() / shape.x).min(area.height() / shape.y);
            ui.painter().image(t.id(), Rect::from_center_size(area.center(), fit), Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), Color32::WHITE);
        }
    }
}

/// Tries every clue picture, for the `check` command.
pub fn check(data: &Path) {
    let mut files = Files { data: data.to_owned(), clues: Vec::new(), icons: Reader::new(data) };
    let photos = Evidence::ALL.into_iter().flat_map(crate::clue::pictures).map(|p| p.0);
    let books = (0..3).flat_map(|t| (0..crate::art::BOOKS[t].1).map(move |n| Key::Book(t, n)));
    let lights = ["DOTS 1 Cookie_NOMIPSTREAMING", "DOTS 2 Cookie_NOMIPSTREAMING", "DOTS 3 Cookie_NOMIPSTREAMING"].map(Key::Print);
    let prints = of(id::OBAKE).iter().map(|p| Key::Print(p.0));
    for key in photos.chain(prints).chain(lights).chain(books) {
        match files.get(&key) {
            Ok(p) => println!("{key:?}: {:?}", p.size),
            Err(e) => println!("{key:?}: failed: {e}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prints_glow_in_their_shape() {
        let p = glow(Picture { size: [2, 1], rgba: vec![9, 9, 9, 0, 9, 9, 9, 200] });
        assert_eq!(p.rgba, [60, 255, 190, 0, 60, 255, 190, 200]);
        // Without see-through parts the brightness is the shape.
        let p = glow(Picture { size: [2, 1], rgba: vec![0, 0, 0, 255, 80, 90, 70, 255] });
        assert_eq!((p.rgba[3], p.rgba[7]), (0, 90));
    }
}
