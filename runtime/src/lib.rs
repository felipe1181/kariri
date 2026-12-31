//! What every Kariri program needs while it runs: a start, `print` and a clear
//! end when something goes wrong.
//!
//! The compiler calls these functions by name, from the LLVM text that it
//! writes in `src/llvm/`. A change here must be made there too.

mod list;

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

/// A text as the program sees it. Its bytes never change and stay until the
/// program ends.
#[repr(C)]
pub struct Text {
    bytes: *const u8,
    length: usize,
}

impl Text {
    fn new(bytes: Vec<u8>) -> Self {
        let bytes: &'static [u8] = bytes.leak();
        Self {
            bytes: bytes.as_ptr(),
            length: bytes.len(),
        }
    }
}

/// # Safety
///
/// `bytes` must point to `length` bytes that never change.
#[no_mangle]
pub unsafe extern "C" fn kariri_print_text(bytes: *const u8, length: usize) {
    // SAFETY: the caller makes the same promise.
    print_line(unsafe { std::slice::from_raw_parts(bytes, length) });
}

/// Writes in `result` a new text with the two texts, one after the other.
///
/// # Safety
///
/// `result` must have room for a text, and each address must point to as many
/// bytes as the length after it, which never change.
#[no_mangle]
pub unsafe extern "C" fn kariri_join(
    result: *mut Text,
    left: *const u8,
    left_length: usize,
    right: *const u8,
    right_length: usize,
) {
    // SAFETY: the caller promises that these bytes exist and never change.
    let left = unsafe { std::slice::from_raw_parts(left, left_length) };
    // SAFETY: as above.
    let right = unsafe { std::slice::from_raw_parts(right, right_length) };
    let Some(mut joined) = room_for(left.len().saturating_add(right.len())) else {
        out_of_memory()
    };
    joined.extend_from_slice(left);
    joined.extend_from_slice(right);
    // SAFETY: the caller promises that there is room for a text.
    unsafe { result.write(Text::new(joined)) };
}

/// Gives a number below, equal to or above zero when the left text comes
/// before the right one, is equal to it or comes after it.
///
/// # Safety
///
/// Each address must point to as many bytes as the length after it, which
/// never change.
#[no_mangle]
pub unsafe extern "C" fn kariri_compare(
    left: *const u8,
    left_length: usize,
    right: *const u8,
    right_length: usize,
) -> i32 {
    // SAFETY: the caller promises that these bytes exist and never change.
    let left = unsafe { std::slice::from_raw_parts(left, left_length) };
    // SAFETY: as above.
    let right = unsafe { std::slice::from_raw_parts(right, right_length) };
    // In UTF-8, the order of the bytes is the order of the characters.
    match left.cmp(right) {
        std::cmp::Ordering::Less => -1,
        std::cmp::Ordering::Equal => 0,
        std::cmp::Ordering::Greater => 1,
    }
}

/// # Safety
///
/// `result` must have room for a text.
#[no_mangle]
pub unsafe extern "C" fn kariri_int_to_text(result: *mut Text, value: i64) {
    // SAFETY: the caller makes the same promise.
    unsafe { result.write(Text::new(value.to_string().into_bytes())) };
}

/// # Safety
///
/// `result` must have room for a text.
#[no_mangle]
pub unsafe extern "C" fn kariri_float_to_text(result: *mut Text, value: f64) {
    // SAFETY: the caller makes the same promise.
    unsafe { result.write(Text::new(float_text(value).into_bytes())) };
}

/// # Safety
///
/// `result` must have room for a text.
#[no_mangle]
pub unsafe extern "C" fn kariri_bool_to_text(result: *mut Text, value: bool) {
    // SAFETY: the caller makes the same promise.
    unsafe { result.write(Text::new(value.to_string().into_bytes())) };
}

/// An empty list of bytes with this room, if there is enough memory.
fn room_for(length: usize) -> Option<Vec<u8>> {
    let mut bytes = Vec::new();
    bytes.try_reserve_exact(length).ok()?;
    Some(bytes)
}

