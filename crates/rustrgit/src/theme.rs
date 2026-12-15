//! Light and dark palettes, spacing, and bundled fonts.
//!
//! Inter (UI) and JetBrains Mono (hashes and paths) are both under the SIL
//! Open Font License. The license texts sit next to the files in `fonts/`.

use std::sync::Arc;

use egui::{Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Stroke, Visuals};

pub const SPACE_XS: f32 = 4.0;
pub const SPACE_SM: f32 = 8.0;
pub const SPACE_MD: f32 = 12.0;
pub const SPACE_LG: f32 = 16.0;
pub const SPACE_XL: f32 = 24.0;

const LANES: [Color32; 8] = [
    Color32::from_rgb(91, 156, 245),
    Color32::from_rgb(46, 184, 122),
    Color32::from_rgb(214, 154, 54),
    Color32::from_rgb(176, 112, 224),
    Color32::from_rgb(224, 96, 122),
    Color32::from_rgb(64, 176, 176),
    Color32::from_rgb(224, 128, 64),
    Color32::from_rgb(120, 140, 168),
];

/// Colors that change with the active theme.
pub struct Palette {
    pub accent: Color32,
    pub text: Color32,
    pub muted: Color32,
    pub row_select: Color32,
    pub row_hover: Color32,
    pub line: Color32,
    pub danger: Color32,
    pub warning: Color32,
}

pub fn palette(ui: &egui::Ui) -> Palette {
    if ui.visuals().dark_mode {
        Palette {
            accent: Color32::from_rgb(72, 201, 138),
            text: Color32::from_rgb(232, 236, 244),
            muted: Color32::from_rgb(154, 164, 180),
            row_select: Color32::from_rgb(38, 58, 92),
            row_hover: Color32::from_rgb(32, 40, 56),
            line: Color32::from_rgb(46, 54, 70),
            danger: Color32::from_rgb(240, 112, 132),
            warning: Color32::from_rgb(232, 184, 96),
        }
    } else {
        Palette {
            accent: Color32::from_rgb(15, 122, 82),
            text: Color32::from_rgb(28, 36, 48),
            muted: Color32::from_rgb(92, 104, 122),
            row_select: Color32::from_rgb(214, 228, 248),
            row_hover: Color32::from_rgb(236, 240, 246),
            line: Color32::from_rgb(226, 230, 236),
            danger: Color32::from_rgb(176, 42, 64),
            warning: Color32::from_rgb(148, 92, 16),
        }
    }
}

pub fn lane_color(index: u8) -> Color32 {
    LANES[usize::from(index) % LANES.len()]
}

pub fn author_color(name: &str) -> Color32 {
    let mut hash = 2_166_136_261u32;
    for byte in name.bytes() {
        hash ^= u32::from(byte);
        hash = hash.wrapping_mul(16_777_619);
    }
    lane_color((hash % LANES.len() as u32) as u8)
}

pub fn kind_color(ui: &egui::Ui, kind: rustrgit_core::ChangeKind) -> Color32 {
    use rustrgit_core::ChangeKind;
    let colors = palette(ui);
    match kind {
        ChangeKind::Added => colors.accent,
        ChangeKind::Modified => colors.warning,
        ChangeKind::Deleted | ChangeKind::Conflicted => colors.danger,
        ChangeKind::Renamed | ChangeKind::Copied => lane_color(0),
        ChangeKind::Typechange => lane_color(3),
        ChangeKind::Untracked => colors.muted,
    }
}

pub fn semibold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("semibold".into()))
}

/// Which appearance the window follows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThemeChoice {
    /// Match the operating system.
    System,
    /// Always light.
    Light,
    /// Always dark.
    Dark,
}

impl ThemeChoice {
    /// Value stored next to the recent-repository list.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::System => "system",
            Self::Light => "light",
            Self::Dark => "dark",
        }
    }

    /// Parse a stored value. Unknown text falls back to the system appearance.
    #[must_use]
    pub fn from_stored(value: &str) -> Self {
        match value {
            "light" => Self::Light,
            "dark" => Self::Dark,
            _ => Self::System,
        }
    }

    /// Label for the toolbar and the command palette.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::System => "System",
            Self::Light => "Light",
            Self::Dark => "Dark",
        }
    }
}

/// Install both themes and the bundled fonts, then apply `choice`.
pub fn apply(ctx: &egui::Context, choice: ThemeChoice) {
    set_choice(ctx, choice);
    ctx.set_visuals_of(egui::Theme::Dark, visuals(true));
    ctx.set_visuals_of(egui::Theme::Light, visuals(false));
    ctx.all_styles_mut(|style| {
        style.spacing.item_spacing = egui::vec2(SPACE_SM, SPACE_XS);
        style.spacing.button_padding = egui::vec2(SPACE_MD, SPACE_XS);
        style.spacing.indent = SPACE_MD;
        style.spacing.window_margin = egui::Margin::same(SPACE_SM as i8);
        style.interaction.selectable_labels = false;
    });
    ctx.set_fonts(fonts());
}

