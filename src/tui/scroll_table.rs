use colored::{Color as DataColor, Styles};
use ratatui::{
    Frame,
    buffer::Buffer,
    layout::{Constraint, Layout, Position, Rect, Size},
    style::{Color, Style},
    widgets::{Block, Borders, Cell, HighlightSpacing, Row, Table, TableState},
};
use simd_csv::StringRecord;

use crate::cmd::view::DisplayedColumn;
use crate::tui::{
    FrameTheme,
    scroll_view::{ScrollView, ScrollViewState, ScrollbarVisibility},
    style::{BasicTableStyle, CLASSIC_SCROLLTABLE_STYLE},
};
use crate::utils::{ColorOrStyles, DataType};

#[derive(Debug)]
pub struct ScrollTable {
    headers: StringRecord,
    rows: Vec<(StringRecord, Vec<DataType>)>,
    cols: Vec<DisplayedColumn>,
    cum_sum: Vec<usize>, // beginning of each scrollable column
    table_state: TableState,
    scroll_state: ScrollViewState,
    body_size: Size,
    viewport: Size,
    frozen: Option<usize>,
    frame: FrameTheme,
    hide_headers: bool,
    all_records: bool,
}

impl ScrollTable {
    pub fn new(
        headers: StringRecord,
        rows: Vec<(StringRecord, Vec<DataType>)>,
        cols: Vec<DisplayedColumn>,
        frame: FrameTheme,
        hide_headers: bool,
        all_records: bool,
    ) -> Self {
        let body_size = Size::new(0, rows.len() as u16);
        let mut table = Self {
            headers,
            rows,
            cols,
            cum_sum: Vec::new(),
            table_state: TableState::new().with_selected_column(0).with_selected(0),
            scroll_state: ScrollViewState::new(),
            body_size,
            viewport: Size::new(0, 0),
            frame,
            frozen: None,
            hide_headers,
            all_records,
        };
        table.recompute_layout();
        table
    }

    fn update_body_width(&mut self) -> u16 {
        let n = self.n_cols();
        let widths: usize = (0..n).map(|s| self.scroll_width(s)).sum();
        // each column is surrounded by `padding` and separated by a delimiter
        let total = widths + self.col_spacing() * n.saturating_sub(1) + 2 * self.frame.padding;
        self.body_size.width = total.min(u16::MAX as usize) as u16;
        self.body_size.width
    }

    fn update_cum_sum(&mut self) {
        let mut sum = 0_usize;
        self.cum_sum = (0..self.n_cols())
            .map(|s| {
                let start = sum;
                sum += self.scroll_width(s) + self.col_spacing();
                start
            })
            .collect();
    }

    fn recompute_layout(&mut self) {
        self.update_cum_sum();
        self.update_body_width();
    }

    fn col_spacing(&self) -> usize {
        self.frame.col_spacing()
    }

    fn header_height(&self) -> u16 {
        !self.hide_headers as u16
    }

    fn hr_height(&self) -> u16 {
        (!self.hide_headers && self.frame.hr_under_headers) as u16
    }

    pub fn scrollable_columns(&self) -> Vec<usize> {
        (0..self.cols.len())
            .filter(|&i| Some(i) != self.frozen)
            .collect()
    }

    pub fn frozen(&self) -> Option<usize> {
        self.frozen
    }

    pub fn n_cols(&self) -> usize {
        self.cols
            .len()
            .saturating_sub(self.frozen.is_some() as usize)
    }

