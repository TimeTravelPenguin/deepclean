use std::{
    fs,
    io::{self, stdout},
    path::{Path, PathBuf},
};

use ratatui::{
    Terminal,
    crossterm::{
        execute,
        terminal::{
            self, EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode,
        },
    },
    prelude::{Backend, CrosstermBackend},
    style::{Style, Stylize},
    text::Line,
    widgets::{Block, Borders, LineGauge, Padding, Paragraph},
};
use tracing::info;

#[derive(Debug)]
enum CleanResult {
    DryRunSuccess { removable_bytes: u64 },
    NothingToClean,
    SuccessfullyRemoved { bytes_removed: u64 },
    Failure { error: io::Error },
}

impl CleanResult {
    fn bytes(&self) -> u64 {
        match self {
            CleanResult::DryRunSuccess { removable_bytes } => *removable_bytes,
            CleanResult::NothingToClean => 0,
            CleanResult::SuccessfullyRemoved { bytes_removed } => *bytes_removed,
            CleanResult::Failure { .. } => 0,
        }
    }
}

fn is_cargo_project(path: &Path) -> bool {
    path.join("Cargo.toml").exists()
}

pub fn search_for_cargo_projects(starting_dir: &Path, max_depth: usize) -> Vec<PathBuf> {
    let mut cargo_projects = Vec::new();
    let mut dirs_to_visit = vec![(starting_dir.to_path_buf(), 0)];

    while let Some((current_dir, depth)) = dirs_to_visit.pop() {
        if depth > max_depth {
            continue;
        }

        if is_cargo_project(&current_dir) {
            cargo_projects.push(current_dir.clone());
            continue; // TODO: Should we continue searching for nested Cargo projects?
        }

        if let Ok(entries) = fs::read_dir(&current_dir) {
            for entry in entries.flatten() {
                if entry.file_type().map(|ft| ft.is_dir()).unwrap_or(false) {
                    dirs_to_visit.push((entry.path(), depth + 1));
                }
            }
        }
    }

    cargo_projects
}

#[allow(nonstandard_style)]
fn format_size(bytes: u64) -> String {
    const KiB: u64 = 1024;
    const MiB: u64 = KiB * 1024;
    const GiB: u64 = MiB * 1024;

    if bytes >= GiB {
        format!("{:.1} GiB", bytes as f64 / GiB as f64)
    } else if bytes >= MiB {
        format!("{:.1} MiB", bytes as f64 / MiB as f64)
    } else if bytes >= KiB {
        format!("{:.1} KiB", bytes as f64 / KiB as f64)
    } else {
        format!("{} B", bytes)
    }
}

pub fn clean_cargo_projects(projects: Vec<PathBuf>, dry_run: bool) -> io::Result<()> {
    let mut clean_results: Vec<CleanResult> = Vec::new();

    enable_raw_mode()?;
    execute!(stdout(), EnterAlternateScreen)?;

    let mut terminal = Terminal::new(CrosstermBackend::new(stdout()))?;

    let mut gauge = LineGauge::default().filled_style(Style::new().blue().on_blue());

    for (i, project) in projects.iter().enumerate() {
        gauge = gauge.ratio((i + 1) as f64 / projects.len() as f64);

        terminal.draw(|frame| {
            frame.render_widget(&gauge, frame.area());
            let res = render_clean_progress(project, dry_run);
            clean_results.push(res);
        })?;
    }

    execute!(stdout(), LeaveAlternateScreen)?;
    execute!(stdout(), terminal::Clear(terminal::ClearType::All))?;

    let total_bytes_removed: u64 = clean_results.iter().map(|res| res.bytes()).sum();

    let final_message = Paragraph::new(vec![
        Line::from(vec![
            "Projects cleaned: ".into(),
            clean_results.len().to_string().yellow().bold(),
        ]),
        Line::from(vec![
            "Total space freed: ".into(),
            format_size(total_bytes_removed).yellow().bold(),
        ]),
    ])
    .block(
        Block::default()
            .title("Clean Summary".green().bold())
            .borders(Borders::NONE)
            .padding(Padding::horizontal(2)),
    );

    terminal.draw(|frame| {
        frame.render_widget(final_message, frame.area());
    })?;

    disable_raw_mode()?;

    println!();
    Ok(())
}

pub fn render_clean_progress(project_path: &Path, dry_run: bool) -> CleanResult {
    let target = project_path.join("target");

    if !target.exists() || !target.is_dir() {
        info!("No target directory found at {:?}, skipping.", target);
        return CleanResult::NothingToClean;
    }

    let dir_size = match fs_extra::dir::get_size(&target) {
        Ok(meta) => meta,
        Err(e) => {
            return CleanResult::Failure {
                error: io::Error::other(format!("Failed to get size of target directory: {}", e)),
            };
        }
    };

    info!(
        "Found target directory at {:?} with size {}.",
        target,
        format_size(dir_size)
    );

    if dry_run {
        return CleanResult::SuccessfullyRemoved {
            bytes_removed: dir_size,
        };
    }

    fs::remove_dir_all(&target)
        .map(|_| CleanResult::SuccessfullyRemoved {
            bytes_removed: dir_size,
        })
        .unwrap_or_else(|e| CleanResult::Failure { error: e })
}
