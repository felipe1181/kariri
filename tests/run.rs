//! Runs programs with `kariri run`, as a person would, and reads what they show.
//! Each one is also compiled with `kariri build`, and must do exactly the same.

use std::path::PathBuf;
use std::process::{Command, Output};

/// Puts a program in a file of its own, whose name appears in errors.
fn file(name: &str, source: &str) -> PathBuf {
    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR"));
    let path = folder.join(format!("{name}.kri"));
    std::fs::write(&path, source).unwrap();
    path
}

fn kariri() -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_kariri"));
    command.current_dir(env!("CARGO_TARGET_TMPDIR"));
    command
}

#[track_caller]
fn run(name: &str, source: &str) -> Output {
    file(name, source);
    let file = format!("{name}.kri");
    let ran = kariri().args(["run", &file]).output().unwrap();
    let kept = build_and_start(name, &file);
    assert_eq!(text(&kept.stdout), text(&ran.stdout), "{source}");
    assert_eq!(text(&kept.stderr), text(&ran.stderr), "{source}");
    assert_eq!(kept.status.code(), ran.status.code(), "{source}");
    ran
}

/// Gives the errors of `kariri build` when there is no program to start.
fn build_and_start(name: &str, file: &str) -> Output {
    let built = kariri().args(["build", file]).output().unwrap();
    if !built.status.success() {
        return built;
    }
    let program = format!("{name}{}", std::env::consts::EXE_SUFFIX);
    let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(program);
    Command::new(path).output().unwrap()
}

/// The text without the line breaks of Windows.
fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).replace("\r\n", "\n")
}

#[track_caller]
fn shows(name: &str, source: &str, expected: &str) {
    let output = run(name, source);
    assert_eq!(text(&output.stderr), "", "{source}");
    let lines: Vec<&str> = expected.split_whitespace().collect();
    let shown = text(&output.stdout);
    assert_eq!(shown.lines().collect::<Vec<_>>(), lines);
    assert_eq!(output.status.code(), Some(0));
}

/// Checks what was shown before the program stopped, and its error.
#[track_caller]
fn stops(name: &str, source: &str, shown: &str, error: &str) {
    let output = run(name, source);
    assert_eq!(text(&output.stdout), shown, "{source}");
    assert_eq!(text(&output.stderr), error, "{source}");
    assert_eq!(output.status.code(), Some(1));
}

#[test]
fn every_operator_gives_the_right_value() {
    shows(
        "operators",
        "fn show(a: Int, b: Int, x: Float, y: Float) {
           print(a + b)\nprint(a - b)\nprint(a * b)\nprint(a / b)\nprint(a % b)\nprint(-a)
           print(a == b)\nprint(a != b)\nprint(a < b)
           print(a <= b)\nprint(a > b)\nprint(a >= b)
           print(x + y)\nprint(x - y)\nprint(x * y)\nprint(x / y)\nprint(x % y)\nprint(-x)
           print(x == y)\nprint(x != y)\nprint(x < y)
           print(x <= y)\nprint(x > y)\nprint(x >= y)
           print(!(a < b))\nprint((a < b) == (x < y))
         }
         fn main() { show(-7, 2, 7.5, 2.0) }",
        "-5 -9 -14 -3 -1 7 false true true true false false
         9.5 5.5 15.0 3.75 1.5 -7.5 false true false false true true
         false false",
    );
}

/// What is equal, and what is not a number, are the limits of a comparison.
#[test]
fn comparisons_are_right_at_their_limits() {
    shows(
        "limits",
        "fn show(a: Int, x: Float, y: Float) {
           print(a == a)\nprint(a != a)\nprint(a < a)\nprint(a <= a)\nprint(a > a)\nprint(a >= a)
           print(x == y)\nprint(x != y)\nprint(x < y)\nprint(x <= y)\nprint(x > y)\nprint(x >= y)
         }
         fn main() {
           show(3, 0.0 / 0.0, 1.0)
           print(1.0 / 0.0)
           print(9223372036854775806 + 1)
           print(-9223372036854775807 - 1)
         }",
        "true false false true false true
         false true false false false false
         inf 9223372036854775807 -9223372036854775808",
    );
}

