//! Selected commit: message and changed paths.

use egui::{RichText, ScrollArea, Ui};
use rustrgit_core::{CommitSummary, Snapshot};

use crate::app::FileState;
use crate::theme::{self, kind_color, MUTED};
use crate::timefmt::format_git_time;

pub(crate) fn show(
    ui: &mut Ui,
    snapshot: &Snapshot,
    selected: Option<&str>,
    files: Option<&FileState>,
) {
    ui.label(RichText::new("Details").strong().size(13.0));
    ui.separator();
    let Some(id) = selected else {
        ui.add_space(8.0);
        ui.label(
            RichText::new("Select a commit to read its message and the paths it changed.")
                .color(MUTED),
        );
        return;
    };

    ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            if let Some(commit) = snapshot
                .history
                .commits
                .iter()
                .find(|commit| commit.id == id)
            {
                summary(ui, commit);
            } else {
                ui.label("This commit is outside the loaded history.");
                ui.label(RichText::new(id).monospace().small().color(MUTED));
            }
            ui.add_space(8.0);
            ui.label(RichText::new("Files").strong());
            match files.filter(|state| state.commit_id == id) {
                None => {
                    ui.label(RichText::new("Reading files…").color(MUTED));
                }
                Some(state) => {
                    if let Some(error) = &state.error {
                        ui.colored_label(theme::DANGER, error);
                    } else if state.files.is_empty() {
                        ui.label(RichText::new("No file changes.").color(MUTED));
                    } else {
                        for change in &state.files {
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
                        if state.truncated {
                            ui.label(RichText::new("File list truncated.").small().color(MUTED));
                        }
                    }
                }
            }
        });
}

fn summary(ui: &mut Ui, commit: &CommitSummary) {
    ui.label(RichText::new(&commit.summary).strong().size(15.0));
    ui.label(
        RichText::new(&commit.id)
            .monospace()
            .size(11.0)
            .color(MUTED),
    );
    ui.label(format!("{} <{}>", commit.author_name, commit.author_email));
    ui.label(
        RichText::new(format_git_time(
            commit.author_time,
            commit.author_offset_minutes,
        ))
        .color(MUTED),
    );
    if commit.author_name != commit.committer_name
        || commit.author_email != commit.committer_email
        || commit.author_time != commit.committer_time
    {
        ui.label(
            RichText::new(format!(
                "Committed by {} <{}> at {}",
                commit.committer_name,
                commit.committer_email,
                format_git_time(commit.committer_time, commit.committer_offset_minutes)
            ))
            .small()
            .color(MUTED),
        );
    }
    if !commit.parent_ids.is_empty() {
        let parents: Vec<String> = commit
            .parent_ids
            .iter()
            .map(|id| id.chars().take(7).collect())
            .collect();
        ui.label(
            RichText::new(format!("Parents {}", parents.join(" ")))
                .small()
                .color(MUTED),
        );
    }
    if !commit.body.is_empty() {
        ui.add_space(6.0);
        ui.label(commit.body.as_str());
    }
}
