//! The fields and methods of the types that come with the language.

use super::signature::Signature;
use super::symbols::{Declared, Symbols};
use super::ty::Ty;

pub enum Method {
    Plain(Signature),
    /// Takes a function, such as `list.map(x => x + 1)`.
    WithFunction(WithFunction),
}

pub struct WithFunction {
    /// The name of the argument, when it must be written.
    pub name: Option<&'static str>,
    pub input: Ty,
    pub returns: Returns,
    /// Gives the type of the call from what the function returns.
    pub result: Box<dyn Fn(Ty) -> Ty>,
    /// Calls the function for several items at the same time.
    pub parallel: bool,
}

/// What a function given to a method must return.
#[derive(Clone, Copy, PartialEq)]
pub enum Returns {
    Bool,
    Ordered,
    Key,
    Number,
    Anything,
}

const COUNT: (&str, Ty) = ("count", Ty::Int);
const PART: (&str, Ty) = ("text", Ty::Str);

type Methods<'a> = Vec<(&'a str, Method)>;

/// Methods that change the list or map they are called on.
pub const CHANGES_RECEIVER: &[&str] = &["push", "pop", "insert", "remove"];

pub fn fields(ty: &Ty) -> Vec<(&'static str, Ty)> {
    match ty {
        Ty::List(item) => {
            let item = || Ty::optional(Ty::clone(item));
            let mut fields = vec![("len", Ty::Int), ("first", item()), ("last", item())];
            if item().core().has_order() {
                fields.extend([("max", item()), ("min", item())]);
            }
            fields
        }
        Ty::Map(key, value) => vec![
            ("len", Ty::Int),
            ("keys", Ty::list(Ty::clone(key))),
            ("values", Ty::list(Ty::clone(value))),
        ],
        Ty::Str | Ty::Email => vec![("len", Ty::Int)],
        Ty::Response => vec![("status", Ty::Int), ("body", Ty::Str)],
        Ty::Request => vec![("method", Ty::Str), ("path", Ty::Str)],
        Ty::Error => vec![("message", Ty::Str), ("status", Ty::Int)],
        Ty::Time => [
            "year", "month", "day", "hour", "minute", "second", "weekday",
        ]
        .map(|part| (part, Ty::Int))
        .to_vec(),
        Ty::Duration => ["days", "hours", "minutes", "seconds"]
            .map(|unit| (unit, Ty::Float))
            .to_vec(),
        _ => Vec::new(),
    }
}

pub fn methods<'a>(symbols: &Symbols<'a>, ty: &Ty) -> Methods<'a> {
    let mut methods = match ty {
        Ty::List(item) => list(symbols, item),
        Ty::Map(key, value) => map(key, value),
        Ty::Str | Ty::Email => text(),
        Ty::Int => numbers(&[("abs", Ty::Int), ("to_float", Ty::Float)]),
        Ty::Float => numbers(&[
            ("abs", Ty::Float),
            ("sqrt", Ty::Float),
            ("round", Ty::Int),
            ("to_int", Ty::Int),
        ]),
        Ty::Optional(inner) => {
            let or_fail = Signature::of(&[("message", Ty::Str)], Ty::fallible(Ty::clone(inner)))
                .with_optional("status", Ty::Int);
            vec![
                plain("or", &[("value", Ty::clone(inner))], Ty::clone(inner)),
                ("or_fail", Method::Plain(or_fail)),
            ]
        }
        Ty::Fallible(inner) => vec![
            plain("or", &[("value", Ty::clone(inner))], Ty::clone(inner)),
            plain("ok", &[], Ty::optional(Ty::clone(inner))),
        ],
        Ty::Request => vec![plain("header", &[("name", Ty::Str)], Ty::optional(Ty::Str))],
        Ty::Secret => vec![plain("matches", &[("text", Ty::Str)], Ty::Bool)],
        Ty::Table(name) => table(symbols, name),
        Ty::Query(name) => query(symbols, name),
        Ty::Named(name) if symbols.is_table(name) => vec![
            (
                "update",
                Method::Plain(symbols.update(name, Ty::Named(name.clone()))),
            ),
            plain("delete", &[], Ty::fallible(Ty::Unit)),
        ],
        Ty::Actors(name) => vec![plain("at", &[("name", Ty::Str)], Ty::Actor(name.clone()))],
        Ty::Actor(name) => actor(symbols, name),
        _ => Vec::new(),
    };
    if symbols.can_be_key(ty) {
        methods.push(plain("to_str", &[], Ty::Str));
    }
    methods
}

