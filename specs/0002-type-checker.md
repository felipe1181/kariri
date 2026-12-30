# 0002. Type checker

**Status:** Done\
**Activities:** 1.4

## Problem

Syntax alone accepts programs that make no sense, such as adding text to a number. Null, ignored failures and unhandled cases must be found before the program runs.

## Behavior

1. `kariri check` resolves every name and verifies every type, after the syntax.
2. Function signatures state their types. Inside a function, types are inferred.
3. `T?` must be handled before it is used as `T`. There is no null.
4. `T!` must be handled or handed over with `?`. Ignoring it is an error.
5. `match` covers every variant.
6. Only `var` can change.
7. A variable with the name of a field can be passed without repeating the name, as in `insert(email, text)`.
8. Nothing converts by itself. A conversion that can fail, such as text to number, returns a failure.

## Errors

Each declaration reports its first error, so one run shows every independent mistake. The format is the same as in the [syntax](0001-syntax.md). The message shows the expected type, the found type and the fix.

## Safety and limits

- The limits of the parser also bound the checker, so recursion cannot exhaust the stack.
- An alias can go through at most 16 others.

## Done when

- [x] The programs in `examples/` are accepted.
- [x] Tests in `tests/types.rs` accept correct programs and refuse wrong ones.
- [x] Damaged examples never crash the checker.
- [x] `docs/syntax.md` no longer says that types are not verified.

## Open questions

None.
