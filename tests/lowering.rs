//! Checks the intermediate representation from the outside: source text in,
//! its text out.

use kariri::check::check;
use kariri::lower::lower;
use kariri::parser::parse;
use std::fs;

fn try_lower(source: &str) -> Result<String, String> {
    let items = parse(source).unwrap();
    let facts = check(&items).unwrap();
    match lower(&items, &facts) {
        Ok(program) => Ok(program.to_string()),
        Err(errors) => {
            let errors: Vec<String> = errors.iter().map(|e| e.render("a.kri", source)).collect();
            Err(errors.join("\n"))
        }
    }
}

/// Compares without the spaces at the start of each line.
#[track_caller]
fn gives(source: &str, expected: &str) {
    let trimmed = |text: &str| {
        let lines: Vec<&str> = text.trim().lines().map(str::trim).collect();
        lines.join("\n")
    };
    let found = try_lower(source).unwrap();
    assert_eq!(trimmed(&found), trimmed(expected), "\n{found}");
}

/// The program and the text in the spec are the same as here.
#[test]
fn the_example_in_the_spec_is_right() {
    let spec = fs::read_to_string("specs/0012-intermediate-representation.md").unwrap();
    let block = |start: &str| {
        let (_, rest) = spec.split_once(start).unwrap();
        rest.split("```").next().unwrap().to_string()
    };
    let expected = block("```text\n");
    assert_eq!(try_lower(&block("```kri\n")).unwrap(), expected);
}

#[test]
fn only_int_arithmetic_can_stop() {
    gives(
        "fn f(a: Int, x: Float) -> Bool { -a / 2 > a && x % 2 < -x }",
        "fn f(%0 a: Int, %1 x: Float) -> Bool
         %2: Bool
         %3: Int
         %4: Int
         %5: Bool
         %6: Float
         %7: Float
         %8: Bool
         b0:
         %3 = neg %0 @1:34
         %4 = div %3, 2 @1:34
         %5 = greater %4, %0
         if %5 goto b1 else b3
         b1:
         %6 = rem %1, 2.0
         %7 = neg %1
         %8 = less %6, %7
         if %8 goto b2 else b3
         b2:
         %2 = true
         goto b4
         b3:
         %2 = false
         goto b4
         b4:
         return %2",
    );
}

#[test]
fn a_condition_runs_only_what_it_needs() {
    gives(
        "fn f(a: Bool, b: Bool, c: Bool) -> Int { if a || !(b && c) { 1 } else { 2 } }",
        "fn f(%0 a: Bool, %1 b: Bool, %2 c: Bool) -> Int
         %3: Int
         b0:
         if %0 goto b3 else b1
         b1:
         if %1 goto b2 else b3
         b2:
         if %2 goto b4 else b3
         b3:
         %3 = 1
         goto b5
         b4:
         %3 = 2
         goto b5
         b5:
         return %3",
    );
}

#[test]
fn a_loop_can_be_left_and_continued() {
    gives(
        "fn f(n: Int) {
           var i = 0
           while true {
             i += 1
             if i == n { continue }
             if i > 9 { return }
             break
           }
         }",
        "fn f(%0 n: Int)
         %1 i: Int
         %2: Bool
         %3: Bool
         b0:
         %1 = 0
         goto b1
         b1:
         if true goto b2 else b9
         b2:
         %1 = add %1, 1 @4:14
         %2 = equal %1, %0
         if %2 goto b3 else b4
         b3:
         goto b1
         b4:
         goto b5
         b5:
         %3 = greater %1, 9
         if %3 goto b6 else b7
         b6:
         return
         b7:
         goto b8
         b8:
         goto b9
         b9:
         return",
    );
}

/// The end of the range is read once, and outside the loop.
#[test]
fn a_range_is_fixed_before_the_loop() {
    gives(
        "fn f() { var n = 3\nfor n in n..n { }\nfor _ in 0..n { n = 0 } }",
        "fn f()
         %0 n: Int
         %1 n: Int
         %2: Int
         %3: Bool
         %4: Int
         %5: Int
         %6: Bool
         b0:
         %0 = 3
         %1 = %0
         %2 = %0
         goto b1
         b1:
         %3 = less %1, %2
         if %3 goto b2 else b4
         b2:
         goto b3
         b3:
         %1 = add %1, 1 @2:10
         goto b1
         b4:
         %4 = 0
         %5 = %0
         goto b5
         b5:
         %6 = less %4, %5
         if %6 goto b6 else b8
         b6:
         %0 = 0
         goto b7
         b7:
         %4 = add %4, 1 @3:10
         goto b5
         b8:
         return",
    );
}

