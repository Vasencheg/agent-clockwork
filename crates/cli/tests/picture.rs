//! Draw the pictures of the documentation from what the program prints. The one in the
//! README moves: one goal, from the plan to the merge. No agent runs, only the stand-ins do. After a change that is meant,
//! `CWK_RECORD=1` draws them anew: look at them before they are committed.

#![allow(clippy::unwrap_used)] // A test may end at a value it did not expect.

mod drawing;
mod project;

use std::fmt::Write;
use std::path::Path;
use std::{env, fs};

use drawing::{COLUMNS, draw_line, picture};
use project::Project;

/// How many lines the picture has room for, without the one that explains it.
const LINES: usize = 16;

/// What the board looks like for a while.
struct Scene {
    seconds: u32,
    explanation: &'static str,
    command: &'static str,
    lines: Vec<String>,
}

/// One task of the goal: its number, role, title, promise and need.
type Part = (u32, &'static str, &'static str, &'static str, &'static str);

const PARTS: [Part; 5] = [
    (2, "developer", "Drive the lock motor", "driver", ""),
    (3, "developer", "Listen to the phone", "radio", "driver"),
    (4, "reviewer", "Review the code", "result", "radio"),
    (5, "device-tester", "Try it on a real door", "result", "result"),
    (6, "integrator", "Merge it", "", "result"),
];

/// The fields of a task whose agent asks the person.
const QUESTION: &str =
    r#", "question": {"text": "Please stand at the door. Did it open?", "to": null}"#;

/// The fields of a task whose agent asks the person to agree to a merge.
const MERGE_QUESTION: &str = r#", "question": {"text": "All checks passed. Merge the lock into main?", "to": null, "merge": {"branch": "feat/phone-lock", "commit": "4f1c2a9", "into": "main"}}"#;

const PROPOSAL: &str = r#"---
{"id": "prop-0002", "title": "Oil the hinge", "by": "developer"}
---
"#;

const BEGUN: &str = r#"---
{
  "id": "doo-0001", "title": "Open the door", "role": "developer", "kind": "task",
  "stage": "in-progress", "priority": "normal", "branch": "feat/door"
}
---
"#;

