//! Reads a line for the shell and says which commands it runs.
//!
//! It does not run the line, so it sees what is written there, also for `eval`, `sh -c`
//! and a text that is fed to a shell. What a script does, or a value that is known only
//! when the line runs, is not seen: this reminds an agent of its limits and does not
//! lock it in. The line is taken apart in three steps. Texts that are fed to a command
//! are left out, then redirects and comments, and the rest is split into words.

use std::mem;

/// Characters between two commands.
const SEPARATORS: &str = ";&|()\n";

/// Words that stand before the command they run, and take no options with a value.
const PLAIN_PREFIXES: [&str; 14] = [
    "builtin", "command", "coproc", "do", "elif", "else", "if", "nohup", "setsid",
    "then", "until", "while", "{", "!",
];

/// Shells that run a line which they are given as a word after `-c`.
const SHELLS: [&str; 5] = ["bash", "dash", "ksh", "sh", "zsh"];

/// One command of a line: the program and what is typed after it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShellCommand {
    pub words: Vec<String>,
    /// It runs only if the command before it succeeded, in the same brackets.
    pub is_after_success: bool,
    /// What stands before the program: variables, and programs that only start it.
    pub prefixes: Vec<String>,
}

impl ShellCommand {
    /// Return the name of the program without its folder, or an empty text.
    pub fn program(&self) -> &str {
        let program = self.words.first().map_or("", String::as_str);
        program.rsplit('/').next().unwrap_or_default()
    }
}

/// Return the commands of a line. One whose output is put into another stands before
/// it.
pub fn commands(line: &str) -> Vec<ShellCommand> {
    let line = without_fed_texts(&line.replace("\\\n", " "));
    let mut commands = Vec::new();
    let mut words: Vec<String> = Vec::new();
    let (mut is_after_success, mut has_closed) = (false, false);
    let end = "\n".to_string();
    for word in split(&prepared(&line)).into_iter().chain([end]) {
        if word.is_empty() || !word.chars().all(is_separator) {
            words.push(word);
            continue;
        }
        commands.extend(words.iter().flat_map(|part| inserted_commands(part)));
        // What was done in brackets does not hold after them.
        has_closed = word.contains(')') || (words.is_empty() && has_closed);
        if !words.is_empty() {
            let prefixes = prefix_count(&words);
            let own = words.split_off(prefixes);
            let prefixes = mem::take(&mut words);
            let command = ShellCommand { words: own, is_after_success, prefixes };
            let nested = nested_line(&command).map(|line| self::commands(&line));
            commands.push(command);
            if let Some(nested) = nested {
                commands.extend(nested);
                // Another shell takes its folder with it when it ends.
                has_closed = true;
            }
        }
        is_after_success = word.trim() == "&&" && !has_closed;
    }
    commands
}

/// Return the line that a command gives to a shell, or `None` if it gives none.
fn nested_line(command: &ShellCommand) -> Option<String> {
    let program = command.program();
    if program == "eval" {
        let words = &command.words[1..];
        return Some(
            words.strip_prefix(&["--".to_string()]).unwrap_or(words).join(" "),
        );
    }
    let splits = |word: &String| matches!(word.as_str(), "-S" | "--split-string");
    if command.prefixes.iter().any(splits) && command.words.first()?.contains(' ') {
        // `env -S 'git push'` takes the text apart itself.
        return Some(command.words.join(" "));
    }
    let (takes_line, operand) = shell_operand(command)?;
    operand.filter(|_| takes_line).cloned()
}

/// Return whether a shell is told to run a line, and the first word after its options:
/// the line, or else a script. Return `None` for another program.
fn shell_operand(command: &ShellCommand) -> Option<(bool, Option<&String>)> {
    if !SHELLS.contains(&command.program()) {
        return None;
    }
    let mut takes_line = false;
    let mut words = command.words[1..].iter();
    while let Some(word) = words.next() {
        if matches!(word.as_str(), "--" | "-") {
            return Some((takes_line, words.next()));
        }
        if !word.starts_with(['-', '+']) {
            return Some((takes_line, Some(word)));
        }
        let is_long = word.starts_with("--");
        takes_line |= !is_long && word.starts_with('-') && word.contains('c');
        let has_value = matches!(word.as_str(), "--rcfile" | "--init-file")
            || (!is_long && word.ends_with(['o', 'O']));
        if has_value {
            words.next();
        }
    }
    Some((takes_line, None))
}

/// Return whether the last command of a line is a shell that reads its commands from
/// what it is fed.
fn feeds_shell(line: &str) -> bool {
    let commands = commands(line);
    let last = commands.last().and_then(shell_operand);
    last.is_some_and(|(takes_line, operand)| !takes_line && operand.is_none())
}

