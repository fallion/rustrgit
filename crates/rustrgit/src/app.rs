//! Application state. The window is read-only: it loads a [`Snapshot`] and
//! never writes to the repository.

use std::path::PathBuf;
use std::sync::Arc;

use eframe::egui::{self, RichText, Ui};
use rustrgit_core::{matching_commits, FileList, HeadKind, Repo, Snapshot, WorktreeDiff};

use crate::theme::{self, palette, ThemeChoice};
use crate::ui::{self, DiffSource, FilePick, WelcomeAction};

const HISTORY_LIMITS: [usize; 5] = [200, 500, 1000, 2000, 5000];
const DEFAULT_HISTORY_LIMIT: usize = 1000;
const RECENT_KEY: &str = "recent_repositories";
const THEME_KEY: &str = "theme_preference";
const MAX_RECENT: usize = 8;
const MAX_HISTORY: usize = 20_000;

pub(crate) struct FileState {
    pub commit_id: String,
    pub files: Vec<rustrgit_core::PathChange>,
    pub truncated: bool,
    pub error: Option<String>,
}

struct ShownDiff {
    key: String,
    result: std::result::Result<rustrgit_core::TextDiff, String>,
}

enum OpenRequest {
    /// Show “Opening…” before the blocking read.
    Queued(String),
    Loading(String),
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
    recent: Vec<String>,
    open_request: Option<OpenRequest>,
    query: String,
    /// Query `follow_filter` has already applied, so a later branch click is kept.
    filter_query: String,
    focus_search: bool,
    theme: ThemeChoice,
    file_pick: Option<FilePick>,
    diff: Option<ShownDiff>,
    palette_open: bool,
    palette_query: String,
    palette_focus: bool,
    help_open: bool,
}

