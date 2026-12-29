//! Checks the language from the outside: source text in, tree or error out.

use kariri::ast::{Access, ExprKind, ItemKind, StmtKind, Type, TypeBody};
use kariri::parser::parse;
use kariri::token::Symbol;
use std::fs;

fn examples() -> Vec<(String, String)> {
    fs::read_dir("examples")
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .map(|path| {
            let source = fs::read_to_string(&path).unwrap();
            (path.display().to_string(), source)
        })
        .collect()
}

fn item(source: &str) -> ItemKind {
    match parse(source) {
        Ok(mut items) => items.remove(0).kind,
        Err(error) => panic!("{}", error.render("test.kri", source)),
    }
}

/// Parses one expression, placed as the body of a function.
fn expression(source: &str) -> ExprKind {
    let ItemKind::Function(function) = item(&format!("fn f() {{\n{source}\n}}")) else {
        panic!("not a function");
    };
    match function.body.into_iter().next().unwrap().kind {
        StmtKind::Expr(expr) => expr.kind,
        other => panic!("not an expression: {other:?}"),
    }
}

fn error(source: &str) -> String {
    parse(source).unwrap_err().render("test.kri", source)
}

#[test]
fn every_example_is_valid() {
    let examples = examples();
    assert!(!examples.is_empty());
    for (path, source) in examples {
        if let Err(error) = parse(&source) {
            panic!("{}", error.render(&path, &source));
        }
    }
}

/// Damaged input must give an error, never a crash.
#[test]
fn damaged_examples_never_crash() {
    for (_, source) in examples() {
        for (at, c) in source.char_indices() {
            let (before, after) = source.split_at(at);
            let _ = parse(before);
            let _ = parse(after);
            let _ = parse(&format!("{before}{}", &after[c.len_utf8()..]));
            for extra in ["{", "}", "(", ")", "?", "=>", "\"", "\n"] {
                let _ = parse(&format!("{before}{extra}{after}"));
            }
        }
    }
}

#[test]
fn hostile_nesting_and_length_are_refused() {
    let many = 100_000;
    for body in [
        "(".repeat(many),
        "[".repeat(many),
        "-".repeat(many),
        "if a {} else ".repeat(many),
        "x => ".repeat(many),
        "{ ".repeat(many),
    ] {
        let error = error(&format!("fn f() {{\n{body}"));
        let start: String = error.chars().take(80).collect();
        assert!(error.contains("nested too deeply"), "{start}");
    }
    for body in ["1 + ".repeat(many), format!("a{}", ".b".repeat(many))] {
        assert!(error(&format!("fn f() {{\n{body}\n}}")).contains("too long"));
    }
    let ty = "[".repeat(many);
    assert!(error(&format!("type A = {ty}")).contains("nested too deeply"));
}

#[test]
fn multiplication_binds_tighter_than_addition() {
    let ExprKind::Binary {
        operator, right, ..
    } = expression("1 + 2 * 3")
    else {
        panic!("not a binary expression");
    };
    assert_eq!(operator, Symbol::Plus);
    assert!(matches!(
        right.kind,
        ExprKind::Binary {
            operator: Symbol::Star,
            ..
        }
    ));
}

#[test]
fn subtraction_groups_to_the_left() {
    let ExprKind::Binary { left, .. } = expression("9 - 4 - 1") else {
        panic!("not a binary expression");
    };
    assert!(matches!(left.kind, ExprKind::Binary { .. }));
}

#[test]
fn a_leading_dot_continues_the_line_above() {
    assert!(matches!(
        expression("list\n  .take(2)"),
        ExprKind::Call { .. }
    ));
}

#[test]
fn literals_carry_their_unit() {
    assert_eq!(expression("90d"), ExprKind::Duration("90d".into()));
    assert_eq!(expression("0.02 usd"), ExprKind::Money("0.02".into()));
    assert_eq!(expression("\"a\\n\\\"b\""), ExprKind::Text("a\n\"b".into()));
}

#[test]
fn match_accepts_values_names_and_blocks() {
    let source = "match x {\n 1 => \"one\"\n some(y) => { y }\n none => (1, 2)\n _ => -1\n}";
    let ExprKind::Match { arms, .. } = expression(source) else {
        panic!("not a match");
    };
    assert_eq!(arms.len(), 4);
}

#[test]
fn if_chains_and_lambdas_parse() {
    let source = "if a { 1 } else if !b { 2 } else { 3 }";
    assert!(matches!(expression(source), ExprKind::If { .. }));
    assert!(matches!(
        expression("(a, b) => a + b"),
        ExprKind::Lambda { params, .. } if params.len() == 2
    ));
}

#[test]
fn statements_parse() {
    let source = "fn f() -> Int {\n var n = 0\n while n < 9 { n += 1 }\n return n\n}";
    let ItemKind::Function(function) = item(source) else {
        panic!("not a function");
    };
    assert_eq!(function.body.len(), 3);
}

#[test]
fn case_tells_maps_records_and_variants_apart() {
    let body = |source| match item(source) {
        ItemKind::Type { body, .. } => body,
        other => panic!("not a type: {other:?}"),
    };
    assert!(matches!(
        body("type A = {Str: Int}"),
        TypeBody::Alias(Type::Map(..))
    ));
    assert!(matches!(
        body("type A = { size: Int }"),
        TypeBody::Alias(Type::Record(..))
    ));
    assert!(matches!(
        body("type A = cash | card(number: Str)"),
        TypeBody::Variants(variants) if variants.len() == 2
    ));
}

#[test]
fn an_api_must_say_who_can_call_it() {
    assert!(error("api /a {\n}").contains("`auth name` or `public`"));
    let ItemKind::Api(api) = item("api /a auth user {\n}") else {
        panic!("not an api");
    };
    assert_eq!(api.access, Access::Auth("user".into()));
}

#[test]
fn an_error_shows_the_place_the_line_and_the_fix() {
    assert_eq!(
        error("fn f(a: int) {}"),
        "test.kri:1:9: expected a type, found `int`\n  \
         fn f(a: int) {}\n  \
         help: type names start with a capital letter"
    );
}

#[test]
fn mistakes_are_explained() {
    for (source, message) in [
        ("fn f() { 12x }", "invalid number"),
        ("fn f() { \"abc }", "missing its closing"),
        ("fn f() { \"\\q\" }", "unknown escape"),
        ("fn f() { a ; b }", "unexpected character `;`"),
        ("fn f() { a) }", "`)` does not close `{`"),
        ("}", "closes nothing"),
        ("fn f() { 1 = 2 }", "cannot be assigned to"),
        ("fn f() { a?.b = 2 }", "cannot be assigned to"),
        ("fn f() { let a = 1 let b = 2 }", "expected end of line"),
        ("fn f() { (1) => 2 }", "only names can come before"),
        ("fn f() { () }", "a value inside the parentheses"),
        ("fn f() { for a of b {} }", "expected `in`"),
        ("fn f(", "found end of file"),
        ("ai f() -> Str {\n}", "has no instruction"),
        ("ai f() {\n}", "says what it returns"),
        ("actor A {\n let a = 1\n}", "expected `var` or `fn`"),
        ("api /a public {\n fetch () {}\n}", "expected get, post"),
        ("cron 3 {}", "expected a schedule"),
        ("let a = 1", "expected a declaration"),
        ("type A = Str(a..2)", "the smallest value"),
        ("fn f() { match a { + => 1 } }", "expected a pattern"),
    ] {
        let error = error(source);
        assert!(error.contains(message), "{source}\n{error}");
    }
}
