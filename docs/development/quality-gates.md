# Quality gates

Nothing enters `main` while a gate fails. One script runs them on your machine, in the git hook and in CI:

```sh
scripts/check.sh all
```

On Windows, run it from Git Bash.

## Set up once

```sh
git config core.hooksPath .githooks
cargo install --locked cargo-llvm-cov cargo-deny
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
| Coverage | cargo-llvm-cov | Line coverage is below 85% | `scripts/check.sh` |
| Dependencies | cargo-deny | There is an advisory, a refused license or an unknown origin | `deny.toml` |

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
