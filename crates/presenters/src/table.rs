//! Tables whose columns give way to each other when the terminal is narrow. Names stay
//! whole, and long texts are broken into more lines.

use crate::block::Block;
use crate::text::{Style, Text};

/// Empty columns between two columns of a table.
const GAP: usize = 2;

/// Where the text of a column stands.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Alignment {
    #[default]
    Left,
    Center,
    Right,
}

/// A column. Names stay whole while other columns can give way.
#[derive(Debug, Clone)]
pub struct Column {
    pub heading: String,
    pub style: Style,
    pub is_name: bool,
    pub alignment: Alignment,
}

/// Rows of cells. A table without headings shows only the rows.
#[derive(Debug, Clone)]
pub struct Table {
    pub columns: Vec<Column>,
    pub rows: Vec<Vec<Block>>,
    /// The style of the headings, or `None` to leave them out.
    pub heading_style: Option<Style>,
    /// The style of a line beneath the headings, or `None` for no line.
    pub rule_style: Option<Style>,
}

impl Table {
    /// Return how many columns of the terminal it wants, if there are `width`.
    pub fn natural_width(&self, width: usize) -> usize {
        self.preferred_widths(&vec![width; self.columns.len()]).iter().sum()
    }

    /// Return the lines of the table.
    pub fn render(&self, width: usize) -> Vec<Text> {
        let widths = self.fitted_widths(width);
        let mut lines = Vec::new();
        if let Some(style) = self.heading_style {
            let headings =
                self.columns.iter().map(|column| Text::styled(&column.heading, style));
            let headings: Vec<Block> = headings.map(Block::Text).collect();
            self.render_row(&headings, &widths, true, &mut lines);
            if let Some(style) = self.rule_style {
                lines.push(Text::styled("─".repeat(widths.iter().sum()), style));
            }
        }
        for row in &self.rows {
            self.render_row(row, &widths, false, &mut lines);
        }
        lines
    }

    fn render_row(
        &self,
        row: &[Block],
        widths: &[usize],
        is_heading: bool,
        lines: &mut Vec<Text>,
    ) {
        let mut cells = Vec::new();
        for (index, cell) in row.iter().enumerate() {
            let column = &self.columns[index];
            let inner = widths[index].saturating_sub(self.gap_after(index));
            let mut cell = match cell {
                Block::Text(text) if column.is_name => {
                    text.lines().into_iter().map(|line| line.cut(inner)).collect()
                }
                _ => cell.render(inner),
            };
            if !is_heading {
                cell = cell
                    .into_iter()
                    .map(|line| line.with_fallback(column.style))
                    .collect();
            }
            cells.push(cell);
        }
        let height = cells.iter().map(Vec::len).max().unwrap_or(0);
        for number in 0..height {
            let mut line = Text::default();
            for (index, (cell, width)) in cells.iter().zip(widths).enumerate() {
                // Headings of different height end on the same line.
                let above = if is_heading { height - cell.len() } else { 0 };
                let part =
                    number.checked_sub(above).and_then(|number| cell.get(number));
                let part = part.cloned().unwrap_or_default();
                let gap = self.gap_after(index);
                let free = width.saturating_sub(gap + part.width());
                let indent = match self.columns[index].alignment {
                    Alignment::Left => 0,
                    Alignment::Center => free / 2,
                    Alignment::Right => free,
                };
                let part = Text::plain(" ".repeat(indent)).and(part);
                line = line.and(part.padded(*width));
            }
            lines.push(line);
        }
    }

    fn gap_after(&self, index: usize) -> usize {
        if index + 1 == self.columns.len() { 0 } else { GAP }
    }

    /// Return the width that each column wants, up to the limit it has.
    fn preferred_widths(&self, limits: &[usize]) -> Vec<usize> {
        let mut widths = Vec::new();
        for (index, column) in self.columns.iter().enumerate() {
            let gap = self.gap_after(index);
            let inner = limits[index].saturating_sub(gap);
            let cells = self.rows.iter().map(|row| row[index].natural_width(inner));
            let heading =
                self.heading_style.map(|_| Text::plain(&column.heading).width());
            let widest = cells.chain(heading).max().unwrap_or(0);
            widths.push((widest + gap).min(limits[index]).max(1));
        }
        widths
    }

    /// Return the widths of the columns, which together take at most `width`.
    fn fitted_widths(&self, width: usize) -> Vec<usize> {
        let mut widths = self.preferred_widths(&vec![width; self.columns.len()]);
        if widths.iter().sum::<usize>() <= width {
            return widths;
        }
        // The widest column gives way first, down to the next one, then both.
        let may_shrink: Vec<bool> =
            self.columns.iter().map(|column| !column.is_name).collect();
        shrink(&mut widths, &may_shrink, width);
        // Where that is not enough, all do.
        if let Some(excess) = excess_over(&widths, width) {
            let limits = widths.clone();
            take_evenly(&mut widths, &vec![true; self.columns.len()], excess, &limits);
        }
        self.preferred_widths(&widths)
    }
}

fn excess_over(widths: &[usize], width: usize) -> Option<usize> {
    widths.iter().sum::<usize>().checked_sub(width).filter(|excess| *excess > 0)
}

fn shrink(widths: &mut [usize], may_shrink: &[bool], width: usize) {
    while let Some(excess) = excess_over(widths, width) {
        let shrinking = || widths.iter().zip(may_shrink).filter(|(_, may)| **may);
        let widest = shrinking().map(|(width, _)| *width).max().unwrap_or(0);
        let others =
            shrinking().map(|(width, _)| *width).filter(|width| *width != widest);
        let step = widest - others.max().unwrap_or(0);
        if step == 0 {
            return;
        }
        let is_widest: Vec<bool> = widths
            .iter()
            .zip(may_shrink)
            .map(|(width, may)| *may && *width == widest)
            .collect();
        let limits = vec![step.min(excess); widths.len()];
        take_evenly(widths, &is_widest, excess, &limits);
    }
}

/// Take `total` from the chosen widths in equal parts, and from each at most its limit.
fn take_evenly(
    widths: &mut [usize],
    is_chosen: &[bool],
    total: usize,
    limits: &[usize],
) {
    let mut remaining = total;
    let mut count = is_chosen.iter().filter(|chosen| **chosen).count();
    for (index, width) in widths.iter_mut().enumerate() {
        if is_chosen[index] {
            let part = (remaining as f64 / count as f64).round_ties_even() as usize;
            let taken = part.min(limits[index]);
            *width -= taken;
            remaining -= taken;
            count -= 1;
        }
    }
}
