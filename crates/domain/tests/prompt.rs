//! How a text for an agent is put together from templates.

#![allow(clippy::unwrap_used)] // A test may end at a value it did not expect.

use cwk_domain::prompt::{Templates, render};

fn templates(texts: &[(&str, &str)]) -> Templates {
    let texts = texts.iter();
    texts.map(|(name, text)| (name.to_string(), text.to_string())).collect()
}

#[test]
fn a_mark_in_a_value_is_left_as_it_is() {
    let shipped = templates(&[("news", "${INCLUDE:line}!"), ("line", "New: ${TEXT}")]);
    let text = render("news", &shipped, &[("TEXT", "${TEXT} ${INCLUDE:line}")]);
    assert_eq!(text.unwrap(), "New: ${TEXT} ${INCLUDE:line}!");
}

#[test]
fn a_missing_value_is_named() {
    let refusal = render("news", &templates(&[("news", "${WAT}")]), &[("TASK", "a")]);
    assert_eq!(
        refusal.unwrap_err().because,
        "a prompt uses WAT, which has no value. There is: TASK."
    );
}

#[test]
fn a_template_that_includes_itself_is_refused() {
    let shipped = templates(&[("news", "${INCLUDE:news}")]);
    assert!(render("news", &shipped, &[]).is_err());
}

#[test]
fn what_is_no_mark_stays() {
    let shipped = templates(&[("news", "a ${b c} ${ ${lower}")]);
    assert_eq!(render("news", &shipped, &[]).unwrap(), "a ${b c} ${ ${lower}");
}
