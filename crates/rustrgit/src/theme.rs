//! Dark palette tuned for a dense history graph.

use egui::{Color32, Stroke, Visuals};

pub const ACCENT: Color32 = Color32::from_rgb(61, 214, 140);
pub const TEXT: Color32 = Color32::from_rgb(230, 234, 242);
pub const MUTED: Color32 = Color32::from_rgb(148, 156, 173);
pub const ROW_SELECT: Color32 = Color32::from_rgb(36, 52, 82);
pub const ROW_HOVER: Color32 = Color32::from_rgb(30, 36, 50);
pub const LINE: Color32 = Color32::from_rgb(40, 46, 60);
pub const DANGER: Color32 = Color32::from_rgb(255, 122, 144);
pub const WARNING: Color32 = Color32::from_rgb(245, 193, 108);

const LANES: [Color32; 8] = [
    Color32::from_rgb(108, 182, 255),
    Color32::from_rgb(61, 214, 140),
    Color32::from_rgb(245, 193, 108),
    Color32::from_rgb(224, 124, 255),
    Color32::from_rgb(255, 122, 144),
    Color32::from_rgb(126, 224, 214),
    Color32::from_rgb(255, 159, 90),
    Color32::from_rgb(200, 208, 220),
];

pub fn lane_color(index: u8) -> Color32 {
    LANES[usize::from(index) % LANES.len()]
}

pub fn apply(ctx: &egui::Context) {
    ctx.set_theme(egui::ThemePreference::Dark);
    let mut visuals = Visuals::dark();
    visuals.window_fill = Color32::from_rgb(27, 31, 42);
    visuals.panel_fill = Color32::from_rgb(22, 26, 36);
    visuals.extreme_bg_color = Color32::from_rgb(16, 19, 28);
    visuals.faint_bg_color = Color32::from_rgb(34, 39, 52);
    visuals.code_bg_color = Color32::from_rgb(16, 19, 28);
    visuals.override_text_color = Some(TEXT);
    visuals.hyperlink_color = lane_color(0);
    visuals.selection.bg_fill = Color32::from_rgb(42, 74, 120);
    visuals.selection.stroke = Stroke::new(1.0, lane_color(0));
    visuals.widgets.noninteractive.bg_fill = Color32::from_rgb(22, 26, 36);
    visuals.widgets.noninteractive.fg_stroke.color = Color32::from_rgb(197, 203, 214);
    visuals.widgets.inactive.bg_fill = Color32::from_rgb(36, 42, 58);
    visuals.widgets.inactive.fg_stroke.color = TEXT;
    visuals.widgets.hovered.bg_fill = Color32::from_rgb(46, 54, 74);
    visuals.widgets.hovered.fg_stroke.color = Color32::WHITE;
    visuals.widgets.active.bg_fill = Color32::from_rgb(54, 72, 104);
    visuals.widgets.active.fg_stroke.color = Color32::WHITE;
    ctx.set_visuals_of(egui::Theme::Dark, visuals);

    ctx.all_styles_mut(|style| {
        style.spacing.item_spacing = egui::vec2(8.0, 4.0);
        style.spacing.button_padding = egui::vec2(10.0, 4.0);
        style.spacing.indent = 12.0;
    });
}

pub fn kind_color(kind: rustrgit_core::ChangeKind) -> Color32 {
    use rustrgit_core::ChangeKind;
    match kind {
        ChangeKind::Added => ACCENT,
        ChangeKind::Modified => WARNING,
        ChangeKind::Deleted | ChangeKind::Conflicted => DANGER,
        ChangeKind::Renamed | ChangeKind::Copied => lane_color(0),
        ChangeKind::Typechange => lane_color(3),
        ChangeKind::Untracked => MUTED,
    }
}