impl RustrgitApp {
    pub(crate) fn new(cc: &eframe::CreationContext<'_>, cli_path: Option<String>) -> Self {
        let theme = stored_theme(cc.storage);
        theme::apply(&cc.egui_ctx, theme);
        let mut app = Self {
            path_input: String::new(),
            repo: None,
            snapshot: None,
            error: None,
            history_limit: DEFAULT_HISTORY_LIMIT,
            selected: None,
            scroll_to: None,
            files: None,
            recent: load_recent(cc.storage),
            open_request: None,
            query: String::new(),
            filter_query: String::new(),
            focus_search: false,
            theme,
            file_pick: None,
            diff: None,
            palette_open: false,
            palette_query: String::new(),
            palette_focus: false,
            help_open: false,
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
                remember_recent(&mut self.recent, &self.path_input);
                self.snapshot = Some(Arc::new(snapshot));
                self.repo = Some(repo);
                self.error = None;
                self.files = None;
                self.query.clear();
                self.filter_query.clear();
                self.file_pick = None;
                self.diff = None;
                self.palette_open = false;
                self.help_open = false;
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
                self.diff = None;
                self.reconcile_worktree_pick();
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

    fn browse(&mut self, ctx: &egui::Context) {
        let mut dialog = rfd::FileDialog::new().set_title("Open repository");
        if let Some(start) = self
            .snapshot
            .as_ref()
            .and_then(|snapshot| snapshot.workdir.clone())
        {
            dialog = dialog.set_directory(start);
        }
        if let Some(path) = dialog.pick_folder() {
            self.queue_open(ctx, path.display().to_string());
        }
    }

    fn queue_open(&mut self, ctx: &egui::Context, path: String) {
        self.open_request = Some(OpenRequest::Queued(path));
        ctx.request_repaint();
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
        let colors = palette(ui);
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("rustrgit")
                    .font(theme::semibold(15.0))
                    .color(colors.accent),
            );
            if let Some(snapshot) = &self.snapshot {
                ui.separator();
                ui.label(
                    RichText::new(repo_name(snapshot))
                        .font(theme::semibold(14.0))
                        .color(colors.text),
                );
                branch_pill(ui, &head_label(snapshot), colors.accent);
            }
            let mut limit_changed = false;
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .button("Open repository…")
                    .on_hover_text("Choose a folder  ·  Ctrl+O")
                    .clicked()
                {
                    self.browse(ui.ctx());
                }
                self.theme_controls(ui);
                if self.snapshot.is_some() {
                    // Widgets are placed from the right, so the combo is added
                    // before its label and still reads left-to-right on screen.
                    limit_changed = self.history_combo(ui);
                    ui.label(RichText::new("History").color(palette(ui).muted));
                    if ui
                        .button("Refresh")
                        .on_hover_text("Reload the repository  ·  F5")
                        .clicked()
                    {
                        self.reload();
                    }
                }
            });
            if limit_changed {
                self.reload();
            }
        });
        let colors = palette(ui);
        if self.snapshot.is_some() {
            if let Some(error) = &self.error {
                ui.colored_label(colors.danger, error);
            }
        }
        if let Some(label) = self
            .snapshot
            .as_ref()
            .and_then(|snapshot| snapshot.operation.label())
        {
            ui.colored_label(colors.warning, label);
        }
        if self.snapshot.is_some() {
            self.search_row(ui);
        }
    }

    fn theme_controls(&mut self, ui: &mut Ui) {
        // This row is right-to-left, so Dark is added first and the controls
        // still read System, Light, Dark from left to right.
        let mut next = None;
        for choice in [ThemeChoice::Dark, ThemeChoice::Light, ThemeChoice::System] {
            let tip = match choice {
                ThemeChoice::System => "Follow the system appearance",
                ThemeChoice::Light => "Always use the light theme",
                ThemeChoice::Dark => "Always use the dark theme",
            };
            if ui
                .selectable_label(self.theme == choice, choice.label())
                .on_hover_text(tip)
                .clicked()
            {
                next = Some(choice);
            }
        }
        if let Some(choice) = next {
            self.theme = choice;
            theme::set_choice(ui.ctx(), choice);
        }
    }

    fn search_row(&mut self, ui: &mut Ui) {
        ui.add_space(2.0);
        ui.horizontal(|ui| {
            let response = ui.add(
                egui::TextEdit::singleline(&mut self.query)
                    .id_salt("commit-search")
                    .hint_text("Filter by message, author, or hash")
                    .desired_width(280.0),
            );
            if self.focus_search {
                response.request_focus();
                self.focus_search = false;
            }
            response.on_hover_text("Search loaded commits  ·  Ctrl+F");
            ui.label(RichText::new("Ctrl+F").small().color(palette(ui).muted));
            if !self.query.is_empty()
                && ui
                    .small_button("×")
                    .on_hover_text("Clear search  ·  Esc")
                    .clicked()
            {
                self.query.clear();
            }
        });
    }

    fn history_combo(&mut self, ui: &mut Ui) -> bool {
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
        }
        changed
    }

    fn draw_center(&mut self, ui: &mut Ui) {
        if let Some(OpenRequest::Loading(path)) = &self.open_request {
            let label = format!("Opening {path}…");
            ui.add_space(theme::SPACE_XL);
            ui.vertical_centered(|ui| {
                ui.spinner();
                ui.add_space(theme::SPACE_SM);
                ui.label(RichText::new(label).color(palette(ui).muted));
            });
            return;
        }
        let Some(snapshot) = self.snapshot.clone() else {
            match ui::welcome(
                ui,
                self.error.as_deref(),
                &mut self.path_input,
                &self.recent,
            ) {
                WelcomeAction::Pick => self.browse(ui.ctx()),
                WelcomeAction::Open(path) => self.queue_open(ui.ctx(), path),
                WelcomeAction::None => {}
            }
            return;
        };
        let mut load_older = false;
        ui::show_history(
            ui,
            &snapshot.history,
            &mut self.selected,
            &mut self.scroll_to,
            &self.query,
            self.history_limit < MAX_HISTORY,
            &mut load_older,
        );
        if load_older {
            self.load_older();
        }
    }
}