/// The left side is the value from before the right side changed it.
#[test]
fn values_are_read_from_left_to_right() {
    gives(
        "fn f(a: Bool) -> Int { var n = 1\nn - if a { n = 5\n2 } else { n } }",
        "fn f(%0 a: Bool) -> Int
         %1 n: Int
         %2: Int
         %3: Int
         %4: Int
         b0:
         %1 = 1
         %2 = %1
         if %0 goto b1 else b2
         b1:
         %1 = 5
         %3 = 2
         goto b3
         b2:
         %3 = %1
         goto b3
         b3:
         %4 = sub %2, %3 @2:1
         return %4",
    );
}

#[test]
fn arguments_run_as_written_and_defaults_are_functions() {
    gives(
        "fn g(a: Int, b: Int = a + 1, c: Float = 2) -> Int { a }
         fn f() -> Int { g(b: g(1), a: 3) }",
        "fn g.b(%0 a: Int) -> Int
         %1: Int
         b0:
         %1 = add %0, 1 @1:23
         return %1

         fn g.c(%0 a: Int, %1 b: Int) -> Float
         b0:
         return 2.0

         fn g(%0 a: Int, %1 b: Int, %2 c: Float) -> Int
         b0:
         return %0

         fn f() -> Int
         %0: Int
         %1: Float
         %2: Int
         %3: Float
         %4: Int
         b0:
         %0 = call g.b(1)
         %1 = call g.c(1, %0)
         %2 = call g(1, %0, %1)
         %3 = call g.c(3, %2)
         %4 = call g(3, %2, %3)
         return %4",
    );
}

#[test]
fn code_that_never_runs_is_not_written() {
    gives(
        "fn f(a: Bool) -> Int { if a { return 1 } else { return 2 } }
         fn g() -> Int { f(if true { return 1 } else { return 2 }) }",
        "fn f(%0 a: Bool) -> Int
         b0:
         if %0 goto b1 else b2
         b1:
         return 1
         b2:
         return 2

         fn g() -> Int
         %0: Int
         b0:
         if true goto b1 else b2
         b1:
         return 1
         b2:
         return 2",
    );
}

#[test]
fn a_call_without_a_result_assigns_nothing() {
    gives(
        "fn f(n: Int) { if n > 0 { f(n - 1) } }",
        "fn f(%0 n: Int)
         %1: Bool
         %2: Int
         b0:
         %1 = greater %0, 0
         if %1 goto b1 else b2
         b1:
         %2 = sub %0, 1 @1:29
         call f(%2)
         goto b3
         b2:
         goto b3
         b3:
         return",
    );
}

/// Reading a text says `copy`, because the text owns memory.
#[test]
fn texts_are_copied_joined_and_compared() {
    gives(
        "fn f(a: Str, mail: Email, n: Int) -> Str {
           var b = a
           b += \"\\n\" + n.to_str() + mail.to_str()
           if b < a { b } else { \"é\" }
         }",
        "fn f(%0 a: Text, %1 mail: Text, %2 n: Int) -> Text
         %3 b: Text
         %4: Text
         %5: Text
         %6: Text
         %7: Text
         %8: Text
         %9: Text
         %10: Bool
         %11: Text
         b0:
         %3 = copy %0
         %4 = copy %3
         %5 = \"\\n\"
         %6 = to_text %2
         %7 = add copy %5, copy %6
         %8 = add copy %7, copy %1
         %3 = add copy %4, copy %8
         %10 = less copy %3, copy %0
         if %10 goto b1 else b2
         b1:
         %9 = copy %3
         goto b3
         b2:
         %11 = \"é\"
         %9 = copy %11
         goto b3
         b3:
         return copy %9",
    );
}

