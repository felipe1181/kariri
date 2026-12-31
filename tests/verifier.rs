//! Checks that broken intermediate representation is refused.

use kariri::diagnostic::Position;
use kariri::ir::{
    verify, BinaryOperator, Block, BlockId, Ending, Function, Instruction, ListId, Local, LocalId,
    Operand, Operation, Place, Program, Record, RecordId, Step, Type, UnaryOperator,
};

const X: Operand = Operand::Local(LocalId(0));
const Y: Operand = Operand::Local(LocalId(1));
const RETURN: Ending = Ending::Return(None);

/// A function with one `Int` parameter, `%0`, and one other `Int`, `%1`.
fn function(blocks: Vec<Block>) -> Function {
    let int = || Local {
        name: None,
        ty: Type::Int,
    };
    Function {
        name: "f".to_string(),
        params: 1,
        result: None,
        locals: vec![int(), int()],
        blocks,
    }
}

fn block(instructions: Vec<Instruction>, ending: Ending) -> Block {
    Block {
        instructions,
        ending,
    }
}

/// Assigns to `%1`.
fn set(operation: Operation) -> Instruction {
    Instruction {
        target: Some(LocalId(1)),
        operation,
        position: Some(Position { line: 1, column: 1 }),
    }
}

fn choose(then: usize, otherwise: usize) -> Ending {
    Ending::If {
        condition: Operand::Bool(true),
        then: BlockId(then),
        otherwise: BlockId(otherwise),
    }
}

/// The reason to refuse a program with this one function.
fn refusal(function: Function) -> String {
    let functions = vec![function];
    let program = Program {
        records: Vec::new(),
        lists: Vec::new(),
        functions,
    };
    verify(&program).map_or_else(|broken| broken.reason, |()| "accepted".into())
}

fn one(operation: Operation) -> String {
    refusal(function(vec![block(vec![set(operation)], RETURN)]))
}

fn call(name: &str, args: Vec<Operand>) -> Operation {
    let function = name.to_string();
    Operation::Call { function, args }
}

#[test]
fn a_value_must_exist_on_every_path() {
    let zero = || set(Operation::Use(Operand::Int(0)));
    let read = || block(vec![set(Operation::Use(Y))], RETURN);
    let goto = |next| Ending::Goto(BlockId(next));
    let on_one_side = vec![
        block(vec![], choose(1, 2)),
        block(vec![zero()], goto(2)),
        read(),
    ];
    let missing = "%1 is read before it has a value";
    assert_eq!(refusal(function(on_one_side)), missing);
    assert_eq!(refusal(function(vec![read()])), missing);
    let on_both_sides = vec![
        block(vec![], choose(1, 2)),
        block(vec![zero()], goto(3)),
        block(vec![zero()], goto(3)),
        read(),
    ];
    assert_eq!(refusal(function(on_both_sides)), "accepted");
    let before_a_loop = vec![
        block(vec![zero()], goto(1)),
        block(vec![], choose(1, 2)),
        read(),
    ];
    assert_eq!(refusal(function(before_a_loop)), "accepted");
}

/// Locals are followed in groups of 64, and the last one is in the second group.
#[test]
fn every_local_of_a_long_function_is_followed() {
    let count = 70;
    let assign = |local| Instruction {
        target: Some(LocalId(local)),
        ..set(Operation::Use(X))
    };
    let read = |local| set(Operation::Use(Operand::Local(LocalId(local))));
    let long = |assigned: usize| {
        let mut long = function(vec![
            block(
                (1..assigned).map(assign).collect(),
                Ending::Goto(BlockId(1)),
            ),
            block((1..count).rev().map(read).collect(), RETURN),
        ]);
        let int = long.locals[0].clone();
        long.locals = vec![int; count];
        long
    };
    assert_eq!(refusal(long(count)), "accepted");
    let missing = "%69 is read before it has a value";
    assert_eq!(refusal(long(count - 1)), missing);
}

