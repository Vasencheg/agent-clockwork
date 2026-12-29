//! A text that a person or an agent wrote in Markdown, as it looks when read.
//!
//! Paragraphs, headings, lists, tables, quotes, code and bold words are drawn. All else
//! is shown as it was typed, so that nothing is lost: it can hold `__init__.py`, `<id>`
//! or an address.

use crate::block::Block;
use crate::table::{Alignment, Column, Table};
use crate::text::{Style, Text};
use crate::theme::{ACTIVE, QUIET, STRONG};

/// The width that a column of a table needs to be read.
const MIN_COLUMN_WIDTH: usize = 8;

/// How far to the right a line begins that is code.
const CODE_INDENT: usize = 4;

/// The lines around code that was typed as such.
const FENCES: [&str; 2] = ["```", "~~~"];

/// A part of the text.
enum Part {
    Paragraph(Vec<String>),
    Heading(String),
    List(Vec<Item>),
    Code(Vec<String>),
    /// A table, and how it was typed.
    Table(Table, Vec<String>),
    Quote(Vec<Part>),
    /// A line from one side to the other.
    Rule,
}

/// An item of a list, with all that belongs to it.
struct Item {
    /// What stands in front of it: ` • ` or ` 3 `.
    mark: String,
    /// The character it was typed with. Another character begins another list.
    character: char,
    parts: Vec<Part>,
}

/// Return the lines of the text at that width.
pub fn render(text: &str, width: usize) -> Vec<Text> {
    let mut lines = Vec::new();
    for (index, part) in
        read_parts(&text.trim().lines().collect::<Vec<_>>()).iter().enumerate()
    {
        if index > 0 {
            lines.push(Text::default());
        }
        render_part(part, width, &mut lines);
    }
    lines
}

fn render_part(part: &Part, width: usize, lines: &mut Vec<Text>) {
    match part {
        Part::Paragraph(paragraph) => {
            lines.extend(read_marks(&paragraph.join("\n")).wrapped(width));
        }
        Part::Heading(heading) => {
            lines.extend(read_marks(heading).with_fallback(STRONG).wrapped(width));
        }
        Part::List(items) => {
            let marks = items.iter().map(|item| item.mark.chars().count());
            let mark_width = marks.max().unwrap_or(0);
            for item in items {
                let inner = width.saturating_sub(mark_width);
                for (number, line) in
                    render_parts(&item.parts, inner).into_iter().enumerate()
                {
                    let mark = if number == 0 { item.mark.as_str() } else { "" };
                    let mark = Text::styled(format!("{mark:>mark_width$}"), QUIET);
                    lines.push(mark.and(line));
                }
            }
        }
        Part::Code(code) => render_code(code, width, lines),
        Part::Table(table, typed) => {
            if width < table.columns.len() * MIN_COLUMN_WIDTH {
                lines.extend(Text::plain(typed.join("\n")).wrapped(width));
                return;
            }
            lines.push(Text::default());
            for line in table.render(width.saturating_sub(2)) {
                lines.push(Text::plain(" ").and(line));
            }
            lines.push(Text::default());
        }
        Part::Quote(parts) => {
            for line in render_parts(parts, width.saturating_sub(2)) {
                lines.push(Text::styled("▌ ", QUIET).and(line.with_fallback(QUIET)));
            }
        }
        Part::Rule => lines.push(Text::styled("-".repeat(width), QUIET)),
    }
}

/// Return the lines of what is in a list or a quote, where no empty lines are added.
fn render_parts(parts: &[Part], width: usize) -> Vec<Text> {
    let mut lines = Vec::new();
    for part in parts {
        render_part(part, width, &mut lines);
    }
    lines
}

/// Draw code with an empty column on each side.
fn render_code(code: &[String], width: usize, lines: &mut Vec<Text>) {
    lines.push(Text::default());
    let code = Text::styled(code.join("\n"), ACTIVE);
    for line in code.wrapped(width.saturating_sub(2)) {
        lines.push(Text::plain(" ").and(line));
    }
    lines.push(Text::default());
}

