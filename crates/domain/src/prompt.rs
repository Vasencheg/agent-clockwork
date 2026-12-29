//! Put the texts for agents together from templates.
//!
//! In a template `${NAME}` stands for a value and `${INCLUDE:name}` for another
//! template. A missing value or template is a failure: an agent that is told half of a
//! text cannot know what is missing.

use std::collections::BTreeMap;

use crate::failure::{Failure, Result, fail};

/// How deep templates may include each other. A deeper one includes itself.
const MAX_DEPTH: usize = 5;

/// The templates by name.
pub type Templates = BTreeMap<String, String>;

/// Return the text of a template with these values.
pub fn render(
    name: &str,
    templates: &Templates,
    values: &[(&str, &str)],
) -> Result<String> {
    // The values come last, so that nothing in them is taken for a mark.
    let text = with_includes(name, templates, 0)?;
    replace_marks(&text, |mark| {
        let is_name = mark
            .starts_with(|character: char| character.is_ascii_uppercase())
            && mark.chars().all(|character| {
                character.is_ascii_uppercase()
                    || character.is_ascii_digit()
                    || character == '_'
            });
        if !is_name {
            return Ok(None);
        }
        match values.iter().find(|(name, _)| *name == mark) {
            Some((_, value)) => Ok(Some(value.to_string())),
            None => {
                let mut known: Vec<&str> =
                    values.iter().map(|(name, _)| *name).collect();
                known.sort_unstable();
                fail(format!(
                    "a prompt uses {mark}, which has no value. There is: {}.",
                    known.join(", ")
                ))
            }
        }
    })
}

fn with_includes(name: &str, templates: &Templates, depth: usize) -> Result<String> {
    if depth > MAX_DEPTH {
        return fail(format!(
            "an include is nested {MAX_DEPTH} deep. Check whether a piece includes \
             itself."
        ));
    }
    let text = templates.get(name).ok_or_else(|| {
        let known: Vec<&str> = templates.keys().map(String::as_str).collect();
        Failure::new(format!(
            "there is no prompt template called {name}. There is: {}.",
            known.join(", ")
        ))
    })?;
    replace_marks(text, |mark| match mark.strip_prefix("INCLUDE:") {
        Some(name) => with_includes(name, templates, depth + 1).map(Some),
        None => Ok(None),
    })
}

/// Replace each `${...}` by what `value_of` returns. One without a value stays.
fn replace_marks(
    text: &str,
    value_of: impl Fn(&str) -> Result<Option<String>>,
) -> Result<String> {
    let mut replaced = String::new();
    let mut rest = text;
    while let Some((before, after)) = rest.split_once("${") {
        replaced.push_str(before);
        let value = match after.split_once('}') {
            Some((mark, behind)) => value_of(mark)?.map(|value| (value, behind)),
            None => None,
        };
        match value {
            Some((value, behind)) => {
                replaced.push_str(&value);
                rest = behind;
            }
            None => {
                replaced.push_str("${");
                rest = after;
            }
        }
    }
    replaced.push_str(rest);
    Ok(replaced)
}