    pub fn n_rows(&self) -> usize {
        self.rows.len()
    }

    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }

    pub fn selected_row(&self) -> Option<usize> {
        self.table_state.selected()
    }

    #[inline]
    pub fn last_row(&self) -> usize {
        if self.all_records {
            self.n_rows() - 1
        } else {
            self.n_rows() - 2 // "..."-row
        }
    }

    pub fn body_size(&self) -> Size {
        self.body_size
    }

    pub fn viewport(&self) -> Size {
        self.viewport
    }

    pub fn total_size(&self) -> Size {
        let borders = if self.frame.external_borders { 2 } else { 0 };

        // frozen column + body + 1 (scrollbar / right edge)
        let width = self.get_frozen_space() as usize + self.body_size.width as usize + 1 + borders;

        let height =
            self.header_height() as usize + self.hr_height() as usize + self.n_rows() + borders;

        Size::new(
            width.min(u16::MAX as usize) as u16,
            height.min(u16::MAX as usize) as u16,
        )
    }

    fn set_viewport(&mut self, area: Rect) {
        self.viewport.width = area.width.saturating_sub(1);
        self.viewport.height = area.height.saturating_sub(1);
    }

    // ---------------------------------------------------------------------------------

    fn resolve_col(&self, s: usize) -> usize {
        match self.frozen {
            Some(f) if s >= f => s + 1,
            _ => s,
        }
    }

    fn scroll_width(&self, s: usize) -> usize {
        self.cols[self.resolve_col(s)].allowed_width()
    }

    /// Start of column `s`, including its left padding.
    fn col_start(&self, s: usize) -> usize {
        self.cum_sum[s]
    }

    /// End of column `s`, including its right padding (i.e. position of the
    /// delimiter following it).
    fn col_end(&self, s: usize) -> usize {
        self.cum_sum[s] + self.scroll_width(s) + 2 * self.frame.padding
    }

    fn frozen_step(&self) -> usize {
        self.frozen
            .map_or(0, |f| self.cols[f].allowed_width() + self.col_spacing())
    }

    pub fn width_until(&self, col: usize) -> usize {
        self.cum_sum
            .get(col)
            .or(self.cum_sum.last())
            .copied()
            .unwrap_or(0)
    }

    fn n_rows_view(&self) -> u16 {
        (self.viewport.height.saturating_sub(1)) / 4 - 2
    }

    fn last_row_view(&self, off_y: u16) -> u16 {
        off_y + self.n_rows_view()
    }

    // ---------------------------------------------------------------------------------

    pub fn offset(&self) -> Position {
        self.scroll_state.offset()
    }

    fn offset_x(&self) -> usize {
        self.scroll_state.offset().x as usize
    }

    fn max_offset_x(&self) -> usize {
        (self.body_size.width as usize).saturating_sub(self.viewport.width as usize)
    }

    fn set_offset_x(&mut self, x: usize) {
        let mut off = self.scroll_state.offset();
        off.x = x.min(self.max_offset_x()) as u16;
        self.scroll_state.set_offset(off);
    }

    pub fn set_offset_on_col(&mut self, col_idx: usize) {
        let x = self.width_until(col_idx);
        self.set_offset_x(x);
    }

    // ---------------------------------------------------------------------------------

    fn selected_scroll_col(&self) -> usize {
        self.table_state.selected_column().unwrap_or(0)
    }

    pub fn selected_col(&self) -> usize {
        self.resolve_col(self.selected_scroll_col())
    }

    fn select_col(&mut self, s: usize) {
        let last: usize = self.n_cols().saturating_sub(1);
        self.table_state.select_column(Some(s.min(last)));
    }

    // ---------------------------------------------------------------------------------

    pub fn next_col_idx(&self, off_x: u16) -> usize {
        self.cum_sum
            .partition_point(|&start| start <= off_x as usize)
    }

    pub fn last_col_view(&self, off_x: u16, view_w: u16) -> usize {
        let right = off_x as usize + view_w as usize;
        self.cum_sum
            .partition_point(|&start| start < right)
            .saturating_sub(1)
            .min(self.n_cols().saturating_sub(1))
    }

    fn first_visible_col(&self, off: usize) -> usize {
        self.cum_sum
            .partition_point(|&x| x < off)
            .min(self.n_cols().saturating_sub(1))
    }

    fn last_visible_col(&self, off: usize) -> usize {
        let first = self.first_visible_col(off);
        let right = off + self.viewport.width as usize;
        (first..self.n_cols())
            .rev()
            .find(|&s| self.col_end(s) <= right)
            .unwrap_or(first)
    }

    fn ensure_col_visible(&mut self, s: usize) {
        if s >= self.n_cols() {
            return;
        }
        let off = self.offset_x();
        let view_w = self.viewport.width as usize;
        let start = self.col_start(s);
        let end = self.col_end(s);

        if start < off {
            self.set_offset_x(start);
        } else if end > off + view_w {
            let target = if end - start > view_w {
                start
            } else {
                end - view_w
            };
            self.set_offset_x(target);
        }
    }

    fn ensure_selected_visible(&mut self) {
        let s = self.selected_scroll_col();
        self.ensure_col_visible(s);
    }

    fn clamp_selection_to_view(&mut self) {
        if self.n_cols() == 0 {
            return;
        }
        let off = self.offset_x();
        let first = self.first_visible_col(off);
        let last = self.last_visible_col(off).max(first);
        let s = self.selected_scroll_col().clamp(first, last);
        self.select_col(s);
    }

    // ---------------------------------------------------------------------------------

    pub fn scroll_right(&mut self) {
        self.scroll_state.scroll_right();
        self.clamp_selection_to_view();
    }

    pub fn scroll_left(&mut self) {
        self.scroll_state.scroll_left();
        self.clamp_selection_to_view();
    }

    pub fn scroll_col_right(&mut self) {
        let off = self.offset_x();
        let next = self.cum_sum.partition_point(|&x| x <= off);
        if next >= self.n_cols() {
            return;
        }

        self.set_offset_x(self.cum_sum[next]);
        if self.offset_x() == off {
            return;
        }
        self.clamp_selection_to_view();
    }

    pub fn scroll_col_left(&mut self) {
        let off = self.offset_x();
        let prev = self.cum_sum.partition_point(|&x| x < off);
        let target = if prev == 0 { 0 } else { self.cum_sum[prev - 1] };

        self.set_offset_x(target);
        if self.offset_x() == off {
            return;
        }
        self.clamp_selection_to_view();
    }

    pub fn select_next_col(&mut self) {
        let next = self.selected_scroll_col() + 1;
        if next < self.n_cols() {
            self.select_col(next);
            self.ensure_col_visible(next);
        }
    }

    pub fn select_previous_col(&mut self) {
        let selected = self.selected_scroll_col();
        if selected > 0 {
            self.select_col(selected - 1);
            self.ensure_col_visible(selected - 1);
        }
    }

    // ---------------------------------------------------------------------------------

    pub fn select_previous_row(&mut self) {
        // safe: usize cannot be negative
        let selected = self.table_state.selected().unwrap();
        let off_y = self.scroll_state.offset().y as usize;
        if off_y + 1 > selected {
            self.scroll_state.scroll_up();
        }
        self.table_state.scroll_up_by(1);
    }

    pub fn select_next_row(&mut self) {
        let selected = self.table_state.selected().unwrap();
        if selected < self.n_rows() - 1 {
            let off_y = self.scroll_state.offset().y;
            if self.last_row_view(off_y) < selected as u16 {
                self.scroll_state.scroll_down();
            }

            if selected < self.last_row() {
                self.table_state.scroll_down_by(1);
            }
        }
    }

    pub fn scroll_page_up(&mut self) {
        self.table_state.scroll_up_by(self.viewport.height);
        self.scroll_state.scroll_page_up();
        self.scroll_state.scroll_up();
    }

    pub fn scroll_page_down(&mut self) {
        let diff = (self.last_row() - self.table_state.selected().unwrap()) as u16;
        if diff < self.viewport.height {
            self.table_state.scroll_down_by(diff);
        } else {
            self.table_state.scroll_down_by(self.viewport.height);
        }
        self.scroll_state.scroll_page_down();
        self.scroll_state.scroll_down();
    }

    pub fn scroll_to_top(&mut self) {
        self.table_state.select(Some(0));
        self.scroll_state.scroll_to_top();
    }

    pub fn scroll_to_bottom(&mut self) {
        self.table_state.select(Some(self.last_row()));
        self.scroll_state.scroll_to_bottom();
    }

    pub fn scroll_to_left(&mut self) {
        self.select_col(0);
    }

    pub fn scroll_to_right(&mut self) {
        self.select_col(self.n_cols().saturating_sub(1));
    }

    // ---------------------------------------------------------------------------------

    pub fn toggle_freeze(&mut self) {
        if self.cols.len() < 2 {
            return;
        }
        match self.frozen {
            Some(frozen_col) => self.apply_frozen(None, frozen_col),
            None => {
                let selected = self.selected_col();
                self.apply_frozen(Some(selected), selected);
            }
        }
    }

    fn apply_frozen(&mut self, new_frozen: Option<usize>, focus: usize) {
        self.frozen = new_frozen;
        self.recompute_layout();

        let selected = match new_frozen {
            Some(f) if focus > f => focus - 1,
            _ => focus,
        };
        self.select_col(selected);
        let s = self.selected_scroll_col();
        self.set_offset_on_col(s);
    }

    fn delimiter_positions(&self) -> impl Iterator<Item = u16> + '_ {
        (0..self.n_cols().saturating_sub(1))
            .map(move |s| self.col_end(s).min(u16::MAX as usize) as u16)
    }

    fn get_frozen_space(&self) -> u16 {
        if self.frozen.is_some() {
            // padding + column + padding + separator
            self.frozen_step().min(u16::MAX as usize) as u16
        } else {
            0
        }
    }

    fn draw_junctions(
        &self,
        buf: &mut Buffer,
        outer: Rect,
        left: Rect,
        right: Rect,
        off_x: u16,
        edges: TableEdges,
    ) {
        let ruler_y = (self.hr_height() > 0).then_some(right.top() + self.header_height());
        // last column of `right` is taken by the vertical scrollbar
        let right_end = right.right().saturating_sub(1);
        let separator_x = self.frozen().map(|_| left.right().saturating_sub(1));

        if self.frame.external_borders {
            // scrollable column delimiters reach the top border, and the bottom
            // one unless the horizontal scrollbar or the table's bottom edge
            // sits between them
            let reach_bottom = !edges.hscroll && edges.y.is_none();
            let bottom_y = outer.bottom().saturating_sub(1);
            for d in self.delimiter_positions() {
                if d < off_x {
                    continue;
                }
                let x = right.x.saturating_add(d - off_x);
                if x >= right_end {
                    break;
                }
                buf[(x, outer.top())].set_char(self.frame.tee_down);
                if reach_bottom {
                    buf[(x, bottom_y)].set_char(self.frame.tee_up);
                }
            }

            // frozen separator spans the whole height
            if let Some(x) = separator_x {
                buf[(x, outer.top())].set_char(self.frame.separator_tee_down);
                buf[(x, outer.bottom().saturating_sub(1))].set_char(self.frame.separator_tee_up);
            }

            if let Some(y) = ruler_y {
                buf[(outer.left(), y)].set_char(self.frame.tee_right);
                // extend the ruler up to the right border (past the last column
                // and above the vertical scrollbar), or up to the table's right
                // edge when it does not fill the available width
                let end = edges.x.unwrap_or(right.right());
                for x in right.left()..end {
                    if let Some(cell) = buf.cell_mut((x, y))
                        && cell.symbol() == " "
                    {
                        cell.set_char(self.frame.horizontal)
                            .set_style(self.frame.style);
                    }
                }
                if edges.x.is_none() {
                    buf[(outer.right().saturating_sub(1), y)].set_char(self.frame.tee_left);
                }
            }
        }

        if let (Some(x), Some(y)) = (separator_x, ruler_y) {
            buf[(x, y)].set_char(self.frame.separator_cross);
        }
    }

    fn draw_table_edges(
        &self,
        buf: &mut Buffer,
        outer: Rect,
        left: Rect,
        right: Rect,
        body_area: Rect,
        off_x: u16,
        edges: TableEdges,
    ) {
        let ruler_y = (self.hr_height() > 0).then_some(right.top() + self.header_height());
        let separator_x = self.frozen().map(|_| left.right().saturating_sub(1));

        if let Some(y) = edges.y {
            let end = edges.x.unwrap_or(right.right().saturating_sub(1));
            for x in left.left()..end {
                if let Some(cell) = buf.cell_mut((x, y)) {
                    cell.set_char(self.frame.horizontal)
                        .set_style(self.frame.style);
                }
            }
            buf[(outer.left(), y)].set_char(self.frame.tee_right);

            for d in self.delimiter_positions() {
                if d < off_x {
                    continue;
                }
                let x = right.x.saturating_add(d - off_x);
                if x >= end {
                    break;
                }
                buf[(x, y)].set_char(self.frame.tee_up);
            }

            if let Some(x) = separator_x {
                buf[(x, y)].set_char(self.frame.separator_cross);
            }
        }

        if let Some(x) = edges.x {
            let end = edges
                .y
                .unwrap_or(body_area.bottom().saturating_sub(edges.hscroll as u16));
            for y in right.top()..end {
                if let Some(cell) = buf.cell_mut((x, y)) {
                    cell.set_char(self.frame.vertical)
                        .set_style(self.frame.style);
                }
            }
            buf[(x, outer.top())].set_char(self.frame.tee_down);
            if edges.y.is_none() && !edges.hscroll {
                buf[(x, outer.bottom().saturating_sub(1))].set_char(self.frame.tee_up);
            }
            if let Some(y) = ruler_y {
                buf[(x, y)].set_char(self.frame.tee_left);
            }
            if let Some(y) = edges.y {
                // the corner cell is covered by neither line above, so it must
                // receive the frame style itself
                if let Some(cell) = buf.cell_mut((x, y)) {
                    cell.set_char(self.frame.corner_bottom_right)
                        .set_style(self.frame.style);
                }
            }
        }
    }

    fn draw_frozen(&self, frame: &mut Frame, frozen: usize, area: Rect, hscroll: bool) {
        let separator = Block::new()
            .borders(Borders::RIGHT)
            .border_type(self.frame.separator_border_type)
            .border_style(self.frame.style);
        let left_inner = separator.inner(area);
        frame.render_widget(separator, area);

        // frozen_step() reserves `padding` on both sides of the column: the left
        // one is the table's selection column, so that row styles (highlight,
        // stripes) also cover it
        let left_padding = " ".repeat(self.frame.padding);

        let [corner, ruler_area, left_column_area] = Layout::vertical([
            Constraint::Length(self.header_height()),
            Constraint::Length(self.hr_height()),
            Constraint::Min(0),
        ])
        .areas(left_inner);
        if self.hr_height() > 0 {
            let buf = frame.buffer_mut();
            for x in ruler_area.left()..ruler_area.right() {
                if let Some(cell) = buf.cell_mut((x, ruler_area.y)) {
                    cell.set_char(self.frame.horizontal)
                        .set_style(self.frame.style);
                }
            }
        }
        if !self.hide_headers {
            frame.render_widget(
                headers_from_parts(self, &CLASSIC_SCROLLTABLE_STYLE.frozen.header, &[frozen])
                    .highlight_symbol(left_padding.as_str())
                    .highlight_spacing(HighlightSpacing::Always),
                corner,
            );
        }

        // the horizontal scrollbar, if any, takes the last row
        let left_column_area = Rect {
            height: left_column_area.height.saturating_sub(hscroll as u16),
            ..left_column_area
        };
        let mut left_column =
            ScrollView::new(Size::new(self.frozen_step() as u16, self.n_rows() as u16))
                .scrollbars_visibility(ScrollbarVisibility::Never);
        let frozen_table = table_from_parts(
            &self.rows,
            &self.cols,
            &CLASSIC_SCROLLTABLE_STYLE.frozen,
            &[frozen],
        )
        .highlight_symbol(left_padding.as_str())
        .highlight_spacing(HighlightSpacing::Always);

        let mut frozen_row_state = TableState::new().with_selected(self.table_state.selected());
        left_column.render_stateful_widget(frozen_table, left_column.area(), &mut frozen_row_state);

        let off_y = self.offset().y; // after ScrollView's clamp
        let mut left_column_state = ScrollViewState::with_offset(Position::new(0, off_y));
        frame.render_stateful_widget(left_column, left_column_area, &mut left_column_state);
    }

    pub fn draw(&mut self, frame: &mut Frame, outer: Rect) {
        let area = if self.frame.external_borders {
            let border = Block::new()
                .borders(Borders::ALL)
                .border_type(self.frame.border_type)
                .border_style(self.frame.style);
            let inner = border.inner(outer);
            frame.render_widget(border, outer);
            inner
        } else {
            outer
        };

        let scrollable_cols = self.scrollable_columns();
        let left_w = self.get_frozen_space();
        let [left, right] =
            Layout::horizontal([Constraint::Length(left_w), Constraint::Min(0)]).areas(area);

        // scrollable table:
        let [header_area, ruler_area, body_area] = Layout::vertical([
            Constraint::Length(self.header_height()),
            Constraint::Length(self.hr_height()),
            Constraint::Min(0),
        ])
        .areas(right);

        self.set_viewport(body_area);
        self.ensure_selected_visible();

        // left padding of the first column, as the table's selection column so
        // that row styles (highlight, stripes) also cover it
        let left_padding = " ".repeat(self.frame.padding);

        let mut body =
            ScrollView::new(self.body_size).scrollbars_visibility(ScrollbarVisibility::Automatic);

        let body_table = table_from_parts(
            &self.rows,
            &self.cols,
            &CLASSIC_SCROLLTABLE_STYLE.table,
            &scrollable_cols,
        )
        .column_spacing(self.col_spacing() as u16)
        .highlight_symbol(left_padding.as_str())
        .highlight_spacing(HighlightSpacing::Always)
        .column_highlight_style(CLASSIC_SCROLLTABLE_STYLE.body_col_highlight)
        .cell_highlight_style(CLASSIC_SCROLLTABLE_STYLE.body_cell_highlight);

        body.render_stateful_widget(body_table, body.area(), &mut self.table_state);
        let body_inner = body.area();
        draw_col_delimiters(body.buf_mut(), self, body_inner);
        frame.render_stateful_widget(body, body_area, &mut self.scroll_state);

        let off = self.scroll_state.offset(); // after ScrollView's clamp

        if !self.hide_headers {
            let mut header = ScrollView::new(Size::new(self.body_size.width, 1))
                .scrollbars_visibility(ScrollbarVisibility::Never);

            let header_table = headers_from_parts(
                self,
                &CLASSIC_SCROLLTABLE_STYLE.table.header,
                &scrollable_cols,
            )
            .column_spacing(self.col_spacing() as u16)
            .highlight_symbol(left_padding.as_str())
            .highlight_spacing(HighlightSpacing::Always);
            header.render_widget(header_table, header.area());
            let header_inner = header.area();
            draw_col_delimiters(header.buf_mut(), self, header_inner);

            let header_area = Rect {
                width: header_area.width.saturating_sub(1),
                ..header_area
            };
            let mut header_state = ScrollViewState::with_offset(Position::new(off.x, 0));
            frame.render_stateful_widget(header, header_area, &mut header_state);
        }

        if self.hr_height() > 0 {
            let mut ruler = ScrollView::new(Size::new(self.body_size.width, 1))
                .scrollbars_visibility(ScrollbarVisibility::Never);
            let ruler_inner = ruler.area();
            draw_header_ruler(ruler.buf_mut(), self, ruler_inner);
            let ruler_area = Rect {
                width: ruler_area.width.saturating_sub(1),
                ..ruler_area
            };
            let mut ruler_state = ScrollViewState::with_offset(Position::new(off.x, 0));
            frame.render_stateful_widget(ruler, ruler_area, &mut ruler_state);
        }

        let edges = table_edges(self, right, body_area, off);

        if let Some(frozen_col) = self.frozen() {
            self.draw_frozen(frame, frozen_col, left, edges.hscroll);
        }

        self.draw_junctions(frame.buffer_mut(), outer, left, right, off.x, edges);
        self.draw_table_edges(
            frame.buffer_mut(),
            outer,
            left,
            right,
            body_area,
            off.x,
            edges,
        );
    }
}

