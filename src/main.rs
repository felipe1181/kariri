use kariri::ast::Item;
use kariri::check::{check as check_types, Facts};
use kariri::clang::{self, Goal};
use kariri::diagnostic::Diagnostic;
use kariri::llvm::{self, System};
use kariri::lower::{check_main, lower};
use kariri::parser::parse;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};
use std::time::SystemTime;

const HELP: &str = "\
Kariri: a compiled programming language

Usage:
  kariri check <file.kri>  Look for errors in syntax, names and types
  kariri run <file.kri>    Compile and run
  kariri build <file.kri>  Build a native binary
  kariri guide             Show the language in one page
  kariri --version         Show the version
  kariri --help            Show this help

Pre-alpha: run and build need clang, and work for functions with numbers, text,
records, variants, lists, if, match and loops.";

const GUIDE: &str = include_str!("../docs/guide.md");

/// Every program carries this, so that nothing else has to be installed.
const RUNTIME: &[u8] = include_bytes!(env!("KARIRI_RUNTIME"));

/// How a command that worked ends.
#[derive(Debug, PartialEq)]
enum Outcome {
    /// Shows a text.
    Text(String),
    /// Ends with the code of the program that ran.
    Code(u8),
}

fn execute(args: &[String]) -> Result<Outcome, String> {
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let text = match args.as_slice() {
        ["run", file] => return run(file).map(Outcome::Code),
        [] | ["--help" | "-h"] => HELP.to_string(),
        ["--version" | "-V"] => format!("kariri {}", env!("CARGO_PKG_VERSION")),
        ["guide"] => GUIDE.trim_end().to_string(),
        ["check", file] => {
            checked(file)?;
            format!("{file}: no errors")
        }
        ["build", file] => build(file)?,
        [command @ ("check" | "run" | "build"), ..] => {
            return Err(format!("usage: kariri {command} <file.kri>"));
        }
        [other, ..] => return Err(format!("unknown command: `{other}`. See `kariri --help`")),
    };
    Ok(Outcome::Text(text))
}

/// A program without errors, and what the checker learned about it.
struct Checked {
    source: String,
    items: Vec<Item>,
    facts: Facts,
}

fn checked(file: &str) -> Result<Checked, String> {
    validate_file(Path::new(file))?;
    let source =
        std::fs::read_to_string(file).map_err(|error| format!("cannot read `{file}`: {error}"))?;
    let items = parse(&source).map_err(|error| error.render(file, &source))?;
    match check_types(&items) {
        Ok(facts) => Ok(Checked {
            source,
            items,
            facts,
        }),
        Err(errors) => Err(render(&errors, file, &source)),
    }
}

fn render(errors: &[Diagnostic], file: &str, source: &str) -> String {
    let errors: Vec<String> = errors.iter().map(|e| e.render(file, source)).collect();
    errors.join("\nerror: ")
}

/// Compiles the program to a temporary folder and runs it from there.
fn run(file: &str) -> Result<u8, String> {
    let text = translate(file)?;
    in_new_folder(&std::env::temp_dir(), |folder| {
        start(&compile(&text, folder, Goal::Run)?)
    })
}

/// Creates an executable in the current folder, with the name of the file.
fn build(file: &str) -> Result<String, String> {
    let output = executable(Path::new(file))?;
    let text = translate(file)?;
    // A folder beside the executable, so that moving it there is one step. An
    // executable that is running, or an error, never leaves half of a file.
    in_new_folder(Path::new("."), |folder| {
        let program = compile(&text, folder, Goal::Build)?;
        std::fs::rename(program, &output)
            .map_err(|error| format!("cannot create `{output}`: {error}"))
    })?;
    Ok(format!("{file}: created `{output}`"))
}

/// The name of the executable of a file.
fn executable(file: &Path) -> Result<String, String> {
    validate_file(file)?;
    let name = file.file_stem().unwrap_or_default();
    let name = name
        .to_str()
        .ok_or_else(|| format!("the name of `{}` is not valid text", file.display()))?;
    let output = format!("{name}{}", std::env::consts::EXE_SUFFIX);
    if Path::new(&output).extension() == file.extension() {
        return Err(format!(
            "the executable would replace the source `{output}`\n  help: rename `{}`",
            file.display()
        ));
    }
    Ok(output)
}

/// Turns a file into LLVM text.
fn translate(file: &str) -> Result<String, String> {
    let Checked {
        source,
        items,
        facts,
    } = checked(file)?;
    let program = check_main(&items)
        .map_err(|error| vec![error])
        .and_then(|()| lower(&items, &facts))
        .map_err(|errors| render(&errors, file, &source))?;
    let system = if cfg!(windows) {
        System::Windows
    } else {
        System::Other
    };
    Ok(llvm::write(&program, file, system))
}

/// Does some work in a folder that exists only until it ends.
fn in_new_folder<T>(
    parent: &Path,
    work: impl FnOnce(&Path) -> Result<T, String>,
) -> Result<T, String> {
    let folder = temporary_folder(parent)?;
    let result = work(&folder);
    // The work has ended, so a folder left behind changes nothing for it.
    if let Err(error) = std::fs::remove_dir_all(&folder) {
        eprintln!("warning: cannot remove `{}`: {error}", folder.display());
    }
    result
}

