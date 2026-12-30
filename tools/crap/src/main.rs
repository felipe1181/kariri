//! Refuses functions that are complex and poorly tested.
//!
//! Run by `scripts/check.sh coverage`, which explains the arguments. The limits
//! are described in `docs/development/quality-gates.md`.

mod complexity;
mod coverage;

use complexity::Function;
use coverage::Coverage;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const CRAP_LIMIT: f64 = 10.0;
const COMPLEXITY_LIMIT: u32 = 8;

/// The Change Risk Anti-Patterns score of a function.
fn crap(complexity: u32, coverage: f64) -> f64 {
    let complexity = f64::from(complexity);
    complexity.powi(2) * (1.0 - coverage).powi(3) + complexity
}

/// What is wrong with a function, or `None`.
fn problem(function: &Function, share: f64) -> Option<String> {
    let Function {
        name, complexity, ..
    } = function;
    let score = crap(*complexity, share);
    let refused = score >= CRAP_LIMIT || *complexity > COMPLEXITY_LIMIT;
    refused.then(|| {
        let coverage = share * 100.0;
        format!("{name}: CRAP {score:.1}, complexity {complexity}, coverage {coverage:.0}%")
    })
}

struct Report {
    problems: Vec<String>,
    measured: usize,
}

fn read(path: &Path) -> Result<String, String> {
    fs::read_to_string(path).map_err(|error| format!("cannot read `{}`: {error}", path.display()))
}

fn rust_files(folder: &Path) -> Result<Vec<PathBuf>, String> {
    let explain = |error| format!("cannot read `{}`: {error}", folder.display());
    let mut files = Vec::new();
    for entry in fs::read_dir(folder).map_err(explain)? {
        let path = entry.map_err(explain)?.path();
        if path.is_dir() {
            files.extend(rust_files(&path)?);
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            files.push(path);
        }
    }
    files.sort();
    Ok(files)
}

fn check(report: &Path, folder: &Path) -> Result<Report, String> {
    let coverage = Coverage::parse(&read(report)?)?;
    let mut problems = Vec::new();
    let mut measured: usize = 0;
    for path in rust_files(folder)? {
        let functions = complexity::functions(&read(&path)?)
            .map_err(|error| format!("cannot understand `{}`: {error}", path.display()))?;
        let full_path = std::path::absolute(&path)
            .map_err(|error| format!("cannot find `{}`: {error}", path.display()))?;
        for function in functions {
            // Code left out on this system has no coverage to judge.
            let Some(share) = coverage.share(&full_path, &function.lines) else {
                continue;
            };
            measured = measured.saturating_add(1);
            let place = format!("{}:{}", path.display(), function.lines.start());
            problems.extend(problem(&function, share).map(|text| format!("{place} {text}")));
        }
    }
    if measured == 0 {
        return Err("the coverage report has none of these functions".to_string());
    }
    Ok(Report { problems, measured })
}

fn main() -> ExitCode {
    let arguments: Vec<PathBuf> = std::env::args_os().skip(1).map(PathBuf::from).collect();
    let [report, folder] = arguments.as_slice() else {
        eprintln!("usage: crap <coverage.info> <source folder>");
        return ExitCode::FAILURE;
    };
    match check(report, folder) {
        Ok(Report { problems, measured }) => {
            for problem in &problems {
                eprintln!("{problem}");
            }
            println!("{measured} functions measured, {} refused", problems.len());
            ExitCode::from(u8::from(!problems.is_empty()))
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

    fn is_refused(complexity: u32, share: f64) -> bool {
        let function = Function {
            name: "f".to_string(),
            lines: 1..=9,
            complexity,
        };
        problem(&function, share).is_some()
    }

    #[test]
    fn follows_the_published_formula() {
        for (complexity, share, expected) in [(8, 0.5, 16.0), (8, 1.0, 8.0), (12, 1.0, 12.0)] {
            assert!((crap(complexity, share) - expected).abs() < 1e-9);
        }
    }

    #[test]
    fn refuses_what_is_complex_or_poorly_tested() {
        assert!(!is_refused(8, 1.0));
        assert!(is_refused(9, 1.0));
        assert!(is_refused(5, 0.4));
        assert!(is_refused(5, 0.0));
    }
}
