//! Unified diff for one path. Coloring follows the diff, not the language.

use egui::{Color32, RichText, Sense, Ui, Vec2};
use rustrgit_core::{DiffLine, DiffLineKind, TextDiff};

use crate::theme::{self, palette};

const ROW_H: f32 = 18.0;
const GUTTER: f32 = 44.0;

pub(crate) fn show(ui: &mut Ui, diff: &TextDiff) {
    let colors = palette(ui);
    if diff.binary {
        ui.label(RichText::new("Binary file. No textual diff.").color(colors.muted));
        return;
    }
    if diff.lines.is_empty() {
        ui.label(RichText::new("No textual changes for this path.").color(colors.muted));
        return;
    }

    let height = (diff.lines.len() as f32 * ROW_H).clamp(ROW_H * 4.0, 320.0);
    egui::ScrollArea::both()
        .id_salt("diff-scroll")
        .max_height(height)
        .auto_shrink([false, false])
        .show_rows(ui, ROW_H, diff.lines.len(), |ui, range| {
            for line in &diff.lines[range] {
                line_row(ui, line);
            }
        });
    if diff.truncated {
        ui.label(
            RichText::new("Diff truncated.")
                .small()
                .color(colors.warning),
        );
    }
}

fn line_row(ui: &mut Ui, line: &DiffLine) {
    let colors = palette(ui);
    let (bg, fg) = line_colors(ui.visuals().dark_mode, line.kind, colors.text, colors.muted);
    let text_w = ui
        .painter()
        .layout_no_wrap(line.text.clone(), egui::FontId::monospace(12.0), fg)
        .size()
        .x
        + 8.0;
    let width = (GUTTER * 2.0 + 8.0 + text_w).max(ui.available_width());
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, ROW_H), Sense::hover());
    if bg != Color32::TRANSPARENT {
        ui.painter().rect_filled(rect, 0.0, bg);
    }
    let painter = ui.painter();
    let num_font = egui::FontId::monospace(11.0);
    let draw_num = |text: String, right: f32| {
        if text.is_empty() {
            return;
        }
        painter.text(
            egui::pos2(right, rect.center().y),
            egui::Align2::RIGHT_CENTER,
            text,
            num_font.clone(),
            colors.muted,
        );
    };
    draw_num(gutter(line.old_lineno), rect.left() + GUTTER - 6.0);
    draw_num(gutter(line.new_lineno), rect.left() + GUTTER * 2.0 - 6.0);
    painter.text(
        egui::pos2(rect.left() + GUTTER * 2.0 + 6.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        &line.text,
        egui::FontId::monospace(12.0),
        fg,
    );
}

fn gutter(lineno: Option<u32>) -> String {
    lineno.map(|n| format!("{n:>4}")).unwrap_or_default()
}

fn line_colors(
    dark: bool,
    kind: DiffLineKind,
    text: Color32,
    muted: Color32,
) -> (Color32, Color32) {
    let added = if dark {
        Color32::from_rgb(126, 214, 160)
    } else {
        Color32::from_rgb(18, 110, 62)
    };
    let removed = if dark {
        Color32::from_rgb(240, 140, 150)
    } else {
        Color32::from_rgb(160, 36, 52)
    };
    let hunk = if dark {
        Color32::from_rgb(150, 186, 240)
    } else {
        Color32::from_rgb(28, 72, 150)
    };
    match kind {
        DiffLineKind::Added => (added.gamma_multiply(0.18), added),
        DiffLineKind::Removed => (removed.gamma_multiply(0.18), removed),
        DiffLineKind::Hunk => (hunk.gamma_multiply(0.16), hunk),
        DiffLineKind::Context => (Color32::TRANSPARENT, text),
        DiffLineKind::Header | DiffLineKind::Meta => (Color32::TRANSPARENT, muted),
    }
}

/// Heading above a diff, naming the path and which side it came from.
pub(crate) fn heading(ui: &mut Ui, title: &str) {
    let colors = palette(ui);
    ui.add_space(theme::SPACE_SM);
    ui.label(
        RichText::new(title)
            .font(theme::semibold(13.0))
            .color(colors.text),
    );
    ui.add_space(theme::SPACE_XS);
}
