use kariri::ast::Item;
use kariri::check::{check as check_types, Facts};
use kariri::clang;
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

Pre-alpha: run needs clang, and works for functions with numbers, if and loops.
build is not implemented yet.";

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
        ["build", file] => {
            validate_file(Path::new(file))?;
            return Err("`kariri build` is not implemented yet".to_string());
        }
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
    let folder = temporary_folder()?;
    let result =
        compile(&llvm::write(&program, file, system), &folder).and_then(|program| start(&program));
    // The program has ended, so a folder left behind changes nothing for it.
    if let Err(error) = std::fs::remove_dir_all(&folder) {
        eprintln!("warning: cannot remove `{}`: {error}", folder.display());
    }
    result
}

/// Creates a folder that did not exist and that only this user can open, so
/// that nobody else can change the program before it runs.
fn temporary_folder() -> Result<PathBuf, String> {
    let now = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH);
    let name = format!(
        "kariri-{}-{}",
        std::process::id(),
        now.unwrap_or_default().as_nanos()
    );
    let folder = std::env::temp_dir().join(name);
    let mut builder = std::fs::DirBuilder::new();
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
    builder
        .create(&folder)
        .map_err(|error| format!("cannot create `{}`: {error}", folder.display()))?;
    Ok(folder)
}

/// Writes the program and the runtime in the folder, and gives the executable.
fn compile(text: &str, folder: &Path) -> Result<PathBuf, String> {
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
            "program.ll",
            runtime,
            &output,
            env!("KARIRI_LIBRARIES"),
        ))
        .output()
        .map_err(|error| cannot_start_clang(&error))?;
    if compiled.status.success() {
        return Ok(folder.join(output));
    }
    let messages = String::from_utf8_lossy(&compiled.stderr);
    Err(format!("clang could not create the program:\n{messages}"))
}

fn cannot_start_clang(error: &std::io::Error) -> String {
    if error.kind() == std::io::ErrorKind::NotFound {
        let help = clang::how_to_install(std::env::consts::OS);
        return format!("kariri run needs clang, and it was not found\n  help: {help}");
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