/// Return the names of the programs that a line runs, in order.
pub fn programs(line: &str) -> Vec<String> {
    let names = commands(line).into_iter().map(|command| command.program().to_string());
    names.filter(|name| !name.is_empty()).collect()
}

fn is_separator(character: char) -> bool {
    SEPARATORS.contains(character)
}

fn is_name_character(character: char) -> bool {
    character.is_alphanumeric() || character == '_'
}

fn is_blank(character: char) -> bool {
    matches!(character, ' ' | '\t')
}

/// Return the characters from `start` on for which `belongs` holds.
fn run_of(line: &[char], start: usize, belongs: impl Fn(char) -> bool) -> usize {
    line.iter().skip(start).take_while(|character| belongs(**character)).count()
}

/// Leave out the texts that are fed to a command, as after `<<END`: their lines are not
/// commands, unless the command is a shell.
fn without_fed_texts(line: &str) -> String {
    let line: Vec<char> = line.chars().collect();
    let mut rest = String::new();
    let mut index = 0;
    while index < line.len() {
        if let Some(fed) = fed_text(&line, index) {
            let is_for_shell = feeds_shell(&rest);
            rest.extend(fed.rest_of_line);
            if is_for_shell {
                rest.push('\n');
                rest.extend(fed.text);
            }
            index = fed.end;
            continue;
        }
        // What only looks like the beginning of such a text is taken over as it is.
        let end = if line[index..].starts_with(&['<', '<', '<']) {
            index + 3
        } else {
            plain_quote_end(&line, index).unwrap_or(index + 1)
        };
        rest.extend(&line[index..end]);
        index = end;
    }
    rest
}

/// Return the end of a quoted text, if one begins there and no command is inserted in
/// it: such a command can be fed a text too.
fn plain_quote_end(line: &[char], start: usize) -> Option<usize> {
    let end = quoted_end(line, start)?;
    let text = &line[start..end];
    let has_command =
        text.contains(&'`') || text.windows(2).any(|two| two == ['$', '(']);
    (line[start] == '\'' || !has_command).then_some(end)
}

/// A text that is fed to a command, as after `<<END`.
struct FedText<'a> {
    /// What the line of the command has after the name of the end.
    rest_of_line: &'a [char],
    text: &'a [char],
    /// Where the line ends that closes the text.
    end: usize,
}

/// Return the text that is fed to a command, if `<<END` stands there.
fn fed_text(line: &[char], start: usize) -> Option<FedText<'_>> {
    if line.get(start..start + 2)? != ['<', '<'] {
        return None;
    }
    let mut index = start + 2;
    index += usize::from(line.get(index) == Some(&'-'));
    index += run_of(line, index, is_blank);
    let quote =
        line.get(index).copied().filter(|character| matches!(character, '\'' | '"'));
    let is_escaped = line.get(index) == Some(&'\\');
    index += usize::from(quote.is_some() || is_escaped);
    let length = run_of(line, index, |character| match quote {
        Some(quote) => character != quote && character != '\n',
        None => !character.is_whitespace() && !";&|()<>'\"\\`".contains(character),
    });
    let name = &line[index..index + length];
    if name.is_empty()
        || (quote.is_some() && line.get(index + length) != quote.as_ref())
    {
        return None;
    }
    index += length + usize::from(quote.is_some());
    let first_end = index + run_of(line, index, |character| character != '\n');
    let mut line_start = first_end + 1;
    while line_start <= line.len() {
        let name_start = line_start + run_of(line, line_start, is_blank);
        let name_end = name_start + name.len();
        let end = name_end + run_of(line, name_end, is_blank);
        let is_end = line.get(name_start..name_end) == Some(name);
        if is_end && line.get(end).is_none_or(|character| *character == '\n') {
            return Some(FedText {
                rest_of_line: &line[index..first_end],
                text: line.get(first_end + 1..line_start).unwrap_or_default(),
                end,
            });
        }
        line_start += run_of(line, line_start, |character| character != '\n') + 1;
    }
    None
}

