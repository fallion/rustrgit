# rustrgit

A desktop Git client in Rust, aimed at the kind of repository view GitKraken is built around: a commit graph, a branch list, and the working tree, in one window.

This version is **read-only**. It opens a local repository and shows:

- commit history as a list, with a lane graph for branches and merges
- local branches, remote-tracking branches, and tags
- staged, unstaged, untracked, and conflicted paths
- a unified diff for a commit path or a working-tree path
- a search across the loaded commits by message, author, or hash

It does not stage, commit, merge, or talk to remotes yet. Those are the next milestones below.

Appearance is System, Light, or Dark. The choice is stored with the recent-repository list. Inter is the interface font and JetBrains Mono is used for hashes, paths, and diffs. Ctrl+F or Cmd+F focuses the search. The lane graph is hidden while a query is active, so a gap in the list is not drawn as a branch. `?` opens the shortcut list, and Ctrl+K or Cmd+K opens the command palette. Up and down arrows (or J and K) move through the commits that match the current search.

Before this visual pass:

![Previous welcome screen](docs/before-welcome.png)

![Previous history view](docs/before-history.png)

After:

![Welcome screen with Open repository and recent repositories](docs/screenshot.png)

![History, sidebar, and detail panel](docs/history.png)

![Unified diff for the selected commit path](docs/diff.png)

## Setup