#[test]
fn what_is_named_must_exist() {
    let lost = Operand::Local(LocalId(9));
    assert!(one(Operation::Use(lost)).contains("there is no %9"));
    assert!(one(call("g", vec![])).contains("there is no such function"));
    for ending in [Ending::Goto(BlockId(1)), choose(0, 1), choose(1, 0)] {
        let found = refusal(function(vec![block(vec![], ending)]));
        assert!(found.contains("there is no b1"), "{found}");
    }
    assert_eq!(refusal(function(vec![])), "it has no blocks");
    let mut no_locals = function(vec![block(vec![], RETURN)]);
    no_locals.locals.clear();
    assert_eq!(refusal(no_locals), "a parameter has no local");
}

#[test]
fn types_must_agree() {
    let half = Operand::Float(0.5);
    let yes = Operand::Bool(true);
    for operation in [
        Operation::Use(half),
        Operation::Unary(UnaryOperator::Not, X),
        Operation::Unary(UnaryOperator::Negate, yes),
        Operation::Binary(BinaryOperator::Add, X, half),
        Operation::Binary(BinaryOperator::Add, yes, yes),
        Operation::Binary(BinaryOperator::Less, yes, yes),
        Operation::Binary(BinaryOperator::Less, X, X),
        call("f", vec![]),
        call("f", vec![half]),
        call("f", vec![X]),
    ] {
        let found = one(operation.clone());
        assert!(
            found.contains("do not agree") || found.contains("does not fit"),
            "{operation}: {found}"
        );
    }
    let wrong_condition = Ending::If {
        condition: X,
        then: BlockId(0),
        otherwise: BlockId(0),
    };
    for ending in [wrong_condition, Ending::Return(Some(X))] {
        let found = refusal(function(vec![block(vec![], ending)]));
        assert!(found.contains("do not agree"), "{found}");
    }
}

/// The result has the right place, so only the operands can be wrong.
#[test]
fn only_equality_compares_answers() {
    let yes = Operand::Bool(true);
    let compare = |operator| {
        let mut compared = function(vec![block(
            vec![set(Operation::Binary(operator, yes, yes))],
            RETURN,
        )]);
        compared.locals[1].ty = Type::Bool;
        refusal(compared)
    };
    assert_eq!(compare(BinaryOperator::Equal), "accepted");
    assert_eq!(compare(BinaryOperator::NotEqual), "accepted");
    assert!(compare(BinaryOperator::Less).contains("do not agree"));
}

/// `%0` and `%1` are texts here.
#[test]
fn texts_accept_only_what_they_can_do() {
    let try_out = |operation, result| {
        let mut written = function(vec![block(vec![set(operation)], RETURN)]);
        let mut locals = vec![written.locals[0].clone(); 2];
        locals[0].ty = Type::Text;
        locals[1].ty = result;
        written.locals = locals;
        refusal(written)
    };
    let a = Operand::Copy(LocalId(0));
    let binary = |operator| Operation::Binary(operator, a, a);
    let wrong = "the types do not agree";
    for (operation, result, expected) in [
        (Operation::Text("a".into()), Type::Text, "accepted"),
        (Operation::Text("a".into()), Type::Int, "does not fit"),
        (Operation::Use(a), Type::Text, "accepted"),
        (Operation::Use(X), Type::Text, "%0 is read in the wrong way"),
        (Operation::ToText(Operand::Int(1)), Type::Text, "accepted"),
        (Operation::ToText(a), Type::Text, wrong),
        (binary(BinaryOperator::Add), Type::Text, "accepted"),
        (binary(BinaryOperator::Subtract), Type::Text, wrong),
        (binary(BinaryOperator::Less), Type::Bool, "accepted"),
        (
            Operation::Unary(UnaryOperator::Negate, a),
            Type::Text,
            wrong,
        ),
        (Operation::Unary(UnaryOperator::Not, a), Type::Text, wrong),
    ] {
        let found = try_out(operation.clone(), result);
        assert!(found.contains(expected), "{operation}: {found}");
    }
    let copied = one(Operation::Use(Operand::Copy(LocalId(0))));
    assert!(copied.contains("wrong way"), "{copied}");
    let unset = function(vec![block(vec![set(Operation::ToText(Y))], RETURN)]);
    assert!(refusal(unset).contains("does not fit"));
}

