use std::time::Duration;

use ratatui::{
    DefaultTerminal, Frame,
    crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers},
    layout::{Constraint, Layout},
    style::Stylize,
    text::{Line, Span},
};
use simd_csv::StringRecord;

use crate::CliResult;
use crate::cmd::view::DisplayedColumn;
use crate::tui::{FrameTheme, scroll_table::ScrollTable, view_infos::ViewInfo};
use crate::utils::DataType;

pub struct ViewAppOptions {
    pub name: String,
    pub headers: StringRecord,
    pub rows: Vec<(StringRecord, Vec<DataType>)>,
    pub cols: Vec<DisplayedColumn>,
    pub all_records_shown: bool,
    pub hide_headers: bool,
    pub hide_index: bool,
    pub hide_info: bool,
    pub frame_theme: FrameTheme,
}

#[derive(Debug)]
pub struct ViewApp {
    name: String,
    scroll_table: ScrollTable,
    show_info: bool,
    all_records_shown: bool,
    hide_index: bool,
    hide_info: bool,
    quit: bool,
}

impl ViewApp {
    pub fn new(options: ViewAppOptions) -> Self {
        let ViewAppOptions {
            name,
            headers,
            mut rows,
            cols,
            all_records_shown,
            hide_headers,
            hide_index,
            hide_info,
            frame_theme,
        } = options;

        if let Some(row) = rows.first()
            && !all_records_shown
        {
            let n_cols = row.1.len();
            rows.push((
                StringRecord::from_iter(vec!["…"; n_cols]),
                vec![DataType::Nullish; n_cols],
            ));
        }

        let scroll_table = ScrollTable::new(
            headers,
            rows,
            cols,
            frame_theme,
            hide_headers,
            all_records_shown,
        );

        Self {
            name,
            scroll_table,
            show_info: false,
            all_records_shown,
            hide_index,
            hide_info,
            quit: false,
        }
    }

    pub fn n_rows(&self) -> usize {
        if self.all_records_shown {
            self.scroll_table.n_rows()
        } else {
            // last row = "..."
            self.scroll_table.n_rows() - 1
        }
    }

    pub fn n_cols(&self) -> usize {
        self.scroll_table.n_cols()
    }