#[no_mangle]
pub extern "C" fn kariri_print_int(value: i64) {
    print_line(value.to_string().as_bytes());
}

#[no_mangle]
pub extern "C" fn kariri_print_float(value: f64) {
    print_line(float_text(value).as_bytes());
}

#[no_mangle]
pub extern "C" fn kariri_print_bool(value: bool) {
    print_line(value.to_string().as_bytes());
}

fn out_of_memory() -> ! {
    eprintln!("error: the program ran out of memory");
    exit(FAILURE)
}

/// Ends the program because a list has no item at a position.
#[no_mangle]
pub extern "C" fn kariri_stop_outside(at: i64, length: i64, line: u64, column: u64) -> ! {
    let file = FILE.get().map_or("", String::as_str);
    let message = outside_text(at, length);
    eprintln!("{file}:{line}:{column}: {message}");
    exit(FAILURE)
}

fn outside_text(at: i64, length: i64) -> String {
    let items = if length == 1 { "item" } else { "items" };
    format!("position {at} is outside a list of {length} {items}")
}

/// Ends the program with an error at a line of the source.
#[no_mangle]
pub extern "C" fn kariri_stop(reason: i32, line: u64, column: u64) -> ! {
    let file = FILE.get().map_or("", String::as_str);
    eprintln!("{}", stop_text(reason, file, line, column));
    exit(FAILURE)
}

/// When nobody reads the output any more, there is nothing left to do.
fn print_line(text: &[u8]) {
    let mut output = std::io::stdout().lock();
    let written = output
        .write_all(text)
        .and_then(|()| output.write_all(b"\n"));
    if written.is_err() {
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
    fn a_stop_outside_a_list_says_how_many_items_it_has() {
        let text = outside_text(5, 3);
        assert_eq!(text, "position 5 is outside a list of 3 items");
        let text = outside_text(-2, 1);
        assert_eq!(text, "position -2 is outside a list of 1 item");
    }

    #[test]
    fn a_text_too_large_for_the_memory_has_no_room() {
        assert!(room_for(usize::MAX).is_none());
        assert_eq!(room_for(3).map(|bytes| bytes.len()), Some(0));
    }

    /// Reads what a function of this runtime wrote.
    fn made(write: impl FnOnce(*mut Text)) -> &'static [u8] {
        let mut text = Text::new(Vec::new());
        write(&mut text);
        // SAFETY: the runtime wrote the text, and never frees its bytes.
        unsafe { std::slice::from_raw_parts(text.bytes, text.length) }
    }

    #[test]
    fn texts_are_made_joined_and_compared() {
        let (a, b) = ("é".as_bytes(), b"z");
        let (x, y, m, n) = (a.as_ptr(), b.as_ptr(), a.len(), b.len());
        // SAFETY: each address comes from a text with the length beside it.
        let order = |a, m, b, n| unsafe { kariri_compare(a, m, b, n) };
        assert_eq!(order(x, m, y, n), 1);
        assert_eq!(order(y, n, x, m), -1);
        assert_eq!(order(x, m, x, m), 0);
        // SAFETY: as above, and `made` gives room for a text.
        let joined = made(|out| unsafe { kariri_join(out, x, m, y, n) });
        assert_eq!(joined, "éz".as_bytes());
        // SAFETY: `made` gives room for a text.
        let int = made(|out| unsafe { kariri_int_to_text(out, -5) });
        assert_eq!(int, b"-5");
        // SAFETY: as above.
        let float = made(|out| unsafe { kariri_float_to_text(out, 2.0) });
        assert_eq!(float, b"2.0");
        // SAFETY: as above.
        let bool = made(|out| unsafe { kariri_bool_to_text(out, true) });
        assert_eq!(bool, b"true");
        // SAFETY: the address and the length are of the same text.
        unsafe { kariri_print_text(x, m) };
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