[mise](https://mise.jdx.dev) installs the Rust toolchain. `mise.toml` pins **Rust 1.100.1** with rustfmt and clippy. `rust-toolchain.toml` names that same release, so rustup and CI (which runs `jdx/mise-action`) stay on it. The crates declare a minimum of Rust 1.95; the pin is the version this repo is built with.

Install mise, then the toolchain:

```bash
curl https://mise.run | sh
# restart the shell, or follow https://mise.jdx.dev/getting-started.html
cd rustrgit
mise install
```

libgit2 is compiled from source, so you also need CMake and a C compiler. The window uses [egui](https://github.com/emilk/egui) / eframe, which needs the usual platform GUI libraries.

Linux (Debian/Ubuntu):

```bash
sudo apt-get install build-essential cmake pkg-config \
  libgtk-3-dev libxcb-render0-dev libxcb-shape0-dev libxcb-xfixes0-dev \
  libxkbcommon-dev libwayland-dev libssl-dev
```

macOS: the Xcode command-line tools, plus CMake (`xcode-select --install` and `brew install cmake`).

Windows: Visual Studio Build Tools with the C++ workload, and CMake. The native file dialog and the window do not need extra packages beyond those.

If you already use rustup and skip mise, `rustup show` in this directory selects 1.100.1 from `rust-toolchain.toml`.

## Build and run

```bash
mise run run
# or, after the toolchain is on PATH:
cargo run
```

`rustrgit` is the default workspace member, so either command from this repository launches the window. It starts on a welcome screen. **Open repository…** (on that screen, and in the toolbar) opens the native folder picker. If the folder is not a Git repository, the window says so and keeps the previous view, or stays on the welcome screen when nothing is open yet.

A path is an optional shortcut and skips the picker:

```bash
mise run run -- /path/to/repo
cargo run -- /path/to/repo
```

`rustrgit --help` prints the same usage. On the welcome screen you can also type a path and press Enter.

Refresh with the toolbar button or F5. The history limit (200–5000 commits) is in the toolbar. **Load older commits**, at the end of the list, reads the next 1,000, up to 20,000. Select a commit to read its message and the paths it changed relative to its first parent, then click a path for the unified diff. Click a staged, unstaged, or untracked path for the working-tree diff. Select a branch or tag to jump to that commit. **Open repository…** switches to another folder while the app is running. **System / Light / Dark** in the toolbar changes the appearance immediately.

```bash
mise run test
mise run lint
```

`mise run lint` is `cargo fmt --all --check` and `cargo clippy --workspace --all-targets -- -D warnings`. The same commands work without mise once the toolchain is installed.

## Layout

```
crates/rustrgit-core   Git reads: history, lane layout, refs, status
crates/rustrgit        eframe window
```

`rustrgit-core` is the place for repository behavior. The window asks it for a [`Snapshot`](crates/rustrgit-core/src/model.rs), the file list of one commit, a unified diff, and the commits that match a search. The core crate does not link the GUI.

## Stack

**Git: [git2](https://github.com/rust-lang/git2-rs) (libgit2), vendored.** The client has to grow past reading. Staging, commits, checkout, merge, rebase, and push all exist in libgit2 today, with a stable API. Vendoring libgit2 keeps macOS, Linux, and Windows on the same library version and avoids a system package. The cost is a C toolchain (CMake) and a slower clean build than a pure-Rust crate.

[gitoxide](https://github.com/GitoxideLabs/gitoxide) is the alternative worth keeping in mind. It is pure Rust, often faster at walking huge histories, and a better long-term fit for the graph's hot path. Its write side (merge, rebase, the index) is still behind libgit2. History is capped (default 1000 commits) and the list is virtualized, so libgit2 is fast enough for this milestone. If a large repository shows the walk dominating, the lane layout can stay and the walk can move to gitoxide without changing the window.

**UI: [egui](https://github.com/emilk/egui) / eframe (wgpu).** A GitKraken-style graph is a custom drawing, not a stock widget. egui's painter draws the lanes directly, and `ScrollArea::show_rows` only builds the rows on screen, which is what keeps a long history responsive. One Rust binary covers macOS, Linux, and Windows, with no webview and no separate frontend. The default renderer is wgpu (Metal, Vulkan, DX12).

Tradeoffs against the other toolkits that were in the running:

- **iced** gives a retained, Elm-style UI that stays tidy as the app grows, but free-form graph painting fights that model.
- **Slint** looks more native and is pleasant for forms, but a dense commit graph wants an immediate-mode canvas, and the toolkit's GPL-or-commercial license is an awkward default for this project.
- **Tauri** would make a rich diff viewer easier (HTML, syntax highlighting), at the cost of a second language, a larger stack, and a less direct path for a custom graph.

egui will not look like AppKit or WinUI. GitKraken does not either. The unified diff colors added lines, removed lines, and hunk headers. A side-by-side view with language syntax highlighting is still more work here than it would be in a webview.

## Roadmap

1. **Stage and commit.** Checkbox the working tree, write the index, create a commit on the current branch.
2. **Richer diffs.** Side-by-side patches and language syntax highlighting. Unified diffs for a commit path and for staged, unstaged, and untracked files are already in the window.
3. **Branch operations.** Create, rename, delete, checkout. Fast-forward when it is safe.
4. **Merge and rebase.** Start them, and when they stop, show the conflicted files. Editing a conflict is its own step.
5. **Remotes.** Fetch, pull, and push, with credentials kept out of the repo (https first; SSH after).
6. **Conflict resolution.** Per-file ours/theirs/both, then continue the merge or rebase.
7. **Scale.** Load history off the UI thread, page in older commits, and consider gitoxide for the walk if libgit2 shows up in profiles.

## Screenshot

`docs/before-welcome.png` and `docs/before-history.png` are the previous layout. `docs/screenshot.png` is the welcome screen from a launch with no path. `docs/history.png` is the same window after a repository is open. `docs/diff.png` is the unified diff for the selected commit’s first changed path. To refresh the new shots, compile the optional glow screenshot hook:

```bash
# Welcome screen (no path)
RUSTRGIT_SHOT_THEME=dark \
EFRAME_SCREENSHOT_TO=docs/screenshot.png \
  cargo run -p rustrgit --features screenshot

# Repository view
RUSTRGIT_SHOT_THEME=dark \
EFRAME_SCREENSHOT_TO=docs/history.png \
  cargo run -p rustrgit --features screenshot -- /path/to/repo

# Diff open on the first file of the selected commit
RUSTRGIT_SHOT_THEME=dark RUSTRGIT_SHOT_DIFF=1 \
EFRAME_SCREENSHOT_TO=docs/diff.png \
  cargo run -p rustrgit --features screenshot -- /path/to/repo
```

That feature is not part of the normal build. It enables eframe's glow backend so the framebuffer can be written to a PNG.

## License

MIT. See [LICENSE](LICENSE).
