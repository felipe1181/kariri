# 0001. Syntax

**Status:** In progress\
**Activities:** 1.1, 1.9 and 1.10

## Problem

People and AI models must read and write Kariri without training. The syntax has to look familiar, have one form for each thing and be cheap in tokens.

## Behavior

1. The grammar is in [`docs/syntax.md`](../docs/syntax.md), which is the reference.
2. `kariri check file.kri` prints the first syntax error. With none, it goes on to the [types](0002-type-checker.md).
3. An `api` says `public` or `auth name`.
4. **Formatter (1.9):** `kariri fmt file.kri` rewrites the file in the single official form and keeps every comment. Formatting twice gives the same result as formatting once.

## Errors

Each error has the file, line, column, what was expected, what was found and, when known, how to fix it. The exit code is 1.

```text
test.kri:1:9: expected a type, found `int`
  fn f(a: int) {}
  help: type names start with a capital letter
```

## Safety and limits

- Code nested more than 64 levels deep, or with more than 128 operators or calls hanging from each other, is refused.
- No input can crash or hang the command. Fuzzing (1.10) will search for exceptions every night.

## Done when

- [x] The four programs in `examples/` are accepted.
- [x] Damaging any example at any character gives an error or a tree, never a crash.
- [ ] The formatter keeps every comment and does not change the syntax tree of any example.
- [ ] Fuzzing runs every night, and a crash becomes a test.

## Open questions

- Braces or indentation? Braces for now. The [AI trial](0004-ai-trial.md) did not compare the two.
