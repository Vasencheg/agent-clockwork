//! How long a command is waited for, and how much it may print.

#![allow(clippy::unwrap_used)] // A test may end at a value it did not expect.

use std::process::{Command, Output};
use std::time::{Duration, Instant};

use cwk_adapters::brief_command::run_within;

fn run(line: &str, limit: Duration) -> Option<Output> {
    let mut command = Command::new("sh");
    command.args(["-c", line]);
    run_within(command, limit).unwrap()
}

#[test]
fn a_long_output_comes_whole() {
    let output = run("head -c 300000 /dev/zero; echo x >&2", Duration::from_secs(10));
    let output = output.unwrap();
    assert_eq!((output.stdout.len(), output.stderr.len()), (300_000, 2));
}

#[test]
fn a_program_left_behind_does_not_hold_the_engine_up() {
    let start = Instant::now();
    let output = run("sleep 5 & echo hi", Duration::from_secs(4)).unwrap();
    assert_eq!(output.stdout, b"hi\n");
    assert!(run("sleep 5", Duration::from_millis(300)).is_none());
    assert!(start.elapsed() < Duration::from_secs(2));
}
