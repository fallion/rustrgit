//! Commit list and lane graph.

use egui::{Color32, Rect, RichText, Sense, Stroke, Ui, Vec2};
use rustrgit_core::{Decoration, DecorationKind, GraphRow, History};

use crate::theme::{self, lane_color, MUTED, ROW_HOVER, ROW_SELECT};
use crate::timefmt::format_git_time;

const ROW_H: f32 = 28.0;
const LANE_W: f32 = 14.0;
const AUTHOR_W: f32 = 132.0;
const DATE_W: f32 = 148.0;

pub(crate) fn show(
    ui: &mut Ui,
    history: &History,
    selected: &mut Option<String>,
    scroll_to: &mut Option<String>,
) {
    if history.commits.is_empty() {
        ui.label("This repository has no commits yet.");
        return;
    }

    let graph_w = history.max_columns.max(1) as f32 * LANE_W + 16.0;
    header(ui, graph_w);

    let mut area = egui::ScrollArea::vertical()
        .id_salt("history-scroll")
        .auto_shrink([false, false]);
    if let Some(id) = scroll_to.clone() {
        if let Some(index) = history.commits.iter().position(|commit| commit.id == id) {
            let stride = ROW_H + ui.spacing().item_spacing.y;
            area = area.vertical_scroll_offset(index as f32 * stride);
            *scroll_to = None;
        }
    }
    area.show_rows(ui, ROW_H, history.commits.len(), |ui, range| {
        for index in range {
            let commit = &history.commits[index];
            let is_selected = selected.as_deref() == Some(commit.id.as_str());
            row(ui, commit, graph_w, is_selected, selected);
        }
    });

    if history.truncated {
        ui.add_space(4.0);
        ui.label(
            RichText::new(format!(
                "Showing the latest {} commits. Raise the limit in the toolbar to load more.",
                history.commits.len()
            ))
            .small()
            .color(MUTED),
        );
    }
}

fn header(ui: &mut Ui, graph_w: f32) {
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 18.0), Sense::hover());
    let (author_rect, date_rect) = side_columns(rect);
    let commit_rect = Rect::from_min_max(
        egui::pos2(rect.left() + graph_w, rect.top()),
        egui::pos2(author_rect.left(), rect.bottom()),
    );
    let muted = |text: &str| egui::Label::new(RichText::new(text).small().color(MUTED));
    ui.put(commit_rect, muted("Commit"));
    ui.put(author_rect, muted("Author"));
    ui.put(date_rect, muted("Date"));
    ui.separator();
}

fn side_columns(rect: Rect) -> (Rect, Rect) {
    let date = Rect::from_min_max(egui::pos2(rect.right() - DATE_W, rect.top()), rect.max);
    let author = Rect::from_min_max(
        egui::pos2(date.left() - AUTHOR_W, rect.top()),
        egui::pos2(date.left(), rect.bottom()),
    );
    (author, date)
}