/// A field is read and changed in its place, without a copy of the record.
#[test]
fn records_are_built_read_and_changed() {
    gives(
        "type Line = { from: Point, name: Str }
         type Point = { x: Int, y: Int = x + 1 }
         fn f(line: Line) -> Int {
           var moved = line
           moved.from.x += 2
           moved.from = Point(x: moved.from.y)
           moved.from.x
         }",
        "record r0 Point(x: Int, y: Int)
         record r1 Line(from: r0, name: Text)

         fn Point.new.y(%0 x: Int) -> Int
         %1: Int
         b0:
         %1 = add %0, 1 @2:42
         return %1

         fn f(%0 line: r1) -> Int
         %1 moved: r1
         %2: Int
         %3: Int
         %4: Int
         %5: Int
         %6: r0
         %7: Int
         b0:
         %1 = copy %0
         %2 = get %1.0.0
         %3 = add %2, 2 @5:12
         set %1.0.0 = %3
         %4 = get %1.0.1
         %5 = call Point.new.y(%4)
         %6 = r0(%4, %5)
         set %1.0 = copy %6
         %7 = get %1.0.0
         return %7",
    );
}

/// An item is read and changed in its place, without a copy of the list.
#[test]
fn lists_are_built_read_and_changed() {
    gives(
        "type P = { x: Int, near: [P] }
         fn f(ps: [P], n: Int) -> Int {
           var all = ps
           all[f(ps, 1)].x = 1
           all.push(all[n - 1])
           all[0].near = []
           all.len + ((1..n) + [n]).len
         }",
        "record r0 P(x: Int, near: l0)
         list l0 [r0]
         list l1 [Int]

         fn f(%0 ps: l0, %1 n: Int) -> Int
         %2 all: l0
         %3: Int
         %4: Int
         %5: r0
         %6: l0
         %7: Int
         %8: l1
         %9: l1
         %10: l1
         %11: Int
         %12: Int
         b0:
         %2 = copy %0
         %3 = call f(copy %0, 1)
         set %2[%3].0 = 1 @4:12
         %4 = sub %1, 1 @5:25
         %5 = get %2[%4] @5:21
         push %2, copy %5
         %6 = l0[]
         set %2[0].1 = copy %6 @6:12
         %7 = length %2
         %8 = l1[1..%1]
         %9 = l1[%1]
         %10 = add copy %8, copy %9
         %11 = length %10
         %12 = add %7, %11 @7:12
         return %12",
    );
}

/// The list is copied before the loop, which then visits the items it had.
#[test]
fn a_loop_goes_through_a_copy_of_the_list() {
    gives(
        "fn f(list: [Int]) { for x in list { } }",
        "list l0 [Int]

         fn f(%0 list: l0)
         %1: l0
         %2: Int
         %3: Int
         %4: Bool
         %5 x: Int
         b0:
         %1 = copy %0
         %2 = length %1
         %3 = 0
         goto b1
         b1:
         %4 = less %3, %2
         if %4 goto b2 else b4
         b2:
         %5 = get %1[%3] @1:30
         goto b3
         b3:
         %3 = add %3, 1 @1:30
         goto b1
         b4:
         return",
    );
}

#[test]
fn a_list_of_emails_is_a_list_of_texts() {
    let source = "fn f(a: [Email], b: [[Email]]) -> [[Str]] { b + [a] }";
    let text = try_lower(source).unwrap();
    assert!(
        text.starts_with("list l0 [Text]\nlist l1 [l0]\n\n"),
        "{text}"
    );
}

/// A case is confirmed by its number, and the last line needs no question.
#[test]
fn a_match_asks_for_one_case_at_a_time() {
    gives(
        "type Shape = dot | box(w: Int, h: Int = w)
         fn f(s: Shape) -> Int {
           match s {
             box(w, 2) => w
             box(_, h) => h
             dot => 0
           }
         }",
        "record r0 Shape.dot()
         record r1 Shape.box(w: Int, h: Int)
         record r2 Shape(case: Int) #0 r0 #1 r1

         fn Shape.box.h(%0 w: Int) -> Int
         b0:
         return %0

         fn f(%0 s: r2) -> Int
         %1: Int
         %2: Int
         %3: Bool
         %4 w: Int
         %5: Int
         %6: Bool
         %7: Int
         %8: Bool
         %9 h: Int
         b0:
         %2 = get %0.0
         %3 = equal %2, 1
         if %3 goto b1 else b3
         b1:
         %4 = get %0#1.0
         %5 = get %0#1.1
         %6 = equal %5, 2
         if %6 goto b2 else b3
         b2:
         %1 = %4
         goto b6
         b3:
         %7 = get %0.0
         %8 = equal %7, 1
         if %8 goto b4 else b5
         b4:
         %9 = get %0#1.1
         %1 = %9
         goto b6
         b5:
         %1 = 0
         goto b6
         b6:
         return %1",
    );
}

