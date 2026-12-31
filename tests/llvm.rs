//! Checks the parts of the LLVM text that depend on the system, because each
//! machine runs programs for only one.

use kariri::check::check;
use kariri::llvm::{write, System};
use kariri::lower::lower;
use kariri::parser::parse;

fn text(file: &str, system: System) -> String {
    compiled("fn f() { }\nfn main() { f() }", file, system)
}

fn compiled(source: &str, file: &str, system: System) -> String {
    let items = parse(source).unwrap();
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

/// Asks if there is room for what a function with these parameters puts in the
/// stack, and gives how many bytes it counted.
fn counted_bytes(types: &str, params: &str) -> Option<String> {
    let text = compiled(
        &format!("{types}\nfn f({params}) {{ }}"),
        "a.kri",
        System::Other,
    );
    let (_, rest) = text.split_once("load i64, ptr @kariri_stack_limit\n")?;
    let (_, bytes) = rest.lines().next()?.rsplit_once(", ")?;
    Some(bytes.to_string())
}

/// Records are the only values large enough for a function that calls no other
/// to need room.
#[test]
fn a_function_asks_for_room_when_its_locals_are_large() {
    let fields: Vec<String> = (0..1_000).map(|n| format!("f{n}: Int")).collect();
    let types = format!(
        "type Big = {{ {} }}\ntype Half = {{ {} }}\ntype Pair = {{ half: Half, text: Str }}",
        fields.join(", "),
        fields[..500].join(", ")
    );
    let bigs = |ints: usize| {
        let bigs = (0..8).map(|n| format!("b{n}: Big"));
        let ints = (0..ints).map(|n| format!("i{n}: Int"));
        bigs.chain(ints).collect::<Vec<_>>().join(", ")
    };
    // Eight records of 8,000 bytes and 192 numbers take exactly 64 KB.
    assert_eq!(counted_bytes(&types, &bigs(192)), None);
    let above = counted_bytes(&types, &bigs(193));
    assert_eq!(above.as_deref(), Some("65544"));
    let pairs: Vec<String> = (0..17).map(|n| format!("p{n}: Pair")).collect();
    let nested = counted_bytes(&types, &pairs.join(", "));
    assert_eq!(nested.as_deref(), Some("68272"));
}
