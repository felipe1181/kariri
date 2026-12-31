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

#[test]
fn records_are_values() {
    writes(
        "records",
        "type Point = { x: Int, y: Int = x * 2 }
         type Line = { name: Str, from: Point, to: Point = Point(x: 9), width: Float = 0.5 }
         fn moved(line: Line, by: Int) -> Line {
           var out = line
           out.to.x += by
           out.from = Point(y: 1, x: by)
           out.name += \"'\"
           out
         }
         fn show(line: Line) {
           print(line.name + \" \" + line.from.x.to_str() + \" \" + line.from.y.to_str())
           print(line.to.x.to_str() + \" \" + line.to.y.to_str() + \" \" + line.width.to_str())
         }
         fn main() {
           let a = Line(from: Point(x: 1), name: \"a\")
           show(moved(a, 5))
           show(a)
           print(moved(a, 3).to.x)
           var p = a.from
           print(p.x + if true { p.x = 40\np.x } else { 0 })
         }",
        "a' 5 1\n14 18 0.5\na 1 2\n9 18 0.5\n12\n41\n",
    );
}

#[test]
fn records_are_equal_when_every_field_is() {
    shows(
        "equal",
        "type In = { text: Str, ok: Bool }
         type Out = { number: Float, inner: In, count: Int }
         fn new(text: Str = \"a\", ok: Bool = true, number: Float = 1.0, count: Int = 1) -> Out {
           Out(number, inner: In(text, ok), count)
         }
         fn main() {
           let a = new()
           print(a == new(text: \"\" + \"a\"))
           print(a != new())
           print(a == new(text: \"b\"))
           print(a == new(ok: false))
           print(a == new(number: 2.0))
           print(a == new(count: 2))
           print(a != new(count: 2))
           print(new(number: 0.0 / 0.0) == new(number: 0.0 / 0.0))
         }",
        "true false false false false false true false",
    );
}

/// Each call takes 16 KB or more, which must count against the limit.
#[test]
fn large_records_never_pass_the_end_of_the_stack() {
    let list = |field: fn(usize) -> String| (0..1_000).map(field).collect::<Vec<_>>().join(", ");
    let fields = list(|n| format!("f{n}: Int"));
    let values = list(|n| format!("f{n}: n + {n}"));
    let source = format!(
        "type Big = {{ {fields} }}
         fn new(n: Int) -> Big {{ Big({values}) }}
         fn last(big: Big) -> Int {{
           var a = big\na.f0 += 1\nvar b = a\nb.f1 += a.f0\nvar c = b\nc.f2 += b.f1
           var d = c\nd.f3 += c.f2\nvar e = d\ne.f4 += d.f3\nvar f = e\nf.f5 += e.f4
           var g = f\ng.f6 += f.f5\nvar h = g\nh.f7 += g.f6\nvar i = h\ni.f999 += h.f7
           if a == i {{ 0 }} else {{ i.f999 }}
         }}
         fn down(big: Big, n: Int) -> Int {{
           if n == 0 {{ return last(big) }}
           var next = big
           next.f999 += 1
           down(next, n - 1) + if next == big {{ 1 }} else {{ 0 }}
         }}
         fn main() {{ print(down(new(0), 100))\nprint(down(new(0), 1000000)) }}"
    );
    // The last field, one for each call, and then 1 and all numbers up to 7.
    let shown = format!("{}\n", 999 + 100 + 1 + 28);
    let error = "error: the program ran out of stack\n";
    stops("large", &source, &shown, error);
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
fn a_list_is_a_value() {
    shows(
        "lists",
        "type Box = { name: Str, tags: [Str] = [] }
         fn longer(list: [Int]) -> [Int] {
           var new = list\nnew.push(9)\nnew
         }
         fn main() {
           var a = [1, 2, 3]
           let b = a
           a[0] = 10\na[-1] += 5\na.push(4)
           print(a == [10, 2, 8, 4])\nprint(b == [1, 2, 3])
           print(longer(b).len)\nprint(b.len)
           var rows = [[1], [2, 3]]
           let before = rows
           rows[1][0] = 7\nrows[0].push(5)
           print(before == [[1], [2, 3]])\nprint(rows == [[1, 5], [7, 3]])
           var box = Box(name: \"a\")
           let old = box
           box.tags.push(\"x\")\nbox.tags.push(box.name + \"y\")
           print(old.tags.len)\nprint(box.tags[1])
           let later = box
           box.tags.push(\"z\")
           print(later.tags.len)
           var boxes = [box, old]
           let joined = boxes + boxes
           boxes[0].tags[0] = \"new\"
           print(box.tags[0])\nprint(boxes[0].tags[0])\nprint(joined[2].tags[0])
           rows.push(rows[0])\nrows[2][0] = 0
           print(rows[0][0])
         }",
        "true true 4 3 true true 0 ay 2 x new x 1",
    );
}

/// A record can hold a list of itself, and the same list can be in many places.
#[test]
fn a_tree_is_a_value() {
    shows(
        "tree",
        "type Node = { id: Int, kids: [Node] }
         fn main() {
           var node = Node(id: 1, kids: [])
           for id in 2..5 { node = Node(id: id, kids: [node, node]) }
           let old = node
           node.kids[0].kids[1].id = 99
           print(old == node)
           print(old.kids[0].kids[1].id)
           print(node.kids[0].kids[1].id)
           print(node.kids[1].kids[1].id)
           node.kids.push(node)
           print(node.kids[2].kids.len)
         }",
        "false 2 99 2 2",
    );
}

const SHAPES: &str = "
type Level = low | mid | high
type Shape = dot | circle(r: Float) | box(w: Int, h: Int = w * 2) | group(name: Str, all: [Shape])
type Card = { shape: Shape, level: Level = mid }
fn area(shape: Shape) -> Float {
  match shape {
    dot => 0.0
    circle(r) => r * r * 3
    box(_, 5) => 5.5
    box(w, h) => if w * h > 10 { 10.5 } else { 1.5 }
    group(_, all) => {
      var total = 0.0
      for shape in all { total += area(shape) }
      total
    }
  }
}
";

#[test]
fn a_match_runs_the_first_line_that_fits() {
    let source = "fn name(n: Int) -> Str {
           match n {
             1 => \"one\"
             2 => \"two\"
             other => other.to_str() + \"!\"
           }
         }
         fn rank(level: Level) -> Int {
           match level {
             low => 1
             mid => { return 20 }
             high => 3
           }
         }
         fn main() {
           print(area(dot))\nprint(area(circle(r: 2)))\nprint(area(box(w: 1, h: 5)))
           print(area(box(w: 3)))\nprint(area(box(w: 1)))
           print(area(group(name: \"g\", all: [dot, circle(r: 1), box(w: 1)])))
           print(name(1) + name(2) + name(7))
           print(rank(low))\nprint(rank(mid))\nprint(rank(high))
           match \"b\" {
             \"a\" => print(1)
             \"b\" => print(2)
             _ => print(3)
           }
           let empty = match 1 == 1 {
             true => []
             false => [1]
           }
           print(empty.len)
         }";
    let source = format!("{SHAPES}{source}");
    shows(
        "match",
        &source,
        "0.0 12.0 5.5 10.5 1.5 4.5 onetwo7! 1 20 3 2 0",
    );
}

#[test]
fn a_variant_is_a_value() {
    let source = "fn main() {
           var a = group(name: \"g\", all: [dot])
           let old = a
           var both = [a, a]
           both[0] = box(w: 1)
           print(both[1] == a)\nprint(both[0] == a)\nprint(both[0] == box(w: 1, h: 3))
           if a is group(_, all) {
             var more = all
             more.push(dot)
             a = group(name: \"g\", all: more)
           }
           print(a == old)\nprint(old == group(name: \"g\", all: [dot]))
           var card = Card(shape: a)
           let before = card
           card.level = high
           print(card == before)\nprint(card.shape == before.shape)
           print(before.level == mid)
         }";
    let source = format!("{SHAPES}{source}");
    shows(
        "variants",
        &source,
        "true false false false true false true true",
    );
}

#[test]
fn a_condition_can_ask_for_a_variant() {
    let source = "fn main() {
           let n = 9
           let shape = box(w: 1)
           if shape is box(n, h) && h > n { print(n + h) } else { print(n) }
           if shape is box(n, 3) { print(n) } else { print(n) }
           print(shape is dot || shape is box(_, 2))\nprint(!(shape is dot))
           var i = 0
           while i is 0 || i is 1 { i += 1 }
           print(i)
           var now = circle(r: 1)
           while now is circle(r) && r < 3 { now = circle(r: r + 1) }
           print(area(now))
         }";
    let source = format!("{SHAPES}{source}");
    shows("is", &source, "3 9 true true 2 27.0");
}

#[test]
fn an_empty_list_takes_the_type_around_it() {
    shows(
        "empty",
        "fn nothing() -> [Int] { [] }
         fn pick(ok: Bool) -> [Int] { if ok { [] } else { [1] } }
         fn early(n: Int) -> [Str] { if n > 0 { return [] } else { return [\"a\"] } }
         fn count(emails: [Email] = []) -> Int { emails.len }
         fn main() {
           var a = [1]
           a = []
           print(a == [])\nprint([] == a)\nprint([[], [1]] == [[1], []])
           print(nothing() == pick(true))\nprint(pick(false).len)
           print(early(1).len + early(0).len)\nprint(count())
           a += [1, 2]\na += []
           print(a + [] == [1, 2])
           let both: [Int] = [] + []
           let one = if a.len == 2 { [] } else { [1] }
           print(both == one)
           let other = if a.len == 2 { [1] } else { [] }
           print(other.len)\nprint([[]] == [both])
           let halves: [Float] = [1, 0.5]
           print(halves[0])
           var rows: [[Float]] = [[], []]
           rows[0].push(1.5)
           print(rows[0][0])\nprint(rows[1].len)
         }",
        "true true false true 1 1 0 true true 1 true 1.0 1.5 0",
    );
}

#[test]
fn a_loop_visits_the_items_that_the_list_had() {
    shows(
        "visits",
        "fn main() {
           var a = [1, 2, 3]
           for x in a {
             if x == 2 { continue }
             a.push(x)\na[2] = 7
             print(x)
           }
           print(a == [1, 2, 7, 1, 3])
           for x in a { if x == 7 { break }\nprint(x) }
           for word in [\"a\", \"b\"] { print(word) }
           print((0..3) + [9] == [0, 1, 2, 9])
           print((5..2).len)\nprint((3..6)[2])
         }",
        "1 3 true 1 2 a b true 0 5",
    );
}

/// What a position or a value changes on the way does not reach what was
/// already read.
#[test]
fn the_parts_of_a_change_run_from_left_to_right() {
    shows(
        "parts",
        "fn say(n: Int) -> Int { print(n)\nn }
         fn main() {
           var rows = [[0, 0], [0, 0]]
           rows[say(1)][say(0)] = say(7)
           rows[say(-1)][0] += say(1)
           print(rows[1][0])
           var i = 0
           var list = [5, 6]
           let seen = [i, if true { i = 1\ni } else { 0 }, i]
           print(seen == [0, 1, 1])
           print(list[if true { list = [8, 9, 10]\n1 } else { 0 }])
           list[i] = if true { i = 0\n4 } else { 0 }
           print(list == [8, 4, 10])
           print([1.5, 2.0] == [1.5, 2.5])\nprint([true, false] == [true, false])
         }",
        "1 0 7 -1 1 8 true 6 true false true",
    );
}

#[test]
fn a_position_outside_a_list_stops_the_program() {
    for (name, code, message) in [
        (
            "after",
            "list[3]",
            "position 3 is outside a list of 3 items",
        ),
        (
            "first",
            "list[-4]",
            "position -4 is outside a list of 3 items",
        ),
        ("one", "[1][1]", "position 1 is outside a list of 1 item"),
        (
            "far",
            "list[far]",
            "position -9223372036854775808 is outside a list of 3 items",
        ),
    ] {
        let source = format!(
            "fn main() {{\nlet far = -9223372036854775807 - 1\nlet list = [1, 2, 3]\n\
             print(list[-3])\nprint({code}) }}"
        );
        let output = run(name, &source);
        assert_eq!(text(&output.stdout), "1\n");
        let error = text(&output.stderr);
        let place = error.strip_prefix(&format!("{name}.kri:5:"));
        let (_, found) = place.and_then(|place| place.split_once(": ")).unwrap();
        assert_eq!(found.trim_end(), message);
        assert_eq!(output.status.code(), Some(1));
    }
    let change = "fn main() {\nvar a = [1, 2]\na[2] = 3 }";
    let error = "change.kri:3:1: position 2 is outside a list of 2 items\n";
    stops("change", change, "", error);
}

#[test]
fn a_list_without_enough_memory_or_stack_stops_the_program() {
    let huge = "fn main() { let end = 9223372036854775807\nlet a = (0..end) }";
    let error = "error: the program ran out of memory\n";
    stops("huge", huge, "", error);
    let chain = "type Node = { kids: [Node] }
         fn chain() -> Node {
           var node = Node(kids: [])
           for i in 0..2000000 { node = Node(kids: [node]) }
           node
         }
         fn main() { print(chain() == chain()) }";
    let error = "error: the program ran out of stack\n";
    stops("chain", chain, "", error);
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
            "fn main() { let a = [1].sort() }",
            "`.sort()` cannot run yet",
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
