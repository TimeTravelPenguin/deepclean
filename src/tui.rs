use std::{
    fs,
    io::{self, stdout},
    path::PathBuf,
};

use ratatui::{
    crossterm::{
        event::{self, Event, KeyCode, KeyEvent, KeyEventKind},
        execute,
        terminal::{EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode},
    },
    prelude::*,
    widgets::{Block, Borders, Cell, Paragraph, Row, Table, TableState},
};

use crate::projects::{self, CargoProject, CargoProjectError};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SortBy {
    Name,
    Size,
    DateCreated,
    DateModified,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SortOrder {
    Ascending,
    Descending,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ListFilter {
    All,
    WithTarget,
    WithoutTarget,
}

pub struct Tui {
    is_running: bool,
    working_dir: PathBuf,
    table_state: TableState,
    projects: Vec<CargoProject>,
    search_depth: usize,
    sort_by: SortBy,
    sort_order: SortOrder,
    filter: ListFilter,
}

impl Tui {
    pub fn new(working_dir: PathBuf) -> Self {
        Self {
            is_running: false,
            working_dir,
            table_state: TableState::default(),
            projects: Vec::new(),
            search_depth: 5,
            sort_by: SortBy::Name,
            sort_order: SortOrder::Ascending,
            filter: ListFilter::All,
        }
    }

    pub fn run<B: Backend>(&mut self, terminal: &mut Terminal<B>) -> io::Result<()>
    where
        io::Error: From<B::Error>,
    {
        self.is_running = true;
        self.search_for_cargo_projects().map_err(io::Error::other)?;
        self.table_state.select_first();

        enable_raw_mode()?;
        execute!(stdout(), EnterAlternateScreen)?;

        while self.is_running {
            terminal.draw(|frame| self.draw(frame))?;
            self.handle_events()?;
        }

        execute!(stdout(), LeaveAlternateScreen)?;
        disable_raw_mode()?;

        Ok(())
    }

    fn handle_events(&mut self) -> io::Result<()> {
        match event::read()? {
            // it's important to check that the event is a key press event as
            // crossterm also emits key release and repeat events on Windows.
            Event::Key(key_event) if key_event.kind == KeyEventKind::Press => {
                self.handle_key_event(key_event)
            }
            _ => {}
        };
        Ok(())
    }

    fn handle_key_event(&mut self, key_event: KeyEvent) {
        match key_event.code {
            KeyCode::Char('q') => self.exit(),
            KeyCode::Up => self.table_state.select_previous(),
            KeyCode::Down => self.table_state.select_next(),
            KeyCode::Left => self.table_state.select_first(),
            KeyCode::Right => self.table_state.select_last(),
            KeyCode::Char('s') => self.cycle_sort_by(),
            KeyCode::Char('o') => self.toggle_sort_order(),
            KeyCode::Char('f') => self.cycle_filter(),
            _ => {}
        }
    }

    fn cycle_sort_by(&mut self) {
        self.sort_by = match self.sort_by {
            SortBy::Name => SortBy::Size,
            SortBy::Size => SortBy::DateCreated,
            SortBy::DateCreated => SortBy::DateModified,
            SortBy::DateModified => SortBy::Name,
        };
        self.sort_projects();
    }

    fn toggle_sort_order(&mut self) {
        self.sort_order = match self.sort_order {
            SortOrder::Ascending => SortOrder::Descending,
            SortOrder::Descending => SortOrder::Ascending,
        };
        self.sort_projects();
    }

    fn cycle_filter(&mut self) {
        self.filter = match self.filter {
            ListFilter::All => ListFilter::WithTarget,
            ListFilter::WithTarget => ListFilter::WithoutTarget,
            ListFilter::WithoutTarget => ListFilter::All,
        };
    }

    pub fn exit(&mut self) {
        self.is_running = false;
    }

    fn draw(&mut self, frame: &mut Frame) {
        let block = Block::default()
            .borders(Borders::ALL)
            .title("Cargo Cleaner");

        let layout = Layout::vertical([Constraint::Length(1), Constraint::Fill(1)]).spacing(1);
        let [top, main] = block.inner(frame.area()).layout(&layout);

        let top_info_layout = Layout::horizontal([
            Constraint::Fill(1),
            Constraint::Fill(1),
            Constraint::Fill(1),
        ]);

        let [sort_by, sort_order, filter] = top.layout(&top_info_layout);

        frame.render_widget(
            Paragraph::new(format!("Sort By: {:?}", self.sort_by))
                .style(Style::new().bold())
                .right_aligned(),
            sort_by,
        );

        frame.render_widget(
            Paragraph::new(format!("Sort Order: {:?}", self.sort_order))
                .style(Style::new().bold())
                .centered(),
            sort_order,
        );

        frame.render_widget(
            Paragraph::new(format!("Filter: {:?}", self.filter))
                .style(Style::new().bold())
                .left_aligned(),
            filter,
        );

        frame.render_widget(block, frame.area());
        self.render_table(frame, main);
    }

    pub fn render_table(&mut self, frame: &mut Frame, area: Rect) {
        let header = Row::new(["Project", "Target Size", "Path"])
            .style(Style::new().bold())
            .bottom_margin(1);

        let rows = self
            .projects
            .iter()
            .filter(|p| match self.filter {
                ListFilter::All => true,
                ListFilter::WithTarget => p.target().is_some(),
                ListFilter::WithoutTarget => p.target().is_none(),
            })
            .map(|project| {
                let project_name = project.name();
                let project_name_cell = if let Some(name) = project_name {
                    Cell::new(name)
                } else {
                    Cell::new("Error").black().bold().on_red()
                };

                Row::new([
                    project_name_cell,
                    Cell::new(project.size().to_string()),
                    Cell::new(project.path().display().to_string()),
                ])
            })
            .collect::<Vec<_>>();

        let total_size: u64 = self.projects.iter().map(|p| p.size().as_bytes()).sum();
        let footer = Row::new([
            "Total Size".into(),
            projects::Size::from(total_size).to_string(),
            "".into(),
        ]);

        let widths = [
            Constraint::Percentage(30),
            Constraint::Percentage(20),
            Constraint::Percentage(50),
        ];

        let table = Table::new(rows, widths)
            .header(header)
            .footer(footer.italic())
            .column_spacing(1)
            .style(Color::White)
            .row_highlight_style(Style::new().on_black().bold())
            .column_highlight_style(Color::Gray)
            .cell_highlight_style(Style::new().reversed().yellow())
            .highlight_symbol("> ");

        frame.render_stateful_widget(table, area, &mut self.table_state);
    }

    fn search_for_cargo_projects(&mut self) -> Result<(), CargoProjectError> {
        self.projects.clear();
        let mut dirs_to_visit = vec![(self.working_dir.to_path_buf(), 0)];

        while let Some((current_dir, depth)) = dirs_to_visit.pop() {
            if depth > self.search_depth {
                continue;
            }

            if CargoProject::is_cargo_project(&current_dir) {
                let proj = CargoProject::try_new(current_dir.clone())?;
                self.projects.push(proj);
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

        Ok(())
    }

    fn sort_projects(&mut self) {
        match self.sort_by {
            SortBy::Name => {
                if self.sort_order == SortOrder::Ascending {
                    self.projects.sort_by_key(|p| p.name());
                } else {
                    self.projects
                        .sort_by_key(|p| p.name().map(std::cmp::Reverse));
                }
            }
            SortBy::Size => {
                if self.sort_order == SortOrder::Ascending {
                    self.projects.sort_by_key(|p| p.size().as_bytes());
                } else {
                    self.projects
                        .sort_by_key(|p| std::cmp::Reverse(p.size().as_bytes()));
                }
            }
            SortBy::DateCreated => {
                if self.sort_order == SortOrder::Ascending {
                    self.projects
                        .sort_by_key(|p| p.date_created().unwrap_or(std::time::UNIX_EPOCH));
                } else {
                    self.projects.sort_by_key(|p| {
                        std::cmp::Reverse(p.date_created().unwrap_or(std::time::UNIX_EPOCH))
                    });
                }
            }
            SortBy::DateModified => {
                if self.sort_order == SortOrder::Ascending {
                    self.projects
                        .sort_by_key(|p| p.date_modified().unwrap_or(std::time::UNIX_EPOCH));
                } else {
                    self.projects.sort_by_key(|p| {
                        std::cmp::Reverse(p.date_modified().unwrap_or(std::time::UNIX_EPOCH))
                    });
                }
            }
        }
    }
}
