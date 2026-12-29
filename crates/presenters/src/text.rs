//! Text with colours, and how it is broken into lines that fit. A character can be two
//! columns wide, so widths are counted in columns.

use unicode_width::UnicodeWidthChar;

/// A colour of the terminal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Colour {
    Red,
    Green,
    Yellow,
    Cyan,
    Grey,
}

/// How a character is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Style {
    /// `None` is the colour the terminal has for text.
    pub colour: Option<Colour>,
    pub is_bold: bool,
}

impl Style {
    /// Return this style, and where it says nothing, what `fallback` says.
    pub fn with_fallback(self, fallback: Style) -> Style {
        Style {
            colour: self.colour.or(fallback.colour),
            is_bold: self.is_bold || fallback.is_bold,
        }
    }

    /// Return the sequence that switches a terminal to this style.
    fn code(self) -> String {
        let colour = match self.colour {
            None => "",
            Some(Colour::Red) => ";31",
            Some(Colour::Green) => ";32",
            Some(Colour::Yellow) => ";33",
            Some(Colour::Cyan) => ";36",
            Some(Colour::Grey) => ";90",
        };
        let bold = if self.is_bold { ";1" } else { "" };
        format!("\u{1b}[0{bold}{colour}m")
    }
}

/// Signs in a row, each with its own style.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Text {
    characters: Vec<(char, Style)>,
}

impl Text {
    /// Return a text without a style.
    pub fn plain(text: impl AsRef<str>) -> Text {
        Text::styled(text, Style::default())
    }

    /// Return a text in one style. A tab becomes spaces, and what would steer the
    /// terminal becomes a visible character.
    pub fn styled(text: impl AsRef<str>, style: Style) -> Text {
        let text = text.as_ref().replace("\r\n", "\n").replace('\t', "    ");
        let visible = |character: char| {
            let is_shown = character == '\n' || !character.is_control();
            if is_shown { character } else { char::REPLACEMENT_CHARACTER }
        };
        Text {
            characters: text
                .chars()
                .map(|character| (visible(character), style))
                .collect(),
        }
    }

    /// Return this text with another one after it.
    pub fn and(mut self, next: Text) -> Text {
        self.characters.extend(next.characters);
        self
    }

    /// Return whether there is nothing to read.
    pub fn is_empty(&self) -> bool {
        self.characters.is_empty()
    }

    /// Return the text without its styles.
    pub fn as_plain(&self) -> String {
        self.characters.iter().map(|(character, _)| character).collect()
    }

    /// Return the text with this style wherever its own says nothing.
    pub fn with_fallback(mut self, fallback: Style) -> Text {
        for (_, style) in &mut self.characters {
            *style = style.with_fallback(fallback);
        }
        self
    }

    /// Return how many columns the widest line takes.
    pub fn width(&self) -> usize {
        self.lines().iter().map(|line| width_of(&line.characters)).max().unwrap_or(0)
    }

    /// Return the text with spaces after it, up to `width` columns.
    pub fn padded(self, width: usize) -> Text {
        let missing = width.saturating_sub(width_of(&self.characters));
        self.and(Text::plain(" ".repeat(missing)))
    }

    /// Return the text cut to `width` columns, with a character that it was cut.
    pub fn cut(mut self, width: usize) -> Text {
        if width_of(&self.characters) <= width {
            return self;
        }
        while width_of(&self.characters) + 1 > width && self.characters.pop().is_some()
        {
        }
        self.and(Text::plain("…"))
    }

    /// Return the lines that the text was written in.
    pub fn lines(&self) -> Vec<Text> {
        let lines = self.characters.split(|(character, _)| *character == '\n');
        lines.map(|characters| Text { characters: characters.to_vec() }).collect()
    }

    /// Return lines of at most `width` columns, broken between words. Only a word that
    /// is wider than a line is broken itself.
    pub fn wrapped(&self, width: usize) -> Vec<Text> {
        let mut wrapped = Vec::new();
        for line in self.lines() {
            wrap_line(&line.characters, width.max(1), &mut wrapped);
        }
        wrapped
    }

    /// Return the text as it is written to the terminal.
    pub fn render(&self, has_colours: bool) -> String {
        if !has_colours {
            return self.as_plain();
        }
        let mut out = String::new();
        let mut current = Style::default();
        for (character, style) in &self.characters {
            if *style != current {
                out.push_str(&style.code());
                current = *style;
            }
            out.push(*character);
        }
        if current != Style::default() {
            out.push_str(&Style::default().code());
        }
        out
    }
}

fn width_of(characters: &[(char, Style)]) -> usize {
    characters.iter().map(|(character, _)| character.width().unwrap_or(0)).sum()
}

/// Break one line and add what comes of it to `lines`.
fn wrap_line(characters: &[(char, Style)], width: usize, lines: &mut Vec<Text>) {
    let is_space = |index: usize| characters[index].0.is_whitespace();
    let mut push = |from: usize, to: usize| {
        lines.push(Text {
            characters: without_overhang(&characters[from..to], width).to_vec(),
        });
    };
    let mut line_start = 0;
    let mut index = 0;
    while index < characters.len() {
        // A word: the spaces before the first one, its characters, the spaces after it.
        let word_start = index;
        while index < characters.len() && is_space(index) {
            index += 1;
        }
        while index < characters.len() && !is_space(index) {
            index += 1;
        }
        let word_end = index;
        while index < characters.len() && is_space(index) {
            index += 1;
        }
        if width_of(&characters[line_start..word_end]) <= width {
            continue;
        }
        if word_start > line_start {
            push(line_start, word_start);
            line_start = word_start;
        }
        while width_of(&characters[line_start..word_end]) > width {
            let mut cut = line_start + 1;
            while cut < word_end && width_of(&characters[line_start..=cut]) <= width {
                cut += 1;
            }
            push(line_start, cut);
            line_start = cut;
        }
    }
    // An empty line stays one.
    if line_start < characters.len() || characters.is_empty() {
        push(line_start, characters.len());
    }
}

/// Return a line without the spaces at its end that do not fit.
fn without_overhang(
    mut characters: &[(char, Style)],
    width: usize,
) -> &[(char, Style)] {
    while width_of(characters) > width
        && let Some(((character, _), rest)) = characters.split_last()
        && character.is_whitespace()
    {
        characters = rest;
    }
    characters
}