/// Put the goal on the board. The parts before `current` are handed over, and that one
/// has these further fields.
fn write_goal(project: &Project, current: u32, stage: &str, fields: &str) {
    let write = |number: u32, stage: &str, rest: &str| {
        let text = format!(
            "---\n{{\"id\": \"doo-000{number}\", {rest}, \"kind\": \"task\", \"priority\": \"normal\", \"stage\": \"{stage}\"}}\n---\n"
        );
        project
            .write(&format!("door/.agent-clockwork/tasks/doo-000{number}.md"), &text);
    };
    let has_begun = current > 2 || stage != "new";
    write(
        1,
        if has_begun { "in-progress" } else { "new" },
        r#""role": "architect", "title": "Open the door from the phone", "branch": "feat/phone-lock""#,
    );
    for (number, role, title, promise, need) in PARTS {
        let is_done = number < current;
        let mut rest =
            format!(r#""role": "{role}", "title": "{title}", "parent": "doo-0001""#);
        if !promise.is_empty() {
            let kind = if promise == "result" { "string" } else { "file" };
            let delivered = if is_done {
                r#", "delivered": {"value": "door.c", "by": "code", "source": "door.c", "commit": "4f1c2a9"}"#
            } else {
                ""
            };
            let promise =
                format!(r#""name": "{promise}", "type": "{kind}"{delivered}"#);
            write!(rest, r#", "provides": [{{{promise}}}]"#).unwrap();
        }
        if !need.is_empty() {
            let task = number - 1;
            write!(
                rest,
                r#", "requires": [{{"task": "doo-000{task}", "name": "{need}"}}]"#
            )
            .unwrap();
        }
        if number == current {
            rest += fields;
        }
        let stage = match number {
            _ if is_done => "fixed",
            _ if number == current => stage,
            _ => "new",
        };
        write(number, stage, &rest);
    }
}

/// Type a command at a terminal in colour, and return its lines.
fn printed(project: &Project, words: &[&str], keys: &str, editor: &str) -> Vec<String> {
    let columns = COLUMNS.to_string();
    let shown = project.type_with(words, keys, editor, &[("COLUMNS", &columns)]);
    assert!(!shown.contains('✗'), "{shown:#?}");
    shown.lines().flat_map(broken_by_the_terminal).collect()
}

/// Break a line that the program leaves to the terminal, as a terminal does. All others
/// fit already.
fn broken_by_the_terminal(line: &str) -> Vec<String> {
    let line = line.trim_end();
    if line.contains('\u{1b}') || line.is_empty() {
        return vec![line.to_string()];
    }
    let characters: Vec<char> = line.chars().collect();
    characters.chunks(COLUMNS).map(|part| part.iter().collect()).collect()
}

/// Return the frames of the board, without the lines about the motor and the folders.
fn board(project: &Project) -> Vec<String> {
    let mut lines = printed(project, &["board"], "", "true");
    let end = lines.iter().rposition(|line| line.contains('╰')).unwrap();
    lines.truncate(end + 1);
    lines
}

fn scenes(project: &Project) -> Vec<Scene> {
    let watch = "cwk board --watch";
    let mut scenes = Vec::new();
    let mut add = |seconds, explanation, command, lines| {
        scenes.push(Scene { seconds, explanation, command, lines });
    };
    write_goal(project, 2, "new", "");
    let plan = "You said what you want. The architect made a plan of it.";
    add(3, plan, watch, board(project));

    let work = [
        (2, "The motor starts whoever has something to do."),
        (3, "One gear turns the next."),
        (4, "Somebody else reads the code."),
        (3, "The review found a fault. The work goes back, with the reason."),
        (4, "It is mended, and read again."),
    ];
    for (number, explanation) in work {
        write_goal(project, number, "in-progress", "");
        project.set_terminal(&format!("doo-000{number}"), "working");
        add(3, explanation, watch, board(project));
    }

    write_goal(project, 5, "in-progress", QUESTION);
    add(4, "Agents have no legs. The clock strikes for you.", watch, board(project));
    let answer = "sed -i '1i Yes, in a second.' \"$1\"";
    let answered = printed(project, &["answer"], "a\n", answer);
    add(4, "You answer, and it goes on.", "cwk answer", answered);

    write_goal(project, 6, "in-progress", MERGE_QUESTION);
    let agreed = printed(project, &["answer"], "a\n", "true");
    add(4, "The last word is yours.", "cwk answer", agreed);
    scenes
}

fn draw(scenes: &[Scene]) -> String {
    let total: u32 = scenes.iter().map(|scene| scene.seconds).sum();
    let percent = |seconds: u32| f64::from(seconds) * 100.0 / f64::from(total);
    let (mut styles, mut drawn, mut begin) = (String::new(), String::new(), 0);
    for (number, scene) in scenes.iter().enumerate() {
        assert!(scene.lines.len() < LINES, "{}: {:#?}", scene.command, scene.lines);
        let end = begin + scene.seconds;
        let before = if begin == 0 { "" } else { "0%{opacity:0}" };
        writeln!(
            styles,
            "@keyframes s{number}{{{before}{:.2}%{{opacity:1}}{:.2}%,100%{{opacity:0}}}}\n\
             .s{number}{{animation:s{number} {total}s step-end infinite}}",
            percent(begin),
            percent(end),
        )
        .unwrap();
        begin = end;
        // Without motion the first scene stays.
        let hidden = if number == 0 { "" } else { r#" opacity="0""# };
        writeln!(drawn, r#"<g class="s{number}"{hidden}>"#).unwrap();
        drawn += &draw_line(&format!("\u{1b}[36m$\u{1b}[0m {}", scene.command), 0);
        for (row, line) in scene.lines.iter().enumerate() {
            drawn += &draw_line(line, row + 1);
        }
        let explanation = format!("\u{1b}[33m{}\u{1b}[0m", scene.explanation);
        drawn += &draw_line(&explanation, LINES + 1);
        drawn += "</g>\n";
    }
    let styles = format!(
        "<style>\n{styles}@media (prefers-reduced-motion:reduce)\
         {{g{{animation:none!important}}}}\n</style>\n"
    );
    picture("One goal, from the plan to the merge", LINES + 2, &styles, &drawn)
}

/// Draw what a command has printed.
fn draw_still(title: &str, lines: &[String]) -> String {
    let drawn: String =
        lines.iter().enumerate().map(|(row, line)| draw_line(line, row)).collect();
    picture(title, lines.len(), "", &drawn)
}

/// Return the names of the pictures in the pages, with what each has to look like.
fn stills(project: &Project) -> Vec<(&'static str, String)> {
    let print = |words: &[&str]| printed(project, words, "", "true");
    let mut stills = Vec::new();
    write_goal(project, 2, "new", "");
    stills.push(("plan", draw_still("The plan on the board", &board(project))));

    let waiting = |lines: Vec<String>| {
        let end = lines.iter().position(|line| line.contains('╰')).unwrap();
        lines[..=end].to_vec()
    };
    write_goal(project, 5, "in-progress", QUESTION);
    let question = waiting(board(project));
    stills.push(("question", draw_still("A question waits for you", &question)));
    write_goal(project, 6, "in-progress", MERGE_QUESTION);
    let question = waiting(board(project));
    stills
        .push(("merge-question", draw_still("A merge waits for your yes", &question)));

    project.write("door/.agent-clockwork/proposals/prop-0002.md", PROPOSAL);
    let proposals = print(&["proposal", "list"]);
    stills.push(("proposals", draw_still("The open proposals", &proposals)));
    let note = "door/.agent-clockwork/knowledge/developer/adc-noise.md";
    project.write(note, "Use 16 samples.\n");
    let knowledge = print(&["knowledge", "list"]);
    stills.push(("knowledge", draw_still("The knowledge of the roles", &knowledge)));

    for number in 1..=6 {
        remove_task(project, &format!("doo-000{number}"));
    }
    project.git(&["branch", "feat/door"]);
    project.write("door/.agent-clockwork/tasks/doo-0001.md", BEGUN);
    let report = "The motor turns for 2 seconds, and the test sees the door open.";
    let output =
        project.run(&["task", "hand-off", "--id", "doo-0001", "--report", report]);
    assert!(output.status.success(), "{output:?}");
    let accepted = printed(project, &["answer"], "a\n", "true");
    stills.push(("accept", draw_still("Finished work is accepted", &accepted)));
    stills
}

fn remove_task(project: &Project, id: &str) {
    let path = format!("door/.agent-clockwork/tasks/{id}.md");
    fs::remove_file(project.top.join(path)).unwrap();
}

/// Return a project whose board has no task yet.
fn empty_project(name: &str) -> Project {
    let project = Project::new(name);
    for id in ["peb-1", "peb-2"] {
        remove_task(&project, id);
    }
    for folder in ["proposals", "knowledge/developer"] {
        let folder = project.door.join(".agent-clockwork").join(folder);
        fs::create_dir_all(folder).unwrap();
    }
    project
}

/// Compare a picture with its file, or write the file.
fn check(name: &str, drawn: &str) {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/images");
    let path = folder.join(format!("{name}.svg"));
    if env::var_os("CWK_RECORD").is_some() {
        fs::write(&path, drawn).unwrap();
    }
    let is_same = fs::read_to_string(&path).unwrap_or_default() == drawn;
    let command = "CWK_RECORD=1 cargo test -p cwk-cli --test picture";
    assert!(is_same, "{name}.svg shows something else. Draw it anew: {command}");
}

#[test]
fn the_picture_of_the_readme_shows_what_the_program_prints() {
    check("one-goal", &draw(&scenes(&empty_project("picture"))));
}

#[test]
fn the_pictures_of_the_pages_show_what_the_program_prints() {
    for (name, drawn) in stills(&empty_project("pictures")) {
        check(name, &drawn);
    }
}
