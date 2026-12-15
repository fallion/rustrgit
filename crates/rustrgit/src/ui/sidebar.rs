//! Resizable branch, remote, and tag list.

use std::collections::BTreeMap;

use egui::{Color32, RichText, ScrollArea, Sense, Stroke, Ui, Vec2};
use rustrgit_core::{BranchInfo, BranchKind, Snapshot};

use crate::theme::palette;

pub(crate) fn show(
    ui: &mut Ui,
    snapshot: &Snapshot,
    selected: &mut Option<String>,
    scroll_to: &mut Option<String>,
) {
    ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            let locals: Vec<&BranchInfo> = snapshot
                .branches
                .iter()
                .filter(|branch| branch.kind == BranchKind::Local)
                .collect();
            egui::CollapsingHeader::new(section_title("Branches", locals.len()))
                .id_salt("sidebar-branches")
                .default_open(true)
                .show(ui, |ui| {
                    if locals.is_empty() {
                        muted(ui, "No local branches");
                    }
                    for branch in locals {
                        branch_row(ui, branch, branch.name.as_str(), selected, scroll_to);
                    }
                });

            let mut remotes: BTreeMap<&str, Vec<&BranchInfo>> = BTreeMap::new();
            for branch in snapshot
                .branches
                .iter()
                .filter(|branch| branch.kind == BranchKind::Remote)
            {
                let remote = branch
                    .name
                    .split_once('/')
                    .map_or("remote", |(name, _)| name);
                remotes.entry(remote).or_default().push(branch);
            }
            let remote_count: usize = remotes.values().map(Vec::len).sum();
            egui::CollapsingHeader::new(section_title("Remotes", remote_count))
                .id_salt("sidebar-remotes")
                .default_open(true)
                .show(ui, |ui| {
                    if remotes.is_empty() {
                        muted(ui, "No remote-tracking branches");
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
                });

            egui::CollapsingHeader::new(section_title("Tags", snapshot.tags.len()))
                .id_salt("sidebar-tags")
                .default_open(true)
                .show(ui, |ui| {
                    if snapshot.tags.is_empty() {
                        muted(ui, "No tags");
                    }
                    for tag in &snapshot.tags {
                        let colors = palette(ui);
                        ui.horizontal(|ui| {
                            tag_icon(ui, colors.warning);
                            let label = RichText::new(&tag.name).color(colors.warning);
                            let response = ui.selectable_label(false, label);
                            let tip = match &tag.message {
                                Some(message) => format!("{}\n{message}", tag.name),
                                None => tag.name.clone(),
                            };
                            if response.on_hover_text(tip).clicked() {
                                if let Some(commit) = &tag.peeled_commit {
                                    *selected = Some(commit.clone());
                                    *scroll_to = Some(commit.clone());
                                    ui.ctx().request_repaint();
                                }
                            }
                        });
                    }
                });
        });
}

fn section_title(name: &str, count: usize) -> String {
    format!("{name}  {count}")
}

fn muted(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).small().color(palette(ui).muted));
}

fn branch_row(
    ui: &mut Ui,
    branch: &BranchInfo,
    label: &str,
    selected: &mut Option<String>,
    scroll_to: &mut Option<String>,
) {
    let colors = palette(ui);
    let is_selected = selected.as_deref() == Some(branch.target.as_str());
    ui.horizontal(|ui| {
        let icon_color = if branch.is_head {
            colors.accent
        } else if branch.kind == BranchKind::Remote {
            colors.muted
        } else {
            colors.text
        };
        if branch.kind == BranchKind::Remote {
            remote_icon(ui, icon_color);
        } else {
            branch_icon(ui, icon_color);
        }
        let text = if branch.is_head {
            RichText::new(label).color(colors.accent).strong()
        } else {
            RichText::new(label)
        };
        let response = ui.selectable_label(is_selected, text);
        let tip = match &branch.upstream {
            Some(upstream) => format!("{}\ntracking {upstream}", branch.name),
            None => branch.name.clone(),
        };
        if response.on_hover_text(tip).clicked() {
            *selected = Some(branch.target.clone());
            *scroll_to = Some(branch.target.clone());
            ui.ctx().request_repaint();
        }
    });
}

fn branch_icon(ui: &mut Ui, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(14.0), Sense::hover());
    let painter = ui.painter();
    let center = rect.center();
    let stroke = Stroke::new(1.4, color);
    painter.circle_stroke(center, 3.2, stroke);
    painter.line_segment(
        [
            egui::pos2(center.x, rect.top() + 1.0),
            egui::pos2(center.x, center.y - 3.2),
        ],
        stroke,
    );
}

fn remote_icon(ui: &mut Ui, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(14.0), Sense::hover());
    let painter = ui.painter();
    let stroke = Stroke::new(1.3, color);
    painter.circle_stroke(egui::pos2(rect.left() + 4.5, rect.center().y), 2.4, stroke);
    painter.circle_stroke(egui::pos2(rect.right() - 4.5, rect.center().y), 2.4, stroke);
}

fn tag_icon(ui: &mut Ui, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(14.0), Sense::hover());
    let c = rect.center();
    let painter = ui.painter();
    painter.add(egui::Shape::closed_line(
        vec![
            egui::pos2(c.x, rect.top() + 2.0),
            egui::pos2(rect.right() - 2.0, c.y),
            egui::pos2(c.x, rect.bottom() - 2.0),
            egui::pos2(rect.left() + 2.0, c.y),
        ],
        Stroke::new(1.4, color),
    ));
}
