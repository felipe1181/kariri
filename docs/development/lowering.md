# How lowering works

This page is for people who change the step that turns the checked tree into the intermediate representation, or IR. What the IR means is in [spec 0012](../../specs/0012-intermediate-representation.md).

| File | Subject |
| --- | --- |
| [`src/ir/mod.rs`](../../src/ir/mod.rs) | What the IR is made of |
| [`src/ir/text.rs`](../../src/ir/text.rs) | The IR as text, which the tests compare |
| [`src/ir/verify.rs`](../../src/ir/verify.rs) | Refuses IR that makes no sense, before a back end can receive it |
| [`src/lower/mod.rs`](../../src/lower/mod.rs) | Declarations, variables and the errors |
| [`src/lower/statements.rs`](../../src/lower/statements.rs), [`expressions.rs`](../../src/lower/expressions.rs) | The rules for each part of the tree |
| [`src/lower/matching.rs`](../../src/lower/matching.rs) | `match`, `is` and their patterns |
| [`src/lower/places.rs`](../../src/lower/places.rs) | Fields, items, and changes to them |
| [`src/lower/types.rs`](../../src/lower/types.rs) | The place of each type, the kinds of list, and the limits of a record |
| [`src/lower/builder.rs`](../../src/lower/builder.rs) | Writes the blocks of one function |

Four rules keep it simple:

1. **Ask the checker for types.** `Facts` has the type of each expression. Lowering never works one out.
2. **Write no code that cannot run.** After `return` or `break`, the builder drops everything until a block that something goes to.
3. **Read from left to right.** A variable declared with `var` is copied when code that could change it runs before its value is used.
4. **Say what is missing.** A part of the language without lowering gives `cannot_run_yet`. `mistake` is for what the checker should have ruled out.

To see the IR of a program, write a test in [`tests/lowering.rs`](../../tests/lowering.rs).
