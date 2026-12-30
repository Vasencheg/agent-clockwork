//! Where the answers go: results to one stream, refusals to the other. Commands for
//! agents print plain text and do not use it.

use std::env;
use std::io::{self, IsTerminal, Write};

use cwk_domain::failure::Failure;
use cwk_presenters::block::Block;
use cwk_presenters::refusal;
use cwk_presenters::text::Text;
use cwk_presenters::theme;

use crate::arguments;

/// The width of a line where nothing says how wide the terminal is.
const DEFAULT_WIDTH: usize = 80;

/// The terminal, or the file or program that the output goes to.
pub struct Console {
    width: usize,
}

impl Console {
    /// Find out how wide the lines can be: `COLUMNS` goes before what the terminal
    /// says.
    pub fn new() -> Console {
        let asked = env::var("COLUMNS").ok().and_then(|text| text.parse().ok());
        let seen = || terminal_size::terminal_size().map(|(width, _)| width.0.into());
        let width = asked.or_else(seen).filter(|width| *width > 0);
        Console { width: width.unwrap_or(DEFAULT_WIDTH) }
    }

    /// Return whether a person types here and reads what is printed.
    pub fn is_interactive(&self) -> bool {
        io::stdin().is_terminal() && io::stdout().is_terminal()
    }

    /// Return whether the answer goes to a terminal.
    pub fn is_terminal(&self) -> bool {
        io::stdout().is_terminal()
    }

    /// Print a part of the answer.
    pub fn print(&self, block: &Block) {
        self.write(block, io::stdout());
    }

    /// Print one line, broken where it does not fit.
    pub fn print_line(&self, line: Text) {
        self.print(&Block::Text(line));
    }

    /// Print lines under each other.
    pub fn print_lines(&self, lines: Vec<Text>) {
        for line in lines {
            self.print_line(line);
        }
    }

    /// Print a text as it is, so that it can go into a file.
    pub fn print_raw(&self, text: &str) {
        // The reader may have left, as `head` does. Then no one reads the fault.
        let _ = io::stdout().write_all(text.as_bytes());
    }

    /// Print why something was not done.
    pub fn refuse(&self, failure: &Failure) {
        let because = if arguments::is_terminal_of_agent() {
            refusal::for_agent(failure)
        } else {
            refusal::for_person(failure)
        };
        self.write(&Block::Text(theme::refused(&because)), io::stderr());
    }

    /// Print a line that is not a part of the answer.
    pub fn print_aside(&self, line: Text) {
        self.write(&Block::Text(line), io::stderr());
    }

    fn write(&self, block: &Block, mut stream: impl Write + IsTerminal) {
        let has_colours = stream.is_terminal() && env::var_os("NO_COLOR").is_none();
        for line in block.render(self.width) {
            // The reader may have left, as `head` does. Then no one reads the fault.
            let _ = writeln!(stream, "{}", line.render(has_colours));
        }
    }
}
