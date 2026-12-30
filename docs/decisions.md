# Decisions

One section per decision, oldest first. To change one, add a new section and mark the old one as replaced, so that the history stays readable.

## 1. Test the syntax with AI before generating code

**Accepted on 2026-12-29.**

No model has seen Kariri. In languages with little training material, unaided success is close to zero on hard tasks, and repairing errors costs more tokens than writing code. Changing the syntax is cheap now and expensive once a code generator depends on it.

**So** the type checker, the guide and a trial with 50 tasks come before the first binary.

**Result on 2026-12-29:** a large model solved 45 of 50 tasks on the first attempt and all by the second, above the criterion of 80%. Smaller models were not tested. See the [results](../evals/results.md).

## 2. Write the first compiler in Rust and the second in Kariri

**Accepted on 2026-12-29.**

Rust gives us speed, memory safety and mature libraries for Cranelift, LLVM, networking and Postgres. A compiler written in Kariri tests the language in a large program, and lets people who know Kariri contribute to it.

**So** the Rust version delivers the whole language first. The move starts only when it is complete and stable, and goes one part at a time. The Rust version is kept to rebuild everything from scratch.

**The cost** is maintaining two compilers during the move.

## 3. No garbage collector

**Accepted on 2026-12-29.**

Garbage collection pauses appear as latency spikes under load, and the collector needs spare memory.

**So** the compiler finds the owner of each value and chooses the stack, a request arena or reference counting. See [where a value lives](architecture/runtime.md#where-a-value-lives).

**The cost** is that a hidden copy can make a program slower than Rust written by hand. `kariri cost` must show those copies.

## 4. LLVM for production, Cranelift for development

**Accepted on 2026-12-29.**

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

## 13. Risk, duplication and mutation are measured, not judged

**Accepted on 2026-12-30.**

Agents write much of the code, and they write it faster than people can read it. The limits follow the methods of Robert C. Martin for working with agents: test first, simple functions, and tests that are themselves tested.

**So** CRAP, duplication and mutation are gates, with the limits in [Quality gates](development/quality-gates.md). They measure `main` as it is, with no list of exceptions.

- Where a limit already in force was stricter, it stays.
- A `match` counts as one decision. Counting each arm would push people to `_ =>`, which hides the cases the compiler checks today.
- `tools/crap` is ours. The tools that exist count each arm of a `match`, and the calculation is small. It depends on `syn`, which never enters the compiler.
- Mutation runs only on the changed code, because the whole compiler takes far longer than a pull request can wait.
