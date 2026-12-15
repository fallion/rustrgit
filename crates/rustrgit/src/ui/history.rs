//! Commit list and lane graph. Rows are virtualized.

use egui::{
    epaint::QuadraticBezierShape, Align2, Color32, FontId, Pos2, Rect, RichText, Sense, Shape,
    Stroke, Ui, Vec2,
};
use rustrgit_core::{CommitSummary, Decoration, DecorationKind, GraphRow, History};

use crate::theme::{self, author_color, lane_color, palette};
use crate::timefmt::{format_git_time, format_relative};

const ROW_H: f32 = 36.0;
const LANE_W: f32 = 16.0;
const AUTHOR_W: f32 = 168.0;
const DATE_W: f32 = 112.0;

pub(crate) fn show(
    ui: &mut Ui,
    history: &History,
    selected: &mut Option<String>,
    scroll_to: &mut Option<String>,
    query: &str,
    can_load_more: bool,
    load_older: &mut bool,
) {
    if history.commits.is_empty() {
        empty(ui, "This repository has no commits yet.");
        return;
    }

    let matches = rustrgit_core::matching_commits(history, query);
    let searching = !query.trim().is_empty();
    let colors = palette(ui);
    if searching {
        ui.label(
            RichText::new(format!(
                "{} of {} commits match. The graph is hidden until the search is cleared.",
                matches.len(),
                history.commits.len()
            ))
            .small()
            .color(colors.muted),
        );
        ui.add_space(theme::SPACE_XS);
    }
    if matches.is_empty() {
        empty(ui, "No commits match this search.");
        if history.truncated && can_load_more {
            load_older_button(ui, load_older);
        }
        return;
    }

    let graph_w = if searching {
        8.0
    } else {
        history.max_columns.max(1) as f32 * LANE_W + 18.0
    };
    header(ui, graph_w, &colors);

    ui.spacing_mut().item_spacing.y = 0.0;
    let mut area = egui::ScrollArea::vertical()
        .id_salt("history-scroll")
        .auto_shrink([false, false]);
    if let Some(id) = scroll_to.clone() {
        if let Some(index) = matches
            .iter()
            .position(|&slot| history.commits[slot].id == id)
        {
            area = area.vertical_scroll_offset(index as f32 * ROW_H);
            *scroll_to = None;
        }
    }
    let extra = usize::from(history.truncated && can_load_more);
    area.show_rows(ui, ROW_H, matches.len() + extra, |ui, range| {
        for index in range {
            if index >= matches.len() {
                load_row(ui, load_older);
                continue;
            }
            let commit = &history.commits[matches[index]];
            let is_selected = selected.as_deref() == Some(commit.id.as_str());
            row(ui, commit, graph_w, searching, is_selected, selected);
        }
    });
    if history.truncated && !can_load_more {
        ui.add_space(theme::SPACE_SM);
        ui.label(
            RichText::new("Showing the oldest commits this window will load.")
                .small()
                .color(colors.muted),
        );
    }
}

fn load_older_button(ui: &mut Ui, load_older: &mut bool) {
    ui.add_space(theme::SPACE_SM);
    if ui
        .button("Load older commits")
        .on_hover_text("Read the next 1,000 commits. Search only sees commits already loaded.")
        .clicked()
    {
        *load_older = true;
    }
}

fn load_row(ui: &mut Ui, load_older: &mut bool) {
    let available = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(available, ROW_H), Sense::hover());
    let button = Rect::from_center_size(rect.center(), Vec2::new(200.0, 24.0));
    if ui
        .put(button, egui::Button::new("Load older commits"))
        .on_hover_text("Read the next 1,000 commits. Search only sees commits already loaded.")
        .clicked()
    {
        *load_older = true;
    }
}

fn empty(ui: &mut Ui, message: &str) {
    ui.add_space(theme::SPACE_XL);
    ui.vertical_centered(|ui| {
        ui.label(RichText::new(message).color(palette(ui).muted));
    });
}

fn header(ui: &mut Ui, graph_w: f32, colors: &theme::Palette) {
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 22.0), Sense::hover());
    let (author_rect, date_rect) = side_columns(rect);
    let commit_rect = Rect::from_min_max(
        egui::pos2(rect.left() + graph_w, rect.top()),
        egui::pos2(author_rect.left(), rect.bottom()),
    );
    let label = |text: &str| {
        egui::Label::new(RichText::new(text).small().color(colors.muted)).sense(Sense::hover())
    };
    ui.put(commit_rect, label("Commit"));
    ui.put(author_rect, label("Author"));
    ui.put(date_rect, label("When"));
    ui.painter()
        .hline(rect.x_range(), rect.bottom(), Stroke::new(1.0, colors.line));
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
    commit: &CommitSummary,
    graph_w: f32,
    hide_graph: bool,
    is_selected: bool,
    selected: &mut Option<String>,
) {
    let colors = palette(ui);
    let available = ui.available_width();
    let (rect, response) = ui.allocate_exact_size(Vec2::new(available, ROW_H), Sense::click());
    let bg = if is_selected {
        colors.row_select
    } else if response.hovered() {
        colors.row_hover
    } else {
        Color32::TRANSPARENT
    };
    if bg != Color32::TRANSPARENT {
        ui.painter()
            .rect_filled(rect, egui::CornerRadius::same(4), bg);
    }

    if !hide_graph {
        let graph_rect = Rect::from_min_size(rect.min, Vec2::new(graph_w, rect.height()));
        paint_graph(ui.painter(), graph_rect, &commit.graph);
    }

    let (author_rect, date_rect) = side_columns(rect);
    let text_rect = Rect::from_min_max(
        egui::pos2(rect.left() + graph_w, rect.top()),
        egui::pos2(author_rect.left() - theme::SPACE_SM, rect.bottom()),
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
                        .size(12.0)
                        .color(colors.muted),
                )
                .sense(Sense::hover()),
            );
            for decoration in commit.decorations.iter().take(3) {
                pill(ui, decoration, lane_color(commit.graph.color));
            }
            let extra = commit.decorations.len().saturating_sub(3);
            if extra > 0 {
                ui.label(
                    RichText::new(format!("+{extra}"))
                        .small()
                        .color(colors.muted),
                );
            }
            let summary_w = ui.available_width().max(24.0);
            ui.add_sized(
                Vec2::new(summary_w, ROW_H),
                egui::Label::new(RichText::new(&commit.summary).size(13.5))
                    .truncate()
                    .sense(Sense::hover()),
            );
        },
    );

    paint_author(ui, author_rect, &commit.author_name, &commit.author_email);
    let when = format_relative(commit.author_time, commit.author_offset_minutes);
    let absolute = format_git_time(commit.author_time, commit.author_offset_minutes);
    ui.put(
        date_rect,
        egui::Label::new(
            RichText::new(when)
                .monospace()
                .size(12.0)
                .color(colors.muted),
        )
        .truncate()
        .sense(Sense::hover()),
    )
    .on_hover_text(absolute);

    if response
        .on_hover_text(format!("{}\n{}", commit.summary, commit.id))
        .clicked()
    {
        *selected = Some(commit.id.clone());
        ui.ctx().request_repaint();
    }
}

