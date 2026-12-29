//! Files with a JSON header between `---` lines and text beneath it.
//!
//! Tasks and proposals are kept this way: fields for the engine above, prose for people
//! and agents below. No missing value is guessed: a damaged file is refused by name.

use cwk_domain::failure::{Failure, Result, fail};
use serde_json::{Map, Value};

const FENCE: &str = "---";

/// Return the header of a file and the text beneath it.
pub fn read(text: &str) -> Result<(Fields, String)> {
    let mut lines = text.lines();
    if lines.next().map(str::trim) != Some(FENCE) {
        return fail("a file like this starts with a header fence");
    }
    let lines: Vec<&str> = lines.collect();
    let Some(end) = lines.iter().position(|line| *line == FENCE) else {
        return fail("the header fence is never closed");
    };
    let header = Fields::from_json(&lines[..end].join("\n"), "the header")?;
    Ok((header, lines[end + 1..].join("\n").trim().to_string()))
}

/// Return the text of a file with this header and this text beneath it.
pub fn write(header: Map<String, Value>, prose: &str) -> String {
    format!("{FENCE}\n{}\n{FENCE}\n\n{}\n", indented(header), prose.trim())
}

/// Return fields as JSON with a line for each.
pub fn indented(fields: Map<String, Value>) -> String {
    format!("{:#}", Value::Object(fields))
}

/// Named values of a file. Each question for one names it when it is not as expected.
#[derive(Debug, Clone)]
pub struct Fields(Map<String, Value>);

impl Fields {
    /// Return the fields written as JSON. `label` says what they are.
    pub fn from_json(text: &str, label: &str) -> Result<Fields> {
        match serde_json::from_str(text) {
            Ok(value) => Fields::from_value(&value, label),
            Err(error) => fail(format!("{label} is not readable: {error}")),
        }
    }

    /// Return the fields in a value.
    pub fn from_value(value: &Value, label: &str) -> Result<Fields> {
        match value {
            Value::Object(fields) => Ok(Fields(fields.clone())),
            _ => fail(format!("{label} is a set of fields")),
        }
    }

    /// Return all names with their values.
    pub fn all(&self) -> impl Iterator<Item = (&str, &Value)> {
        self.0.iter().map(|(name, value)| (name.as_str(), value))
    }

    /// Return the value under `key`, or `None` if there is none.
    pub fn get(&self, key: &str) -> Option<&Value> {
        self.0.get(key)
    }

    /// Return the text under `key`.
    pub fn text(&self, key: &str) -> Result<&str> {
        match self.get(key) {
            Some(Value::String(text)) => Ok(text),
            _ => fail(format!("`{key}` has to be a text")),
        }
    }

    /// Return the text under `key`, or `None` if there is none.
    pub fn optional_text(&self, key: &str) -> Result<Option<&str>> {
        match self.get(key) {
            None | Some(Value::Null) => Ok(None),
            Some(_) => self.text(key).map(Some),
        }
    }

    /// Return the whole number under `key`, or 0 if there is none.
    pub fn count(&self, key: &str) -> Result<u64> {
        let Some(value) = self.get(key) else {
            return Ok(0);
        };
        value.as_u64().ok_or_else(|| {
            Failure::new(format!("`{key}` has to be a whole number, and not {value}."))
        })
    }

    /// Return whether `key` is set to true. Without the key it is not.
    pub fn flag(&self, key: &str) -> Result<bool> {
        match self.get(key) {
            None => Ok(false),
            Some(Value::Bool(flag)) => Ok(*flag),
            Some(value) => {
                fail(format!("`{key}` has to be true or false, and not {value}."))
            }
        }
    }

    /// Return the fields under `key`, or `None` if there are none.
    pub fn fields(&self, key: &str) -> Result<Option<Fields>> {
        match self.get(key) {
            None | Some(Value::Null) => Ok(None),
            Some(value) => Fields::from_value(value, key).map(Some),
        }
    }

    /// Return the list under `key`, or an empty one if there is none.
    pub fn list(&self, key: &str) -> Result<&[Value]> {
        match self.get(key) {
            None => Ok(&[]),
            Some(Value::Array(values)) => Ok(values),
            Some(_) => fail(format!("{key} is a list")),
        }
    }

    /// Return the list of fields under `key`. `label` says what each of them is.
    pub fn list_of_fields(&self, key: &str, label: &str) -> Result<Vec<Fields>> {
        self.list(key)?.iter().map(|value| Fields::from_value(value, label)).collect()
    }
}