impl eframe::App for RustrgitApp {
    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        storage.set_string(RECENT_KEY, self.recent.join("\n"));
        storage.set_string(THEME_KEY, self.theme.as_str().to_owned());
    }

    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if ctx.input(|input| input.key_pressed(egui::Key::F5)) {
            self.reload();
        }
        self.keyboard(ctx);
        match self.open_request.take() {
            Some(OpenRequest::Queued(path)) => {
                self.open_request = Some(OpenRequest::Loading(path));
                ctx.request_repaint();
            }
            Some(OpenRequest::Loading(path)) => self.open_input(&path),
            None => {}
        }
    }

    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        let title = self
            .snapshot
            .as_ref()
            .map(|snapshot| format!("rustrgit — {}", repo_name(snapshot)))
            .unwrap_or_else(|| "rustrgit".to_owned());
        ui.ctx()
            .send_viewport_cmd(egui::ViewportCommand::Title(title));
        self.follow_filter();
        self.sync_files();
        #[cfg(feature = "screenshot")]
        self.shot_diff();
        self.sync_diff();

        egui::Panel::top("toolbar").show(ui, |ui| self.toolbar(ui));
        if self.snapshot.is_some() {
            egui::Panel::left("sidebar")
                .resizable(true)
                .default_size(230.0)
                .min_size(160.0)
                .show(ui, |ui| {
                    let before = self.selected.clone();
                    if let Some(snapshot) = &self.snapshot {
                        ui::show_sidebar(ui, snapshot, &mut self.selected, &mut self.scroll_to);
                    }
                    if self.selected != before {
                        self.query.clear();
                        self.filter_query.clear();
                    }
                });
        }
        if self.snapshot.is_some() {
            let mut clicked = None;
            egui::Panel::right("detail")
                .resizable(true)
                .default_size(420.0)
                .min_size(280.0)
                .show(ui, |ui| {
                    let Some(snapshot) = &self.snapshot else {
                        return;
                    };
                    clicked = Some(if let Some(shown) = &self.diff {
                        let view = Some(shown.result.as_ref().map_err(String::as_str));
                        ui::show_detail(
                            ui,
                            snapshot,
                            self.selected.as_deref(),
                            self.files.as_ref(),
                            self.file_pick.as_ref(),
                            view,
                        )
                    } else {
                        ui::show_detail(
                            ui,
                            snapshot,
                            self.selected.as_deref(),
                            self.files.as_ref(),
                            self.file_pick.as_ref(),
                            None,
                        )
                    });
                });
            if let Some(Some(pick)) = clicked {
                self.file_pick = Some(pick);
                self.diff = None;
            }
        }
        egui::CentralPanel::default().show(ui, |ui| self.draw_center(ui));
        self.overlays(ui.ctx());
    }
}

impl RustrgitApp {
    fn keyboard(&mut self, ctx: &egui::Context) {
        let command = ctx.input(|input| input.modifiers.command);
        if ctx.input(|input| input.key_pressed(egui::Key::Escape)) {
            if self.palette_open {
                self.palette_open = false;
                return;
            }
            if self.help_open {
                self.help_open = false;
                return;
            }
            if !self.query.is_empty() {
                self.query.clear();
                return;
            }
        }
        if command && ctx.input(|input| input.key_pressed(egui::Key::K)) {
            self.palette_open = !self.palette_open;
            self.help_open = false;
            self.palette_query.clear();
            self.palette_focus = self.palette_open;
            return;
        }
        if command && ctx.input(|input| input.key_pressed(egui::Key::F)) {
            self.focus_search = self.snapshot.is_some();
            self.palette_open = false;
            return;
        }
        if command && ctx.input(|input| input.key_pressed(egui::Key::O)) {
            self.browse(ctx);
            return;
        }
        let typing = ctx.memory(|memory| memory.focused().is_some());
        let question = ctx.input(|input| {
            input
                .events
                .iter()
                .any(|event| matches!(event, egui::Event::Text(text) if text == "?"))
        });
        if !typing && question {
            self.help_open = !self.help_open;
            self.palette_open = false;
            return;
        }
        if typing || self.palette_open || self.help_open || self.snapshot.is_none() {
            return;
        }
        let down = ctx.input(|input| {
            input.key_pressed(egui::Key::ArrowDown) || input.key_pressed(egui::Key::J)
        });
        let up = ctx.input(|input| {
            input.key_pressed(egui::Key::ArrowUp) || input.key_pressed(egui::Key::K)
        });
        if down {
            self.move_selection(1);
        } else if up {
            self.move_selection(-1);
        }
    }

