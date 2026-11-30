//! Branches and tags.

use std::collections::BTreeMap;

use egui::{RichText, ScrollArea, Ui};
use rustrgit_core::{BranchInfo, BranchKind, Snapshot};

use crate::theme::{self, MUTED};

pub(crate) fn show(
    ui: &mut Ui,
    snapshot: Option<&Snapshot>,
    selected: &mut Option<String>,
    scroll_to: &mut Option<String>,
) {
    let Some(snapshot) = snapshot else {
        ui.label(
            RichText::new("Branches and tags show up after a repository is opened.").color(MUTED),
        );
        return;
    };

    ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            section(ui, "Branches");
            let locals: Vec<&BranchInfo> = snapshot
                .branches
                .iter()
                .filter(|branch| branch.kind == BranchKind::Local)
                .collect();
            if locals.is_empty() {
                ui.label(RichText::new("No local branches").small().color(MUTED));
            }
            for branch in locals {
                branch_row(ui, branch, branch_label(branch), selected, scroll_to);
            }

            ui.add_space(10.0);
            section(ui, "Remotes");
            let mut remotes: BTreeMap<&str, Vec<&BranchInfo>> = BTreeMap::new();
            for branch in snapshot
                .branches
                .iter()
                .filter(|branch| branch.kind == BranchKind::Remote)
            {
                let (remote, _) = split_remote(&branch.name);
                remotes.entry(remote).or_default().push(branch);
            }
            if remotes.is_empty() {
                ui.label(
                    RichText::new("No remote-tracking branches")
                        .small()
                        .color(MUTED),
                );
            }
            for (remote, branches) in remotes {
                ui.collapsing(remote, |ui| {
                    for branch in branches {
                        let label = branch
                            .name
                            .split_once('/')
                            .map_or(branch.name.as_str(), |(_, name)| name);
                        branch_row(ui, branch, label, selected, scroll_to);
                    }
                });
            }

            ui.add_space(10.0);
            section(ui, "Tags");
            if snapshot.tags.is_empty() {
                ui.label(RichText::new("No tags").small().color(MUTED));
            }
            for tag in &snapshot.tags {
                let label = RichText::new(&tag.name).color(theme::WARNING);
                if ui.selectable_label(false, label).clicked() {
                    if let Some(commit) = &tag.peeled_commit {
                        *selected = Some(commit.clone());
                        *scroll_to = Some(commit.clone());
                        ui.ctx().request_repaint();
                    }
                }
            }
        });
}

fn section(ui: &mut Ui, title: &str) {
    ui.label(RichText::new(title).strong().size(13.0));
    ui.add_space(2.0);
}

fn branch_label(branch: &BranchInfo) -> &str {
    branch.name.as_str()
}

fn branch_row(
    ui: &mut Ui,
    branch: &BranchInfo,
    label: &str,
    selected: &mut Option<String>,
    scroll_to: &mut Option<String>,
) {
    let text = if branch.is_head {
        RichText::new(format!("● {label}"))
            .color(theme::ACCENT)
            .strong()
    } else {
        RichText::new(label)
    };
    let is_selected = selected.as_deref() == Some(branch.target.as_str());
    if ui.selectable_label(is_selected, text).clicked() {
        *selected = Some(branch.target.clone());
        *scroll_to = Some(branch.target.clone());
        ui.ctx().request_repaint();
    }
}

fn split_remote(name: &str) -> (&str, &str) {
    name.split_once('/').unwrap_or(("remote", name))
}
