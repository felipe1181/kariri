use kariri::check::check as check_types;
use kariri::parser::parse;
use std::path::Path;
use std::process::ExitCode;

const HELP: &str = "\
Kariri: a compiled programming language

Usage:
  kariri check <file.kri>  Look for errors in syntax, names and types
  kariri run <file.kri>    Compile and run
  kariri build <file.kri>  Build a native binary
  kariri guide             Show the language in one page
  kariri --version         Show the version
  kariri --help            Show this help

Pre-alpha: run and build are not implemented yet.";

const GUIDE: &str = include_str!("../docs/guide.md");

fn execute(args: &[String]) -> Result<String, String> {
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match args.as_slice() {
        [] | ["--help" | "-h"] => Ok(HELP.to_string()),
        ["--version" | "-V"] => Ok(format!("kariri {}", env!("CARGO_PKG_VERSION"))),
        ["guide"] => Ok(GUIDE.trim_end().to_string()),
        ["check", file] => check(file),
        [command @ ("run" | "build"), file] => {
            validate_file(Path::new(file))?;
            Err(format!("`kariri {command}` is not implemented yet"))
        }
        [command @ ("check" | "run" | "build"), ..] => {
            Err(format!("usage: kariri {command} <file.kri>"))
        }
        [other, ..] => Err(format!("unknown command: `{other}`. See `kariri --help`")),
    }
}

fn check(file: &str) -> Result<String, String> {
    validate_file(Path::new(file))?;
    let source =
        std::fs::read_to_string(file).map_err(|error| format!("cannot read `{file}`: {error}"))?;
    let errors = match parse(&source) {
        Ok(items) => check_types(&items).err().unwrap_or_default(),
        Err(error) => vec![error],
    };
    if errors.is_empty() {
        return Ok(format!("{file}: no errors"));
    }
    let errors: Vec<String> = errors.iter().map(|e| e.render(file, &source)).collect();
    Err(errors.join("\nerror: "))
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
        Ok(Ok(Ok(text))) => {
            println!("{text}");
            ExitCode::SUCCESS
        }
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
        execute(&args)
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