fn plain(name: &'static str, params: &[(&str, Ty)], result: Ty) -> (&'static str, Method) {
    (name, Method::Plain(Signature::of(params, result)))
}

fn with_function(
    name: &'static str,
    input: &Ty,
    returns: Returns,
    result: impl Fn(Ty) -> Ty + 'static,
) -> (&'static str, Method) {
    let method = WithFunction {
        name: None,
        input: input.clone(),
        returns,
        result: Box::new(result),
        parallel: false,
    };
    (name, Method::WithFunction(method))
}

fn list(symbols: &Symbols, item: &Ty) -> Methods<'static> {
    let same = Ty::list(item.clone());
    let maybe = Ty::optional(item.clone());
    let given = ("item", item.clone());
    let at = ("at", Ty::Int);
    let mut methods = vec![
        plain("push", std::slice::from_ref(&given), Ty::Unit),
        plain("pop", &[], maybe.clone()),
        plain("insert", &[at.clone(), given.clone()], Ty::Unit),
        plain("remove", &[at], item.clone()),
        plain("contains", &[given], Ty::Bool),
        plain("reverse", &[], same.clone()),
        plain("unique", &[], same.clone()),
        plain("take", &[COUNT], same.clone()),
        plain("skip", &[COUNT], same.clone()),
        plain(
            "enumerate",
            &[],
            Ty::list(Ty::Tuple(vec![Ty::Int, item.clone()])),
        ),
        with_function("any", item, Returns::Bool, |_| Ty::Bool),
        with_function("all", item, Returns::Bool, |_| Ty::Bool),
        with_function("count", item, Returns::Bool, |_| Ty::Int),
        with_function("find", item, Returns::Bool, move |_| maybe.clone()),
        with_function("sum", item, Returns::Number, |number| number),
        with_function("map", item, Returns::Anything, Ty::list),
    ];
    methods.extend(selections(item, &same));
    let group = same.clone();
    methods.push(with_function("group", item, Returns::Key, move |key| {
        Ty::Map(Box::new(key), Box::new(group.clone()))
    }));
    let (name, par) = with_function("par", item, Returns::Anything, Ty::list);
    if let Method::WithFunction(par) = par {
        let par = WithFunction {
            parallel: true,
            ..par
        };
        methods.push((name, Method::WithFunction(par)));
    }
    methods.extend(by_item(symbols, item, same));
    methods
}

/// Methods that keep or reorder items. Lists and queries share them.
fn selections(item: &Ty, same: &Ty) -> Methods<'static> {
    let keep = |same: &Ty| {
        let same = same.clone();
        move |_| same.clone()
    };
    let (name, descending) = with_function("sort", item, Returns::Ordered, keep(same));
    let mut methods = vec![
        with_function("where", item, Returns::Bool, keep(same)),
        with_function("sort", item, Returns::Ordered, keep(same)),
    ];
    if let Method::WithFunction(descending) = descending {
        let descending = WithFunction {
            name: Some("desc"),
            ..descending
        };
        methods.push((name, Method::WithFunction(descending)));
    }
    methods
}