fn colorizer_style(colorizer: ColorOrStyles, base: Style) -> Style {
    match colorizer {
        ColorOrStyles::Color(color) => {
            let color = match color {
                DataColor::White => Color::White,
                DataColor::Red => Color::Red,
                DataColor::Blue => Color::Blue,
                DataColor::Cyan => Color::Cyan,
                DataColor::Green => Color::Green,
                DataColor::Yellow => Color::Yellow,
                DataColor::Magenta => Color::Magenta,
                _ => return base,
            };
            base.fg(color)
        }
        // ColorOrStyles::Styles(Styles::Dimmed) => base.add_modifier(Modifier::DIM).fg(Color::DarkGray),
        ColorOrStyles::Styles(Styles::Dimmed) => base.fg(Color::DarkGray),
        _ => base,
    }
}

fn row_of<'a>(
    record: &'a StringRecord,
    data_types: Option<&[DataType]>,
    cols: &[usize],
    base_style: Style,
) -> Row<'a> {
    Row::new(cols.iter().map(|&c| {
        let mut cell_style = base_style;
        if let Some(data_type) = data_types.and_then(|types| types.get(c)) {
            cell_style = colorizer_style(data_type.as_colorizer(), base_style);
        }
        Cell::new(record.get(c).unwrap_or("")).style(cell_style)
    }))
}

