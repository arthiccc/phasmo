//! Blocks in columns that fill the screen, so that pages fit without scrolling.
use eframe::egui::{Align, Frame, Id, Layout, Ui};

/// Cuts blocks into this many columns in their order, with the longest column as short as possible.
// tetris, but the pieces are paragraphs and u cant rotate them
fn cut(tall: &[f32], cols: usize) -> Vec<usize> {
    let ends = |cap: f32| -> Option<Vec<usize>> {
        let (mut out, mut sum) = (Vec::new(), 0.0);
        for (n, h) in tall.iter().enumerate() {
            if sum > 0.0 && sum + h > cap {
                out.push(n);
                sum = 0.0;
            }
            sum += h;
        }
        out.push(tall.len());
        (out.len() <= cols).then_some(out)
    };
    let mut low = tall.iter().copied().fold(0.0, f32::max);
    let mut high = tall.iter().sum::<f32>().max(low);
    for _ in 0..14 {
        let mid = (low + high) / 2.0;
        if ends(mid + 0.01).is_some() { high = mid } else { low = mid }
    }
    ends(high + 0.01).unwrap_or_else(|| vec![tall.len()])
}

fn longest(tall: &[f32], ends: &[usize]) -> f32 {
    let mut from = 0;
    ends.iter().map(|to| tall[std::mem::replace(&mut from, *to)..*to].iter().sum::<f32>()).fold(0.0, f32::max)
}

/// How many columns of at least this width fit.
pub fn columns(ui: &Ui, least: f32, most: usize) -> usize {
    ((ui.available_width() / least) as usize).clamp(1, most)
}

/// Draws `n` blocks. `salt` names the page: its heights are remembered to split it well.
pub fn flow(ui: &mut Ui, salt: impl std::hash::Hash + std::fmt::Debug, cols: usize, n: usize, draw: &mut dyn FnMut(&mut Ui, usize)) {
    if n == 0 {
        return;
    }
    let id = Id::unique(("flow", ui.scope_id().with(salt), cols, n));
    let known: Option<(Vec<f32>, Vec<usize>)> = ui.data(|d| d.get_temp(id));
    if known.is_none() {
        // Measured first, shown after that.
        ui.ctx().request_discard("new page");
    }
    let (mut tall, old) = known.unwrap_or_else(|| (vec![150.0; n], Vec::new()));
    let best = cut(&tall, cols);
    // A caption that grows by a line does not move blocks to another column.
    let ends = if old.last() == Some(&n) && longest(&tall, &old) <= longest(&tall, &best) * 1.12 { old } else { best };
    let gap = ui.spacing().item_spacing.y;
    ui.columns(cols, |sides| {
        let mut from = 0;
        for (ui, to) in sides.iter_mut().zip(&ends) {
            // Columns stretch their text by default.
            ui.with_layout(Layout::top_down(Align::Min), |ui| {
                for i in std::mem::replace(&mut from, *to)..*to {
                    let r = ui.push_id(i, |ui| draw(ui, i)).response;
                    tall[i] = r.rect.height() + gap;
                }
            });
        }
    });
    ui.data_mut(|d| d.insert_temp(id, (tall, ends)));
}

/// A block with a background.
pub fn card(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    Frame::new().fill(ui.visuals().faint_bg_color).corner_radius(8.0).inner_margin(10.0).show(ui, |ui| {
        ui.set_width(ui.available_width());
        add(ui);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn columns_are_balanced() {
        assert_eq!(cut(&[1.0, 1.0, 1.0, 3.0], 2), [3, 4]);
        assert_eq!(cut(&[5.0, 1.0, 1.0, 1.0], 2), [1, 4]);
        assert_eq!(cut(&[2.0], 3), [1]);
        assert_eq!(longest(&[1.0, 1.0, 1.0, 3.0], &[3, 4]), 3.0);
        // Everything is in some column, and never in more than there are.
        for n in 1..20 {
            let tall: Vec<f32> = (0..n).map(|i| 10.0 + (i * 37 % 91) as f32).collect();
            for cols in 1..4 {
                let c = cut(&tall, cols);
                assert!(c.len() <= cols && c.last() == Some(&n));
            }
        }
    }
}
