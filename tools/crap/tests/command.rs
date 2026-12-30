//! Checks the command as `scripts/check.sh` uses it, on a small project.

use std::path::PathBuf;
use std::process::{Command, Output};
use std::{fs, io};

const SIMPLE: &str = "fn simple() {}\n";
const COMPLEX: &str = "fn complex() {\n    if a { if b { if c { if d {} } } }\n}\n";

/// Creates the project and measures it with this coverage of `complex`.
fn measure(name: &str, complex_lines: &str) -> io::Result<Output> {
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let source = root.join("src");
    fs::create_dir_all(source.join("inner"))?;
    let simple = source.join("simple.rs");
    let complex = source.join("inner").join("complex.rs");
    fs::write(&simple, SIMPLE)?;
    fs::write(&complex, COMPLEX)?;
    fs::write(source.join("notes.txt"), "not Rust")?;
    let report = root.join("coverage.info");
    let lines = format!(
        "SF:{}\nDA:1,1\nend_of_record\nSF:{}\n{complex_lines}\nend_of_record\n",
        simple.display(),
        complex.display(),
    );
    fs::write(&report, lines)?;
    Command::new(env!("CARGO_BIN_EXE_crap"))
        .args([report, source])
        .output()
}

fn text(bytes: &[u8]) -> &str {
    str::from_utf8(bytes).unwrap_or("not UTF-8").trim_end()
}

#[test]
fn tested_functions_pass() {
    let output = measure("tested", "DA:2,1").unwrap();
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(text(&output.stdout), "2 functions measured, 0 refused");
    assert_eq!(text(&output.stderr), "");
}

#[test]
fn a_poorly_tested_function_is_refused_with_its_numbers() {
    let output = measure("untested", "DA:1,1\nDA:2,0\nDA:3,0").unwrap();
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(text(&output.stdout), "2 functions measured, 1 refused");
    let problem = text(&output.stderr);
    assert!(
        problem.ends_with("complex.rs:1 complex: CRAP 12.4, complexity 5, coverage 33%"),
        "{problem}"
    );
}

#[test]
fn a_report_about_other_files_is_an_error() {
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("other");
    fs::create_dir_all(&root).unwrap();
    let report = root.join("coverage.info");
    fs::write(&report, "SF:/elsewhere.rs\nDA:1,1\nend_of_record\n").unwrap();
    fs::write(root.join("simple.rs"), SIMPLE).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_crap"))
        .args([&report, &root])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        text(&output.stderr),
        "error: the coverage report has none of these functions"
    );
}
