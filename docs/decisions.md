# Decisions

One section per decision, oldest first. To change one, add a new section and mark the old one as replaced, so that the history stays readable.

## 1. Test the syntax with AI before generating code

**Accepted on 2026-12-29.**

No model has seen Kariri. In languages with little training material, unaided success is close to zero on hard tasks, and repairing errors costs more tokens than writing code. Changing the syntax is cheap now and expensive once a code generator depends on it.

**So** the type checker, the guide and a trial with 50 tasks come before the first binary.

**Result on 2026-12-29:** a large model solved 45 of 50 tasks on the first attempt and all by the second, above the criterion of 80%. Smaller models were not tested. See the [results](../evals/results.md).

## 2. Write the first compiler in Rust and the second in Kariri

**Accepted on 2026-12-29.**

Rust gives us speed, memory safety and mature libraries for networking and Postgres. A compiler written in Kariri tests the language in a large program, and lets people who know Kariri contribute to it.

**So** the Rust version delivers the whole language first. The move starts only when it is complete and stable, and goes one part at a time. The Rust version is kept to rebuild everything from scratch.

**The cost** is maintaining two compilers during the move.

## 3. No garbage collector

**Accepted on 2026-12-29.**

Garbage collection pauses appear as latency spikes under load, and the collector needs spare memory.

**So** the compiler finds the owner of each value and chooses the stack, a request arena or reference counting. See [where a value lives](architecture/runtime.md#where-a-value-lives).

**The cost** is that a hidden copy can make a program slower than Rust written by hand. `kariri cost` must show those copies.

## 4. LLVM for production, Cranelift for development

**Accepted on 2026-12-29. Replaced on 2026-12-30 by [decision 11](#11-only-llvm-through-its-text-format-and-clang).**

LLVM produces the fastest code and compiles slowly. Cranelift does the opposite.

**So** `kariri build` uses LLVM and `kariri run` uses Cranelift. A gate compares their results.

## 5. Routes say who can call them

**Accepted on 2026-12-29.**

Missing authentication is one of the most common failures in services, and it is invisible in the code.

**So** an `api` without `auth` or `public` does not compile. The parser already enforces this.

## 6. Braces instead of indentation

**Proposed.** The AI trial used braces and passed. It did not compare the two forms.

The indented version of the sample service used 5% fewer tokens, but there a wrong space changes the meaning of the program without any warning.

## 7. Only Postgres, and one AI provider, in the first version

**Proposed.**

Each additional database or provider multiplies tests. The interface stays ready for others.

## 8. English in the code and the repository

**Accepted on 2026-12-29.**

Models know English terms best, and contributors come from anywhere.

## 9. The command line teaches the language, and MCP is optional

**Proposed.**

Coding agents already use the terminal, and the description of each MCP tool also costs tokens.

**So** `kariri guide`, `kariri check` and `kariri init` are the main path. `kariri mcp` offers the same content in three tools, and becomes the recommended path only if the 50 tasks show that it is better.

## 10. One intermediate representation, made of blocks and locals

**Accepted on 2026-12-30.**

The steps after the checker must agree on what a program does. A form in which each local is assigned only once is common in compilers, but LLVM already builds it by itself, and finding the last use of a value is simpler on ordinary variables.

**So** the checked program becomes blocks of simple instructions over locals that can change, described in [spec 0012](../specs/0012-intermediate-representation.md). Every decision about meaning is made before the code generator, so WebAssembly or another back end can come later without repeating them.

**The cost** is one more step between the source and the binary.

## 11. Only LLVM, through its text format and `clang`

**Accepted on 2026-12-30.** It replaces [decision 4](#4-llvm-for-production-cranelift-for-development).

Cranelift would let `kariri run` work with nothing installed. Version 0.139.1 does not pass our [dependency gate](development/quality-gates.md): it brings two versions of `hashbrown`, `mach2` and `windows-sys`, and the Zlib license of `foldhash`. It also needs a second back end, and `unsafe` to run code in memory.

Linking LLVM into the compiler means installing the exact LLVM version on every development machine and in CI, on three systems. Its text format needs no library, and `clang` also links the final binary.

**So** both `kariri run` and `kariri build` write LLVM text and call `clang`. The dependency gate keeps its limits, and the compiler keeps having no dependencies. In a [test outside the repository](#12-compare-speed-with-rust-that-has-the-same-checks), code written this way ran as fast as Rust with the same checks.

**The cost** is that whoever runs or builds a program must have `clang`, that `kariri run` takes longer to start, and that the text can change between LLVM versions.

## 12. Compare speed with Rust that has the same checks

**Accepted on 2026-12-30.**

Kariri stops on integer overflow, and Rust in release mode does not. We measured what that check costs, on Linux x86-64, with rustc 1.100.1 `-O`, clang 18 `-O3` and Cranelift 0.139.1. Median of 7 runs, in seconds:

| Program | Rust | Rust with checks | LLVM text with checks | Cranelift with checks |
| --- | --- | --- | --- | --- |
| Longest Collatz sequence below 3 million | 0.58 | 0.87 | 0.87 | 1.04 |
| Recursive Fibonacci of 40 | 0.30 | 0.50 | not measured | not measured |
| Primes below 2 million | 0.37 | 0.37 | not measured | not measured |

The check alone costs from nothing to 1.7×, so no compiler that keeps it can promise 1.3× against Rust without it.

**So** the goal of 1.3× is measured against Rust with `overflow-checks = true`, and both comparisons are published.

**The cost** is that a program made only of integer arithmetic can be slower than Rust as most people compile it.

## 13. Risk, duplication and mutation are measured, not judged

**Accepted on 2026-12-30.**

Agents write much of the code, and they write it faster than people can read it. The limits follow the methods of Robert C. Martin for working with agents: test first, simple functions, and tests that are themselves tested.

**So** CRAP, duplication and mutation are gates, with the limits in [Quality gates](development/quality-gates.md). They measure `main` as it is, with no list of exceptions.

- Where a limit already in force was stricter, it stays.
- A `match` counts as one decision. Counting each arm would push people to `_ =>`, which hides the cases the compiler checks today.
- `tools/crap` is ours. The tools that exist count each arm of a `match`, and the calculation is small. It depends on `syn`, which never enters the compiler.
- Mutation runs only on the changed code, because the whole compiler takes far longer than a pull request can wait.
