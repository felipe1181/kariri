use kariri::parser::parse;
use std::path::Path;
use std::process::ExitCode;

const HELP: &str = "\
Kariri: a compiled programming language

Usage:
  kariri check <file.kri>  Look for syntax errors
  kariri run <file.kri>    Compile and run
  kariri build <file.kri>  Build a native binary
  kariri --version         Show the version
  kariri --help            Show this help

Pre-alpha: run and build are not implemented yet.";

fn execute(args: &[String]) -> Result<String, String> {
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match args.as_slice() {
        [] | ["--help" | "-h"] => Ok(HELP.to_string()),
        ["--version" | "-V"] => Ok(format!("kariri {}", env!("CARGO_PKG_VERSION"))),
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
    match parse(&source) {
        Ok(_) => Ok(format!("{file}: no syntax errors")),
        Err(diagnostic) => Err(diagnostic.render(file, &source)),
    }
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

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match execute(&args) {
        Ok(text) => {
            println!("{text}");
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("error: {error}");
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
    fn rejects_unknown_command() {
        assert!(run(&["dance"]).unwrap_err().contains("unknown"));
    }
}
