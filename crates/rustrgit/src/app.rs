//! Application state. The window is read-only: it loads a [`Snapshot`] and
//! never writes to the repository.

use std::path::PathBuf;
use std::sync::Arc;

use eframe::egui::{self, RichText, Ui};
use rustrgit_core::{FileList, HeadKind, Repo, Snapshot};

use crate::theme::{self, MUTED};
use crate::ui;

const HISTORY_LIMITS: [usize; 5] = [200, 500, 1000, 2000, 5000];
const DEFAULT_HISTORY_LIMIT: usize = 1000;

pub(crate) struct FileState {
    pub commit_id: String,
    pub files: Vec<rustrgit_core::PathChange>,
    pub truncated: bool,
    pub error: Option<String>,
}

pub(crate) struct RustrgitApp {
    path_input: String,
    repo: Option<Repo>,
    snapshot: Option<Arc<Snapshot>>,
    error: Option<String>,
    history_limit: usize,
    selected: Option<String>,
    scroll_to: Option<String>,
    files: Option<FileState>,
}

impl RustrgitApp {
    pub(crate) fn new(cc: &eframe::CreationContext<'_>, cli_path: Option<String>) -> Self {
        theme::apply(&cc.egui_ctx);
        let mut app = Self {
            path_input: String::new(),
            repo: None,
            snapshot: None,
            error: None,
            history_limit: DEFAULT_HISTORY_LIMIT,
            selected: None,
            scroll_to: None,
            files: None,
        };
        // A path argument is a shortcut. With no argument the window stays on
        // the welcome screen, even when the current directory is a repository,
        // so `cargo run` from this workspace does not open itself.
        if let Some(path) = cli_path {
            app.open_input(&path);
        }
        app
    }

    fn open_input(&mut self, input: &str) {
        if input.trim().is_empty() {
            self.error = Some("Choose a folder that contains a Git repository.".to_owned());
            self.restore_open_path();
            return;
        }
        let path = expand_path(input);
        let repo = match Repo::open(&path) {
            Ok(repo) => repo,
            Err(err) => {
                self.error = Some(err.explain());
                // Keep the toolbar path on the repository still on screen.
                // The error text names the folder that was rejected.
                if self.repo.is_some() {
                    self.restore_open_path();
                } else {
                    self.path_input = path.display().to_string();
                }
                return;
            }
        };
        self.path_input = displayed_repo_path(&repo);
        match repo.snapshot(self.history_limit) {
            Ok(snapshot) => {
                let selected = initial_selection(&snapshot);
                self.scroll_to = selected.clone();
                self.selected = selected;
                self.snapshot = Some(Arc::new(snapshot));
                self.repo = Some(repo);
                self.error = None;
                self.files = None;
            }
            Err(err) => {
                self.repo = Some(repo);
                self.snapshot = None;
                self.error = Some(err.to_string());
            }
        }
    }

    fn reload(&mut self) {
        let Some(repo) = &self.repo else {
            if !self.path_input.trim().is_empty() {
                let path = self.path_input.clone();
                self.open_input(&path);
            }
            return;
        };
        let shown = displayed_repo_path(repo);
        match repo.snapshot(self.history_limit) {
            Ok(snapshot) => {
                self.path_input = shown;
                self.snapshot = Some(Arc::new(snapshot));
                self.error = None;
                self.files = None;
            }
            Err(err) => self.error = Some(err.to_string()),
        }
    }

    /// Point the toolbar path at the repository that is still open.
    fn restore_open_path(&mut self) {
        let Some(shown) = self.repo.as_ref().map(displayed_repo_path) else {
            return;
        };
        self.path_input = shown;
    }

    fn browse(&mut self) {
        let mut dialog = rfd::FileDialog::new().set_title("Open repository");
        if let Some(start) = self
            .snapshot
            .as_ref()
            .and_then(|snapshot| snapshot.workdir.clone())
        {
            dialog = dialog.set_directory(start);
        }
        if let Some(path) = dialog.pick_folder() {
            self.open_input(&path.display().to_string());
        }
    }

    fn sync_files(&mut self) {
        let Some(id) = self.selected.clone() else {
            self.files = None;
            return;
        };
        if self
            .files
            .as_ref()
            .is_some_and(|state| state.commit_id == id)
        {
            return;
        }
        let Some(repo) = &self.repo else {
            return;
        };
        self.files = Some(match repo.commit_files(&id) {
            Ok(list) => file_state(id, list),
            Err(err) => FileState {
                commit_id: id,
                files: Vec::new(),
                truncated: false,
                error: Some(err.to_string()),
            },
        });
    }