    fn title(&self) -> Line<'_> {
        Line::default().spans([
            "Displaying ".into(),
            self.n_cols().to_string().cyan(),
            " cols from ".into(),
            self.n_rows().to_string().cyan(),
            format!(
                "{} rows of ",
                if !self.all_records_shown {
                    " first"
                } else {
                    ""
                }
            )
            .into(),
            self.name.as_str().dim(),
        ])
    }

    fn footer(&self) -> Line<'static> {
        let commands = [
            ("↑ ↓ ← →", "scroll"),
            ("q", "quit"),
            ("f", "sticky col"),
            ("i", "infos"),
        ];

        Line::default().spans(
            commands
                .into_iter()
                .enumerate()
                .flat_map(|(i, (key, desc))| {
                    [
                        if i == 0 {
                            Span::raw("")
                        } else {
                            Span::raw(" ")
                        },
                        key.bold().yellow(),
                        Span::raw(" "),
                        Span::raw(desc),
                    ]
                })
                .collect::<Vec<_>>(),
        )
    }

    pub fn run(mut self, terminal: &mut DefaultTerminal) -> CliResult<()> {
        while !self.quit {
            terminal.draw(|f| self.draw(f))?;

            // treating all recorded events, and *then* drawing
            let mut has_event = event::poll(Duration::from_millis(250))?;

            while has_event {
                if let Event::Key(key) = event::read()? {
                    #[cfg(not(windows))]
                    if key.kind == KeyEventKind::Press {
                        self.handle_key(key);
                    }
                    #[cfg(windows)]
                    if key.kind == KeyEventKind::Press || key.kind == KeyEventKind::Repeat {
                        self.handle_key(key);
                    }
                }
                has_event = event::poll(Duration::ZERO)?;
            }
        }
        Ok(())
    }

    fn handle_key(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Char('c') if key.modifiers.contains(KeyModifiers::CONTROL) => self.quit = true,

            KeyCode::Right if key.modifiers.contains(KeyModifiers::SHIFT) => {
                self.scroll_table.scroll_to_right()
            }
            KeyCode::Left if key.modifiers.contains(KeyModifiers::SHIFT) => {
                self.scroll_table.scroll_to_left();
            }
            KeyCode::Up if key.modifiers.contains(KeyModifiers::SHIFT) => {
                self.scroll_table.scroll_to_top()
            }
            KeyCode::Down if key.modifiers.contains(KeyModifiers::SHIFT) => {
                self.scroll_table.scroll_to_bottom();
            }

            KeyCode::Down => self.scroll_table.select_next_row(),
            KeyCode::Up => self.scroll_table.select_previous_row(),
            KeyCode::Tab => self.scroll_table.scroll_col_right(),
            KeyCode::BackTab => self.scroll_table.scroll_col_left(),

            KeyCode::Right => self.scroll_table.select_next_col(),
            KeyCode::Left => self.scroll_table.select_previous_col(),

            KeyCode::Char('l') => self.scroll_table.scroll_right(),
            KeyCode::Char('h') => self.scroll_table.scroll_left(),

            KeyCode::PageDown => self.scroll_table.scroll_page_down(),
            KeyCode::PageUp => self.scroll_table.scroll_page_up(),
            KeyCode::Home => self.scroll_table.scroll_to_top(),
            KeyCode::End => self.scroll_table.scroll_to_bottom(),

            KeyCode::Char('f') => self.scroll_table.toggle_freeze(),
            KeyCode::Char('i') => self.show_info = !self.show_info,

            KeyCode::Char('q') | KeyCode::Esc => self.quit = true,

            _ => {}
        }
    }

    fn draw(&mut self, frame: &mut Frame) {
        let [title, main, footer] = Layout::vertical([
            Constraint::Length(if self.hide_info { 0 } else { 1 }),
            Constraint::Min(3),
            Constraint::Length(1),
        ])
        .areas(frame.area());

        frame.render_widget(self.title(), title);

        let mut table_size = self.scroll_table.total_size();
        // when the table does not fit horizontally, the horizontal scrollbar
        // steals the last row of the body: reserve it, otherwise the last
        // record gets hidden and a (useless) vertical scrollbar appears
        if table_size.width > main.width {
            table_size.height = table_size.height.saturating_add(1);
        }
        let [table, _] =
            Layout::horizontal([Constraint::Max(table_size.width), Constraint::Min(0)]).areas(main);
        let [table, _] =
            Layout::vertical([Constraint::Max(table_size.height), Constraint::Min(0)]).areas(table);

        self.scroll_table.draw(frame, table);

        frame.render_widget(self.footer(), footer);

        if self.show_info {
            let view = ViewInfo {
                #[cfg(debug_assertions)]
                canvas: self.scroll_table.body_size(),
                viewport: self.scroll_table.viewport(),
                offset: self.scroll_table.offset(),
            };

            view.draw_info(frame, self);
        }
    }

    pub fn is_empty(&self) -> bool {
        self.scroll_table.is_empty()
    }

    pub fn selected_row(&self) -> Option<usize> {
        if self.is_empty() {
            return None;
        }
        self.scroll_table
            .selected_row()
            .filter(|&x| x < self.n_rows())
    }

    pub fn selected_column(&self) -> Option<usize> {
        if self.scroll_table.n_cols() == 0 {
            return None;
        }
        if !self.hide_index {
            Some(self.scroll_table.selected_col())
                .filter(|&x| x > 0)
                .map(|x| x - 1)
        } else {
            Some(self.scroll_table.selected_col())
        }
    }

    pub fn frozen_column(&self) -> Option<usize> {
        self.scroll_table.frozen()
    }

    pub fn next_col_idx(&self, off_x: u16) -> usize {
        self.scroll_table.next_col_idx(off_x)
    }

    pub fn last_col_view(&self, off_x: u16, view_w: u16) -> usize {
        self.scroll_table.last_col_view(off_x, view_w)
    }
}