/// Only code that can change a variable makes a copy of it first.
#[test]
fn a_list_is_copied_only_when_it_can_change_on_the_way() {
    let copies = |index: &str| {
        let source = format!("fn f(n: Int) -> Int {{\nvar a = [1]\na[{index}] }}");
        let text = try_lower(&source).unwrap();
        text.matches("= copy").count()
    };
    assert_eq!(copies("n + a[-n]"), 0);
    assert_eq!(copies("f(n) + [n][0]"), 0);
    assert_eq!(copies("if n > 0 { a = [2]\n1 } else { 0 }"), 1);
}

/// Records live in the stack, so their size has a limit.
#[test]
fn a_record_has_a_largest_size() {
    let fields = |count: usize| {
        let fields: Vec<String> = (0..count).map(|n| format!("f{n}: Int")).collect();
        format!("type A = {{ {} }}\nfn f(a: A) {{ }}", fields.join(", "))
    };
    assert!(try_lower(&fields(1_000)).is_ok());
    let error = "2:6: the type `A` is too large";
    assert!(try_lower(&fields(1_001)).unwrap_err().contains(error));

    // Each record has two of the one before, so the last has 2^40 values.
    let mut doubles = "type A0 = { x: Int }\n".to_string();
    // Each record has only the one before, but they go very deep.
    let mut deep = doubles.clone();
    for n in 1..=40 {
        let last = n - 1;
        doubles += &format!("type A{n} = {{ a: A{last}, b: A{last} }}\n");
    }
    for n in 1..=20_000 {
        deep += &format!("type A{n} = {{ a: A{} }}\n", n - 1);
    }
    for source in [
        doubles + "fn f(a: A40) { }",
        deep.clone() + "fn f(a: A100) { }",
        deep.clone() + "fn f(a: A20000) { }",
        "type A = { a: A }\nfn f(a: A) { }".to_string(),
        "type A = end | next(a: A)\nfn f(a: A) { }".to_string(),
    ] {
        let error = try_lower(&source).unwrap_err();
        assert!(error.contains("is too large"), "{error}");
        assert!(error.contains("1,000 values"), "{error}");
    }
    assert!(try_lower(&(deep + "fn f(a: A99) { }")).is_ok());
}

#[test]
fn what_cannot_run_yet_says_so() {
    for (source, message) in [
        ("table T { id: Id }", "1:1: `table` cannot run yet"),
        ("cron \"0 3 * * *\" { }", "`cron` cannot run yet"),
        ("queue q() { }", "`queue` cannot run yet"),
        ("actor A { var n = 0 }", "`actor` cannot run yet"),
        ("ai a() -> Int { \"x\" }", "`ai` cannot run yet"),
        ("api /a public { }", "`api` cannot run yet"),
        ("fn f() { max(1, 2) }", "1:10: `max` cannot run yet"),
        ("fn f(t: Id) { }", "a value of type Id cannot run yet"),
        (
            "fn f() -> Int! { 1 }",
            "a value of type Int! cannot run yet",
        ),
        ("fn f() { let a = [1].first }", "`.first` cannot run yet"),
        ("fn f() { let a = [1].sort() }", "`.sort()` cannot run yet"),
        (
            "fn f(a: Str) { let b = a[0] }",
            "an item of this value cannot",
        ),
        ("fn f(a: [Id]) { }", "a value of type Id cannot run yet"),
        ("fn f() { let (a, b) = (1, 2) }", "a tuple cannot run yet"),
        ("fn f() -> Float { 2.0.sqrt() }", "`.sqrt()` cannot run yet"),
        ("fn f(a: Int?) { }", "a value of type Int? cannot run yet"),
        ("fn f(a: Str) -> Int { a.len }", "`.len` cannot run yet"),
        (
            "table T { id: Id }\nfn f(a: T) { }",
            "a value of type T cannot run yet",
        ),
        (
            "type P = { a: Int, b: Time = now() }",
            "`now` cannot run yet",
        ),
        ("fn f() { let a = 2s }", "a duration cannot run yet"),
        ("fn f() { let a = 2 usd }", "money cannot run yet"),
        ("fn f() { let a = {1: 2} }", "a map cannot run yet"),
        ("fn f() { let a = (1, 2) }", "a tuple cannot run yet"),
        ("fn f() { let a = atomic { 1 } }", "`atomic` cannot run yet"),
        ("fn f() { assert true }", "`assert` cannot run yet"),
    ] {
        let error = try_lower(source).expect_err(source);
        assert!(error.contains(message), "{source}\n{error}");
        assert!(error.contains("`kariri check` already verifies it"));
    }
}