/// Split a text into its parts.
fn read_parts(lines: &[&str]) -> Vec<Part> {
    let mut parts: Vec<Part> = Vec::new();
    let mut is_open = false; // Whether the next line can go on with a paragraph.
    let mut index = 0;
    while let Some(line) = lines.get(index) {
        let rest = &lines[index..];
        let typed = line.trim();
        let was_open = std::mem::take(&mut is_open);
        let (part, count) = if typed.is_empty() {
            index += 1;
            continue;
        } else if indent_of(line) >= CODE_INDENT && !was_open {
            read_indented_code(rest)
        } else if indent_of(line) >= CODE_INDENT {
            (None, 1)
        } else if let Some(fence) = fence_of(typed) {
            read_fenced_code(rest, fence)
        } else if let Some(columns) =
            rest.get(1).and_then(|line| columns_of(typed, line))
        {
            let count = rest.iter().take_while(|line| !line.trim().is_empty()).count();
            let rows = rest[..count].iter().map(|line| line.trim().to_string());
            (Some(read_table(columns, rows.collect())), count)
        } else if is_rule(typed) {
            (Some(Part::Rule), 1)
        } else if typed.starts_with('>') {
            read_quote(rest)
        } else if let Some(heading) = read_heading(typed) {
            (Some(Part::Heading(heading.to_string())), 1)
        } else if let Some(mark) =
            Mark::read(line).filter(|mark| !was_open || mark.is_first())
        {
            let (item, count) = read_item(rest, mark);
            match parts.last_mut() {
                Some(Part::List(items)) if has_sign(items, item.character) => {
                    items.push(item);
                    (None, count)
                }
                _ => (Some(Part::List(vec![item])), count),
            }
        } else {
            (None, 0)
        };
        index += count.max(1);
        match (part, parts.last_mut()) {
            (Some(part), _) => parts.push(part),
            (None, Some(Part::Paragraph(paragraph))) if was_open => {
                paragraph.push(typed.to_string());
                is_open = true;
            }
            (None, _) if count == 0 => {
                parts.push(Part::Paragraph(vec![typed.to_string()]));
                is_open = true;
            }
            (None, _) => {}
        }
    }
    parts
}

fn has_sign(items: &[Item], character: char) -> bool {
    items.last().is_some_and(|item| item.character == character)
}

/// Return whether a line begins a part of its own, even right beneath a paragraph.
fn begins_part(line: &str) -> bool {
    let typed = line.trim();
    fence_of(typed).is_some()
        || is_rule(typed)
        || typed.starts_with('>')
        || read_heading(typed).is_some()
        || Mark::read(line).is_some()
}

fn indent_of(line: &str) -> usize {
    line.len() - line.trim_start_matches(' ').len()
}

/// Return a line without up to `count` spaces in front.
fn without_indent(line: &str, count: usize) -> &str {
    &line[indent_of(line).min(count)..]
}

fn fence_of(line: &str) -> Option<&'static str> {
    FENCES.into_iter().find(|fence| line.starts_with(fence))
}

/// Read code between two fences. Return it, and how many lines it takes.
fn read_fenced_code(lines: &[&str], fence: &str) -> (Option<Part>, usize) {
    let indent = indent_of(lines[0]);
    let code = lines[1..].iter().take_while(|line| line.trim() != fence);
    let code: Vec<String> =
        code.map(|line| without_indent(line, indent).to_string()).collect();
    let count = code.len() + 2;
    (Some(Part::Code(code)), count)
}

/// Read code that was typed further to the right.
fn read_indented_code(lines: &[&str]) -> (Option<Part>, usize) {
    let is_code =
        |line: &&&str| line.trim().is_empty() || indent_of(line) >= CODE_INDENT;
    let mut code: Vec<&str> = lines.iter().take_while(is_code).copied().collect();
    while code.last().is_some_and(|line| line.trim().is_empty()) {
        code.pop();
    }
    let code: Vec<String> =
        code.iter().map(|line| without_indent(line, CODE_INDENT).to_string()).collect();
    let count = code.len();
    (Some(Part::Code(code)), count)
}

/// Read the lines behind `>`, and those that go on with their last paragraph.
fn read_quote(lines: &[&str]) -> (Option<Part>, usize) {
    let mut quoted: Vec<&str> = Vec::new();
    for line in lines {
        match line.trim_start().strip_prefix('>') {
            Some(text) => quoted.push(text.strip_prefix(' ').unwrap_or(text)),
            None if continues_paragraph(quoted.last(), line) => {
                quoted.push(line.trim())
            }
            None => break,
        }
    }
    let count = quoted.len();
    (Some(Part::Quote(read_parts(&quoted))), count)
}

/// Return whether a line without the mark of a quote or a list still belongs to the
/// paragraph before it.
fn continues_paragraph(before: Option<&&str>, line: &str) -> bool {
    let is_text = |line: &str| !line.trim().is_empty() && !is_rule(line.trim());
    before.is_some_and(|before| is_text(before)) && is_text(line) && !begins_part(line)
}

/// What an item of a list begins with: `- `, `* `, `+ `, `3. ` or `3) `.
struct Mark {
    shown: String,
    character: char,
    /// Where the text of the item begins.
    text_at: usize,
}

impl Mark {
    fn read(line: &str) -> Option<Mark> {
        let indent = indent_of(line);
        let typed = &line[indent..];
        let (mark, text) = typed.split_once(' ').unwrap_or((typed, ""));
        let character = mark.chars().last()?;
        let shown = match mark {
            "-" | "*" | "+" => " • ".to_string(),
            _ => {
                let number: u32 = mark.strip_suffix(['.', ')'])?.parse().ok()?;
                format!(" {number} ")
            }
        };
        let is_shown = indent < CODE_INDENT && !text.trim().is_empty();
        let gap = 1 + indent_of(text);
        let gap = if gap > CODE_INDENT { 1 } else { gap };
        is_shown.then_some(Mark {
            shown,
            character,
            text_at: indent + mark.len() + gap,
        })
    }

