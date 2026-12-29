//! How texts, tables and Markdown are laid out at a width.

use cwk_presenters::block::Block;
use cwk_presenters::markdown;
use cwk_presenters::text::Text;
use cwk_presenters::theme;

fn plain(lines: Vec<Text>) -> Vec<String> {
    lines.iter().map(|line| line.as_plain().trim_end().to_string()).collect()
}

#[test]
fn a_line_breaks_between_words() {
    let lines = Text::plain("open the door").wrapped(8);
    assert_eq!(plain(lines), ["open the", "door"]);
}

#[test]
fn a_word_wider_than_the_line_is_broken_itself() {
    let lines = Text::plain("an unbreakable word").wrapped(6);
    assert_eq!(plain(lines), ["an", "unbrea", "kable", "word"]);
}

#[test]
fn a_wide_sign_takes_two_columns() {
    assert_eq!(Text::plain("板子").width(), 4);
    assert_eq!(plain(Text::plain("板子").wrapped(2)), ["板", "子"]);
}

#[test]
fn a_name_stays_whole_where_the_text_beside_it_gives_way() {
    let rows = vec![vec![Text::plain("peb-1234"), Text::plain("open the front door")]];
    let table = theme::table(&["task", "title"], &[], rows);
    assert_eq!(
        plain(table.render(20)),
        ["task      title", "peb-1234  open the", "          front door"]
    );
}

#[test]
fn a_frame_is_as_wide_as_the_terminal() {
    let frame = theme::section("In work", theme::empty_placeholder(), "cwk room");
    assert_eq!(
        plain(frame.render(24)),
        [
            "╭─ In work ────────────╮",
            "│ nothing              │",
            "╰─────────── cwk room ─╯"
        ]
    );
}

#[test]
fn items_of_a_list_stand_beneath_the_one_they_belong_to() {
    let lines = markdown::render("Done:\n- the driver\n  - tested\n- docs", 40);
    assert_eq!(plain(lines), ["Done:", "", " • the driver", "    • tested", " • docs"]);
}

#[test]
fn marks_without_their_other_half_are_shown_as_typed() {
    let lines = markdown::render("2 * 3 and `x and **y and __init__.py <id>", 60);
    assert_eq!(plain(lines), ["2 * 3 and `x and **y and __init__.py <id>"]);
}

#[test]
fn code_and_bold_words_lose_their_marks() {
    let block = Block::Markdown("run `make` **now**".to_string());
    assert_eq!(plain(block.render(40)), ["run make now"]);
}

#[test]
fn a_table_has_its_columns_beneath_each_other() {
    let lines =
        plain(markdown::render("| pin | use |\n| --- | --- |\n| 4 | clock |", 40));
    let at = |word: &str| {
        lines.iter().find_map(|line| line.find(word)).unwrap_or(usize::MAX)
    };
    assert_eq!(at("use"), at("clock"));
    assert!(lines.iter().all(|line| !line.contains('|')), "{lines:?}");
}

#[test]
fn code_is_shown_as_it_was_typed() {
    let lines = plain(markdown::render("```\n- **a**  b\n```", 30));
    assert!(lines.iter().any(|line| line.trim() == "- **a**  b"), "{lines:?}");
}

#[test]
fn a_sign_wider_than_the_line_does_not_stop_the_board() {
    assert_eq!(plain(Text::plain("a 開").wrapped(1)), ["a", "開"]);
    assert_eq!(plain(Text::plain("開板").wrapped(1)), ["開", "板"]);
}

#[test]
fn a_text_cannot_steer_the_terminal() {
    let text = Text::plain("red \u{1b}[31m\r\nnext\rline\u{9b}2J");
    let shown: Vec<String> = text.lines().iter().map(Text::as_plain).collect();
    assert_eq!(shown, ["red \u{fffd}[31m", "next\u{fffd}line\u{fffd}2J"]);
}