#[test]
fn loops_conditions_and_calls_work_together() {
    shows(
        "together",
        "fn fib(n: Int) -> Int { if n < 2 { n } else { fib(n - 1) + fib(n - 2) } }
         fn collatz(limit: Int) -> Int {
           var best = 0
           for start in 1..limit {
             var n = start
             var steps = 0
             while n != 1 {
               n = if n % 2 == 0 { n / 2 } else { n * 3 + 1 }
               steps += 1
             }
             if steps > best { best = steps }
           }
           best
         }
         fn primes(max: Int, first: Int = 2) -> Int {
           var count = 0
           for n in first..max {
             var is_prime = true
             var by = 2
             while by * by <= n {
               if n % by == 0 { is_prime = false\nbreak }
               by += 1
             }
             if !is_prime { continue }
             count += 1
           }
           count
         }
         fn main() {
           print(fib(20))
           print(collatz(1000))
           print(primes(100))
           print(primes(100, first: 50))
           var x = 10
           let y = x - if x > 3 || x / 0 == 1 { x = 4\n1 } else { 2 }
           print(x)
           print(y)
           print(sub(x, if x == 4 { x = 1\n2 } else { 0 }))
           x += 9\nprint(x)\nx -= 3\nprint(x)\nx *= 4\nprint(x)\nx /= 5\nprint(x)
         }
         fn sub(a: Int, b: Int) -> Int { a - b }",
        "6765 178 25 10 4 9 2 10 7 28 5",
    );
}

/// Checks the whole output, because a text can have spaces and line breaks.
#[track_caller]
fn writes(name: &str, source: &str, expected: &str) {
    let output = run(name, source);
    assert_eq!(text(&output.stderr), "", "{source}");
    assert_eq!(text(&output.stdout), expected);
    assert_eq!(output.status.code(), Some(0));
}

#[test]
fn a_text_is_written_as_it_is() {
    writes(
        "hello",
        "fn main() { print(\"hello\")\nprint(\"\")\nprint(\"olá \\\"%s\\\" \\\\00\\n\\t😀\") }",
        "hello\n\nolá \"%s\" \\00\n\t😀\n",
    );
}