fn table_from_parts<'a>(
    rows: &'a [(StringRecord, Vec<DataType>)],
    cols: &[DisplayedColumn],
    style: &BasicTableStyle,
    scrollable_cols: &[usize],
) -> Table<'a> {
    let rows = rows.iter().map(|(record, data_types)| {
        row_of(record, Some(data_types), scrollable_cols, style.body_text)
    });
    Table::new(
        rows,
        scrollable_cols
            .iter()
            .map(|&index| cols[index].allowed_width() as u16),
    )
    .style(style.body_text)
    .row_highlight_style(style.body_row_highlight)
}

fn headers_from_parts<'a>(
    table: &'a ScrollTable,
    style: &Style,
    scrollable_cols: &[usize],
) -> Table<'a> {
    let head = row_of(&table.headers, None, scrollable_cols, *style);
    Table::new(
        [head],
        scrollable_cols
            .iter()
            .map(|&index| table.cols[index].allowed_width() as u16),
    )
    .style(*style)
}

fn draw_col_delimiters(buf: &mut Buffer, table: &ScrollTable, area: Rect) {
    for x in table.delimiter_positions() {
        if x < area.left() || x >= area.right() {
            continue;
        }
        for y in area.top()..area.bottom() {
            buf[(x, y)]
                .set_char(table.frame.vertical)
                .set_style(table.frame.style);
        }
    }
}