/// The record `r0` has an `Int` and a text. `r1` has an `r0`.
fn records() -> Vec<Record> {
    let record = |name: &str, types: &[Type]| Record {
        name: name.to_string(),
        fields: types
            .iter()
            .map(|ty| Local {
                name: None,
                ty: *ty,
            })
            .collect(),
        cases: Vec::new(),
    };
    let inner = Type::Record(RecordId(0));
    vec![
        record("Inner", &[Type::Int, Type::Text]),
        record("Outer", &[inner]),
        Record {
            cases: vec![RecordId(0), RecordId(1)],
            ..record("Either", &[Type::Int])
        },
    ]
}

/// The number of a case and what it holds always go together.
#[test]
fn a_case_holds_what_it_declares() {
    let one = Operand::Int(1);
    let either = RecordId(2);
    let at = |path: &[Step]| Place {
        local: LocalId(0),
        path: path.to_vec(),
    };
    let build = |record, case, fields: &[Operand]| Operation::Case {
        record,
        case,
        fields: fields.to_vec(),
    };
    let wrong = "the types do not agree";
    let (field, case) = (Step::Field(0), Step::Case(0));
    let (int, ty) = (Some(Type::Int), Some(Type::Record(either)));
    for (operation, result, expected) in [
        (Operation::Get(at(&[field])), int, "accepted"),
        (Operation::Get(at(&[case, field])), int, "accepted"),
        (Operation::Get(at(&[field, case])), int, "only a record has"),
        (
            Operation::Get(at(&[Step::Case(2)])),
            int,
            "r2 has no case 2",
        ),
        (Operation::Set(at(&[case, field]), one), None, "accepted"),
        (Operation::Set(at(&[field]), one), None, "cannot change"),
        (build(either, 0, &[one]), ty, wrong),
        (build(either, 2, &[]), ty, "r2 has no case 2"),
        (build(RecordId(0), 0, &[]), ty, "r0 has no case 0"),
        (
            Operation::Record {
                record: either,
                fields: vec![one],
            },
            ty,
            wrong,
        ),
    ] {
        let found = with(Type::Record(either), operation.clone(), result);
        assert!(found.contains(expected), "{operation}: {found}");
    }
}

/// `l0` holds numbers and `l1` holds records.
fn lists() -> Vec<Type> {
    vec![Type::Int, Type::Record(RecordId(0))]
}

/// Tries one operation where `%0` is an `r1`.
fn with_records(operation: Operation, result: Option<Type>) -> String {
    with(Type::Record(RecordId(1)), operation, result)
}

/// Tries one operation where `%0` has this type.
fn with(ty: Type, operation: Operation, result: Option<Type>) -> String {
    let mut instruction = set(operation);
    instruction.target = instruction.target.filter(|_| result.is_some());
    let mut written = function(vec![block(vec![instruction], RETURN)]);
    written.locals[0].ty = ty;
    written.locals[1].ty = result.unwrap_or(Type::Int);
    let program = Program {
        records: records(),
        lists: lists(),
        functions: vec![written],
    };
    verify(&program).map_or_else(|broken| broken.reason, |()| "accepted".into())
}

