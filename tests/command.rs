//! Checks the `kariri` command as someone uses it: arguments in, text and exit code out.

use std::process::{Command, Output};

fn kariri(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_kariri"))
        .args(args)
        .output()
        .unwrap()
}

#[test]
fn a_correct_program_succeeds() {
    let output = kariri(&["check", "examples/tickets.kri"]);
    assert_eq!(output.status.code(), Some(0));
    let text = String::from_utf8(output.stdout).unwrap();
    assert_eq!(text.trim_end(), "examples/tickets.kri: no errors");
    assert!(output.stderr.is_empty());
}

#[test]
fn a_mistake_fails_and_goes_to_the_error_output() {
    let output = kariri(&["check", "missing.kri"]);
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stdout.is_empty());
    let text = String::from_utf8(output.stderr).unwrap();
    assert_eq!(text.trim_end(), "error: file not found: `missing.kri`");
}
