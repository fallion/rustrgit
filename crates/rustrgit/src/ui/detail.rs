//! Selected commit and the working tree, stacked in the right panel.

use egui::{RichText, ScrollArea, Ui};
use rustrgit_core::CommitSummary;

use crate::app::FileState;
use crate::theme::{self, kind_color, palette};
use crate::timefmt::format_git_time;
use crate::ui::status;

pub(crate) fn show(
    ui: &mut Ui,
    snapshot: &rustrgit_core::Snapshot,
    selected: Option<&str>,
    files: Option<&FileState>,
) {
    let colors = palette(ui);
    ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.label(
                RichText::new("Commit")
                    .font(theme::semibold(13.0))
                    .color(colors.muted),
            );
            ui.add_space(theme::SPACE_SM);
            match selected {
                None => {
                    ui.label(
                        RichText::new(
                            "Select a commit to read its message and the paths it changed.",
                        )
                        .color(colors.muted),
                    );
                }
                Some(id) => {
                    if let Some(commit) = snapshot
                        .history
                        .commits
                        .iter()
                        .find(|commit| commit.id == id)
                    {
                        summary(ui, commit);
                    } else {
                        ui.label("This commit is outside the loaded history.");
                        ui.label(RichText::new(id).monospace().small().color(colors.muted));
                    }
                    ui.add_space(theme::SPACE_MD);
                    ui.label(
                        RichText::new("Files")
                            .font(theme::semibold(13.0))
                            .color(colors.muted),
                    );
                    ui.add_space(theme::SPACE_XS);
                    match files.filter(|state| state.commit_id == id) {
                        None => {
                            ui.label(RichText::new("Reading files…").color(colors.muted));
                        }
                        Some(state) => files_of(ui, state),
                    }
                }
            }

            ui.add_space(theme::SPACE_LG);
            ui.separator();
            ui.add_space(theme::SPACE_SM);
            status::show(ui, &snapshot.status);
        });
}

fn summary(ui: &mut Ui, commit: &CommitSummary) {
    let colors = palette(ui);
    ui.label(
        RichText::new(&commit.summary)
            .font(theme::semibold(16.0))
            .color(colors.text),
    );
    ui.add_space(theme::SPACE_XS);
    ui.label(
        RichText::new(&commit.id)
            .monospace()
            .size(11.0)
            .color(colors.muted),
    );
    ui.label(format!("{} <{}>", commit.author_name, commit.author_email));
    ui.label(
        RichText::new(format_git_time(
            commit.author_time,
            commit.author_offset_minutes,
        ))
        .color(colors.muted),
    );
    if commit.author_name != commit.committer_name
        || commit.author_email != commit.committer_email
        || commit.author_time != commit.committer_time
    {
        ui.label(
            RichText::new(format!(
                "Committed by {} <{}>",
                commit.committer_name, commit.committer_email
            ))
            .small()
            .color(colors.muted),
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
                .color(colors.muted),
        );
    }
    if !commit.body.is_empty() {
        ui.add_space(theme::SPACE_SM);
        ui.label(commit.body.as_str());
    }
}

fn files_of(ui: &mut Ui, state: &FileState) {
    let colors = palette(ui);
    if let Some(error) = &state.error {
        ui.colored_label(colors.danger, error);
        return;
    }
    if state.files.is_empty() {
        ui.label(RichText::new("No file changes.").color(colors.muted));
        return;
    }
    for change in &state.files {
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
    if state.truncated {
        ui.label(
            RichText::new("File list truncated.")
                .small()
                .color(colors.muted),
        );
    }
}
