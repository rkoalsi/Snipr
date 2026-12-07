//! Snipr: press a hotkey, drag a box around anything on screen, and the text
//! in it lands on your clipboard.

// Release builds on Windows are GUI apps (no console window when started from
// the tray or at login); `attach_parent_console` restores CLI output.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod app;
mod bench;
mod engine;
mod history;
mod hotkey;
mod output;
mod pipeline;
mod platform;
mod qr;
mod settings;
mod tray;

use std::path::PathBuf;

use anyhow::{Context, Result};
use clap::{Parser, Subcommand};
use snip_core::JoinMode;

#[derive(Parser, Debug)]
#[command(name = "snip", version = snip_core::VERSION, about = "Snip any text on your screen.")]
pub struct Cli {
    #[command(subcommand)]
    command: Option<Command>,

    /// Merge the recognised lines into one paragraph instead of keeping line breaks.
    #[arg(long, global = true)]
    join_lines: bool,

    /// Don't show confirmation and error toasts.
    #[arg(long, global = true)]
    no_notify: bool,

    /// More logging (-v debug, -vv trace).
    #[arg(short, long, action = clap::ArgAction::Count, global = true)]
    verbose: u8,
}

#[derive(Subcommand, Debug)]
enum Command {
    /// Run in the background with a tray icon and a global hotkey (default).
    Daemon {
        /// Global hotkey for this run, e.g. "ctrl+alt+t", "super+shift+2" or "f9".
        /// Overrides the one chosen in the tray menu (Change Shortcut…).
        /// Default: Cmd+Shift+2 on macOS, Ctrl+Shift+2 elsewhere.
        #[arg(long)]
        hotkey: Option<String>,
    },
    /// Capture once: select an area, copy its text, exit. Bind this to a
    /// shortcut in your desktop settings on Wayland.
    Capture,
    /// Run the OCR pipeline on image files and print the text.
    Ocr {
        /// Images to read. With --bench and no images, uses assets/samples/*.png.
        images: Vec<PathBuf>,
        /// Benchmark: run each image repeatedly and print p50/p95 latency.
        #[arg(long)]
        bench: bool,
        /// Iterations per image for --bench.
        #[arg(long, default_value_t = 20)]
        iterations: usize,
    },
    /// Internal: keep clipboard contents alive on Linux after `snip capture` exits.
    #[command(name = "__hold-clipboard", hide = true)]
    HoldClipboard,
}

impl Cli {
    pub fn join_mode(&self) -> JoinMode {
        if self.join_lines {
            JoinMode::Paragraph
        } else {
            JoinMode::KeepLineBreaks
        }
    }
}

fn main() {
    platform::init_process();
    let cli = Cli::parse();
    init_logging(cli.verbose);

    if let Err(e) = run(cli) {
        eprintln!("snip: {e:#}");
        std::process::exit(1);
    }
}

fn run(cli: Cli) -> Result<()> {
    match &cli.command {
        None => app::run_daemon(&cli, None),
        Some(Command::Daemon { hotkey }) => app::run_daemon(&cli, hotkey.as_deref()),
        Some(Command::Capture) => app::run_capture(&cli),
        Some(Command::Ocr { images, bench: true, iterations }) => {
            bench::run(images, *iterations, cli.join_mode())
        }
        Some(Command::Ocr { images, .. }) => ocr_files(images, cli.join_mode()),
        Some(Command::HoldClipboard) => output::hold_clipboard_from_stdin(),
    }
}

fn ocr_files(images: &[PathBuf], join: JoinMode) -> Result<()> {
    anyhow::ensure!(!images.is_empty(), "give at least one image path (or use --bench)");
    let engine = engine::load_blocking()?;
    for (i, path) in images.iter().enumerate() {
        let img = image::open(path).with_context(|| format!("opening {}", path.display()))?.into_rgba8();
        let result = pipeline::recognize(engine.as_ref(), &img, join)?;
        if images.len() > 1 {
            if i > 0 {
                println!();
            }
            println!("==> {} <==", path.display());
        }
        println!("{}", result.text);
    }
    Ok(())
}

fn init_logging(verbose: u8) {
    use tracing_subscriber::EnvFilter;
    let default = match verbose {
        0 if cfg!(debug_assertions) => "info,snip=debug,snip_capture=debug,snip_overlay=debug",
        0 => "warn,snip=info",
        1 => "info,snip=debug,snip_core=debug,snip_ocr=debug,snip_capture=debug,snip_overlay=debug",
        _ => "debug,snip=trace",
    };
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new(default));
    let _ = tracing_subscriber::fmt().with_env_filter(filter).with_writer(std::io::stderr).try_init();
}
