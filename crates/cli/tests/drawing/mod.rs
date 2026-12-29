//! Draws the lines of a terminal, with their colours, as a picture for a page.

use std::fmt::Write;

/// How wide the terminal is.
pub const COLUMNS: usize = 90;

/// The size of one character, and the space around all of them.
const WIDTH: f64 = 8.6;
const HEIGHT: f64 = 19.0;
const MARGIN: f64 = 18.0;

/// The colours of a terminal, by the number that the program prints for them.
const COLOURS: [(&str, &str); 7] = [
    ("", "#d4d8e0"),
    ("31", "#f47067"),
    ("32", "#6bc46d"),
    ("33", "#e5b93c"),
    ("36", "#56c5d6"),
    ("90", "#768390"),
    ("1", "#ffffff"),
];

/// Return the picture of a terminal with that many lines. `drawn` is what stands in it,
/// and `styles` moves it.
pub fn picture(title: &str, count: usize, styles: &str, drawn: &str) -> String {
    let as_float = |number: usize| f64::from(u32::try_from(number).unwrap());
    let width = MARGIN * 2.0 + WIDTH * as_float(COLUMNS);
    let height = MARGIN * 2.0 + HEIGHT * as_float(count);
    // A page makes a picture smaller where it is too wide, and never larger.
    let (shown_width, shown_height) = (width * 1.5, height * 1.5);
    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {width:.0} {height:.0}" width="{shown_width:.0}" height="{shown_height:.0}" font-family="ui-monospace,SFMono-Regular,Menlo,Consolas,'DejaVu Sans Mono',monospace" font-size="14">
<title>{title}</title>
{styles}<rect width="100%" height="100%" rx="10" fill="#1c2128"/>
{drawn}</svg>
"##
    )
}

/// Return the parts of a line that have one colour, with the column where each begins.
fn coloured_parts(line: &str) -> Vec<(usize, String, String)> {
    let mut parts = Vec::new();
    let (mut column, mut colour) = (0, String::new());
    for (index, part) in line.split("\u{1b}[").enumerate() {
        let mut text = part;
        if index > 0 {
            let (code, rest) = part.split_once('m').unwrap();
            // Each code begins with a 0, which ends the one before.
            colour = code.trim_start_matches(['0', ';']).to_string();
            text = rest;
        }
        if !text.is_empty() {
            parts.push((column, colour.clone(), text.to_string()));
            column += text.chars().count();
        }
    }
    parts
}

/// Return the strokes of a character that belongs to a frame or a tree, from the upper
/// left corner of its place.
fn strokes(character: char) -> Option<String> {
    let (width, height, x, y) = (WIDTH, HEIGHT, WIDTH / 2.0, HEIGHT / 2.0);
    Some(match character {
        '─' => format!("m0 {y}h{width}"),
        '│' => format!("m{x} 0v{height}"),
        '├' => format!("m{x} 0v{height}m0 -{y}h{x}"),
        '└' => format!("m{x} 0v{y}h{x}"),
        '╭' => format!("m{x} {height}v-{}q0 -4 4 -4h{:.1}", y - 4.0, x - 4.0),
        '╮' => format!("m0 {y}h{:.1}q4 0 4 4v{}", x - 4.0, y - 4.0),
        '╰' => format!("m{x} 0v{}q0 4 4 4h{:.1}", y - 4.0, x - 4.0),
        '╯' => format!("m{x} 0v{}q0 4 -4 4h-{:.1}", y - 4.0, x - 4.0),
        _ => return None,
    })
}

fn escaped(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

/// Draw one line. Each word has its own place, so the columns stand under each other in
/// every font.
pub fn draw_line(line: &str, row: usize) -> String {
    let top = MARGIN + HEIGHT * f64::from(u32::try_from(row).unwrap());
    let place_of =
        |column: usize| MARGIN + WIDTH * f64::from(u32::try_from(column).unwrap());
    let mut drawn = String::new();
    for (start, colour, text) in coloured_parts(line) {
        let is_bold = colour == "1" || colour.starts_with("1;");
        let weight = if is_bold { r#" font-weight="bold""# } else { "" };
        let name = colour.strip_prefix("1;").unwrap_or(&colour);
        let known = COLOURS.iter().find(|(code, _)| *code == name);
        let value =
            known.unwrap_or_else(|| panic!("the colour {colour} of {line:?}")).1;
        let characters: Vec<char> = text.chars().collect();
        let mut path = String::new();
        let mut words = String::new();
        let mut index = 0;
        while index < characters.len() {
            let x = place_of(start + index);
            if let Some(stroke) = strokes(characters[index]) {
                write!(path, "M{x:.1} {top}{stroke}").unwrap();
                index += 1;
                continue;
            }
            let is_word =
                |character: &char| *character != ' ' && strokes(*character).is_none();
            let length = characters[index..]
                .iter()
                .take_while(|character| is_word(character))
                .count();
            if length > 0 {
                let word: String = characters[index..index + length].iter().collect();
                let (y, word) = (top + 14.0, escaped(&word));
                write!(words, r#"<tspan x="{x:.1}" y="{y}">{word}</tspan>"#).unwrap();
            }
            index += length.max(1);
        }
        if !path.is_empty() {
            writeln!(drawn, r#"<path d="{path}" fill="none" stroke="{value}"/>"#)
                .unwrap();
        }
        if !words.is_empty() {
            writeln!(drawn, r#"<text fill="{value}"{weight}>{words}</text>"#).unwrap();
        }
    }
    drawn
}
