---
name: change-syntax
description: Add or change Kariri syntax in the lexer, parser, type checker, guide and examples. Use for any change to what a .kri file can contain.
---

# Change the syntax

Read [how the front end works](../../../docs/development/front-end.md) first.

1. Confirm that an approved spec describes the change.
2. Write tests in `tests/syntax.rs`: one that is accepted and one for each way to get it wrong, with the full error message.
3. Change `src/token.rs` only for a new word or symbol. A new reserved word breaks programs that use it as a name, so prefer `eat_word`, which is special in one place only.
4. Add the node to `src/ast.rs`, then the rule to the right file in `src/parser/`.
5. Wrap a rule that can contain itself in `nested`. Limit any loop over operators or calls.
6. Write what was expected in each error, and use `with_help` when the fix is known.
7. Teach the checker in `src/check/` what the new form means, with tests in `tests/types.rs`.
8. Update `docs/syntax.md`, use the new form in a program in `examples/`, and update `docs/guide.md` within its limit of 7,000 bytes.
9. Use `pass-gates`.