    fn move_selection(&mut self, delta: isize) {
        let Some(history) = self.snapshot.as_ref().map(|snapshot| &snapshot.history) else {
            return;
        };
        if history.commits.is_empty() {
            return;
        }
        let indexes = matching_commits(history, &self.query);
        if indexes.is_empty() {
            return;
        }
        let current = self
            .selected
            .as_ref()
            .and_then(|id| {
                indexes
                    .iter()
                    .position(|&slot| history.commits[slot].id == *id)
            })
            .unwrap_or(0);
        let last = indexes.len() as isize - 1;
        let next = (current as isize + delta).clamp(0, last) as usize;
        let id = history.commits[indexes[next]].id.clone();
        self.selected = Some(id.clone());
        self.scroll_to = Some(id);
    }

    fn follow_filter(&mut self) {
        if self.query == self.filter_query {
            return;
        }
        self.filter_query = self.query.clone();
        if self.query.trim().is_empty() {
            return;
        }
        let Some(history) = self.snapshot.as_ref().map(|snapshot| &snapshot.history) else {
            return;
        };
        let indexes = matching_commits(history, &self.query);
        if indexes.is_empty() {
            return;
        }
        let visible = self
            .selected
            .as_ref()
            .is_some_and(|id| indexes.iter().any(|&slot| history.commits[slot].id == *id));
        if !visible {
            let id = history.commits[indexes[0]].id.clone();
            self.selected = Some(id.clone());
            self.scroll_to = Some(id);
        }
    }

    fn reconcile_worktree_pick(&mut self) {
        let Some(pick) = self.file_pick.clone() else {
            return;
        };
        if pick.source == DiffSource::Commit {
            return;
        }
        let Some(status) = self.snapshot.as_ref().map(|snapshot| &snapshot.status) else {
            return;
        };
        let listed = |changes: &[rustrgit_core::PathChange]| {
            changes.iter().any(|change| change.path == pick.path)
        };
        let still_there = match pick.source {
            DiffSource::Staged => listed(&status.staged),
            DiffSource::Unstaged => listed(&status.unstaged),
            DiffSource::Untracked => listed(&status.untracked),
            DiffSource::Commit => true,
        };
        if still_there {
            return;
        }
        let source = if listed(&status.staged) {
            Some(DiffSource::Staged)
        } else if listed(&status.unstaged) {
            Some(DiffSource::Unstaged)
        } else if listed(&status.untracked) {
            Some(DiffSource::Untracked)
        } else {
            None
        };
        match source {
            Some(source) => {
                self.file_pick = Some(FilePick { source, ..pick });
                self.diff = None;
            }
            None => {
                self.file_pick = None;
                self.diff = None;
            }
        }
    }

