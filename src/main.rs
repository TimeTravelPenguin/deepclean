use std::io::{self, stdout};
use std::{fs, path::PathBuf};

use clap::Parser;
use clap_verbosity_flag::{ErrorLevel, Verbosity};
use lazy_static::lazy_static;
use ratatui::Terminal;
use ratatui::prelude::CrosstermBackend;
use tracing::info;
use tracing_error::ErrorLayer;
use tracing_subscriber::{Layer, layer::SubscriberExt, util::SubscriberInitExt};

use crate::clean::{clean_cargo_projects, search_for_cargo_projects};
use crate::cli::Cli;
use crate::tui::Tui;

mod clean;
mod cli;
mod projects;
mod tui;

lazy_static! {
    pub static ref PROJECT_NAME: String = env!("CARGO_CRATE_NAME").to_uppercase().to_string();
    pub static ref DATA_FOLDER: PathBuf = std::env::var(format!("{}_DATA", PROJECT_NAME.clone()))
        .ok()
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(".").join(format!(".{}", env!("CARGO_CRATE_NAME"))));
    pub static ref LOG_ENV: String = format!("{}_LOGLEVEL", PROJECT_NAME.clone());
    pub static ref LOG_FILE: String = format!("{}.log", env!("CARGO_PKG_NAME"));
}

fn main() -> color_eyre::Result<()> {
    color_eyre::install()?;

    let args = Cli::parse();
    initialize_logging(args.verbosity).expect("Failed to initialize logging");

    match args.command {
        cli::ApplicationCommand::Tui { common } => {
            run_tui(common)?;
        }
        cli::ApplicationCommand::Clean { dry_run, common } => {
            run_clean(dry_run, common)?;
        }
    }

    Ok(())
}

fn initialize_logging(verbosity: Verbosity<ErrorLevel>) -> io::Result<()> {
    let directory = DATA_FOLDER.clone();
    fs::create_dir_all(directory.clone())?;

    let log_path = directory.join(LOG_FILE.clone());
    let log_file = std::fs::File::create(log_path)?;

    // let log_filter = std::env::var("RUST_LOG")
    //     .or_else(|_| std::env::var(LOG_ENV.clone()))
    //     .unwrap_or_else(|_| format!("{}=info", env!("CARGO_CRATE_NAME")));
    let log_filter = verbosity.tracing_level_filter();

    let file_subscriber = tracing_subscriber::fmt::layer()
        .with_file(true)
        .with_line_number(true)
        .with_writer(log_file)
        .with_target(false)
        .with_ansi(false)
        // .with_filter(tracing_subscriber::filter::EnvFilter::builder().parse_lossy(log_filter));
        .with_filter(log_filter);

    tracing_subscriber::registry()
        .with(file_subscriber)
        .with(ErrorLayer::default())
        .init();

    Ok(())
}

fn run_clean(dry_run: bool, common: cli::CommonArgs) -> Result<(), color_eyre::eyre::Error> {
    let starting_dir = common.path.canonicalize().unwrap_or_else(|_| {
        panic!(
            "Failed to canonicalize path {:?}. Please ensure it exists and is accessible.",
            common.path
        )
    });
    info!(
        "Running in Clean mode with path: {:?}, search depth: {}, and dry_run: {}",
        starting_dir, common.search_depth, dry_run
    );
    let cargo_projects = search_for_cargo_projects(&starting_dir, common.search_depth);
    info!("Found {} Cargo projects", cargo_projects.len());
    clean_cargo_projects(cargo_projects, dry_run)?;
    Ok(())
}

fn run_tui(common: cli::CommonArgs) -> io::Result<()> {
    let starting_dir = common.path.canonicalize().unwrap_or_else(|_| {
        panic!(
            "Failed to canonicalize path {:?}. Please ensure it exists and is accessible.",
            common.path
        )
    });

    info!(
        "Running in TUI mode with path: {:?} and search depth: {}",
        starting_dir, common.search_depth
    );

    let mut terminal = Terminal::new(CrosstermBackend::new(stdout()))?;
    let mut tui = Tui::new(starting_dir);
    tui.run(&mut terminal)?;

    Ok(())
}
