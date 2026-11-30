//! Working tree status.

use egui::{RichText, ScrollArea, Ui};
use rustrgit_core::{PathChange, WorktreeStatus};

use crate::theme::{self, kind_color, MUTED};

pub(crate) fn show(ui: &mut Ui, status: Option<&WorktreeStatus>) {
    let Some(status) = status else {
        ui.label(
            RichText::new("Working tree status shows up after a repository is opened.")
                .color(MUTED),
        );
        return;
    };

    ui.horizontal(|ui| {
        ui.label(RichText::new("Working tree").strong());
        ui.label(
            RichText::new(format!(
                "{} staged   {} unstaged   {} untracked",
                status.staged.len(),
                status.unstaged.len(),
                status.untracked.len()
            ))
            .small()
            .color(MUTED),
        );
        if status.truncated {
            ui.label(
                RichText::new("list truncated")
                    .small()
                    .color(theme::WARNING),
            );
        }
    });

    if !status.conflicted.is_empty() {
        ui.label(
            RichText::new(format!(
                "{} conflicted paths. rustrgit does not resolve conflicts yet.",
                status.conflicted.len()
            ))
            .color(theme::DANGER),
        );
        for change in &status.conflicted {
            file_line(ui, change);
        }
    }

    if status.is_clean() {
        ui.add_space(8.0);
        ui.label(RichText::new("Working tree clean").color(theme::ACCENT));
        return;
    }

    ui.columns(3, |columns| {
        file_column(&mut columns[0], "Staged", &status.staged);
        file_column(&mut columns[1], "Unstaged", &status.unstaged);
        file_column(&mut columns[2], "Untracked", &status.untracked);
    });
}

fn file_column(ui: &mut Ui, title: &str, files: &[PathChange]) {
    ui.label(
        RichText::new(format!("{title} ({})", files.len()))
            .small()
            .strong(),
    );
    ScrollArea::vertical()
        .id_salt(title)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            if files.is_empty() {
                ui.label(RichText::new("—").color(MUTED));
                return;
            }
            for change in files {
                file_line(ui, change);
            }
        });
}

fn file_line(ui: &mut Ui, change: &PathChange) {
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(change.kind.letter())
                .monospace()
                .strong()
                .color(kind_color(change.kind)),
        );
        ui.label(RichText::new(change.label()).monospace().size(12.0));
    });
}
