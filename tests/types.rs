//! Checks names and types from the outside: source text in, errors out.

use kariri::check::check;
use kariri::parser::parse;
use std::fs;

const DECLARATIONS: &str = "
type Level = low | high
type Shape = circle(radius: Float) | square(side: Float) | dot
type Point = { x: Int, y: Int = 0 }
table User {
  id: Id
  name: Str
  age: Int?
  level: Level = low
  created: Time = now()
}
ai rank(text: Str) -> Level {
  \"Rank it.\"
}
fn double(n: Int) -> Int { n * 2 }
fn risky(n: Int) -> Int! { n }
fn caller(request: Request) -> User! {
  User.find(request.header(\"id\").or_fail(\"no id\")?.to_id()?)
}
api /users auth caller {
  get /:id (id: Id) -> User! { User.find(id) }
  post (name: Str) -> User! {
    if caller.level != high { fail(\"not allowed\", status: 403) }
    User.insert(name)
  }
}
actor Counter {
  var total = 0
  fn add(n: Int) -> Int {
    total += n
    total
  }
}
";

fn errors(source: &str) -> Vec<String> {
    match parse(source) {
        Ok(items) => check(&items)
            .err()
            .unwrap_or_default()
            .iter()
            .map(|error| error.render("test.kri", source))
            .collect(),
        Err(error) => panic!("{}", error.render("test.kri", source)),
    }
}

/// Checks declarations written after the shared ones.
fn errors_in(source: &str) -> Vec<String> {
    errors(&format!("{DECLARATIONS}{source}"))
}

fn accepts(source: &str) {
    let errors = errors_in(source);
    assert!(errors.is_empty(), "{source}\n{}", errors.join("\n"));
}

/// Fails with every case whose error does not contain the message.
fn rejects(cases: impl Iterator<Item = (String, &'static str)>) {
    let wrong: Vec<String> = cases
        .map(|(source, message)| (errors_in(&source).join("\n"), source, message))
        .filter(|(errors, _, message)| !errors.contains(message))
        .map(|(errors, source, message)| format!("{source}\nwanted: {message}\n{errors}"))
        .collect();
    assert!(wrong.is_empty(), "{}", wrong.join("\n\n"));
}

/// Wraps lines in a function that can fail and gives nothing back.
fn body(lines: &str) -> String {
    format!("fn test(user: User, ns: [Int], names: [Str]) -> Unit! {{\n{lines}\n}}")
}

#[test]
fn every_example_is_correct() {
    for entry in fs::read_dir("examples").unwrap() {
        let path = entry.unwrap().path();
        let source = fs::read_to_string(&path).unwrap();
        let errors = errors(&source);
        assert!(errors.is_empty(), "{path:?}\n{}", errors.join("\n"));
    }
}

/// The guide is what an AI reads before it writes Kariri, so its code must be
/// right and it must stay short: 7,000 bytes are about 2,000 tokens.
#[test]
fn the_guide_is_short_and_correct() {
    let guide = fs::read_to_string("docs/guide.md").unwrap();
    let code: String = guide
        .split("```kri")
        .skip(1)
        .filter_map(|part| part.split("```").next())
        .collect();
    assert!(code.contains("api /orders"));
    assert_eq!(errors(&code), Vec::<String>::new());
    assert!(guide.len() <= 7_000, "{} bytes", guide.len());
}

#[test]
fn ordinary_code_is_accepted() {
    for lines in [
        "let a: Float = 1\nlet b = 2 * a + 0.5\nprint(b)",
        "let a = -3 + ns[0] % 2\nprint(a)",
        "var n = 0\nwhile n < 9 { n += 1 }",
        "for i in 0..10 { print(i) }",
        "for (i, name) in names.enumerate() { print(i.to_str() + name) }",
        "let (a, b) = (1, \"x\")\nprint(a)\nprint(b)",
        "var m: {Str: Int} = {}\nfor n in names { m[n] = m[n].or(0) + 1 }\nfor (k, v) in m { print(k + v.to_str()) }",
        "let m = {\"a\": 1, \"b\": 2}\nprint(m.keys.join(\", \"))\nprint(m.values.sum())",
        "let a = ns.where(n => n > 1).map(n => n * 2).sort().take(3)\nprint(a.len)",
        "let a = ns.map(double).sum()\nprint(a)",
        "let a = names.group(n => n.len)\nprint(a[3].or([]).len)",
        "let a = names.par(max: 4, n => http.get(n, timeout: 2s)?.status)\nprint(a.len)",
        "let total = ns.sort(desc: n => n).first.or(0)\nprint(max(total, 3))",
        "if user.age is some(age) && age > 17 { print(age) }",
        "let a = if user.age == none { 0 } else { user.age.or(1) }\nprint(a)",
        "let a = match user.level {\n low => 1\n high => 2\n}\nprint(a)",
        "match risky(1) {\n ok(n) => print(n)\n err(e) => print(e.message)\n}",
        "let s: Shape = circle(radius: 2)\nlet a = match s {\n circle(r) => r * r\n square(side) => side * side\n dot => 0.0\n}\nprint(a)",
        "match ns[0] {\n 1 => print(\"one\")\n n => print(n)\n}",
        "match ns.len == 1 {\n true => print(1)\n false => print(2)\n}",
        "var p = Point(x: 1)\np.y = 2\nprint(p.x + p.y)",
        "let u = User.where(u => u.age == none || u.level == high).sort(desc: u => u.created).first()?\nif u is some(u2) { print(u2.name) }",
        "let users = User.all().take(5)?\nprint(users.map(u => u.name).join(\",\"))",
        "User.where(u => u.level == low).update(level: high)?\nuser.update(name: \"x\")?\nuser.delete()?",
        "let n = Counter.at(\"home\").add(2)?\nprint(n)",
        "let p: Point = http.get(\"u\")?.json()?\nprint(p.x)",
        "let ps: [Point] = http.post(\"u\", body: \"{}\", token: env(\"KEY\"))?.json()?\nprint(ps.len)",
        "let age = now() - user.created\nif age > 3d { print(age.days) }\nprint(0.5 usd * 3)",
        "let level: Level? = none\nprint(level == high)",
        "let s = \"a,b\".split(\",\").reverse().join(\"\").upper().trim()\nprint(s[0])",
        "return",
        "let n = atomic {\n let u = User.find(user.id)?\n u.update(level: high)?\n 3\n}?\nprint(n)",
        "atomic { User.insert(name: \"x\")? }?",
        "atomic { user.delete()? }",
        "atomic { print(double(1)) }?",
        "let age = user.age.or_fail(\"no age\", status: 404)?\nprint(age)",
        "for (_, _) in names.enumerate() {\n if ns.len > 1 { break }\n else { continue }\n}",
        "double(1)",
        "var m = {1: 2}\nm.remove(1)",
        "mail.send(to: \"a@b.co\", subject: \"x\", body: \"y\")",
        "let ok = env(\"KEY\").matches(user.name)\nprint(ok)",
    ] {
        accepts(&body(lines));
    }
    accepts("fn f(a: Int) -> Str { if a > 1 { \"many\" } else if a == 1 { \"one\" } else { \"none\" } }");
    accepts("fn f(a: Int) -> Int! { if a > 1 { return 1 }\n fail(\"small\") }");
    accepts("fn f(a: (Int, Str)) -> [(Str, (Int))]? {\n let (n, s) = a\n [(s, n)]\n}");
    accepts("type Id2 = Id\nfn f(id: Id2) -> User! { User.find(id) }");
    accepts("test \"a\" {\n mock caller => User(name: \"ana\")\n mock rank => high\n let u = post /users(name: \"b\")?\n assert u.age is some(n)\n assert n > 1\n}");
}

const MISTAKES: &[(&str, &str)] = &[
    ("print(nams)", "did you mean `names`?"),
    ("print(names.length)", "it has: len"),
    ("print(names.len())", "remove the parentheses"),
    ("let a = names.sort\nprint(1)", "call it with `.sort(...)`"),
    ("print(user.nome)", "did you mean `name`?"),
    ("let a: Int = \"1\"", ".to_int()?`"),
    ("let a: Str = 1", "convert it with `.to_str()`"),
    ("print(\"n: \" + 1)", ".to_str()"),
    (
        "risky(1)\nprint(1)",
        "this failure would be lost\n  risky(1)\n  help: add `?`",
    ),
    ("let a: Int = risky(1)", "add `?`"),
    ("User.insert(name: \"x\")", "add `?`"),
    ("print(user.age + 1)", ".or(value)"),
    ("let a = user.age?", "or_fail"),
    ("let a = double(1)?", "cannot fail"),
    ("print(user?.name)", "use `.`"),
    ("print(User.where(u => u.age == 1).name)", "add `?`"),
    ("let a = 1\na = 2", "declare it with `var a`"),
    ("var m = {1: 2}\nm[1] += 1", ".or(value)"),
    ("var m = {1: Point(x: 1)}\nm[1].x = 2", ".or(value)"),
    ("var u = user\nu.name += \"x\"", "row.update(name: value)?"),
    ("let a = []", "write it"),
    ("let a = none", "write it"),
    (
        "var n = 0\nns.par(x => {\n n += x\n x\n})",
        "may run in parallel",
    ),
    ("let a = high == circle(radius: 1)", "does not work"),
    (
        "match user.level { low => print(1) }",
        "does not cover `high`",
    ),
    (
        "match user.age { some(a) => print(a) }",
        "does not cover `none`",
    ),
    (
        "match user.age {\n some(3) => print(3)\n none => print(1)\n}",
        "does not cover `some`",
    ),
    (
        "match user.level {\n low => print(1)\n hihg => print(2)\n}",
        "did you mean `high`?",
    ),
    (
        "match ns.len { 1 => print(1) }",
        "does not cover every value",
    ),
    ("user.name = \"x\"", "cannot change"),
    ("var u = user\nu.name = \"x\"", "row.update(name: value)?"),
    ("let p = Point(1, 2)", "write its name"),
    ("let p = Point(y: 2)", "needs `x`, of type Int"),
    ("let p = Point(x: 1, z: 2)", "unknown argument `z`"),
    ("print(double(1, 2))", "one argument too many"),
    ("print(env(\"KEY\"))", "found Secret"),
    ("print(env(\"KEY\") == \"a\")", "secret.matches(text)"),
    ("post /users(name: \"a\")?", "only in tests"),
    ("mock rank => high", "only in tests"),
    ("let a: Point = \"x\".json()", "has no method `json`"),
    ("let a = http.get(\"u\")?.json()?", "write it"),
    ("let f = x => x", "is not a value"),
    ("ns.push(1)", "cannot change"),
    ("[1].push(1)", "put it in a `var` first"),
    ("atomic { http.get(\"u\")? }?", "`http` leaves the database"),
    (
        "atomic { Counter.at(\"a\").add(1)? }?",
        "`Counter` leaves the database",
    ),
    ("atomic { rank(\"a\")? }?", "`rank` leaves the database"),
    ("atomic { atomic { 1 }? }?", "already inside"),
    ("atomic { return }?", "cannot leave `atomic`"),
    ("var n = 1\natomic { n = 2 }?", "more than once"),
    ("atomic { 1 }\nprint(1)", "would be lost"),
    ("break", "only inside a loop"),
    (
        "for n in ns { let a = ns.map(x => { break }) }",
        "only inside a loop",
    ),
    ("return\nprint(1)", "never runs"),
    ("let a = ns.map(n => { return n })", "cannot leave"),
    ("let a = ((1, 2), 3)", "a tuple cannot hold another"),
    ("let (a, b, c) = (1, 2)", "does not have 3 parts"),
    ("for n in 3 { print(n) }", "expected [_], found Int"),
    ("let a = 99999999999999999999", "does not fit"),
    (
        "mail.send(to: \"ab\", subject: \"x\", body: \"y\")",
        "not an email",
    ),
    ("let a = [1, \"a\"]", "expected Int, found Str"),
    ("let a = {1.5: 1, \"a\": 2}", "expected Float, found Str"),
    ("let a = {[1]: 1}", "cannot be the key"),
    ("if ns.len { print(1) }", "expected Bool"),
    ("let a = -\"x\"", "expected Int"),
    ("let a = max(1)", "takes two values"),
    ("let a = ns.map(1)", "expected a function"),
    ("let a = ns.map()", "needs a function"),
    ("let a = names.sum()", "needs a function"),
    (
        "let a = names.map(double)",
        "does not take one value of type Str",
    ),
    ("let a = low()\nlet b = Level", "is a type"),
    ("let a = circle", "needs its values"),
    ("let a = double", "is a function"),
    ("user()", "is a variable"),
    ("let a = 5[0]", "has no items"),
    ("let a = user.age is ok(b)", "is matched by some"),
    ("let a = 1\nlet a = 2", "already exists"),
    ("http.fetch(\"a\")?", "it has: get"),
];

#[test]
fn an_error_says_how_to_fix_it() {
    rejects(
        MISTAKES
            .iter()
            .map(|(lines, message)| (body(lines), *message)),
    );
}

const WRONG_DECLARATIONS: &[(&str, &str)] = &[
    ("fn f() -> Int { \"a\" }", "expected Int, found Str"),
    (
        "fn f() -> Int { let a = 1 }",
        "the last line must give the result",
    ),
    ("fn f() -> Int { risky(1)? }", "add `!` to the result"),
    ("fn f(a: (Int, (Int, Str))) {}", "cannot hold another"),
    ("fn a() -> Int! { http.get(\"u\")?.status }\nfn b() -> Int! { a() }\nfn c() -> Int! { atomic { b()? } }", "`b` leaves the database"),
    ("table A {\n id: Id\n tags: [Str] unique\n}", "cannot be unique"),
    ("fn f(a: Usr) {}", "did you mean `User`?"),
    ("fn f(a: Int, a: Int) {}", "already exists"),
    ("fn f(a: Int = \"x\") {}", "expected Int"),
    ("fn f(a: Bool(1..2)) {}", "has no limits"),
    ("fn f(a: Int(3..2)) {}", "out of order"),
    ("fn f(a: {[Int]: Int}) {}", "cannot be the key"),
    ("fn f(a: { b: Int }) {}", "needs a name"),
    ("fn double() {}", "already declared"),
    ("fn print() {}", "already declared"),
    ("type Int = Str", "already declared"),
    (
        "type A = B\ntype B = A\nfn f(a: Int) {}",
        "refers to itself",
    ),
    ("type A = one | one", "appears twice"),
    ("table A {\n name: Str\n}", "needs an id"),
    (
        "ai f(key: Secret) -> Str {\n \"x\"\n}",
        "cannot be sent to a model",
    ),
    (
        "type Login = { next: Login?, key: Secret }\nai f(l: [Login]) -> Str {\n \"x\"\n}",
        "cannot be sent to a model",
    ),
    (
        "type Login = { key: Secret }\napi /a public {\n get () -> Login! { fail(\"x\") }\n}",
        "cannot be sent in a response",
    ),
    (
        "ai f() -> Str {\n temperature: 1\n \"x\"\n}",
        "unknown setting",
    ),
    ("ai f() -> Str {\n model: big\n \"x\"\n}", "use `fast`"),
    (
        "ai f() -> Str {\n tools: [nothing]\n \"x\"\n}",
        "not a tool",
    ),
    ("ai f() -> Str {\n budget: 3\n \"x\"\n}", "expected Money"),
    ("cron \"every day\" { print(1) }", "not a cron schedule"),
    (
        "api /a auth nobody {\n}",
        "fn nobody(request: Request) -> User!",
    ),
    (
        "api /a public {\n get /:id () {}\n}",
        "add it to the parameters",
    ),
    (
        "api /users public {\n get /:key (key: Id) {}\n}",
        "already answers",
    ),
    (
        "actor A {\n var n = 0\n fn a() { n = \"x\" }\n}",
        "expected Int",
    ),
    ("test \"a\" { mock double => 1 }", "cannot be replaced"),
    ("test \"a\" { get /nothing()? }", "no route"),
    ("type B = low\nfn f() { let a = low }", "Level"),
];

#[test]
fn declarations_are_checked() {
    rejects(
        WRONG_DECLARATIONS
            .iter()
            .map(|(source, message)| (source.to_string(), *message)),
    );
}

#[test]
fn each_declaration_reports_its_own_error() {
    assert_eq!(
        errors_in("fn a() { x }\nfn b() { 1 }\nfn c() { y }").len(),
        2
    );
}

/// The tallest tree the parser accepts must not exhaust the stack.
#[test]
fn the_tallest_program_is_checked() {
    let sum = "1 + ".repeat(120);
    let open = "(".repeat(50);
    let source = format!("fn f() -> Int {{ {open}{sum}1{} }}", ")".repeat(50));
    assert!(errors(&source).is_empty());
    let tall = format!("fn f() {{ {}1{} }}", "(".repeat(50), " + 1)".repeat(50));
    assert!(errors(&tall).is_empty());
    let links = format!("fn f() {{ (((1{0}){0}){0}) }}", " + 1".repeat(120));
    assert!(parse(&links).unwrap_err().message.contains("too long"));
}

/// Each part of a program is checked once, however deep it is.
#[test]
fn nested_changes_take_no_extra_time() {
    let mut nested = "1".to_string();
    for _ in 0..24 {
        nested = format!("ns[{nested}].pop().or(0)");
    }
    let source = format!("fn f() {{\n var ns = [[1]]\n print({nested})\n ns[{nested}] += [1]\n}}");
    assert_eq!(errors(&source), Vec::<String>::new());
}

#[test]
fn damaged_examples_never_crash_the_checker() {
    for entry in fs::read_dir("examples").unwrap() {
        let source = fs::read_to_string(entry.unwrap().path()).unwrap();
        let words: Vec<&str> = source.split_inclusive(' ').collect();
        for skipped in 0..words.len() {
            let mut damaged = words.clone();
            damaged.remove(skipped);
            if let Ok(items) = parse(&damaged.concat()) {
                let _ = check(&items);
            }
        }
    }
}
