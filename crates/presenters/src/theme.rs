//! What each colour, mark and frame means. The one place that chooses them.

use crate::block::{Block, Frame};
use crate::table::{Alignment, Column, Table};
use crate::text::{Colour, Style, Text};

const fn colour(colour: Colour) -> Style {
    Style { colour: Some(colour), is_bold: false }
}

/// Finished, or in order.
pub const GOOD: Style = colour(Colour::Green);
/// The person has to look at it, or an answer is due.
pub const WAITS: Style = colour(Colour::Yellow);
/// Something failed.
pub const WRONG: Style = colour(Colour::Red);
/// Under way, or a command to type.
pub const ACTIVE: Style = colour(Colour::Cyan);
/// Of less interest than what stands beside it.
pub const QUIET: Style = colour(Colour::Grey);
/// A name or a title.
pub const STRONG: Style = Style { colour: None, is_bold: true };

/// Frame one part of an answer. `hint` is the command that goes on from here.
pub fn section(title: &str, body: Block, hint: &str) -> Block {
    bordered_section(title, body, hint, QUIET)
}

/// Frame one part in a colour of its own.
pub fn bordered_section(title: &str, body: Block, hint: &str, border: Style) -> Block {
    Block::Frame(Frame {
        title: title.to_string(),
        body: Box::new(body),
        hint: hint.to_string(),
        border,
        title_style: STRONG,
        hint_style: ACTIVE,
    })
}

/// Frame all there is about one thing. The title is a line inside, because a frame cuts
/// what does not fit in its edge.
pub fn panel(name: &str, title: &str, parts: Vec<Block>, border: Style) -> Block {
    let title = Block::Text(Text::styled(title, STRONG));
    let body = [vec![title, empty_line()], parts].concat();
    bordered_section(name, Block::Group(body), "", border)
}

/// Return an empty line, to stand between two parts.
pub fn empty_line() -> Block {
    Block::Text(Text::default())
}

/// Return a table. Columns whose heading is in `names` hold names, which stay whole: a
/// name that is cut cannot be typed back.
pub fn table(headings: &[&str], names: &[&str], rows: Vec<Vec<Text>>) -> Table {
    let mut columns = Vec::new();
    for (index, heading) in headings.iter().enumerate() {
        columns.push(Column {
            heading: heading.to_string(),
            style: if index == 0 { STRONG } else { Style::default() },
            is_name: index == 0 || names.contains(heading),
            alignment: Alignment::Left,
        });
    }
    let rows = rows.into_iter().map(|row| row.into_iter().map(Block::Text).collect());
    Table {
        columns,
        rows: rows.collect(),
        heading_style: Some(QUIET),
        rule_style: None,
    }
}

/// Return names with their values, one under the other.
pub fn facts(rows: Vec<(&str, Block)>) -> Block {
    let alignment = Alignment::Left;
    let column =
        |style, is_name| Column { heading: String::new(), style, is_name, alignment };
    let rows = rows
        .into_iter()
        .map(|(name, value)| vec![Block::Text(Text::plain(name)), value]);
    Block::Table(Table {
        columns: vec![column(QUIET, true), column(Style::default(), false)],
        rows: rows.collect(),
        heading_style: None,
        rule_style: None,
    })
}

/// Return what stands in a section without entries.
pub fn empty_placeholder() -> Block {
    Block::Text(Text::styled("nothing", QUIET))
}

/// Return the line about one thing that a command changed.
pub fn changed(name: &str, state: &str, title: &str) -> Text {
    let title = if title.is_empty() { "".to_string() } else { format!("  {title}") };
    Text::styled("✓ ", GOOD)
        .and(Text::styled(name, STRONG))
        .and(Text::plain("  "))
        .and(Text::styled(state, ACTIVE))
        .and(Text::plain(title))
}

/// Return the line that says what a command did.
pub fn success(text: &str) -> Text {
    Text::styled(format!("✓ {text}"), GOOD)
}

/// Return a sentence that stands where there is nothing to show.
pub fn quiet(text: &str) -> Text {
    Text::styled(text, QUIET)
}

/// Say that something was refused or failed.
pub fn refused(text: &str) -> Text {
    Text::styled(format!("✗ {text}"), WRONG)
}

/// Say that a message was delivered.
pub fn delivered(text: &str) -> Text {
    Text::styled(format!("☞ {text}"), ACTIVE)
}

/// Say what the person should look at.
pub fn warning(text: &str) -> Text {
    Text::styled(format!("! {text}"), WAITS)
}

/// Say something of less interest.
pub fn note(text: &str) -> Text {
    Text::styled(format!("· {text}"), QUIET)
}
