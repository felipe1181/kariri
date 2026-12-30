//! Creates executables with `kariri build`, as a person would, and runs them.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// An empty folder for one test, because executables go to the current one.
fn folder(name: &str) -> PathBuf {
    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("build-{name}"));
    if folder.exists() {
        std::fs::remove_dir_all(&folder).unwrap();
    }
    std::fs::create_dir_all(&folder).unwrap();
    folder
}

fn build(folder: &Path, file: &str) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_kariri"));
    command.current_dir(folder).args(["build", file]);
    command.output().unwrap()
}

/// The text without the line breaks of Windows.
fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).replace("\r\n", "\n")
}

fn executable(name: &str) -> String {
    format!("{name}{}", std::env::consts::EXE_SUFFIX)
}

/// The names in a folder, in order.
fn names(folder: &Path) -> Vec<String> {
    let entries = std::fs::read_dir(folder).unwrap();
    let mut names: Vec<String> = entries
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}

#[test]
fn the_executable_runs_alone_and_replaces_the_one_before() {
    let folder = folder("replaces");
    std::fs::create_dir(folder.join("source")).unwrap();
    let program = executable("count");
    for (source, shown) in [("print(1)", "1\n"), ("print(2)", "2\n")] {
        let source = format!("fn main() {{ {source} }}");
        std::fs::write(folder.join("source/count.kri"), source).unwrap();
        let output = build(&folder, "source/count.kri");
        assert_eq!(text(&output.stderr), "");
        let message = format!("source/count.kri: created `{program}`\n");
        assert_eq!(text(&output.stdout), message);
        let mut alone = Command::new(folder.join(&program));
        let output = alone.env("PATH", "").output().unwrap();
        assert_eq!(text(&output.stdout), shown);
    }
    assert_eq!(names(&folder), [program.as_str(), "source"]);
}

/// Linkers of other systems can write the time in the file.
#[cfg(target_os = "linux")]
#[test]
fn two_builds_are_identical() {
    let source = std::fs::read("examples/primes.kri").unwrap();
    let [first, second] = ["first", "second"].map(|name| {
        let folder = folder(name);
        std::fs::write(folder.join("primes.kri"), &source).unwrap();
        build(&folder, "primes.kri");
        std::fs::read(folder.join("primes")).unwrap()
    });
    assert!(first == second);
}

#[test]
fn an_error_leaves_what_was_there() {
    let folder = folder("error");
    let program = executable("wrong");
    std::fs::write(folder.join("wrong.kri"), "fn main() { x }").unwrap();
    std::fs::write(folder.join(&program), "before").unwrap();
    let output = build(&folder, "wrong.kri");
    assert!(text(&output.stderr).contains("unknown name `x`"));
    assert_eq!(output.status.code(), Some(1));
    let kept = std::fs::read(folder.join(&program)).unwrap();
    assert_eq!(text(&kept), "before");
}

#[test]
fn a_folder_with_the_same_name_is_kept() {
    let folder = folder("folder");
    let program = executable("taken");
    std::fs::write(folder.join("taken.kri"), "fn main() { }").unwrap();
    std::fs::create_dir(folder.join(&program)).unwrap();
    let output = build(&folder, "taken.kri");
    let expected = format!("error: cannot create `{program}`: ");
    assert!(text(&output.stderr).starts_with(&expected));
    assert_eq!(names(&folder).len(), 2);
}

/// Only where executables have no ending of their own.
#[cfg(not(windows))]
#[test]
fn an_executable_never_replaces_a_source() {
    let folder = folder("source");
    std::fs::write(folder.join("a.kri.kri"), "fn main() { }").unwrap();
    let output = build(&folder, "a.kri.kri");
    let expected =
        "error: the executable would replace the source `a.kri`\n  help: rename `a.kri.kri`\n";
    assert_eq!(text(&output.stderr), expected);
}

#[test]
fn without_clang_it_says_how_to_install_it() {
    let folder = folder("clang");
    std::fs::write(folder.join("alone.kri"), "fn main() { }").unwrap();
    let mut command = Command::new(env!("CARGO_BIN_EXE_kariri"));
    command.current_dir(&folder).args(["build", "alone.kri"]);
    let error = text(&command.env("PATH", "").output().unwrap().stderr);
    let expected = "error: kariri build needs clang, and it was not found\n  help: install";
    assert!(error.starts_with(expected), "{error}");
    assert_eq!(names(&folder), ["alone.kri"]);
}
