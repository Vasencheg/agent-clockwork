//! Check a delivered value against the type that its contract promises.
//!
//! A number has to be a number, a verdict `pass` or `fail`, and a file has to be there.
//! What the disk says is given by the caller.

use cwk_domain::contract::{ContractType, PathKind, Scalar};
use cwk_domain::failure::{Result, fail};
use cwk_domain::names::ContractName;
use serde_json::Value;

/// How much of a value that cannot be parsed is shown.
const MAX_SHOWN: usize = 60;

/// Return the single values in a text. A list is a JSON array or separated by commas.
pub fn items_of(value: &str, promised: ContractType) -> Vec<String> {
    let whole = vec![value.trim().to_string()];
    if !promised.is_list {
        return whole;
    }
    let is_json = promised.item == Scalar::Json;
    if is_json || value.trim_start().starts_with('[') {
        let Ok(Value::Array(entries)) = serde_json::from_str(value) else {
            return whole;
        };
        let as_item = |entry| match entry {
            Value::String(text) if !is_json => text,
            other => other.to_string(),
        };
        return entries.into_iter().map(as_item).collect();
    }
    let value = value.trim();
    let items = value.strip_suffix(',').unwrap_or(value).split(',');
    items.map(|item| item.trim().to_string()).collect()
}

/// Refuse a value that is not of the promised type. `paths` are those in the value that
/// exist.
pub fn check(
    name: &ContractName,
    value: &str,
    promised: ContractType,
    paths: &[(String, PathKind)],
) -> Result<()> {
    let is_array = value.trim_start().starts_with('[') && is_json(value);
    if promised.is_list && promised.item == Scalar::Json && !is_array {
        return fail(format!(
            "{name} is a list of json, so it has to be a JSON array."
        ));
    }
    for item in items_of(value, promised) {
        if !is_of_type(&item, promised.item, paths) {
            return fail(format!("{name} {}.", expectation(&item, promised.item)));
        }
    }
    Ok(())
}

fn is_of_type(value: &str, kind: Scalar, paths: &[(String, PathKind)]) -> bool {
    let is_a =
        |wanted| paths.iter().any(|(path, kind)| path == value && *kind == wanted);
    match kind {
        Scalar::Verdict => ["pass", "fail"].contains(&value),
        Scalar::File => is_a(PathKind::File),
        Scalar::Dir => is_a(PathKind::Folder),
        Scalar::Int => is_whole_number(value),
        Scalar::Bool => ["true", "false"].contains(&value.to_lowercase().as_str()),
        Scalar::Url => is_address(value),
        Scalar::Json => is_json(value),
        Scalar::String => !value.is_empty(),
    }
}

/// Return what a value has to be, and what was given.
fn expectation(value: &str, kind: Scalar) -> String {
    match kind {
        Scalar::Verdict => format!(
            "is a verdict, so it has to be `pass` or `fail`, not '{value}'. Put the \
             details in the report"
        ),
        Scalar::File => format!(
            "is a file, and no file is at '{value}'. Give the path from the folder you \
             work in"
        ),
        Scalar::Dir => format!(
            "is a directory, and no directory is at '{value}'. Give the path from the \
             folder you work in"
        ),
        Scalar::Int => format!("has to be a whole number, not '{value}'"),
        Scalar::Bool => format!("has to be `true` or `false`, not '{value}'"),
        Scalar::Url => format!(
            "has to be a whole address such as https://host/path, not '{value}'"
        ),
        Scalar::Json => {
            let start: String = value.chars().take(MAX_SHOWN).collect();
            format!("has to be JSON, and this cannot be parsed: '{start}'")
        }
        Scalar::String => "is empty".to_string(),
    }
}

/// Return whether it is a number such as `-3`, `1_000` or `0x1F`.
fn is_whole_number(value: &str) -> bool {
    let digits = value.strip_prefix(['+', '-']).unwrap_or(value).to_lowercase();
    let bases = [("0x", 16), ("0o", 8), ("0b", 2)];
    let based = bases.into_iter().find_map(|(prefix, base)| {
        let digits = digits.strip_prefix(prefix)?;
        Some((digits.strip_prefix('_').unwrap_or(digits), base))
    });
    let (digits, base) = based.unwrap_or((&digits, 10));
    // An underscore may stand between two digits only.
    digits.split('_').all(|group| {
        !group.is_empty() && group.chars().all(|digit| digit.is_digit(base))
    })
}

/// Return whether it is a whole address: a scheme, and a host or the path of a file.
fn is_address(value: &str) -> bool {
    if value.contains(char::is_whitespace) {
        return false;
    }
    let Some((scheme, rest)) = value.split_once(':') else {
        return false;
    };
    let is_scheme = scheme
        .starts_with(|character: char| character.is_ascii_alphabetic())
        && scheme.chars().all(|character| {
            character.is_ascii_alphanumeric() || "+-.".contains(character)
        });
    if !is_scheme {
        return false;
    }
    let is_end = |character| ['/', '?', '#'].contains(&character);
    let (host, after) = match rest.strip_prefix("//") {
        None => ("", rest),
        Some(rest) => rest.split_at(rest.find(is_end).unwrap_or(rest.len())),
    };
    if scheme.eq_ignore_ascii_case("file") {
        return !after.is_empty() && !after.starts_with(['?', '#']);
    }
    !host.is_empty() && host.contains('[') == host.contains(']')
}

fn is_json(value: &str) -> bool {
    serde_json::from_str::<Value>(value).is_ok()
}
