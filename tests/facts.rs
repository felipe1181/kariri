//! Checks what the checker hands over about each expression.

use kariri::ast::{Expr, ExprId, ExprKind, Item, ItemKind, Stmt, StmtKind};
use kariri::check::{check, Facts, Meaning};
use kariri::parser::parse;

const DECLARATIONS: &str = "
type Level = low | high
type Alert = low | loud(volume: Int)
type Point = { x: Int, y: Int = 0 }
table User {
  id: Id
  name: Str
}
actor Counter {
  var total = 0
}
fn double(n: Int) -> Int { n * 2 }
";

/// Checks a function with these lines and gives its body and the facts.
fn body(lines: &str) -> (Vec<Stmt>, Facts) {
    let source = format!("{DECLARATIONS}fn test(ns: [Int], user: User?) -> Unit! {{\n{lines}\n}}");
    let mut items: Vec<Item> = parse(&source).unwrap();
    let facts = check(&items).unwrap_or_else(|errors| panic!("{lines}\n{errors:?}"));
    match items.pop().unwrap().kind {
        ItemKind::Function(function) => (function.body, facts),
        other => panic!("{other:?}"),
    }
}

/// The value given to the variable of the last line.
fn last_value(body: Vec<Stmt>) -> Expr {
    match body.into_iter().last().unwrap().kind {
        StmtKind::Bind(binding) => binding.value,
        other => panic!("{other:?}"),
    }
}

fn ty(facts: &Facts, id: ExprId) -> String {
    facts.ty(id).map_or("nothing".into(), ToString::to_string)
}

#[test]
fn a_value_has_the_type_that_was_found() {
    for (line, expected) in [
        ("let a = 1", "Int"),
        ("let a: Float = 1", "Float"),
        ("let a = 2 * 0.5", "Float"),
        ("let a = 1 < 2 && true", "Bool"),
        ("let a = ns.map(n => n > 0)", "[Bool]"),
        ("let a: Level = low", "Level"),
        ("let a = user?.name.len", "Int?"),
        ("let a: [Int] = []", "[Int]"),
        ("let a: [Int]? = []", "[Int]"),
        ("let a: [Int]? = if true { [] } else { none }", "[Int]?"),
        ("let a: [Float] = [1, 2]", "[Float]"),
        ("let a: [Int]? = match 1 { 1 => []\n _ => none }", "[Int]?"),
    ] {
        let (body, facts) = body(line);
        assert_eq!(ty(&facts, last_value(body).id), expected, "{line}");
    }
}

#[test]
fn a_number_beside_a_float_is_a_float() {
    let (body, facts) = body("let a = 2 * 0.5");
    let ExprKind::Binary { left, .. } = last_value(body).kind else {
        panic!("expected an operator");
    };
    assert_eq!(ty(&facts, left.id), "Float");
}

#[test]
fn a_step_after_a_safe_dot_keeps_its_own_type() {
    let (body, facts) = body("let a = user?.name.len");
    let ExprKind::Field { value, .. } = last_value(body).kind else {
        panic!("expected a field");
    };
    assert_eq!(ty(&facts, value.id), "Str");
}

#[test]
fn conditions_and_places_have_types() {
    let lines = "var p = Point(x: 1)\nvar m = {1: 2}\n\
                 p.x = 2\nm[1] = 3\nwhile user is some(u) && u.name == \"a\" { break }";
    let (body, facts) = body(lines);
    let found: Vec<String> = body
        .iter()
        .filter_map(|statement| match &statement.kind {
            StmtKind::Assign { target, .. } => Some(ty(&facts, target.id)),
            StmtKind::While { condition, .. } => Some(ty(&facts, condition.id)),
            _ => None,
        })
        .collect();
    assert_eq!(found, ["Int", "Int", "Bool"]);
}

#[test]
fn a_name_has_the_meaning_that_was_found() {
    let variant = |owner: &str| Meaning::Variant(owner.into());
    for (line, expected) in [
        ("let a = ns", Meaning::Variable),
        ("let double = 1\nlet a = double", Meaning::Variable),
        ("let a: Level = low", variant("Level")),
        ("let a: Alert = low", variant("Alert")),
        ("let a = loud(volume: 1)", variant("Alert")),
        ("let a = double(1)", Meaning::Function),
        ("let a = max(1, 2)", Meaning::Builtin),
        ("let a = Point(x: 1)", Meaning::Constructor),
        ("let a = User.count()?", Meaning::Table),
        ("let a = Counter.at(\"x\")", Meaning::Actor),
        ("let a = http.get(\"x\")?", Meaning::Module),
    ] {
        let (body, facts) = body(line);
        let mut expr = last_value(body);
        while let ExprKind::Call { callee: next, .. }
        | ExprKind::Field { value: next, .. }
        | ExprKind::Try(next) = expr.kind
        {
            expr = *next;
        }
        assert_eq!(facts.meaning(expr.id), Some(&expected), "{line}");
    }
}

#[test]
fn a_function_passed_by_name_has_a_meaning() {
    let (body, facts) = body("let a = ns.map(double)");
    let ExprKind::Call { args, .. } = last_value(body).kind else {
        panic!("expected a call");
    };
    assert_eq!(facts.meaning(args[0].value.id), Some(&Meaning::Function));
}