fn row(
    ui: &mut Ui,
    commit: &rustrgit_core::CommitSummary,
    graph_w: f32,
    is_selected: bool,
    selected: &mut Option<String>,
) {
    let available = ui.available_width();
    let (rect, response) = ui.allocate_exact_size(Vec2::new(available, ROW_H), Sense::click());
    let bg = if is_selected {
        ROW_SELECT
    } else if response.hovered() {
        ROW_HOVER
    } else {
        Color32::TRANSPARENT
    };
    if bg != Color32::TRANSPARENT {
        ui.painter().rect_filled(rect, 0.0, bg);
    }
    ui.painter()
        .hline(rect.x_range(), rect.bottom(), Stroke::new(1.0, theme::LINE));

    let graph_rect = Rect::from_min_size(rect.min, Vec2::new(graph_w, rect.height()));
    paint_graph(ui.painter(), graph_rect, &commit.graph);

    let (author_rect, date_rect) = side_columns(rect);
    let text_rect = Rect::from_min_max(
        egui::pos2(rect.left() + graph_w, rect.top()),
        egui::pos2(author_rect.left(), rect.bottom()),
    );
    ui.scope_builder(
        egui::UiBuilder::new()
            .max_rect(text_rect)
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
        |ui| {
            ui.add(
                egui::Label::new(
                    RichText::new(&commit.short_id)
                        .monospace()
                        .color(MUTED)
                        .size(12.0),
                )
                .sense(Sense::hover()),
            );
            for decoration in commit.decorations.iter().take(3) {
                chip(ui, decoration, lane_color(commit.graph.color));
            }
            let extra = commit.decorations.len().saturating_sub(3);
            if extra > 0 {
                ui.label(RichText::new(format!("+{extra}")).small().color(MUTED));
            }
            let summary_w = ui.available_width().max(24.0);
            ui.add_sized(
                Vec2::new(summary_w, ROW_H),
                egui::Label::new(RichText::new(&commit.summary).size(13.0))
                    .truncate()
                    .sense(Sense::hover()),
            );
        },
    );
    ui.put(
        author_rect,
        egui::Label::new(RichText::new(&commit.author_name).color(MUTED))
            .truncate()
            .sense(Sense::hover()),
    );
    ui.put(
        date_rect,
        egui::Label::new(
            RichText::new(format_git_time(
                commit.author_time,
                commit.author_offset_minutes,
            ))
            .monospace()
            .color(MUTED)
            .size(12.0),
        )
        .truncate()
        .sense(Sense::hover()),
    );

    if response.clicked() {
        *selected = Some(commit.id.clone());
        ui.ctx().request_repaint();
    }
}

fn chip(ui: &mut Ui, decoration: &Decoration, lane: Color32) {
    let (fill, text) = match decoration.kind {
        DecorationKind::LocalBranch | DecorationKind::Head => (lane.gamma_multiply(0.22), lane),
        DecorationKind::RemoteBranch => (
            Color32::from_rgb(36, 48, 68),
            Color32::from_rgb(156, 186, 220),
        ),
        DecorationKind::Tag => (Color32::from_rgb(68, 54, 28), theme::WARNING),
    };
    let name = if decoration.is_head {
        format!("● {}", decoration.name)
    } else {
        decoration.name.clone()
    };
    egui::Frame::NONE
        .fill(fill)
        .corner_radius(egui::CornerRadius::same(3))
        .inner_margin(egui::Margin::symmetric(6, 2))
        .show(ui, |ui| {
            ui.label(RichText::new(name).size(11.0).color(text).strong());
        });
}

fn paint_graph(painter: &egui::Painter, rect: Rect, row: &GraphRow) {
    let center_x = |column: usize| rect.left() + 8.0 + column as f32 * LANE_W + LANE_W * 0.5;
    let top = rect.top();
    let bottom = rect.bottom();
    let mid = rect.center().y;
    let stroke = |color: u8| Stroke::new(1.7, lane_color(color));

    for segment in &row.through {
        let x = center_x(segment.column);
        painter.line_segment(
            [egui::pos2(x, top), egui::pos2(x, bottom)],
            stroke(segment.color),
        );
    }
    if row.incoming {
        let x = center_x(row.column);
        painter.line_segment([egui::pos2(x, top), egui::pos2(x, mid)], stroke(row.color));
    }
    for segment in &row.parents {
        let start = egui::pos2(center_x(row.column), mid);
        let end = egui::pos2(center_x(segment.column), bottom);
        let stroke = stroke(segment.color);
        if segment.column == row.column {
            painter.line_segment([start, end], stroke);
        } else {
            let corner = egui::pos2(end.x, start.y);
            painter.line_segment([start, corner], stroke);
            painter.line_segment([corner, end], stroke);
        }
    }

    let node = egui::pos2(center_x(row.column), mid);
    painter.circle_filled(node, 4.0, lane_color(row.color));
    painter.circle_stroke(node, 4.0, Stroke::new(1.0, Color32::from_rgb(16, 19, 28)));
}
