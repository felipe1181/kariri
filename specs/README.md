# Specs

A spec says how a feature must behave and how to prove it works. It is written before the code, so that people and agents build the same thing.

| Spec | Feature | Status |
| --- | --- | --- |
| [0001](0001-syntax.md) | Syntax | In progress |
| [0002](0002-type-checker.md) | Type checker | Done |
| [0003](0003-agent-tools.md) | Tools for agents | In progress |
| [0004](0004-ai-trial.md) | Trial with AI | In progress |
| [0005](0005-native-binary.md) | Native binary | In progress |
| [0006](0006-services-and-data.md) | Services and data | Draft |
| [0007](0007-ai-calls.md) | AI calls | Draft |
| [0008](0008-concurrency.md) | Concurrency | Draft |
| [0009](0009-raw-layer.md) | Low-level layer | Draft |
| [0010](0010-cloud-packages.md) | Cloud packages | Draft |
| [0011](0011-compiler-in-kariri.md) | Compiler in Kariri | Draft |
| [0012](0012-intermediate-representation.md) | Intermediate representation | In progress |

The [plan](../docs/plan.md) says who builds each part and when.

## Life of a spec

```mermaid
stateDiagram-v2
  [*] --> Draft
  Draft --> Approved: merged with no question that blocks the work
  Approved --> InProgress: activity started
  InProgress --> Done: every item in "Done when" is proven
  Done --> InProgress: behavior changes
```

- **Draft:** the direction is agreed and the details are not. Do not write code from it.
- **Approved:** ready to build.
- **In progress:** being built. If the code shows that the spec is wrong, change the spec in the same pull request.
- **Done:** proven by tests.

## Writing one

1. Copy [`TEMPLATE.md`](TEMPLATE.md) to `NNNN-short-name.md`, with the next number.
2. Fill in every section. Write "None" when a section does not apply.
3. Add it to the table above and to the plan.
4. Run `cargo test --test project`.

A small fix needs no spec.