fn draw_header_ruler(buf: &mut Buffer, table: &ScrollTable, area: Rect) {
    for y in area.top()..area.bottom() {
        for x in area.left()..area.right() {
            buf[(x, y)]
                .set_char(table.frame.horizontal)
                .set_style(table.frame.style);
        }
        for x in table.delimiter_positions() {
            buf[(x, y)].set_char(table.frame.cross);
        }
    }
}

/// Edges closing the table on the right (x) and at the bottom (y) when it
/// does not fill the available space. Only drawn with external borders.
#[derive(Debug, Clone, Copy, Default)]
struct TableEdges {
    x: Option<u16>,
    y: Option<u16>,
    /// whether the body's horizontal scrollbar is displayed (it then takes
    /// the last row of the body area)
    hscroll: bool,
}

/// Mirrors `ScrollView`'s scrollbar visibility logic for
/// `ScrollbarVisibility::Automatic` in both directions (it is not public).
fn horizontal_scrollbars_visible(content: Size, area: Rect) -> bool {
    let h_space = area.width as i32 - content.width as i32;

    h_space.signum() == -1
}

fn table_edges(table: &ScrollTable, right: Rect, body_area: Rect, offset: Position) -> TableEdges {
    let hscroll = horizontal_scrollbars_visible(table.body_size, body_area);

    if !table.frame.external_borders {
        return TableEdges {
            hscroll,
            ..TableEdges::default()
        };
    }

    // last column of `right` is taken by the vertical scrollbar
    let right_end = right.right().saturating_sub(1) as usize;
    let x = (table.n_cols() > 0)
        .then(|| {
            let w = table.body_size.width as usize;
            right.x as usize + w.saturating_sub(offset.x as usize)
        })
        .filter(|&x| x < right_end)
        .map(|x| x as u16);

    // last row of `body_area` is taken by the horizontal scrollbar, if any
    let body_bottom = body_area.bottom().saturating_sub(hscroll as u16) as usize;
    let y = Some(body_area.y as usize + table.n_rows().saturating_sub(offset.y as usize))
        .filter(|&y| y < body_bottom)
        .map(|y| y as u16);

    TableEdges { x, y, hscroll }
}
