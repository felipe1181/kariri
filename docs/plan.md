# Development plan

This plan splits the work into activities small enough for one pull request each, so that several people can build the language at the same time.

A stage ends when its criterion is met, and that decides whether we go on. The behavior of each feature is in its [spec](../specs/README.md).

```mermaid
flowchart LR
  s1["1. Tested syntax<br/>(criterion met)"] --> s2["2. First binary<br/>(next)"] --> s3["3. Service"]
  s3 --> s4["4. AI"] --> s5["5. Cloud"] --> s6["6. Compiler<br/>in Kariri"] --> s7["7. Later"]
```

## How to take an activity

1. Choose one marked **Free** whose dependencies are **Done**.
2. Create a branch, put your GitHub user in the Owner column, change the status to **In progress** and open a draft pull request right away. The open pull requests show who is on what.
3. If the spec is a draft, finish it and get it approved in a smaller pull request first.
4. Deliver only that activity, and mark it **Done** in the same pull request.

If an activity grows past about 400 changed lines, split it here and deliver the first part.

**Status:** Free, Reserved (has an owner, not started), In progress, Done. **Size:** S is up to a day, M a few days, L a week or more. Sizes are guesses for one person.

## Two people at the same time

These two tracks rarely touch the same files:

| Track | Work | Files |
| --- | --- | --- |
| Language | Intermediate representation, code generation | `src/check/` and new compiler modules |
| Tools and quality | Formatter, JSON output, guide, fuzzing, benchmarks, CI | `src/main.rs`, `src/format/`, `fuzz/`, `.github/` |

**A good start today:** one person takes 2.24, which brings absence and failures to programs that run. The other takes 1.10, which is small and shows how the front end works, and then 1.7 and 1.9.

## Stage 1. Tested syntax

**Ends when** a model passes 80% of the tasks in `kariri check`, in up to 3 attempts, reading only the guide.

**Met on 2026-12-29:** all 50 tasks solved in up to 2 attempts by one large model. The [results](../evals/results.md) say what this does not prove yet. The free activities below do not hold back stage 2.

| # | Activity | Size | Depends on | Status | Owner | Spec |
| --- | --- | --- | --- | --- | --- | --- |
| 1.1 | Grammar, lexer, parser and `kariri check` for syntax | L | none | Done | felipe1181 | [0001](../specs/0001-syntax.md) |
| 1.2 | First quality gates in CI | S | none | Done | felipe1181 | none |
| 1.3 | Documentation, specs, agent rules and skills | M | 1.2 | Done | felipe1181 | none |
| 1.4 | Type checker | L | 1.1 | Done | felipe1181 | [0002](../specs/0002-type-checker.md) |
| 1.5 | Language guide in up to 2,000 tokens, `docs/guide.md` | S | 1.1 | Done | felipe1181 | [0003](../specs/0003-agent-tools.md) |
| 1.6 | Trial with 50 tasks written by AI, and its report | L | 1.4, 1.5 | Done | felipe1181 | [0004](../specs/0004-ai-trial.md) |
| 1.7 | `kariri check --json` | S | 1.4 | Free | | [0003](../specs/0003-agent-tools.md) |
| 1.8 | `kariri guide` prints the guide of the installed version | S | 1.5 | Done | felipe1181 | [0003](../specs/0003-agent-tools.md) |
| 1.9 | `kariri fmt`, the single formatter, keeping comments | M | 1.1 | Free | | [0001](../specs/0001-syntax.md) |
| 1.10 | Fuzzing of the lexer and parser, every night | S | 1.1 | Free | | [0001](../specs/0001-syntax.md) |
| 1.11 | Refuse unchecked arithmetic in the compiler with clippy's `arithmetic_side_effects` | S | 1.1 | Free | | none |
| 1.12 | `atomic` and `unique`, to protect rules under simultaneous requests | M | 1.6 | Done | felipe1181 | [0006](../specs/0006-services-and-data.md) |
| 1.13 | Repeat the trial with smaller models | S | 1.6 | Free | | [0004](../specs/0004-ai-trial.md) |
| 1.14 | Gates for risk, duplication and mutation, with test first and a report for each change | M | 1.2 | Done | felipe1181 | none |
| 1.15 | Test the 75 planted errors that nobody notices yet in the front end, and run mutation on the whole compiler every week | M | 1.14 | Free | | none |

```mermaid
flowchart LR
  a1["1.1 Parser"] --> a4["1.4 Type checker"]
  a1 --> a5["1.5 Guide"]
  a1 --> a9["1.9 Formatter"]
  a1 --> a10["1.10 Fuzzing"]
  a1 --> a11["1.11 Arithmetic"]
  a4 --> a6["1.6 AI trial"]
  a5 --> a6
  a4 --> a7["1.7 JSON output"]
  a5 --> a8["1.8 kariri guide"]
  a6 --> a12["1.12 atomic and unique"]
  a6 --> a13["1.13 Smaller models"]
  a14["1.14 Risk gates"] --> a15["1.15 Stronger tests"]

  classDef done fill:#d9f2e3,stroke:#2f855a,color:#1a202c
  class a1,a4,a5,a6,a8,a12,a14 done
```