/// Switch appearance without reinstalling fonts.
pub fn set_choice(ctx: &egui::Context, choice: ThemeChoice) {
    ctx.set_theme(match choice {
        ThemeChoice::System => egui::ThemePreference::System,
        ThemeChoice::Light => egui::ThemePreference::Light,
        ThemeChoice::Dark => egui::ThemePreference::Dark,
    });
}

fn visuals(dark: bool) -> Visuals {
    let mut visuals = if dark {
        Visuals::dark()
    } else {
        Visuals::light()
    };
    let colors = if dark {
        palette_of(true)
    } else {
        palette_of(false)
    };
    visuals.window_fill = if dark {
        Color32::from_rgb(22, 26, 34)
    } else {
        Color32::from_rgb(244, 246, 249)
    };
    visuals.panel_fill = if dark {
        Color32::from_rgb(18, 21, 28)
    } else {
        Color32::WHITE
    };
    visuals.extreme_bg_color = if dark {
        Color32::from_rgb(14, 16, 22)
    } else {
        Color32::from_rgb(236, 239, 244)
    };
    visuals.faint_bg_color = colors.row_hover;
    visuals.code_bg_color = visuals.extreme_bg_color;
    visuals.override_text_color = Some(colors.text);
    visuals.hyperlink_color = lane_color(0);
    visuals.selection.bg_fill = colors.row_select;
    visuals.selection.stroke = Stroke::new(1.0, colors.accent);
    visuals.window_corner_radius = CornerRadius::same(8);
    visuals.menu_corner_radius = CornerRadius::same(8);
    for widget in [
        &mut visuals.widgets.noninteractive,
        &mut visuals.widgets.inactive,
        &mut visuals.widgets.hovered,
        &mut visuals.widgets.active,
        &mut visuals.widgets.open,
    ] {
        widget.corner_radius = CornerRadius::same(6);
    }
    visuals.widgets.noninteractive.fg_stroke.color = colors.muted;
    visuals.widgets.inactive.fg_stroke.color = colors.text;
    visuals.widgets.hovered.fg_stroke.color = colors.text;
    visuals.widgets.active.fg_stroke.color = colors.text;
    visuals.widgets.inactive.bg_fill = if dark {
        Color32::from_rgb(36, 42, 56)
    } else {
        Color32::from_rgb(232, 236, 242)
    };
    visuals.widgets.hovered.bg_fill = if dark {
        Color32::from_rgb(48, 56, 74)
    } else {
        Color32::from_rgb(220, 228, 240)
    };
    visuals.widgets.active.bg_fill = colors.row_select;
    visuals
}

fn palette_of(dark: bool) -> Palette {
    if dark {
        Palette {
            accent: Color32::from_rgb(72, 201, 138),
            text: Color32::from_rgb(232, 236, 244),
            muted: Color32::from_rgb(154, 164, 180),
            row_select: Color32::from_rgb(38, 58, 92),
            row_hover: Color32::from_rgb(32, 40, 56),
            line: Color32::from_rgb(46, 54, 70),
            danger: Color32::from_rgb(240, 112, 132),
            warning: Color32::from_rgb(232, 184, 96),
        }
    } else {
        Palette {
            accent: Color32::from_rgb(15, 122, 82),
            text: Color32::from_rgb(28, 36, 48),
            muted: Color32::from_rgb(92, 104, 122),
            row_select: Color32::from_rgb(214, 228, 248),
            row_hover: Color32::from_rgb(236, 240, 246),
            line: Color32::from_rgb(226, 230, 236),
            danger: Color32::from_rgb(176, 42, 64),
            warning: Color32::from_rgb(148, 92, 16),
        }
    }
}

fn fonts() -> FontDefinitions {
    let mut fonts = FontDefinitions::default();
    fonts.font_data.insert(
        "Inter".to_owned(),
        Arc::new(FontData::from_static(include_bytes!(
            "../fonts/Inter-Regular.ttf"
        ))),
    );
    fonts.font_data.insert(
        "InterSemi".to_owned(),
        Arc::new(FontData::from_static(include_bytes!(
            "../fonts/Inter-SemiBold.ttf"
        ))),
    );
    fonts.font_data.insert(
        "JetBrainsMono".to_owned(),
        Arc::new(FontData::from_static(include_bytes!(
            "../fonts/JetBrainsMono-Regular.ttf"
        ))),
    );
    fonts
        .families
        .get_mut(&FontFamily::Proportional)
        .expect("proportional family")
        .insert(0, "Inter".to_owned());
    fonts
        .families
        .get_mut(&FontFamily::Monospace)
        .expect("monospace family")
        .insert(0, "JetBrainsMono".to_owned());
    let mut semibold = vec!["InterSemi".to_owned()];
    if let Some(proportional) = fonts.families.get(&FontFamily::Proportional) {
        semibold.extend(proportional.iter().cloned());
    }
    fonts
        .families
        .insert(FontFamily::Name("semibold".into()), semibold);
    fonts
}