    fn sync_diff(&mut self) {
        let Some(pick) = self.file_pick.clone() else {
            self.diff = None;
            return;
        };
        if pick.source == DiffSource::Commit
            && pick.commit_id.as_deref() != self.selected.as_deref()
        {
            self.file_pick = None;
            self.diff = None;
            return;
        }
        let key = pick.key();
        if self.diff.as_ref().is_some_and(|shown| shown.key == key) {
            return;
        }
        let Some(repo) = &self.repo else {
            return;
        };
        let result = match pick.source {
            DiffSource::Commit => {
                let Some(id) = pick.commit_id.as_deref() else {
                    return;
                };
                repo.file_diff(id, &pick.path)
                    .map_err(|err| err.to_string())
            }
            DiffSource::Staged => repo
                .worktree_file_diff(&pick.path, WorktreeDiff::Staged)
                .map_err(|err| err.to_string()),
            DiffSource::Unstaged => repo
                .worktree_file_diff(&pick.path, WorktreeDiff::Unstaged)
                .map_err(|err| err.to_string()),
            DiffSource::Untracked => repo
                .worktree_file_diff(&pick.path, WorktreeDiff::Untracked)
                .map_err(|err| err.to_string()),
        };
        self.diff = Some(ShownDiff { key, result });
    }

    #[cfg(feature = "screenshot")]
    fn shot_diff(&mut self) {
        if self.file_pick.is_some() || std::env::var_os("RUSTRGIT_SHOT_DIFF").is_none() {
            return;
        }
        let Some(files) = &self.files else {
            return;
        };
        let Some(first) = files.files.first() else {
            return;
        };
        self.file_pick = Some(FilePick {
            path: first.path.clone(),
            source: DiffSource::Commit,
            commit_id: Some(files.commit_id.clone()),
        });
    }

    fn load_older(&mut self) {
        self.history_limit = (self.history_limit + 1000).min(MAX_HISTORY);
        self.reload();
    }

    fn overlays(&mut self, ctx: &egui::Context) {
        if self.help_open {
            egui::Window::new("Keyboard shortcuts")
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
                .show(ctx, |ui| {
                    ui.set_min_width(360.0);
                    for (keys, action) in SHORTCUTS {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(*keys).monospace().strong());
                            ui.label(*action);
                        });
                    }
                    ui.add_space(theme::SPACE_SM);
                    ui.label(
                        RichText::new("Press Esc or ? to close.")
                            .small()
                            .color(palette(ui).muted),
                    );
                });
        }
        if !self.palette_open {
            return;
        }
        let mut chosen = None;
        egui::Window::new("Commands")
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_TOP, egui::vec2(0.0, 72.0))
            .show(ctx, |ui| {
                ui.set_min_width(380.0);
                let response = ui.add(
                    egui::TextEdit::singleline(&mut self.palette_query)
                        .id_salt("command-palette")
                        .hint_text("Type a command")
                        .desired_width(360.0),
                );
                if self.palette_focus {
                    response.request_focus();
                    self.palette_focus = false;
                }
                let submit = ui.input(|input| input.key_pressed(egui::Key::Enter));
                ui.add_space(theme::SPACE_XS);
                let commands = self.commands();
                if commands.is_empty() {
                    ui.label(RichText::new("No matching commands").color(palette(ui).muted));
                }
                for (index, command) in commands.iter().enumerate() {
                    let activate = ui.selectable_label(index == 0, command.label).clicked()
                        || (index == 0 && submit);
                    if activate {
                        chosen = Some(command.kind);
                    }
                }
            });
        if let Some(kind) = chosen {
            self.run_command(ctx, kind);
        }
    }

    fn commands(&self) -> Vec<Command> {
        let needle = self.palette_query.trim().to_lowercase();
        let mut commands = vec![
            Command {
                label: "Open repository…",
                kind: CommandKind::Open,
            },
            Command {
                label: "Theme: System",
                kind: CommandKind::Theme(ThemeChoice::System),
            },
            Command {
                label: "Theme: Light",
                kind: CommandKind::Theme(ThemeChoice::Light),
            },
            Command {
                label: "Theme: Dark",
                kind: CommandKind::Theme(ThemeChoice::Dark),
            },
            Command {
                label: "Keyboard shortcuts",
                kind: CommandKind::Help,
            },
        ];
        if self.snapshot.is_some() {
            commands.insert(
                1,
                Command {
                    label: "Refresh",
                    kind: CommandKind::Refresh,
                },
            );
            commands.insert(
                2,
                Command {
                    label: "Search commits",
                    kind: CommandKind::Search,
                },
            );
            if self.snapshot.as_ref().is_some_and(|snapshot| {
                snapshot.history.truncated && self.history_limit < MAX_HISTORY
            }) {
                commands.push(Command {
                    label: "Load older commits",
                    kind: CommandKind::LoadOlder,
                });
            }
            if !self.query.is_empty() {
                commands.push(Command {
                    label: "Clear search",
                    kind: CommandKind::ClearSearch,
                });
            }
        }
        if needle.is_empty() {
            return commands;
        }
        commands.retain(|command| command.label.to_lowercase().contains(&needle));
        commands
    }

    fn run_command(&mut self, ctx: &egui::Context, kind: CommandKind) {
        self.palette_open = false;
        match kind {
            CommandKind::Open => self.browse(ctx),
            CommandKind::Refresh => self.reload(),
            CommandKind::Search => self.focus_search = true,
            CommandKind::Theme(choice) => {
                self.theme = choice;
                theme::set_choice(ctx, choice);
            }
            CommandKind::Help => self.help_open = true,
            CommandKind::LoadOlder => self.load_older(),
            CommandKind::ClearSearch => self.query.clear(),
        }
    }
}

