//! The whole screen of the terminal, as `cwk board --watch` uses it. What stood there
//! before comes back in the end.

use std::env;
use std::io::{self, Write};

use cwk_presenters::block::Block;
use cwk_presenters::page;
use terminal_size::terminal_size;

/// Show the other screen that a terminal has, without the cursor.
const OPEN: &str = "\x1b[?1049h\x1b[?25l";
const CLOSE: &str = "\x1b[?25h\x1b[?1049l";
const TO_START: &str = "\x1b[H";
const CLEAR_REST_OF_LINE: &str = "\x1b[K";
const CLEAR_BELOW: &str = "\x1b[J";

/// The size where the terminal does not say it.
const DEFAULT_SIZE: (usize, usize) = (80, 24);

/// The screen, until this is dropped.
pub struct Screen;

impl Screen {
    pub fn open() -> Screen {
        write(OPEN);
        Screen
    }

    /// Return how many columns and lines there are.
    pub fn size() -> (usize, usize) {
        terminal_size()
            .map_or(DEFAULT_SIZE, |(width, height)| (width.0.into(), height.0.into()))
    }

    /// Draw as much of a block as fits. The old lines are written over, because a
    /// screen that is emptied first flickers.
    pub fn draw(&self, block: &Block, (width, height): (usize, usize)) {
        let has_colours = env::var_os("NO_COLOR").is_none();
        let lines = page::fitted(block, width, height);
        let lines: Vec<String> = lines
            .iter()
            .map(|line| format!("{}{CLEAR_REST_OF_LINE}", line.render(has_colours)))
            .collect();
        write(&format!("{TO_START}{}{CLEAR_BELOW}", lines.join("\r\n")));
    }
}

impl Drop for Screen {
    fn drop(&mut self) {
        write(CLOSE);
    }
}

fn write(text: &str) {
    let mut out = io::stdout();
    // A terminal that is gone shows nothing any more.
    let _ = out.write_all(text.as_bytes()).and_then(|()| out.flush());
}
