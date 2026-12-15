//! Window panels.

mod detail;
mod diffview;
mod history;
mod sidebar;
mod status;

pub(crate) use detail::show as show_detail;
pub(crate) use history::show as show_history;
pub(crate) use sidebar::show as show_sidebar;

use egui::{RichText, Ui};

use crate::theme::{self, palette};

pub(crate) enum WelcomeAction {
    None,
    Pick,
    Open(String),
}

/// A path the user asked to diff.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct FilePick {
    pub path: String,
    pub source: DiffSource,
    /// Commit the path belongs to, when `source` is [`DiffSource::Commit`].
    pub commit_id: Option<String>,
}

/// Which comparison produced a diff.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DiffSource {
    Commit,
    Staged,
    Unstaged,
    Untracked,
}

impl DiffSource {
    fn label(self) -> &'static str {
        match self {
            Self::Commit => "Commit diff",
            Self::Staged => "Staged diff",
            Self::Unstaged => "Unstaged diff",
            Self::Untracked => "Untracked file",
        }
    }
}

impl FilePick {
    pub(crate) fn title(&self) -> String {
        format!("{}  {}", self.source.label(), self.path)
    }

    pub(crate) fn key(&self) -> String {
        format!(
            "{}:{}:{}",
            self.source.label(),
            self.commit_id.as_deref().unwrap_or(""),
            self.path
        )
    }
}

/// Welcome screen: picker, a typed path, and repositories opened earlier.
pub(crate) fn welcome(
    ui: &mut Ui,
    error: Option<&str>,
    path: &mut String,
    recent: &[String],
) -> WelcomeAction {
    let mut action = WelcomeAction::None;
    let colors = palette(ui);
    ui.vertical_centered(|ui| {
        ui.add_space(64.0);
        ui.label(
            RichText::new("rustrgit")
                .font(theme::semibold(32.0))
                .color(colors.accent),
        );
        ui.add_space(theme::SPACE_SM);
        ui.label(
            RichText::new("Read a repository’s history, branches, and working tree.")
                .color(colors.muted),
        );
        ui.add_space(theme::SPACE_LG);
        if ui
            .add_sized([220.0, 36.0], egui::Button::new("Open repository…"))
            .clicked()
        {
            action = WelcomeAction::Pick;
        }
        ui.add_space(theme::SPACE_MD);
        let field_w = 420.0;
        let shift = ((ui.available_width() - field_w) * 0.5).max(0.0);
        ui.horizontal(|ui| {
            ui.add_space(shift);
            let response = ui.add(
                egui::TextEdit::singleline(path)
                    .desired_width(320.0)
                    .hint_text("Or paste a path and press Enter")
                    .font(egui::FontId::monospace(13.0)),
            );
            let submit =
                response.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter));
            if ui.button("Open").clicked() || submit {
                action = WelcomeAction::Open(path.clone());
            }
        });
        if let Some(error) = error {
            ui.add_space(theme::SPACE_MD);
            ui.colored_label(colors.danger, error);
        }
    });

    if !recent.is_empty() {
        ui.add_space(theme::SPACE_XL);
        ui.set_max_width(520.0);
        ui.label(
            RichText::new("Recent")
                .font(theme::semibold(13.0))
                .color(colors.muted),
        );
        ui.add_space(theme::SPACE_XS);
        for entry in recent {
            let name = std::path::Path::new(entry)
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or(entry);
            if ui
                .add_sized(
                    [ui.available_width().min(520.0), 34.0],
                    egui::Button::new(format!("{name}   {entry}")).frame(false),
                )
                .clicked()
            {
                action = WelcomeAction::Open(entry.clone());
            }
        }
    } else if error.is_none() {
        ui.add_space(theme::SPACE_LG);
        ui.vertical_centered(|ui| {
            ui.label(
                RichText::new("Repositories you open will be listed here.")
                    .small()
                    .color(colors.muted),
            );
        });
    }
    action
}