    /// Return whether it can begin a list right beneath a paragraph. There, another
    /// number than 1 is a number at the start of a line.
    fn is_first(&self) -> bool {
        self.shown == " • " || self.shown == " 1 "
    }
}

/// Read one item with all that belongs to it: what stands beneath its text.
fn read_item(lines: &[&str], mark: Mark) -> (Item, usize) {
    let mut inside = vec![&lines[0][mark.text_at..]];
    for line in &lines[1..] {
        if line.trim().is_empty() {
            inside.push("");
        } else if indent_of(line) >= mark.text_at {
            inside.push(&line[mark.text_at..]);
        } else if continues_paragraph(inside.last(), line) {
            inside.push(line.trim());
        } else {
            break;
        }
    }
    while inside.last().is_some_and(|line| line.is_empty()) {
        inside.pop();
    }
    let item = Item {
        mark: mark.shown,
        character: mark.character,
        parts: read_parts(&inside),
    };
    (item, inside.len())
}

/// Return whether a line is only `---`, `***` or `___`, or longer.
fn is_rule(line: &str) -> bool {
    let characters: String = line.split_whitespace().collect();
    let is_of = |mark: char| characters.chars().all(|character| character == mark);
    characters.len() >= 3 && ['-', '*', '_'].into_iter().any(is_of)
}

/// Return the columns if these two lines begin a table: the headings, and a line like
/// `|---|:-:|` with as many cells.
fn columns_of(headings: &str, rule: &str) -> Option<Vec<Column>> {
    let headings = cells_of(headings);
    let marks = cells_of(rule.trim());
    let is_mark = |cell: &&str| {
        let line = cell.trim_start_matches(':').trim_end_matches(':');
        !line.is_empty() && line.chars().all(|character| character == '-')
    };
    if !rule.contains('|')
        || headings.len() != marks.len()
        || !marks.iter().all(is_mark)
    {
        return None;
    }
    let column = |(heading, mark): (&&str, &&str)| Column {
        heading: read_marks(heading).as_plain(),
        style: Style::default(),
        is_name: false,
        alignment: match (mark.starts_with(':'), mark.ends_with(':')) {
            (true, true) => Alignment::Center,
            (false, true) => Alignment::Right,
            _ => Alignment::Left,
        },
    };
    Some(headings.iter().zip(&marks).map(column).collect())
}

/// Read a table. One with cells that have no column is shown as it was typed.
fn read_table(columns: Vec<Column>, typed: Vec<String>) -> Part {
    let mut rows = Vec::new();
    for line in &typed[2..] {
        let mut cells = cells_of(line);
        if cells.len() > columns.len() || line.contains("\\|") {
            return Part::Code(typed);
        }
        cells.resize(columns.len(), "");
        rows.push(
            cells.into_iter().map(|cell| Block::Text(read_marks(cell))).collect(),
        );
    }
    let (heading_style, rule_style) = (Some(STRONG), Some(QUIET));
    Part::Table(Table { columns, rows, heading_style, rule_style }, typed)
}

/// Return the cells of a line of a table.
fn cells_of(line: &str) -> Vec<&str> {
    let line = line.strip_prefix('|').unwrap_or(line);
    let line = line.strip_suffix('|').unwrap_or(line);
    line.split('|').map(str::trim).collect()
}

/// Return the text of a heading: one to six `#`, then a space.
fn read_heading(line: &str) -> Option<&str> {
    let text = line.trim_start_matches('#');
    let level = line.len() - text.len();
    if (1..=6).contains(&level) { text.strip_prefix(' ').map(str::trim) } else { None }
}

/// Return a text with its bold words and code drawn. A mark without its other half is
/// shown as it was typed.
fn read_marks(text: &str) -> Text {
    let mut drawn = Text::default();
    let mut rest = text;
    while let Some(index) = rest.find(['`', '*']) {
        let (before, marked) = rest.split_at(index);
        drawn = drawn.and(Text::plain(before));
        if let Some((code, after)) = between(marked, "`") {
            drawn = drawn.and(Text::styled(code.replace('\n', " "), ACTIVE));
            rest = after;
        } else if let Some((bold, after)) = between(marked, "**") {
            drawn = drawn.and(read_marks(bold).with_fallback(STRONG));
            rest = after;
        } else {
            let (mark, after) = marked.split_at(1);
            drawn = drawn.and(Text::plain(mark));
            rest = after;
        }
    }
    drawn.and(Text::styled(rest, Style::default()))
}

/// Return what stands between two marks at the start of `text`, and what follows.
fn between<'a>(text: &'a str, mark: &str) -> Option<(&'a str, &'a str)> {
    let (inside, after) = text.strip_prefix(mark)?.split_once(mark)?;
    let is_tight = !inside.is_empty() && (mark == "`" || inside.trim() == inside);
    if is_tight { Some((inside, after)) } else { None }
}