/// Return a line without redirects and comments, and with inserted commands in quotes,
/// so that each stays one word.
fn prepared(line: &str) -> String {
    let line: Vec<char> = line.chars().collect();
    let mut text = String::new();
    let mut index = 0;
    while index < line.len() {
        let character = line[index];
        if let Some(end) = redirect_end(&line, index) {
            // It ends a word.
            text.push(' ');
            index = end;
        } else if let Some(end) = closing(&line, index, '`') {
            text.push('"');
            text.extend(line[index..end].iter().filter(|character| **character != '"'));
            text.push('"');
            index = end;
        } else if let Some(end) = quoted_end(&line, index) {
            let piece: String = line[index..end].iter().collect();
            match character {
                '\'' => text.push_str(&without_insertions(&piece)),
                '$' => text.push_str(&without_insertions(&with_plain_quotes(&piece))),
                _ => text.push_str(&without_escaped_insertions(&piece)),
            }
            index = end;
        } else if character == '#' {
            text.push(' ');
            index += run_of(&line, index, |character| character != '\n');
        } else {
            text.push(character);
            index += 1;
            if !character.is_whitespace() && !is_separator(character) {
                // Within a word it begins no comment.
                let count = run_of(&line, index, |character| character == '#');
                text.extend(&line[index..index + count]);
                index += count;
            }
        }
    }
    text
}

/// Return a text in which the shell inserts nothing. The brackets of `$(…)` stay, so
/// that the command in them is still seen if another shell gets the text as its line.
fn without_insertions(text: &str) -> String {
    text.replace("$(", "(").replace('`', ";")
}

/// Return a text in double quotes without what looks like an inserted command but has a
/// backslash before it.
fn without_escaped_insertions(text: &str) -> String {
    let mut plain = String::new();
    let mut characters = text.chars();
    while let Some(character) = characters.next() {
        if character != '\\' {
            plain.push(character);
            continue;
        }
        match characters.next() {
            Some('$') => {}
            Some('`') => plain.push(';'),
            escaped => plain.extend(['\\'].into_iter().chain(escaped)),
        }
    }
    plain
}

/// Return a text such as `$'don\'t'` in double quotes.
fn with_plain_quotes(text: &str) -> String {
    let mut plain = "\"".to_string();
    let mut characters = text.strip_prefix("$'").unwrap_or(text).chars().peekable();
    while let Some(character) = characters.next() {
        let is_end = characters.peek().is_none();
        match if character == '\\' { characters.next() } else { Some(character) } {
            _ if is_end => plain.push('"'),
            Some('n') if character == '\\' => plain.push('\n'),
            Some(inside @ ('"' | '\\')) => plain.extend(['\\', inside]),
            inside => plain.extend(inside),
        }
    }
    plain
}

/// Return the end of a text that begins and ends with `quote`, if it begins there.
fn closing(line: &[char], start: usize, quote: char) -> Option<usize> {
    if line.get(start) != Some(&quote) {
        return None;
    }
    let length = line[start + 1..].iter().position(|character| *character == quote)?;
    Some(start + length + 2)
}

/// Return the end of a quoted text or an escaped character, if one begins there.
fn quoted_end(line: &[char], start: usize) -> Option<usize> {
    match line.get(start)? {
        '\\' => (start + 1 < line.len()).then_some(start + 2),
        '\'' => closing(line, start, '\''),
        '"' => end_after_escapes(line, start + 1, '"'),
        '$' if line.get(start + 1) == Some(&'\'') => {
            end_after_escapes(line, start + 2, '\'')
        }
        _ => None,
    }
}

/// Return the end of a text that `quote` closes, unless a backslash is before it.
fn end_after_escapes(line: &[char], start: usize, quote: char) -> Option<usize> {
    let mut index = start;
    while *line.get(index)? != quote {
        index += if line[index] == '\\' { 2 } else { 1 };
    }
    Some(index + 1)
}

/// Return the end of a redirect with its file, as `2> file`, if one begins there.
fn redirect_end(line: &[char], start: usize) -> Option<usize> {
    let mut index = start;
    if line[start] == '&' {
        index += 1;
    } else {
        let digits = run_of(line, start, |character| character.is_numeric());
        let before = start.checked_sub(1).map(|before| line[before]);
        if digits > 0
            && before.is_some_and(|character| {
                !character.is_whitespace() && !";&|()".contains(character)
            })
        {
            return None;
        }
        index += digits;
    }
    let operator: String = line.iter().skip(index).take(3).collect();
    let operators = ["<<<", ">>", ">|", "<&", ">&", "<>", "<", ">"];
    index += operators.into_iter().find(|known| operator.starts_with(known))?.len();
    index += run_of(line, index, is_blank);
    let file = index;
    while let Some(character) = line.get(index) {
        if let Some(end) = quoted_end(line, index) {
            index = end;
        } else if character.is_whitespace() || ";&|()<>'\"\\".contains(*character) {
            break;
        } else {
            index += 1;
        }
    }
    (index > file).then_some(index)
}