struct Command {
    label: &'static str,
    kind: CommandKind,
}

#[derive(Clone, Copy)]
enum CommandKind {
    Open,
    Refresh,
    Search,
    Theme(ThemeChoice),
    Help,
    LoadOlder,
    ClearSearch,
}

const SHORTCUTS: &[(&str, &str)] = &[
    ("Ctrl/Cmd+K", "Command palette"),
    ("Ctrl/Cmd+F", "Search commits"),
    ("Ctrl/Cmd+O", "Open repository"),
    ("?", "This list"),
    ("Esc", "Close an overlay, or clear the search"),
    ("J / K", "Next or previous commit"),
    ("Up / Down", "Next or previous commit"),
    ("F5", "Refresh"),
];

fn branch_pill(ui: &mut Ui, label: &str, color: egui::Color32) {
    egui::Frame::NONE
        .fill(color.gamma_multiply(0.18))
        .corner_radius(egui::CornerRadius::same(10))
        .inner_margin(egui::Margin::symmetric(8, 3))
        .show(ui, |ui| {
            ui.label(RichText::new(label).size(12.0).color(color).strong());
        });
}

fn stored_theme(storage: Option<&dyn eframe::Storage>) -> ThemeChoice {
    #[cfg(feature = "screenshot")]
    if let Ok(mode) = std::env::var("RUSTRGIT_SHOT_THEME") {
        return ThemeChoice::from_stored(&mode);
    }
    load_theme(storage)
}

fn load_theme(storage: Option<&dyn eframe::Storage>) -> ThemeChoice {
    storage
        .and_then(|storage| storage.get_string(THEME_KEY))
        .map(|value| ThemeChoice::from_stored(&value))
        .unwrap_or(ThemeChoice::System)
}

fn load_recent(storage: Option<&dyn eframe::Storage>) -> Vec<String> {
    storage
        .and_then(|storage| storage.get_string(RECENT_KEY))
        .map(|raw| {
            raw.lines()
                .map(str::trim)
                .filter(|line| !line.is_empty())
                .take(MAX_RECENT)
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default()
}

fn remember_recent(recent: &mut Vec<String>, path: &str) {
    recent.retain(|entry| entry != path);
    recent.insert(0, path.to_owned());
    recent.truncate(MAX_RECENT);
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
