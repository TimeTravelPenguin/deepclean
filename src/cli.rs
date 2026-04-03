use std::path::PathBuf;

use clap::{Args, Parser};

#[derive(Parser, Debug)]
#[command(version, about, long_about = None)]
pub struct Cli {
    #[command(subcommand)]
    pub command: ApplicationCommand,

    #[command(flatten)]
    pub verbosity: clap_verbosity_flag::Verbosity,
}

impl Cli {
    pub fn common_args(&self) -> &CommonArgs {
        self.command.common_args()
    }
}

#[derive(clap::Subcommand, Debug)]
pub enum ApplicationCommand {
    /// Interactively clean Rust projects using a tui.
    Tui {
        #[command(flatten)]
        common: CommonArgs,
    },
    /// Recursively search for and clean Rust projects.
    Clean {
        #[arg(short, long)]
        dry_run: bool,

        #[command(flatten)]
        common: CommonArgs,
    },
}

impl ApplicationCommand {
    pub fn common_args(&self) -> &CommonArgs {
        match self {
            ApplicationCommand::Tui { common } => common,
            ApplicationCommand::Clean { common, .. } => common,
        }
    }
}

#[derive(Args, Debug)]
pub struct CommonArgs {
    /// The path to the directory to search for Rust projects.
    #[arg(short, long, default_value = ".")]
    pub path: PathBuf,

    /// The maximum depth to search for files.
    #[arg(short, long, default_value_t = 5)]
    pub search_depth: usize,
}