#[test]
fn records_have_the_fields_they_declare() {
    let (inner, outer) = (RecordId(0), RecordId(1));
    let all = Operand::Copy(LocalId(0));
    let one = Operand::Int(1);
    let at = |path: &[usize]| Place {
        local: LocalId(0),
        path: path.iter().copied().map(Step::Field).collect(),
    };
    let build = |record, fields: &[Operand]| Operation::Record {
        record,
        fields: fields.to_vec(),
    };
    let equal = |operator| Operation::Binary(operator, all, all);
    let wrong = "the types do not agree";
    let int = Some(Type::Int);
    for (operation, result, expected) in [
        (Operation::Get(at(&[0, 0])), int, "accepted"),
        (Operation::Get(at(&[0, 1])), int, "does not fit"),
        (Operation::Get(at(&[0, 1])), Some(Type::Text), "accepted"),
        (
            Operation::Get(at(&[])),
            Some(Type::Record(outer)),
            "accepted",
        ),
        (Operation::Get(at(&[1])), int, "r1 has no field 1"),
        (
            Operation::Get(at(&[0, 0, 0])),
            int,
            "only a record has fields",
        ),
        (Operation::Set(at(&[0, 0]), one), None, "accepted"),
        (Operation::Set(at(&[0, 1]), one), None, wrong),
        (build(inner, &[one]), Some(Type::Record(inner)), wrong),
        (build(inner, &[one, one]), Some(Type::Record(inner)), wrong),
        (build(outer, &[all]), Some(Type::Record(outer)), wrong),
        (build(RecordId(3), &[]), int, "there is no r3"),
        (equal(BinaryOperator::Equal), Some(Type::Bool), "accepted"),
        (equal(BinaryOperator::Less), Some(Type::Bool), wrong),
        (equal(BinaryOperator::Add), Some(Type::Record(outer)), wrong),
        (Operation::Print(all), None, wrong),
        (Operation::ToText(all), Some(Type::Text), wrong),
    ] {
        let found = with_records(operation.clone(), result);
        assert!(found.contains(expected), "{operation}: {found}");
    }
}

#[test]
fn lists_have_items_of_one_type() {
    let (numbers, records) = (ListId(0), ListId(1));
    let one = Operand::Int(1);
    let half = Operand::Float(0.5);
    let item = Step::Item(one);
    let at = |path: &[Step]| Place {
        local: LocalId(0),
        path: path.to_vec(),
    };
    let build = |list, items: &[Operand]| Operation::List {
        list,
        items: items.to_vec(),
    };
    let wrong = "the types do not agree";
    let no_items = "only a list has items";
    let (int, list) = (Some(Type::Int), Some(Type::List(records)));
    let ints = Some(Type::List(numbers));
    for (operation, result, expected) in [
        (Operation::Get(at(&[item, Step::Field(0)])), int, "accepted"),
        (Operation::Get(at(&[item])), int, "does not fit"),
        (Operation::Get(at(&[Step::Item(half)])), int, wrong),
        (Operation::Get(at(&[item, item])), int, no_items),
        (
            Operation::Get(at(&[Step::Field(0)])),
            int,
            "only a record has",
        ),
        (
            Operation::Set(at(&[item, Step::Field(0)]), one),
            None,
            "accepted",
        ),
        (Operation::Set(at(&[item]), one), None, wrong),
        (Operation::Length(at(&[])), int, "accepted"),
        (Operation::Length(at(&[item])), int, no_items),
        (Operation::Push(at(&[]), one), None, wrong),
        (Operation::Push(at(&[item]), one), None, no_items),
        (build(records, &[]), list, "accepted"),
        (build(records, &[one]), list, wrong),
        (build(numbers, &[one, one]), ints, "accepted"),
        (build(numbers, &[one, half]), ints, wrong),
        (build(ListId(2), &[]), int, "there is no l2"),
    ] {
        let found = with(Type::List(records), operation.clone(), result);
        assert!(found.contains(expected), "{operation}: {found}");
    }
}

