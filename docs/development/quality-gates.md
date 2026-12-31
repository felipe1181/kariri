# Quality gates

Nothing enters `main` while a gate fails. One script runs them on your machine, in the git hook and in CI:

```sh
scripts/check.sh all
```

On Windows, run it from Git Bash.

## Set up once

```sh
git config core.hooksPath .githooks
cargo install --locked cargo-llvm-cov cargo-deny cargo-mutants@27.1.0 jscpd@5.5.0
```

The tests run programs, so they also need [`clang`](https://releases.llvm.org/). The machines of CI already have it.

The first line turns on the hooks: format, lints, documentation and tests run before each commit. The compiler version comes from [`rust-toolchain.toml`](../../rust-toolchain.toml).

## Gates in force

| Gate | Tool | Blocks when | Where the rule lives |
| --- | --- | --- | --- |
| Format | rustfmt | The code is not formatted | `rustfmt.toml` |
| Warnings | clippy, rustdoc | There is any warning | `Cargo.toml` |
| Simple code | clippy | A function has over 60 lines or cognitive complexity above 15 | `clippy.toml` |
| No crashes | clippy | Production code uses `unwrap`, `expect`, `panic`, `todo`, `unreachable`, unchecked indexing or `as` | `Cargo.toml` |
| No silenced rule | clippy | Any `#[allow(...)]` appears | `Cargo.toml` |
| `unsafe` only in the runtime | rustc, clippy | `unsafe` appears in the compiler, or in `runtime/` without a written reason | `Cargo.toml`, `runtime/Cargo.toml` |
| Tests | cargo test, on Linux, macOS and Windows | A test fails | `tests/`, `src/` |
| Same output | `tests/run.rs` | A test program shows, or ends with, something different with `kariri run` and with `kariri build` | `tests/run.rs` |
| Repository | `tests/project.rs` | A link is broken, a spec lacks a section, or the skills differ between agents | `tests/project.rs` |
| Guide | `tests/types.rs` | A program in the guide is wrong, or the guide passes 7,000 bytes, about 2,000 tokens | `tests/types.rs` |
| Architecture | `tests/project.rs` | Modules depend on each other in a cycle, or code outside `src/main.rs` touches files, processes, the network or the terminal | `tests/project.rs` |
| Coverage | cargo-llvm-cov | Less than 90% of lines or of regions is tested, in `src/` and `runtime/` together | `scripts/check.sh` |
| Risk of change | `tools/crap` | A function of `src/` or `runtime/` has CRAP of 10 or more, or cyclomatic complexity above 8 | `tools/crap/src/main.rs` |
| Duplication | jscpd | Over 3% of the lines repeat, counting code that is 80% alike | `scripts/check.sh` |
| Mutation | cargo-mutants, in pull requests | The tests notice less than 85% of the errors planted in the changed code | `scripts/check.sh` |
| Dependencies | cargo-deny | There is an advisory, a refused license or an unknown origin | `deny.toml` |

## What the numbers mean

**Cyclomatic complexity** counts the paths through a function: 1, plus 1 for each `if`, loop, `match`, guard, `let ... else`, `&&` and `||`. A `match` counts once, however many arms it has, because the compiler proves that none is missing. The `?` operator does not count.

**CRAP** joins complexity and coverage, to show which functions are risky to change:

```text
CRAP = complexity² × (1 − coverage)³ + complexity
```

A function of complexity 8 with every line tested has 8. The same function with half of its lines tested has 16, and is refused.

**Regions** are the pieces of code between decisions. They stand in for branch coverage, which Rust only measures in its unstable version.

**Mutation** plants a small error, such as `<` in place of `<=`, and runs the tests. If they still pass, nobody checks that behavior. Coverage says that a line ran. Mutation says that someone looked at the result.

An error that goes unnoticed is one of three things: an example is missing, a test compares too little, or the change alters nothing. The first two need a test. The third needs a sentence in the pull request.

Warnings are off while the errors run. Otherwise an error that leaves a variable unused would be refused by the compiler and never reach the tests.

### Where the compiler stands

Measured on 2026-12-30, on all of `src/`. The mutation gate only sees the code that each pull request changes, so this number is a reference and blocks nothing.

| Measure | Result |
| --- | --- |
| Lines and regions tested | 97.00% and 94.95% |
| Functions above the limits | 0 of 272 |
| Repeated lines, with `tools/` and `tests/` | 0.33% |
| Planted errors that the tests notice | 621 of 696, or 89%. Activity 1.15 of the [plan](../plan.md) covers the rest |

## Gates to come

| Gate | Blocks when | Activity in the [plan](../plan.md) |
| --- | --- | --- |
| Hostile input | Fuzzing crashes or hangs the compiler | 1.10 |
| Arithmetic | An operation can overflow without being handled | 1.11 |
| Performance | A benchmark gets more than 5% slower | 2.9 |
| Release | The signature or the origin does not match | 5.6 |

Long tests will run every night and before each release, so that a pull request gets its answer within 10 minutes.

## When a gate fails

Fix the cause. Raising a limit, removing a test or silencing a rule changes the standard for everyone, so it needs its own pull request and a section in [Decisions](../decisions.md).
