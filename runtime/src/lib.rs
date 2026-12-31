//! What every Kariri program needs while it runs: a start, `print` and a clear
//! end when something goes wrong.
//!
//! The compiler calls these functions by name, from the LLVM text that it
//! writes in `src/llvm/`. A change here must be made there too.

use std::io::Write;
use std::process::exit;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::OnceLock;

const FAILURE: i32 = 1;

/// Memory for calls inside calls. The system hands it over only as it is used.
const STACK_BYTES: usize = 64 * 1024 * 1024;

/// What a function that confirmed the limit can still use, with the functions
/// of this runtime that it calls.
const STACK_MARGIN: usize = 256 * 1024;

/// A program function stops the program if its stack goes below this address.
#[no_mangle]
pub static kariri_stack_limit: AtomicUsize = AtomicUsize::new(0);

/// The source file, shown in errors.
static FILE: OnceLock<String> = OnceLock::new();

/// Runs the program and gives the code it ends with.
///
/// # Safety
///
/// `file` must point to `length` bytes that never change.
#[no_mangle]
pub unsafe extern "C" fn kariri_start(
    program: extern "C" fn(),
    file: *const u8,
    length: usize,
) -> i32 {
    // SAFETY: the caller promises that these bytes exist and never change.
    let file = unsafe { std::slice::from_raw_parts(file, length) };
    FILE.get_or_init(|| String::from_utf8_lossy(file).into_owned());
    let running = std::thread::Builder::new()
        .stack_size(STACK_BYTES)
        .spawn(move || {
            let here = std::ptr::from_ref(&file).addr();
            let limit = here.saturating_sub(STACK_BYTES - STACK_MARGIN);
            kariri_stack_limit.store(limit, Ordering::Relaxed);
            program();
        });
    match running.map(std::thread::JoinHandle::join) {
        Ok(Ok(())) => 0,
        _ => {
            eprintln!("error: the program could not start");
            FAILURE
        }
    }
}

#[no_mangle]
pub extern "C" fn kariri_print_int(value: i64) {
    print_line(&value.to_string());
}

#[no_mangle]
pub extern "C" fn kariri_print_float(value: f64) {
    print_line(&float_text(value));
}

#[no_mangle]
pub extern "C" fn kariri_print_bool(value: bool) {
    print_line(&value.to_string());
}

/// Ends the program with an error at a line of the source.
#[no_mangle]
pub extern "C" fn kariri_stop(reason: i32, line: u64, column: u64) -> ! {
    let file = FILE.get().map_or("", String::as_str);
    eprintln!("{}", stop_text(reason, file, line, column));
    exit(FAILURE)
}

/// When nobody reads the output any more, there is nothing left to do.
fn print_line(text: &str) {
    if writeln!(std::io::stdout().lock(), "{text}").is_err() {
        exit(FAILURE);
    }
}

/// The fewest digits that read back as the same number, always with a point or
/// an exponent, so that a `Float` never looks like an `Int`.
fn float_text(value: f64) -> String {
    format!("{value:?}")
}

fn stop_text(reason: i32, file: &str, line: u64, column: u64) -> String {
    let message = match reason {
        0 => "the result does not fit in Int",
        1 => "division by zero",
        _ => return "error: the program ran out of stack".to_string(),
    };
    format!("{file}:{line}:{column}: {message}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_float_is_short_and_never_looks_like_an_int() {
        for (value, expected) in [
            (2.0, "2.0"),
            (0.1 + 0.2, "0.30000000000000004"),
            (-0.0, "-0.0"),
            (1e300, "1e300"),
            (1.0 / 3.0, "0.3333333333333333"),
            (f64::INFINITY, "inf"),
            (f64::NAN, "NaN"),
        ] {
            assert_eq!(float_text(value), expected);
        }
    }

    #[test]
    fn a_stop_says_where_and_why() {
        let text = |reason| stop_text(reason, "a.kri", 3, 12);
        assert_eq!(text(0), "a.kri:3:12: the result does not fit in Int");
        assert_eq!(text(1), "a.kri:3:12: division by zero");
        assert_eq!(text(2), "error: the program ran out of stack");
    }

    #[test]
    fn a_program_runs_with_a_stack_limit() {
        extern "C" fn program() {
            kariri_print_int(1);
            kariri_print_float(0.5);
            kariri_print_bool(true);
            assert_ne!(kariri_stack_limit.load(Ordering::Relaxed), 0);
        }
        let file = b"a.kri";
        // SAFETY: the bytes are a constant with this length.
        let code = unsafe { kariri_start(program, file.as_ptr(), file.len()) };
        assert_eq!(code, 0);
        assert_eq!(FILE.get().map(String::as_str), Some("a.kri"));
    }
}
