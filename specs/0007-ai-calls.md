# 0007. AI calls

**Status:** Draft\
**Activities:** 4.1 to 4.5

## Problem

Calling a model involves a schema, validation, retries, cost and injected instructions. Each service solves this again, often without a spending limit.

## Behavior

1. The return type of `ai` becomes the schema sent to the model.
2. `model` uses a nickname, such as `fast`, defined in `kariri.toml`.
3. `tools` lists the functions the model can call. It reaches nothing else.
4. `budget` and the deadline stop the call when reached.
5. The fixed part of the prompt comes first, to use the provider's cache.
6. Tokens and cost appear in the metrics.
7. `mock name => value` replaces the answer in a test. Tests make no real call by default.

## Errors

An answer outside the type, a reached budget, a missed deadline and a provider failure are distinct failures. The caller handles them or hands them over with `?`.

## Safety and limits

- The instruction and the text from outside travel in separate messages.
- The arguments a model sends to a tool are validated like a request.
- A tool runs with the permissions of whoever made the request.
- This reduces prompt injection and does not eliminate it. The documentation must say so.

## Done when

- [ ] `examples/support.kri` works with a real provider and with a mock.
- [ ] A test proves that a function outside the list is never called.
- [ ] A test proves that the call stops at the budget.
- [ ] Changing the provider changes only `kariri.toml`.

## Open questions

- Which provider comes first?
- How is the cost of an answer estimated before it ends?
