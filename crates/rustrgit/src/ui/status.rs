//! Compact working-tree list for the detail panel.

use egui::{RichText, Sense, Ui, Vec2};
use rustrgit_core::{PathChange, WorktreeStatus};

use crate::theme::{self, kind_color, palette};
use crate::ui::{DiffSource, FilePick};

pub(crate) fn show(
    ui: &mut Ui,
    status: &WorktreeStatus,
    current: Option<&FilePick>,
) -> Option<FilePick> {
    let colors = palette(ui);
    ui.horizontal(|ui| {
        ui.label(
            RichText::new("Working tree")
                .font(theme::semibold(13.0))
                .color(colors.text),
        );
        if status.truncated {
            ui.label(RichText::new("truncated").small().color(colors.warning));
        }
    });
    ui.add_space(theme::SPACE_XS);

    let mut picked = None;
    if !status.conflicted.is_empty() {
        ui.label(
            RichText::new(format!(
                "{} conflicted paths. This build does not resolve them.",
                status.conflicted.len()
            ))
            .color(colors.danger),
        );
        for change in &status.conflicted {
            let _ = file_button(ui, change, false);
        }
        ui.add_space(theme::SPACE_SM);
    }

    if status.is_clean() {
        ui.label(RichText::new("Working tree clean").color(colors.accent));
        return None;
    }

    picked = picked.or(group(
        ui,
        "Staged",
        DiffSource::Staged,
        &status.staged,
        current,
    ));
    picked = picked.or(group(
        ui,
        "Unstaged",
        DiffSource::Unstaged,
        &status.unstaged,
        current,
    ));
    picked = picked.or(group(
        ui,
        "Untracked",
        DiffSource::Untracked,
        &status.untracked,
        current,
    ));
    picked
}

fn group(
    ui: &mut Ui,
    title: &str,
    source: DiffSource,
    files: &[PathChange],
    current: Option<&FilePick>,
) -> Option<FilePick> {
    if files.is_empty() {
        return None;
    }
    let colors = palette(ui);
    ui.add_space(theme::SPACE_XS);
    ui.label(
        RichText::new(format!("{title}  {}", files.len()))
            .small()
            .color(colors.muted),
    );
    let mut picked = None;
    for change in files {
        let selected =
            current.is_some_and(|pick| pick.source == source && pick.path == change.path);
        if file_button(ui, change, selected) {
            picked = Some(FilePick {
                path: change.path.clone(),
                source,
                commit_id: None,
            });
        }
    }
    picked
}

pub(crate) fn file_button(ui: &mut Ui, change: &PathChange, selected: bool) -> bool {
    let colors = palette(ui);
    let width = ui.available_width();
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, 22.0), Sense::click());
    let bg = if selected {
        colors.row_select
    } else if response.hovered() {
        colors.row_hover
    } else {
        egui::Color32::TRANSPARENT
    };
    if bg != egui::Color32::TRANSPARENT {
        ui.painter()
            .rect_filled(rect, egui::CornerRadius::same(4), bg);
    }
    let painter = ui.painter().with_clip_rect(rect);
    painter.text(
        egui::pos2(rect.left() + 2.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        change.kind.letter(),
        egui::FontId::monospace(13.0),
        kind_color(ui, change.kind),
    );
    painter.text(
        egui::pos2(rect.left() + 22.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        change.label(),
        egui::FontId::monospace(12.0),
        colors.text,
    );
    response
        .on_hover_text(format!("Show diff for {}", change.label()))
        .clicked()
}