/// Creates a folder that did not exist and that only this user can open, so
/// that nobody else can change the program before it runs.
fn temporary_folder(parent: &Path) -> Result<PathBuf, String> {
    let now = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH);
    let name = format!(
        "kariri-{}-{}",
        std::process::id(),
        now.unwrap_or_default().as_nanos()
    );
    let folder = parent.join(name);
    private_folder()
        .create(&folder)
        .map_err(|error| format!("cannot create `{}`: {error}", folder.display()))?;
    Ok(folder)
}

#[cfg(unix)]
fn private_folder() -> std::fs::DirBuilder {
    let mut builder = std::fs::DirBuilder::new();
    std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
    builder
}

/// On Windows, a folder gets the permissions of the one it is in.
#[cfg(not(unix))]
fn private_folder() -> std::fs::DirBuilder {
    std::fs::DirBuilder::new()
}

/// Writes the program and the runtime in the folder, and gives the executable.
fn compile(text: &str, folder: &Path, goal: Goal) -> Result<PathBuf, String> {
    let write = |name: &str, content: &[u8]| {
        let path = folder.join(name);
        std::fs::write(&path, content)
            .map_err(|error| format!("cannot write `{}`: {error}", path.display()))
    };
    write("program.ll", text.as_bytes())?;
    // Each linker knows a library by the ending of its own system.
    let runtime = if cfg!(windows) {
        "runtime.lib"
    } else {
        "runtime.a"
    };
    write(runtime, RUNTIME)?;
    let output = format!("program{}", std::env::consts::EXE_SUFFIX);
    let compiled = Command::new("clang")
        .current_dir(folder)
        .args(clang::arguments(
            goal,
            "program.ll",
            runtime,
            &output,
            env!("KARIRI_LIBRARIES"),
        ))
        .output()
        .map_err(|error| cannot_start_clang(goal, &error))?;
    if compiled.status.success() {
        return Ok(folder.join(output));
    }
    let messages = String::from_utf8_lossy(&compiled.stderr);
    Err(format!("clang could not create the program:\n{messages}"))
}

fn cannot_start_clang(goal: Goal, error: &std::io::Error) -> String {
    if error.kind() == std::io::ErrorKind::NotFound {
        let help = clang::how_to_install(std::env::consts::OS);
        let command = goal.command();
        return format!("kariri {command} needs clang, and it was not found\n  help: {help}");
    }
    format!("cannot start clang: {error}")
}

/// Runs the program with the input and output of this command.
fn start(program: &Path) -> Result<u8, String> {
    let status = Command::new(program)
        .status()
        .map_err(|error| format!("cannot start the program: {error}"))?;
    let code = status.code().and_then(|code| u8::try_from(code).ok());
    code.ok_or_else(|| format!("the program was interrupted: {status}"))
}

fn validate_file(path: &Path) -> Result<(), String> {
    if path.extension().is_none_or(|ext| ext != "kri") {
        return Err(format!(
            "`{}` does not have the .kri extension",
            path.display()
        ));
    }
    if !path.is_file() {
        return Err(format!("file not found: `{}`", path.display()));
    }
    Ok(())
}

/// Windows gives the main thread 1 MB, too little for the tallest program that
/// the parser accepts.
const STACK_BYTES: usize = 8 * 1024 * 1024;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = std::thread::Builder::new()
        .stack_size(STACK_BYTES)
        .spawn(move || execute(&args))
        .map(std::thread::JoinHandle::join);
    match result {
        Ok(Ok(Ok(Outcome::Text(text)))) => {
            println!("{text}");
            ExitCode::SUCCESS
        }
        Ok(Ok(Ok(Outcome::Code(code)))) => ExitCode::from(code),
        Ok(Ok(Err(error))) => {
            eprintln!("error: {error}");
            ExitCode::FAILURE
        }
        Ok(Err(_)) => {
            eprintln!("error: the compiler stopped because of a mistake of its own");
            ExitCode::FAILURE
        }
        Err(error) => {
            eprintln!("error: cannot start the compiler: {error}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(args: &[&str]) -> Result<String, String> {
        let args: Vec<String> = args.iter().map(|a| a.to_string()).collect();
        execute(&args).map(|outcome| match outcome {
            Outcome::Text(text) => text,
            Outcome::Code(code) => code.to_string(),
        })
    }

    #[test]
    fn shows_version() {
        assert!(run(&["--version"]).unwrap().starts_with("kariri "));
    }

    #[test]
    fn rejects_other_extensions() {
        assert!(run(&["run", "hello.txt"]).unwrap_err().contains(".kri"));
    }

    #[test]
    fn reports_missing_file() {
        assert!(run(&["build", "missing.kri"])
            .unwrap_err()
            .contains("not found"));
    }

    #[test]
    fn checks_a_file() {
        assert!(run(&["check", "examples/tickets.kri"]).is_ok());
    }

    #[test]
    fn shows_every_error_of_a_file() {
        let path = std::env::temp_dir().join("kariri_two_errors.kri");
        std::fs::write(&path, "fn a() { x }\nfn b() { y }").unwrap();
        let error = run(&["check", path.to_str().unwrap()]).unwrap_err();
        assert!(error.contains("`x`") && error.contains("`y`"), "{error}");
    }

    #[test]
    fn rejects_unknown_command() {
        assert!(run(&["dance"]).unwrap_err().contains("unknown"));
    }
}