/// Split a line into words and separators, without the quotes.
fn split(line: &str) -> Vec<String> {
    words_and_separators(line).unwrap_or_else(|| {
        // A quote that never closes is for the shell to refuse.
        let mut words: Vec<String> = Vec::new();
        let mut last = None;
        for character in line.chars() {
            let kind = (!character.is_whitespace() || character == '\n')
                .then(|| is_separator(character));
            match words.last_mut() {
                Some(word) if kind.is_some() && kind == last => word.push(character),
                _ if kind.is_some() => words.push(character.to_string()),
                _ => {}
            }
            last = kind;
        }
        words
    })
}

/// Do the same as the shell, or return `None` if a quote does not close.
fn words_and_separators(line: &str) -> Option<Vec<String>> {
    let mut words = Vec::new();
    // `None` between two words. A quoted word can be empty.
    let mut word: Option<String> = None;
    let mut is_separating = false;
    let mut rest = line.chars();
    while let Some(character) = rest.next() {
        let separates = is_separator(character);
        if matches!(character, ' ' | '\t' | '\r') || separates != is_separating {
            words.extend(word.take());
        }
        is_separating = separates;
        match character {
            ' ' | '\t' | '\r' => {}
            '\\' => word.get_or_insert_default().push(rest.next()?),
            '\'' | '"' => {
                let word = word.get_or_insert_default();
                loop {
                    match rest.next()? {
                        end if end == character => break,
                        '\\' if character == '"' => {
                            let escaped = rest.next()?;
                            if !matches!(escaped, '\\' | '"') {
                                word.push('\\');
                            }
                            word.push(escaped);
                        }
                        inside => word.push(inside),
                    }
                }
            }
            _ => word.get_or_insert_default().push(character),
        }
    }
    words.extend(word);
    Some(words)
}

/// Return the commands whose output becomes a part of a word: `$(…)` or in backquotes.
fn inserted_commands(word: &str) -> Vec<ShellCommand> {
    let mut inner = Vec::new();
    let mut rest = word;
    while let Some(index) = rest.find(['$', '`']) {
        let from = &rest[index..];
        let inside = match from.strip_prefix("$(") {
            Some(inside) => inside.rfind(')').map(|end| (&inside[..end], end + 3)),
            None => from
                .strip_prefix('`')
                .and_then(|inside| Some((inside, inside.find('`')?)))
                .map(|(inside, end)| (&inside[..end], end + 2)),
        };
        let (inside, length) = inside.unwrap_or(("", 1));
        inner.extend(commands(inside));
        rest = &from[length..];
    }
    inner
}

/// Return how many words stand before the program: variables, and programs that only
/// start the next one.
fn prefix_count(words: &[String]) -> usize {
    let mut with_value: Option<&[&str]> = None;
    let mut index = 0;
    while let Some(word) = words.get(index) {
        if let Some(options) = options_of_prefix(word) {
            with_value = Some(options);
        } else if with_value.is_some_and(|options| options.contains(&word.as_str())) {
            index += 1;
        } else if !is_assignment(word)
            && !(with_value.is_some() && (word.starts_with('-') || is_duration(word)))
        {
            return index;
        }
        index += 1;
    }
    words.len()
}

/// Return the options whose value is the next word, if the word is a program that
/// starts another.
fn options_of_prefix(word: &str) -> Option<&'static [&'static str]> {
    match word {
        "env" => Some(&["-u", "--unset", "-C", "--chdir"]),
        "exec" => Some(&["-a"]),
        "stdbuf" => Some(&["-i", "-o", "-e", "--input", "--output", "--error"]),
        "nice" => Some(&["-n", "--adjustment"]),
        "sudo" => Some(&["-u", "--user", "-g", "--group", "-D", "--chdir"]),
        "time" => Some(&["-f", "--format", "-o", "--output"]),
        "timeout" => Some(&["-s", "--signal", "-k", "--kill-after"]),
        "xargs" => Some(&["-I", "-n", "-P", "-d", "-a", "-L", "-s"]),
        _ => PLAIN_PREFIXES.contains(&word).then_some(&[]),
    }
}

fn is_assignment(word: &str) -> bool {
    word.split_once('=').is_some_and(|(name, _)| {
        !name.is_empty() && name.chars().all(is_name_character)
    })
}

fn is_duration(word: &str) -> bool {
    let number = word.strip_suffix(['s', 'm', 'h', 'd']).unwrap_or(word);
    let is_part = |character: char| character.is_numeric() || character == '.';
    !number.is_empty() && number.chars().all(is_part)
}
