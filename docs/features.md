# Features

Kariri is a compiled language for cloud services that use AI. It has no virtual machine and no garbage collector. Databases, routes, queues and model calls are part of the language, so a service needs less code, and an AI agent spends fewer tokens to write it.

**What works today:** `kariri check` finds errors in syntax, names and types, and `kariri guide` prints the language in one page. `kariri run` runs programs made of functions, `Int`, `Float`, `Bool`, `if`, loops and `print`, and needs `clang` installed. Everything else on this page is planned, and its performance figures are targets, not measurements.

## A whole service

[`examples/tickets.kri`](../examples/tickets.kri) stores support tickets, asks a model for their priority and exposes three validated routes:

```text
type Priority = low | normal | high

table Ticket {
  id: Id
  email: Email
  text: Str(1..4000)
  priority: Priority
  created: Time = now()
}

ai triage(text: Str) -> Priority {
  "Classify the urgency of this support ticket."
}

api /tickets public {
  post (email: Email, text: Str(1..4000)) -> Ticket! {
    let priority = triage(text)?
    Ticket.insert(email, text, priority)
  }
}
```

From this, the compiler will produce the database migration, input validation, SQL with parameters, HTTP errors, the OpenAPI description and the schema sent to the model.

## What each feature does

| Feature | What you write | What you get | Status | Spec |
| --- | --- | --- | --- | --- |
| Syntax check | `kariri check` | The error, its line and how to fix it | Works | [0001](../specs/0001-syntax.md) |
| Types | `Str(1..4000)`, `T?`, `T!` | No null and no ignored failure. Limits verified on input when programs run | Works in `check` | [0002](../specs/0002-type-checker.md) |
| Tools for agents | `kariri guide`, `init`, `context`, `fix`, `cost`, `mcp` | The language in 2,000 tokens, and only the context an agent needs | `guide` works | [0003](../specs/0003-agent-tools.md) |
| Native binary | `kariri build`, `kariri run` | One file, with no runtime to install | Both work with numbers, text, records, variants and lists | [0005](../specs/0005-native-binary.md) |
| Services and data | `api`, `table` | Validated routes and safe SQL | Planned | [0006](../specs/0006-services-and-data.md) |
| AI calls | `ai` | A typed answer, a budget and a list of allowed tools | Planned | [0007](../specs/0007-ai-calls.md) |
| Concurrency | `par`, `actor`, `queue`, `cron` | Work that ends with its block, and failures that stay contained | Planned | [0008](../specs/0008-concurrency.md) |
| Low level | `raw`, `struct`, `extern "C"` | Pointers, memory layout, SIMD and C libraries | Planned | [0009](../specs/0009-raw-layer.md) |
| Cloud packages | `kariri build` for Lambda or a container | A small arm64 package | Planned | [0010](../specs/0010-cloud-packages.md) |

## Goals and how we measure them

| Goal | Measure | Target |
| --- | --- | --- |
| Speed close to C and Rust | The same programs on the same machine | Up to 1.3× the time of Rust with the same [overflow checks](decisions.md#12-compare-speed-with-rust-that-has-the-same-checks) |
| Many simultaneous users | Requests per second of a JSON service with Postgres | At least 80% of Rust |
| Stable under load | p99.9 latency at twice the supported load | Refuses the excess without crashing |
| Low cloud cost | Idle memory and start time on arm64 | Up to 15 MB and 20 ms |
| Few tokens | Total tokens until a task passes its tests | Half of TypeScript, with the same success rate |
| Easy to learn | Size of the complete language guide | Up to 2,000 tokens |

In the first [trial](../evals/results.md), a large model that had never seen Kariri solved 45 of 50 tasks on the first attempt and all of them by the second, reading only the guide. The programs were checked and not run.

## Out of scope for the first version

Graphical interfaces, operating system kernels, model training, macros and class inheritance.