/// Methods that only some lists have, depending on the item.
fn by_item(symbols: &Symbols, item: &Ty, same: Ty) -> Methods<'static> {
    let mut methods = Vec::new();
    if item.has_order() {
        methods.push(plain("sort", &[], same));
    }
    if is_number(item) {
        methods.push(plain("sum", &[], item.clone()));
    }
    if *item == Ty::Str {
        methods.push(plain("join", &[("separator", Ty::Str)], Ty::Str));
    }
    if let Ty::Tuple(pair) = item {
        if let [key, value] = pair.as_slice() {
            if symbols.can_be_key(key) {
                let map = Ty::Map(Box::new(key.clone()), Box::new(value.clone()));
                methods.push(plain("to_map", &[], map));
            }
        }
    }
    methods
}

pub fn is_number(ty: &Ty) -> bool {
    matches!(ty, Ty::Int | Ty::Float | Ty::Money | Ty::Duration)
}

fn map(key: &Ty, value: &Ty) -> Methods<'static> {
    let key = ("key", key.clone());
    vec![
        plain("contains", std::slice::from_ref(&key), Ty::Bool),
        plain("remove", &[key], Ty::optional(value.clone())),
    ]
}

fn text() -> Methods<'static> {
    let mut methods = vec![
        plain("split", &[("separator", Ty::Str)], Ty::list(Ty::Str)),
        plain("chars", &[], Ty::list(Ty::Str)),
        plain("contains", &[PART], Ty::Bool),
        plain("starts_with", &[PART], Ty::Bool),
        plain("ends_with", &[PART], Ty::Bool),
        plain("replace", &[("old", Ty::Str), ("new", Ty::Str)], Ty::Str),
        plain("take", &[COUNT], Ty::Str),
        plain("skip", &[COUNT], Ty::Str),
        plain("to_int", &[], Ty::fallible(Ty::Int)),
        plain("to_float", &[], Ty::fallible(Ty::Float)),
        plain("to_email", &[], Ty::fallible(Ty::Email)),
        plain("to_id", &[], Ty::fallible(Ty::Id)),
    ];
    methods.extend(["trim", "lower", "upper", "reverse"].map(|name| plain(name, &[], Ty::Str)));
    methods
}

fn numbers(conversions: &[(&'static str, Ty)]) -> Methods<'static> {
    conversions
        .iter()
        .map(|(name, result)| plain(name, &[], result.clone()))
        .collect()
}

fn table(symbols: &Symbols, name: &str) -> Methods<'static> {
    let row = Ty::Named(name.to_string());
    let rows = Ty::Query(name.to_string());
    let mut insert = symbols.constructor(name);
    insert.result = Ty::fallible(insert.result);
    vec![
        plain("find", &[("id", Ty::Id)], Ty::fallible(row.clone())),
        ("insert", Method::Plain(insert)),
        plain("all", &[], rows.clone()),
        plain("count", &[], Ty::fallible(Ty::Int)),
        with_function("where", &row, Returns::Bool, move |_| rows.clone()),
    ]
}

fn query(symbols: &Symbols, name: &str) -> Methods<'static> {
    let row = Ty::Named(name.to_string());
    let rows = Ty::Query(name.to_string());
    let mut methods = vec![
        plain("take", &[COUNT], rows.clone()),
        plain("skip", &[COUNT], rows.clone()),
        plain("first", &[], Ty::fallible(Ty::optional(row.clone()))),
        plain("count", &[], Ty::fallible(Ty::Int)),
        plain("delete", &[], Ty::fallible(Ty::Int)),
        ("update", Method::Plain(symbols.update(name, Ty::Int))),
        with_function("sum", &row, Returns::Number, Ty::fallible),
    ];
    methods.extend(selections(&row, &rows));
    methods
}

/// Calls to an actor go through its queue, so all of them can fail.
fn actor<'a>(symbols: &Symbols<'a>, name: &str) -> Methods<'a> {
    let Some(Declared::Actor(functions)) = symbols.types.get(name) else {
        return Vec::new();
    };
    functions
        .iter()
        .map(|(name, signature)| {
            let mut signature = signature.clone();
            signature.result = Ty::fallible(signature.result);
            (*name, Method::Plain(signature))
        })
        .collect()
}
