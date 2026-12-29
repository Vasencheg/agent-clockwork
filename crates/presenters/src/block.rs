//! The parts that an answer is put together from. A block is drawn at the width there
//! is, and blocks can hold each other.

use crate::markdown;
use crate::table::Table;
use crate::text::{Style, Text};

/// Something that can be drawn at the width there is.
#[derive(Debug, Clone)]
pub enum Block {
    Text(Text),
    /// A text that is written in Markdown.
    Markdown(String),
    Table(Table),
    /// One of two tables: the first where it fits, else the second.
    Either {
        wide: Table,
        narrow: Table,
        needed_width: usize,
    },
    /// Parts under each other.
    Group(Vec<Block>),
    Frame(Frame),
}

/// A frame with a title in its upper edge, and a hint in its lower one.
#[derive(Debug, Clone)]
pub struct Frame {
    pub title: String,
    pub body: Box<Block>,
    /// The command that goes on from here, or an empty text.
    pub hint: String,
    pub border: Style,
    pub title_style: Style,
    pub hint_style: Style,
}

impl Block {
    /// Return the lines, none wider than `width`.
    pub fn render(&self, width: usize) -> Vec<Text> {
        match self {
            Block::Text(text) => text.wrapped(width),
            Block::Markdown(text) => markdown::render(text, width),
            Block::Table(table) => table.render(width),
            Block::Either { wide, narrow, needed_width } => {
                if width >= *needed_width {
                    wide.render(width)
                } else {
                    narrow.render(width)
                }
            }
            Block::Group(blocks) => {
                blocks.iter().flat_map(|block| block.render(width)).collect()
            }
            Block::Frame(frame) => frame.render(width),
        }
    }

    /// Return how many columns it wants, if there are `width`.
    pub fn natural_width(&self, width: usize) -> usize {
        match self {
            Block::Text(text) => text.width().min(width),
            Block::Table(table) => table.natural_width(width),
            Block::Group(blocks) => {
                blocks.iter().map(|block| block.natural_width(width)).max().unwrap_or(0)
            }
            Block::Markdown(_) | Block::Either { .. } | Block::Frame(_) => width,
        }
    }
}

impl Frame {
    fn render(&self, width: usize) -> Vec<Text> {
        // Four columns go to the edges, and as many to the corners with a line each.
        let inner = width.saturating_sub(4);
        let line = |count: usize| Text::styled("─".repeat(count), self.border);
        let edge = |text: &str| Text::styled(text, self.border);
        let title = named(&self.title, self.title_style, inner);
        let mut lines = vec![
            edge("╭─")
                .and(title.clone())
                .and(line(inner - title.width().min(inner)))
                .and(edge("─╮")),
        ];
        for body_line in self.body.render(inner) {
            lines.push(edge("│ ").and(body_line.padded(inner)).and(edge(" │")));
        }
        let hint = named(&self.hint, self.hint_style, inner);
        lines.push(
            edge("╰─")
                .and(line(inner - hint.width().min(inner)))
                .and(hint)
                .and(edge("─╯")),
        );
        lines
    }
}

/// Return a text for the edge of a frame, or nothing for an empty one.
fn named(text: &str, style: Style, width: usize) -> Text {
    if text.is_empty() {
        return Text::default();
    }
    Text::styled(format!(" {text} "), style).cut(width)
}