Activities in green are done.

## Stage 2. First binary

**Ends when** five programs run in up to 1.3× the time of Rust with the same overflow checks. The reason is in [decision 12](decisions.md#12-compare-speed-with-rust-that-has-the-same-checks).

| # | Activity | Size | Depends on | Status | Owner | Spec |
| --- | --- | --- | --- | --- | --- | --- |
| 2.1 | Design of the intermediate representation | M | 1.4 | Done | felipe1181 | [0012](../specs/0012-intermediate-representation.md) |
| 2.2 | Lower functions, numbers, `if` and loops | M | 2.16 | Done | felipe1181 | [0012](../specs/0012-intermediate-representation.md) |
| 2.3 | LLVM text, the runtime and `kariri run`, with `print` | L | 2.17, 2.21 | Done | felipe1181 | [0005](../specs/0005-native-binary.md) |
| 2.4 | Text: `print`, `+`, comparisons and `to_str()` of numbers | M | 2.3 | Done | felipe1181 | [0005](../specs/0005-native-binary.md) |
| 2.5 | Variants, `match` and `is` | M | 2.23 | Done | felipe1181 | [0005](../specs/0005-native-binary.md) |
| 2.6 | Ownership: stack, reference counting and removal of copies | L | 2.23 | Free | | [0005](../specs/0005-native-binary.md) |
| 2.7 | `kariri build` | S | 2.3 | Done | felipe1181 | [0005](../specs/0005-native-binary.md) |
| 2.8 | Gate that compares the output of `run` and `build` | S | 2.7 | Done | felipe1181 | [0005](../specs/0005-native-binary.md) |
| 2.9 | Five benchmarks against Rust, and the 5% gate | M | 2.6, 2.7, 2.19 | Free | | [0005](../specs/0005-native-binary.md) |
| 2.10 | CI on Linux arm64 | S | 2.3 | Free | | none |
| 2.11 | Run `test` blocks | M | 2.24 | Free | | [0005](../specs/0005-native-binary.md) |
| 2.12 | `kariri cost`: allocations, copies and size per function | M | 2.6 | Free | | [0003](../specs/0003-agent-tools.md) |
| 2.13 | `raw`, `struct` and `extern "C"` | L | 2.6 | Free | | [0009](../specs/0009-raw-layer.md) |
| 2.14 | `kariri guide <topic>`, with the list of methods taken from the checker | M | 1.8 | Free | | [0003](../specs/0003-agent-tools.md) |
| 2.15 | `kariri init`, with short instructions for agents | S | 1.8 | Free | | [0003](../specs/0003-agent-tools.md) |
| 2.16 | The checker hands over the type of each expression and the meaning of each name | M | 2.1 | Done | felipe1181 | [0012](../specs/0012-intermediate-representation.md) |
| 2.17 | Decide how Cranelift passes the dependency gate: it is not used | S | 2.1 | Done | felipe1181 | [0005](../specs/0005-native-binary.md) |
| 2.18 | Maps | M | 2.24 | Free | | [0005](../specs/0005-native-binary.md) |
| 2.19 | Members of lists, maps and text, such as `map`, `sort` and `split` | L | 2.18 | Free | | [0005](../specs/0005-native-binary.md) |
| 2.20 | `Money`, `Duration` and `Time` | M | 2.3 | Free | | [0005](../specs/0005-native-binary.md) |
| 2.21 | Verify the intermediate representation before a back end receives it | S | 2.2 | Done | felipe1181 | [0012](../specs/0012-intermediate-representation.md) |
| 2.22 | Records: create, read and change fields | M | 2.4 | Done | felipe1181 | [0005](../specs/0005-native-binary.md) |
| 2.23 | Lists: create, change and go through, with verified access | M | 2.22 | Done | felipe1181 | [0005](../specs/0005-native-binary.md) |
| 2.24 | `T?`, `T!` and `?` | M | 2.5 | Free | | [0005](../specs/0005-native-binary.md) |

The way to the first program that runs:

```mermaid
flowchart LR
  b1["2.1 Design"] --> b16["2.16 Types from<br/>the checker"] --> b2["2.2 Lowering"] --> b21["2.21 Verifier"] --> b3["2.3 LLVM text and<br/>kariri run"]
  b1 --> b17["2.17 Dependency<br/>gate"] --> b3
  b3 --> b4["2.4 Text"] --> b22["2.22 Records"] --> b23["2.23 Lists"]
  b3 --> b7["2.7 kariri build"]
  b23 --> b6["2.6 Ownership"]
  b23 --> b5["2.5 Variants"] --> b24["2.24 T? and T!"] --> b18["2.18 Maps"] --> b19["2.19 Members"]
  b6 --> b9["2.9 Benchmarks"]
  b7 --> b9
  b19 --> b9

  classDef done fill:#d9f2e3,stroke:#2f855a,color:#1a202c
  class b1,b2,b3,b4,b5,b7,b16,b17,b21,b22,b23 done
```

## Stage 3. Service

**Ends when** a service reaches 80% of the throughput of an equivalent one in Rust, and spends 24 hours under load without growing in memory.

| # | Activity | Size | Depends on | Status | Owner | Spec |
| --- | --- | --- | --- | --- | --- | --- |
| 3.1 | Runtime with one event loop per core and load limits | L | 2.6 | Free | | [0006](../specs/0006-services-and-data.md) |
| 3.2 | `kariri.toml`, permissions and the `Secret` type | M | 2.5 | Free | | [0006](../specs/0006-services-and-data.md) |
| 3.3 | HTTP server and JSON | L | 3.1 | Free | | [0006](../specs/0006-services-and-data.md) |
| 3.4 | `api`: routes, validation, access and errors | L | 3.3 | Free | | [0006](../specs/0006-services-and-data.md) |
| 3.5 | `table`: connection to Postgres and migrations | L | 3.1, 3.2 | Free | | [0006](../specs/0006-services-and-data.md) |
| 3.6 | `atomic`, `unique` and queries with parameters: `find`, `insert`, `where`, `sort`, `take`, `delete` | L | 3.5 | Free | | [0006](../specs/0006-services-and-data.md) |
| 3.7 | OpenAPI description | S | 3.4 | Free | | [0006](../specs/0006-services-and-data.md) |
| 3.8 | HTTP client that refuses internal addresses | M | 3.1 | Free | | [0006](../specs/0006-services-and-data.md) |
| 3.9 | Load test against Rust, and 24 hours of stability | M | 3.4, 3.6 | Free | | [0006](../specs/0006-services-and-data.md) |

## Stage 4. AI

**Ends when** an agent spends half the tokens per task compared with TypeScript, with the same success rate.

| # | Activity | Size | Depends on | Status | Owner | Spec |
| --- | --- | --- | --- | --- | --- | --- |
| 4.1 | Client for the first provider, with models by nickname | M | 3.2, 3.8 | Free | | [0007](../specs/0007-ai-calls.md) |
| 4.2 | `ai` with typed answers | L | 4.1 | Free | | [0007](../specs/0007-ai-calls.md) |
| 4.3 | Allowed tools | M | 4.2 | Free | | [0007](../specs/0007-ai-calls.md) |
| 4.4 | Budget, deadline, cache and metrics | M | 4.2 | Free | | [0007](../specs/0007-ai-calls.md) |
| 4.5 | `mock` in tests, with no real calls by default | S | 4.2, 2.11 | Free | | [0007](../specs/0007-ai-calls.md) |
| 4.6 | `kariri context` and `kariri fix` | M | 1.7 | Free | | [0003](../specs/0003-agent-tools.md) |
| 4.7 | `kariri mcp`, optional, measured with the 50 tasks | M | 2.14, 4.6 | Free | | [0003](../specs/0003-agent-tools.md) |
| 4.8 | Measurement of tokens per solved task against TypeScript | M | 4.5, 4.7 | Free | | [0004](../specs/0004-ai-trial.md) |

## Stage 5. Cloud

**Ends when** a real service is in production on AWS.

| # | Activity | Size | Depends on | Status | Owner | Spec |
| --- | --- | --- | --- | --- | --- | --- |
| 5.1 | `par` and tasks that end with their block | M | 3.1 | Free | | [0008](../specs/0008-concurrency.md) |
| 5.2 | `actor` with supervision | L | 5.1 | Free | | [0008](../specs/0008-concurrency.md) |
| 5.3 | `queue` with retries | L | 3.5, 5.1 | Free | | [0008](../specs/0008-concurrency.md) |
| 5.4 | `cron` | M | 5.3 | Free | | [0008](../specs/0008-concurrency.md) |
| 5.5 | Packages for a container and for Lambda | M | 3.4 | Free | | [0010](../specs/0010-cloud-packages.md) |
| 5.6 | Signed releases with proven origin | M | 2.7 | Free | | [0010](../specs/0010-cloud-packages.md) |
| 5.7 | A real service in production | L | 4.2, 5.5 | Free | | [0010](../specs/0010-cloud-packages.md) |

## Stage 6. Compiler in Kariri

**Starts when** the Rust version is complete and stable. **Ends when** the compiler in Kariri compiles itself, passes the same tests and produces identical binaries in two builds in a row.

| # | Activity | Size | Depends on | Status | Owner | Spec |
| --- | --- | --- | --- | --- | --- | --- |
| 6.1 | Lexer and parser in Kariri | L | 5.7 | Free | | [0011](../specs/0011-compiler-in-kariri.md) |
| 6.2 | Type checker in Kariri | L | 6.1 | Free | | [0011](../specs/0011-compiler-in-kariri.md) |
| 6.3 | Code generator in Kariri | L | 6.2, 2.13 | Free | | [0011](../specs/0011-compiler-in-kariri.md) |
| 6.4 | The compiler compiles itself, compared build by build | M | 6.3 | Free | | [0011](../specs/0011-compiler-in-kariri.md) |
| 6.5 | The Kariri version becomes official | S | 6.4 | Free | | [0011](../specs/0011-compiler-in-kariri.md) |

## Stage 7. Later

WebAssembly, a package manager and other databases. Use will decide the order.
