//! Window panels.

mod detail;
mod history;
mod sidebar;
mod status;

pub(crate) use detail::show as show_detail;
pub(crate) use history::show as show_history;
pub(crate) use sidebar::show as show_sidebar;
pub(crate) use status::show as show_status;

use egui::{RichText, Ui};

use crate::theme::{self, MUTED};

/// Welcome screen. Returns whether **Open repository…** was clicked.
pub(crate) fn welcome(ui: &mut Ui, error: Option<&str>) -> bool {
    let mut open = false;
    ui.vertical_centered(|ui| {
        ui.add_space(72.0);
        ui.label(
            RichText::new("rustrgit")
                .size(28.0)
                .strong()
                .color(theme::ACCENT),
        );
        ui.add_space(8.0);
        ui.label(
            RichText::new(
                "Open a local Git repository to read its history, branches, and working tree.",
            )
            .color(MUTED),
        );
        ui.label(RichText::new("This version does not change the repository.").color(MUTED));
        ui.add_space(18.0);
        open = ui
            .add_sized([220.0, 32.0], egui::Button::new("Open repository…"))
            .clicked();
        if let Some(error) = error {
            ui.add_space(16.0);
            ui.colored_label(theme::DANGER, error);
        }
    });
    open
}
