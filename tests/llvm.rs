//! Checks the parts of the LLVM text that depend on the system, because each
//! machine runs programs for only one.

use kariri::check::check;
use kariri::llvm::{write, System};
use kariri::lower::lower;
use kariri::parser::parse;

fn text(file: &str, system: System) -> String {
    let items = parse("fn f() { }\nfn main() { f() }").unwrap();
    let facts = check(&items).unwrap();
    write(&lower(&items, &facts).unwrap(), file, system)
}

/// With this attribute, Windows would call a function that does not exist.
#[test]
fn only_windows_touches_the_stack_by_itself() {
    let attribute = "\"probe-stack\"=\"inline-asm\"";
    let functions = |system| text("a.kri", system).matches(attribute).count();
    assert_eq!(functions(System::Other), 2);
    assert_eq!(functions(System::Windows), 0);
}

#[test]
fn the_file_name_is_written_byte_by_byte() {
    let text = text("a \"\\\n~é.kri", System::Other);
    let expected = "@file = private constant [12 x i8] c\"a \\22\\5C\\0A~\\C3\\A9.kri\"\n";
    assert!(text.contains(expected), "{text}");
}