#[test]
fn types_and_tests_give_no_code() {
    gives("type P = { x: Int }\ntest \"a\" { assert 1 == 1 }", "");
}

#[test]
fn each_declaration_reports_its_own_error() {
    let error = try_lower("fn a() { max(1, 2) }\nfn b() { min(1, 2) }").unwrap_err();
    assert_eq!(error.matches("cannot run yet").count(), 2, "{error}");
}

/// Each default receives the parameters before it, so a short file could ask
/// for a program that does not fit in memory.
#[test]
fn a_program_has_a_largest_size() {
    let params: Vec<String> = (0..2_000).map(|n| format!("p{n}: Int = {n}")).collect();
    let result = try_lower(&format!("fn f({}) {{ }}", params.join(", ")));
    let error = result.err().unwrap_or_default();
    assert!(error.contains("the program is too large"), "{error}");
}

/// As deep and as long as the parser allows.
#[test]
fn the_tallest_program_does_not_exhaust_the_stack() {
    let sum = vec!["a"; 120].join(" + ");
    let source = format!(
        "fn f(a: Int, b: Bool) -> Int {{\nvar x = {sum}\n{}x = {}a{}{}\nx }}",
        "if b { ".repeat(20),
        "-(".repeat(10),
        ")".repeat(10),
        " }".repeat(20)
    );
    assert!(try_lower(&source).is_ok());
}

/// Damages correct programs and lowers what the checker still accepts.
#[test]
fn damaged_programs_never_crash() {
    let mut sources = vec!["fn g(a: Int, b: Int = a + 1) -> Int { a * b }
fn f(n: Int, ok: Bool) -> Float {
  var x = 1.5
  for i in 0..n { if i % 2 == 0 && !ok { continue } else { x = x * 2 } }
  while x > 9 || ok { x /= 2 break }
  if g(n) > 3 { return -x }
  x
}
type T = { x: Int, ts: [T] = [] }
fn h(a: [T], n: Int) -> [[Int]] {
  var b = a + [T(x: 1)]
  for t in b { if t.x > n { b[n].ts.push(t) } }
  b[-1].ts[0].x += b.len
  if b == a { [[], [1]] } else { [1..n] }
}
type S = dot | box(w: Int, s: [S] = [])
fn m(s: S, n: Int) -> S {
  while s is box(w, t) && w < n { return t[0] }
  match n { 1 => box(w: n)
  k => match s { box(3, _) => dot
  box(w, _) => box(w: k + w)
  dot => s } }
}"
    .replace(" break", "\nbreak")];
    for entry in fs::read_dir("examples").unwrap() {
        sources.push(fs::read_to_string(entry.unwrap().path()).unwrap());
    }
    let mut lowered = 0;
    for source in sources {
        for (at, c) in source.char_indices() {
            let (before, after) = source.split_at(at);
            let damaged = format!("{before}{}", &after[c.len_utf8()..]);
            let Ok(items) = parse(&damaged) else { continue };
            let Ok(facts) = check(&items) else { continue };
            match lower(&items, &facts) {
                Ok(program) => {
                    lowered += 1;
                    assert_eq!(Ok(program), lower(&items, &facts));
                }
                Err(errors) => assert!(
                    errors.iter().all(|e| !e.message.contains("mistake")),
                    "{damaged}\n{errors:?}"
                ),
            }
        }
    }
    assert!(lowered > 50, "only {lowered} programs");
}