#[test]
fn texts_can_be_joined_kept_and_given_back() {
    writes(
        "join",
        "fn greet(name: Str, mark: Str = \"!\") -> Str { \"Hi, \" + name + mark }
         fn main() {
           var a = greet(\"Ana\")
           let before = a
           a += \" Bye\"
           print(a)\nprint(before)
           print(greet(mark: \"?\", name: \"\"))
           var line = \"\"
           for i in 0..5 { line += i.to_str() }
           print(line)
           print(a + if a == before { \"\" } else { a = \"changed\"\n\".\" })
         }",
        "Hi, Ana! Bye\nHi, Ana!\nHi, ?\n01234\nHi, Ana! Bye.\n",
    );
}

#[test]
fn numbers_become_the_text_that_print_shows() {
    writes(
        "to_str",
        "fn main() {
           print((-9223372036854775807 - 1).to_str() + \"|\" + 2.0.to_str() + \"|\" + (0.1 + 0.2).to_str())
           print(true.to_str() + false.to_str() + \"same\".to_str())
         }",
        "-9223372036854775808|2.0|0.30000000000000004\ntruefalsesame\n",
    );
}

/// By character, so a capital comes before a small letter, and an accent after.
#[test]
fn texts_have_an_order() {
    shows(
        "order",
        "fn show(a: Str, b: Str) {
           print(a == b)\nprint(a != b)\nprint(a < b)\nprint(a <= b)\nprint(a > b)\nprint(a >= b)
         }
         fn main() {
           show(\"a\", \"ab\")\nshow(\"é\", \"z\")\nshow(\"B\", \"B\")\nshow(\"\", \"A\")
           print(\"B\" < \"a\")
         }",
        "false true true true false false
         false true false false true true
         true false false true false true
         false true true true false false
         true",
    );
}

#[test]
fn an_error_stops_the_program_at_its_place() {
    let smallest = "let low = -9223372036854775807 - 1\n";
    let big = "let big = 9223372036854775807\n";
    let overflow = "the result does not fit in Int";
    for (name, before, code, reason) in [
        ("add", big, "print(big + 1)", overflow),
        ("subtract", smallest, "print(low - 1)", overflow),
        ("multiply", big, "print(big * 2)", overflow),
        ("negate", smallest, "print(-low)", overflow),
        ("divide", smallest, "print(low / -1)", overflow),
        ("remainder", smallest, "print(low % -1)", overflow),
        (
            "by_zero",
            "let zero = 0\n",
            "print(1 / zero)",
            "division by zero",
        ),
        (
            "rest_by_zero",
            "let zero = 0\n",
            "print(1 % zero)",
            "division by zero",
        ),
    ] {
        let source = format!("fn main() {{\nprint(1)\n{before}{code}\nprint(2) }}");
        let error = format!("{name}.kri:4:7: {reason}\n");
        stops(name, &source, "1\n", &error);
    }
}

#[test]
fn calls_nested_too_deep_stop_with_a_message() {
    stops(
        "deep",
        "fn down(n: Int) -> Int { down(n + 1) + 1 }\nfn main() { print(1)\nprint(down(0)) }",
        "1\n",
        "error: the program ran out of stack\n",
    );
}

#[test]
fn deep_calls_that_fit_are_allowed() {
    shows(
        "fits",
        "fn sum(n: Int) -> Int { if n == 0 { 0 } else { n + sum(n - 1) } }
         fn main() { print(sum(100000)) }",
        "5000050000",
    );
}

/// Its locals take more than a page, so the stack must be touched in order.
#[test]
fn a_function_can_have_many_variables() {
    let declare: String = (0..2_000)
        .map(|n| format!("var v{n} = n + {n}\n"))
        .collect();
    let add: String = (0..2_000)
        .map(|n| format!("n = n + v{n}\nv{n} = n\n"))
        .collect();
    let source = format!(
        "fn many(start: Int) -> Int {{\nvar n = start\n{declare}{add}n }}
         fn main() {{ print(many(1)) }}"
    );
    // One, and then 1 + 0, 1 + 1, 1 + 2 and so on.
    shows("many", &source, "2001001");
}

#[test]
fn a_program_that_cannot_start_says_why() {
    let takes = "main takes nothing and returns nothing or Unit!";
    for (name, source, message) in [
        (
            "no_main",
            "fn f() { }",
            "no_main.kri:1:1: this file has no main function",
        ),
        ("params", "\nfn main(n: Int) { }", takes),
        ("result", "fn main() -> Int { 1 }", takes),
        ("wrong", "fn main() { x }", "unknown name `x`"),
        ("syntax", "fn main( { }", "syntax.kri:1:10: expected"),
        (
            "later",
            "fn main() { let a = [1] }",
            "a list cannot run yet",
        ),
        ("unit", "fn main() -> Unit! { }", "Unit! cannot run yet"),
    ] {
        let output = run(name, source);
        let error = text(&output.stderr);
        assert!(
            error.starts_with("error: ") && error.contains(message),
            "{error}"
        );
        assert_eq!(output.status.code(), Some(1));
        assert_eq!(text(&output.stdout), "");
    }
}

/// The name goes into the program, so it could try to become code.
#[test]
fn a_strange_file_name_is_only_a_name() {
    let name = if cfg!(windows) {
        "é$(x) %s;'"
    } else {
        "é\"\\00 $(x) %s;'\nret"
    };
    let error = format!("{name}.kri:1:19: division by zero\n");
    stops(name, "fn main() { print(1 / 0) }", "", &error);
}

#[test]
fn without_clang_it_says_how_to_install_it() {
    file("alone", "fn main() { }");
    let output = kariri().args(["run", "alone.kri"]).env("PATH", "").output();
    let error = text(&output.unwrap().stderr);
    assert!(
        error.contains("kariri run needs clang, and it was not found\n  help: install"),
        "{error}"
    );
}

#[test]
fn nothing_is_left_behind() {
    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("temporary");
    std::fs::create_dir_all(&folder).unwrap();
    file("clean", "fn main() { print(1 / 0) }");
    let mut command = kariri();
    // Linux and macOS read the first, and Windows the second.
    command.env("TMPDIR", &folder).env("TMP", &folder);
    let output = command.args(["run", "clean.kri"]).output().unwrap();
    assert!(text(&output.stderr).contains("division by zero"));
    assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 0);
}

/// The program that the README tells a newcomer to run.
#[test]
fn the_first_example_runs() {
    let source = std::fs::read_to_string("examples/primes.kri").unwrap();
    shows("primes", &source, "2 3 5 7 11 13 17 19");
}
