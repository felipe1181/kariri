# How the front end works

This page is for people who change the lexer, the parser or the type checker. The overall picture is in the [compiler view](../architecture/compiler.md).

## Lexer

[`src/lexer.rs`](../../src/lexer.rs) walks through the text once and produces tokens.

- It keeps a list of open brackets. A line break inside `( )` or `[ ]` produces no token, and elsewhere it ends a statement.
- Keywords and symbols are declared once, in [`src/token.rs`](../../src/token.rs), by the `spelled!` macro. Longer symbols come first, so that `=>` is never read as `=` and `>`.
- Numbers stay as text in the tree.

## Parser

[`src/parser/`](../../src/parser) is a recursive descent parser: each grammar rule is a function, and the function has the name of the rule.

| File | Rules |
| --- | --- |
| `mod.rs` | Shared tools: `eat`, `expect`, `comma_separated`, `lines`, `nested` |
| `items.rs` | Declarations: `fn`, `type`, `table`, `api`, `ai` and others |
| `statements.rs` | `let`, `for`, `return` and others |
| `expressions.rs` | Operators, calls, `if`, `match` and lambdas |
| `patterns.rs` | The left side of `match` and `is` |
| `types.rs` | Types and their limits |

Three rules keep it safe and clear:

1. **Stop at the first error.** Every message is a cause, never a consequence of an earlier one.
2. **Wrap every rule that can contain itself in `nested`,** which refuses code more than 64 levels deep. A chain of operators or calls stops at 128.
3. **Say what was expected and what was found.** Add `with_help` when the fix is known.

## Type checker

[`src/check/`](../../src/check) receives the syntax tree and returns a list of errors or, for a correct program, what it learned about it. It works in two passes:

1. `symbols.rs` collects everything the file declares, so the order of declarations does not matter.
2. Each declaration is checked on its own and reports its first error. One run shows every independent mistake, and no consequence of another.

| File | Subject |
| --- | --- |
| `ty.rs`, `signature.rs` | Types, and what a call accepts and returns |
| `symbols.rs`, `names.rs`, `scope.rs` | What a name means at each point |
| `items.rs`, `statements.rs`, `expressions.rs`, `operators.rs`, `matching.rs` | The rules for each part of the tree |
| `calls.rs`, `builtins.rs`, `methods.rs` | Calls, functions of the language and members of its types |
| `facts.rs` | What is handed over: the type of each expression and the meaning of each name |
| `mismatch.rs`, `suggest.rs` | How to fix a wrong type or a mistyped name |

An expression is checked knowing what the code around it wants. That is how `low` becomes a `Priority`, and how an ignored failure is noticed.

The parser gives each expression a number, its `ExprId`. The facts are kept by that number, outside the tree, so the tree never changes after it is built.

## Adding a piece of syntax

```mermaid
flowchart LR
  spec["Spec approved"] --> test["Failing test in<br/>tests/syntax.rs"]
  test --> token["token.rs,<br/>if there is a new word"]
  token --> ast["ast.rs"]
  ast --> rule["Rule in parser/"]
  rule --> check["src/check/"]
  check --> grammar["docs/syntax.md<br/>and docs/guide.md"]
  grammar --> example["examples/"]
  example --> gates["scripts/check.sh all"]
```

New syntax must appear in an example. The tests damage every example at every character, so an example also tests the new rule against hostile input.

## Tests

- [`tests/syntax.rs`](../../tests/syntax.rs) uses the library from the outside: text in, tree or error out.
- [`tests/types.rs`](../../tests/types.rs) does the same for names and types. It also checks that the guide is correct and short.
- Unit tests beside the code are for what cannot be reached from outside, such as the command's arguments.
- [`tests/facts.rs`](../../tests/facts.rs) checks what the type checker hands over.
- [`tests/project.rs`](../../tests/project.rs) checks the repository itself: links, specs and skills.
