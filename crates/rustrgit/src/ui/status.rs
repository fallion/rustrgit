//! Compact working-tree list for the detail panel.

use egui::{RichText, Ui};
use rustrgit_core::{PathChange, WorktreeStatus};

use crate::theme::{self, kind_color, palette};

pub(crate) fn show(ui: &mut Ui, status: &WorktreeStatus) {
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

    if !status.conflicted.is_empty() {
        ui.label(
            RichText::new(format!(
                "{} conflicted paths. This build does not resolve them.",
                status.conflicted.len()
            ))
            .color(colors.danger),
        );
        for change in &status.conflicted {
            file_line(ui, change);
        }
        ui.add_space(theme::SPACE_SM);
    }

    if status.is_clean() {
        ui.label(RichText::new("Working tree clean").color(colors.accent));
        return;
    }

    group(ui, "Staged", &status.staged);
    group(ui, "Unstaged", &status.unstaged);
    group(ui, "Untracked", &status.untracked);
}

fn group(ui: &mut Ui, title: &str, files: &[PathChange]) {
    if files.is_empty() {
        return;
    }
    let colors = palette(ui);
    ui.add_space(theme::SPACE_XS);
    ui.label(
        RichText::new(format!("{title}  {}", files.len()))
            .small()
            .color(colors.muted),
    );
    for change in files {
        file_line(ui, change);
    }
}

fn file_line(ui: &mut Ui, change: &PathChange) {
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(change.kind.letter())
                .monospace()
                .strong()
                .color(kind_color(ui, change.kind)),
        );
        ui.label(RichText::new(change.label()).monospace().size(12.0));
    });
}