#[test]
fn whole_lists_are_made_joined_and_compared() {
    let (numbers, records) = (ListId(0), ListId(1));
    let all = Operand::Copy(LocalId(0));
    let one = Operand::Int(1);
    let half = Operand::Float(0.5);
    let range = |list, end| Operation::Range {
        list,
        first: one,
        end,
    };
    let wrong = "the types do not agree";
    let ints = Some(Type::List(numbers));
    let list = Some(Type::List(records));
    for (operation, result, expected) in [
        (range(numbers, one), ints, "accepted"),
        (range(numbers, half), ints, wrong),
        (range(records, one), list, wrong),
        (
            Operation::Binary(BinaryOperator::Add, all, all),
            list,
            "accepted",
        ),
        (
            Operation::Binary(BinaryOperator::Equal, all, all),
            Some(Type::Bool),
            "accepted",
        ),
        (
            Operation::Binary(BinaryOperator::Less, all, all),
            Some(Type::Bool),
            wrong,
        ),
        (Operation::Print(all), None, wrong),
    ] {
        let found = with(Type::List(records), operation.clone(), result);
        assert!(found.contains(expected), "{operation}: {found}");
    }
}

#[test]
fn an_item_is_reached_only_with_a_position_and_values() {
    let place = |at| Place {
        local: LocalId(0),
        path: vec![Step::Item(at)],
    };
    let tried = |operation, position| {
        let instruction = Instruction {
            target: None,
            operation,
            position,
        };
        let mut written = function(vec![block(vec![instruction], RETURN)]);
        written.locals[0].ty = Type::List(ListId(0));
        let program = Program {
            records: Vec::new(),
            lists: vec![Type::Int],
            functions: vec![written],
        };
        verify(&program).map_or_else(|broken| broken.reason, |()| "accepted".into())
    };
    let one = Operand::Int(1);
    let here = Some(Position { line: 1, column: 1 });
    let change = |at| Operation::Set(place(at), one);
    assert_eq!(tried(change(one), here), "accepted");
    assert!(tried(change(one), None).contains("no position"));
    let unset = "%1 is read before it has a value";
    assert_eq!(tried(change(Y), here), unset);
}

/// Otherwise a record could hold itself, and have no end.
#[test]
fn a_record_holds_only_those_before_it() {
    for ids in [[1, 0].as_slice(), &[2, 0, 1]] {
        let known = records();
        let records: Vec<Record> = ids.iter().map(|id| known[*id].clone()).collect();
        let records_first = records[0].name.clone();
        let program = Program {
            records,
            lists: Vec::new(),
            functions: Vec::new(),
        };
        let broken = verify(&program).unwrap_err();
        assert_eq!(broken.function, records_first);
        assert_eq!(broken.reason, "it holds a record that comes later");
    }
}

/// A change to one field needs the others to have a value.
#[test]
fn a_record_needs_a_value_before_a_field_changes() {
    let place = || Place {
        local: LocalId(1),
        path: vec![Step::Field(0)],
    };
    for operation in [
        Operation::Get(place()),
        Operation::Set(place(), Operand::Int(1)),
    ] {
        let mut instruction = set(operation);
        let reads = matches!(instruction.operation, Operation::Get(_));
        instruction.target = reads.then_some(LocalId(0));
        let mut written = function(vec![block(vec![instruction], RETURN)]);
        written.locals[1].ty = Type::Record(RecordId(0));
        let program = Program {
            records: records(),
            lists: lists(),
            functions: vec![written],
        };
        let reason = verify(&program).unwrap_err().reason;
        assert_eq!(reason, "%1 is read before it has a value");
    }
}

#[test]
fn what_can_stop_needs_a_position() {
    for operation in [
        Operation::Binary(BinaryOperator::Add, X, X),
        Operation::Unary(UnaryOperator::Negate, X),
    ] {
        assert_eq!(one(operation.clone()), "accepted");
        let without = Instruction {
            position: None,
            ..set(operation)
        };
        let found = refusal(function(vec![block(vec![without], RETURN)]));
        assert!(found.contains("no position"), "{found}");
    }
}

#[test]
fn a_name_belongs_to_one_function() {
    let same = || function(vec![block(vec![], RETURN)]);
    let functions = vec![same(), same()];
    let broken = verify(&Program {
        records: Vec::new(),
        lists: Vec::new(),
        functions,
    })
    .unwrap_err();
    assert_eq!(broken.reason, "its name is used twice");
}