fn paint_author(ui: &mut Ui, rect: Rect, name: &str, email: &str) {
    let colors = palette(ui);
    let center = egui::pos2(rect.left() + 12.0, rect.center().y);
    let color = author_color(name);
    ui.painter().circle_filled(center, 11.0, color);
    ui.painter().text(
        center,
        Align2::CENTER_CENTER,
        initials(name),
        FontId::new(10.0, egui::FontFamily::Name("semibold".into())),
        Color32::WHITE,
    );
    let name_rect = Rect::from_min_max(egui::pos2(rect.left() + 28.0, rect.top()), rect.max);
    ui.put(
        name_rect,
        egui::Label::new(RichText::new(name).size(13.0).color(colors.text))
            .truncate()
            .sense(Sense::hover()),
    )
    .on_hover_text(format!("{name} <{email}>"));
}

fn initials(name: &str) -> String {
    let mut parts = name.split_whitespace().filter(|part| !part.is_empty());
    let Some(first) = parts.next() else {
        return "?".to_owned();
    };
    let first_letter = first.chars().next().unwrap_or('?');
    match parts.next().and_then(|part| part.chars().next()) {
        Some(second) => format!("{first_letter}{second}").to_uppercase(),
        None => first_letter.to_uppercase().to_string(),
    }
}

fn pill(ui: &mut Ui, decoration: &Decoration, lane: Color32) {
    let (fill, text) = match decoration.kind {
        DecorationKind::LocalBranch | DecorationKind::Head => (lane.gamma_multiply(0.18), lane),
        DecorationKind::RemoteBranch => {
            let text = if ui.visuals().dark_mode {
                Color32::from_rgb(166, 204, 245)
            } else {
                Color32::from_rgb(24, 72, 138)
            };
            (text.gamma_multiply(0.16), text)
        }
        DecorationKind::Tag => (
            palette(ui).warning.gamma_multiply(0.18),
            palette(ui).warning,
        ),
    };
    let name = if decoration.is_head {
        format!("● {}", decoration.name)
    } else {
        decoration.name.clone()
    };
    egui::Frame::NONE
        .fill(fill)
        .corner_radius(egui::CornerRadius::same(8))
        .inner_margin(egui::Margin::symmetric(7, 2))
        .show(ui, |ui| {
            ui.label(RichText::new(name).size(11.0).color(text).strong());
        });
}

fn paint_graph(painter: &egui::Painter, rect: Rect, row: &GraphRow) {
    let center_x = |column: usize| rect.left() + 10.0 + column as f32 * LANE_W + LANE_W * 0.5;
    let top = rect.top();
    let bottom = rect.bottom();
    let mid = rect.center().y;
    let stroke_of = |color: u8| Stroke::new(2.0, lane_color(color));

    for segment in &row.through {
        let x = center_x(segment.column);
        painter.line_segment(
            [egui::pos2(x, top), egui::pos2(x, bottom)],
            stroke_of(segment.color),
        );
    }
    if row.incoming {
        let x = center_x(row.column);
        painter.line_segment(
            [egui::pos2(x, top), egui::pos2(x, mid)],
            stroke_of(row.color),
        );
    }
    for segment in &row.parents {
        let start = egui::pos2(center_x(row.column), mid);
        let end = egui::pos2(center_x(segment.column), bottom);
        let stroke = stroke_of(segment.color);
        if segment.column == row.column {
            painter.line_segment([start, end], stroke);
        } else {
            let control = Pos2::new(end.x, mid);
            painter.add(Shape::QuadraticBezier(
                QuadraticBezierShape::from_points_stroke(
                    [start, control, end],
                    false,
                    Color32::TRANSPARENT,
                    stroke,
                ),
            ));
        }
    }

    let node = egui::pos2(center_x(row.column), mid);
    painter.circle_filled(node, 5.0, lane_color(row.color));
    painter.circle_stroke(node, 5.0, Stroke::new(2.0, Color32::from_black_alpha(40)));
}
