//! rustrgit desktop window.

mod app;
mod theme;
mod timefmt;
mod ui;

use app::RustrgitApp;

fn main() -> eframe::Result {
    let cli_path = parse_args();
    #[allow(unused_mut)]
    let mut options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1280.0, 800.0])
            .with_min_inner_size([880.0, 560.0])
            .with_title("rustrgit"),
        ..Default::default()
    };
    // The screenshot feature reads the framebuffer back through glow. The
    // default renderer stays wgpu for normal launches.
    #[cfg(feature = "screenshot")]
    {
        options.renderer = eframe::Renderer::Glow;
    }

    eframe::run_native(
        "rustrgit",
        options,
        Box::new(move |cc| Ok(Box::new(RustrgitApp::new(cc, cli_path)))),
    )
}

fn parse_args() -> Option<String> {
    let mut path = None;
    for arg in std::env::args().skip(1) {
        match arg.as_str() {
            "-h" | "--help" => {
                print_help();
                std::process::exit(0);
            }
            other if other.starts_with('-') => {
                eprintln!("unknown option: {other}\nRun rustrgit --help for usage.");
                std::process::exit(2);
            }
            other => {
                if path.is_some() {
                    eprintln!("unexpected extra argument: {other}");
                    std::process::exit(2);
                }
                path = Some(other.to_owned());
            }
        }
    }
    path
}

fn print_help() {
    let version = env!("CARGO_PKG_VERSION");
    println!(
        "\
rustrgit {version}

Usage:
    rustrgit [PATH]
    rustrgit --help

Open PATH as a Git repository. When PATH is omitted, rustrgit restores the last
opened repository, or the current directory when it is inside a work tree.

This version is read-only: commit history, branches, tags, and working tree status.
"
    );
}