    fn toolbar(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.label(RichText::new("rustrgit").strong().color(theme::ACCENT));
            let response = ui.add(
                egui::TextEdit::singleline(&mut self.path_input)
                    .desired_width(360.0)
                    .hint_text("Path to a Git repository"),
            );
            let submit =
                response.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter));
            let open = ui.button("Open").clicked() || submit;
            let browse = ui.button("Open repository…").clicked();
            let refresh = ui.button("Refresh").clicked();
            self.limit_picker(ui);
            if open {
                let path = self.path_input.clone();
                self.open_input(&path);
            }
            if browse {
                self.browse();
            }
            if refresh {
                self.reload();
            }
            if let Some(snapshot) = &self.snapshot {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(head_label(snapshot));
                });
            }
        });
        if self.snapshot.is_some() {
            if let Some(error) = &self.error {
                ui.colored_label(theme::DANGER, error);
            }
        }
        if let Some(label) = self
            .snapshot
            .as_ref()
            .and_then(|snapshot| snapshot.operation.label())
        {
            ui.colored_label(theme::WARNING, label);
        }
    }

    fn limit_picker(&mut self, ui: &mut Ui) {
        ui.label(RichText::new("History").color(MUTED));
        let mut limit = self.history_limit;
        let changed = egui::ComboBox::from_id_salt("history-limit")
            .selected_text(limit.to_string())
            .show_ui(ui, |ui| {
                let mut changed = false;
                for candidate in HISTORY_LIMITS {
                    changed |= ui
                        .selectable_value(&mut limit, candidate, candidate.to_string())
                        .changed();
                }
                changed
            })
            .inner
            .unwrap_or(false);
        if changed {
            self.history_limit = limit;
            self.reload();
        }
    }

    fn draw_center(&mut self, ui: &mut Ui) {
        let Some(snapshot) = self.snapshot.clone() else {
            if ui::welcome(ui, self.error.as_deref()) {
                self.browse();
            }
            return;
        };
        ui::show_history(
            ui,
            &snapshot.history,
            &mut self.selected,
            &mut self.scroll_to,
        );
    }
}

impl eframe::App for RustrgitApp {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if ctx.input(|input| input.key_pressed(egui::Key::F5)) {
            self.reload();
        }
    }

    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        theme::apply(ui.ctx());
        let title = self
            .snapshot
            .as_ref()
            .map(|snapshot| format!("rustrgit — {}", repo_name(snapshot)))
            .unwrap_or_else(|| "rustrgit".to_owned());
        ui.ctx()
            .send_viewport_cmd(egui::ViewportCommand::Title(title));
        self.sync_files();

        egui::Panel::top("toolbar").show(ui, |ui| self.toolbar(ui));
        if self.snapshot.is_some() {
            egui::Panel::left("sidebar")
                .resizable(true)
                .default_size(230.0)
                .min_size(160.0)
                .show(ui, |ui| {
                    ui::show_sidebar(
                        ui,
                        self.snapshot.as_deref(),
                        &mut self.selected,
                        &mut self.scroll_to,
                    );
                });
        }
        if self.snapshot.is_some() {
            egui::Panel::right("detail")
                .resizable(true)
                .default_size(340.0)
                .min_size(240.0)
                .show(ui, |ui| {
                    if let Some(snapshot) = &self.snapshot {
                        ui::show_detail(
                            ui,
                            snapshot,
                            self.selected.as_deref(),
                            self.files.as_ref(),
                        );
                    }
                });
        }
        if self.snapshot.is_some() {
            egui::Panel::bottom("status")
                .resizable(true)
                .default_size(190.0)
                .min_size(96.0)
                .show(ui, |ui| {
                    ui::show_status(ui, self.snapshot.as_ref().map(|snapshot| &snapshot.status));
                });
        }
        egui::CentralPanel::default().show(ui, |ui| self.draw_center(ui));
    }
}

fn displayed_repo_path(repo: &Repo) -> String {
    repo.workdir()
        .unwrap_or_else(|| repo.git_dir())
        .display()
        .to_string()
}

fn initial_selection(snapshot: &Snapshot) -> Option<String> {
    match &snapshot.head.kind {
        HeadKind::Branch { target, .. } | HeadKind::Detached { target } => Some(target.clone()),
        HeadKind::Unborn { .. } => None,
    }
}

fn file_state(commit_id: String, list: FileList) -> FileState {
    FileState {
        commit_id,
        files: list.files,
        truncated: list.truncated,
        error: None,
    }
}

fn head_label(snapshot: &Snapshot) -> String {
    let base = snapshot.head.label();
    match snapshot
        .branches
        .iter()
        .find(|branch| branch.is_head)
        .and_then(|branch| branch.upstream.as_deref())
    {
        Some(upstream) => format!("{base}  →  {upstream}"),
        None => base,
    }
}

fn repo_name(snapshot: &Snapshot) -> String {
    let path = snapshot.workdir.as_deref().unwrap_or(&snapshot.git_dir);
    path.file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("repository")
        .to_owned()
}

fn expand_path(input: &str) -> PathBuf {
    let trimmed = input.trim();
    if trimmed == "~" {
        return home().unwrap_or_else(|| PathBuf::from(trimmed));
    }
    if let Some(rest) = trimmed.strip_prefix("~/") {
        if let Some(home) = home() {
            return home.join(rest);
        }
    }
    PathBuf::from(trimmed)
}

fn home() -> Option<PathBuf> {
    std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from)
}
