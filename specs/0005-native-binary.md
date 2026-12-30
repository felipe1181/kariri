# 0005. Native binary

**Status:** Approved\
**Activities:** 2.3 to 2.9, 2.11 and 2.17 to 2.20

## Problem

Kariri must run as fast as C and Rust, with nothing to install on the server.

## Behavior

### Commands

1. `kariri run file.kri` compiles with Cranelift, in memory, and runs the program. It needs nothing besides the `kariri` command.
2. `kariri build file.kri` creates one executable with LLVM. It writes the program as LLVM text and calls `clang`, which must be installed on the machine that builds and not on the one that runs.
3. Both check the file first, and show the same errors as `kariri check`.
4. Both give the same output for the same program. They start from the same [intermediate representation](0012-intermediate-representation.md) and call the same runtime.

### Program

5. A program starts at `fn main()`, which takes nothing and returns nothing or `Unit!`:

   ```kri
   fn main() {
     print("hello")
   }
   ```

   Files with `api`, `queue` or `cron` start in another way, defined in [0006](0006-services-and-data.md).
6. The last expression of a function is its result.
7. Assigning a value copies it. The compiler removes the copy when nobody can notice.
8. `print` writes the value and a line break to the standard output. A `Float` is written with the fewest digits that read back as the same number, and always with a point or an exponent: `2.0`. What was printed before an error is not lost.
9. `test` blocks run, and a failed `assert` shows both values.

### Runtime

10. The runtime is a separate crate, `runtime/`, and the only one where `unsafe` is allowed. Each use has a written reason, required by a gate. The compiler keeps `unsafe` forbidden.

## Errors

An error while running is written to the standard error output as `file.kri:3:12: message`, and the program ends with code 1.

| When | Message |
| --- | --- |
| A result is too large or too small | `the result does not fit in Int`, or in the type it has |
| `Int` division or remainder by zero | `division by zero` |
| Access out of bounds | `position 5 is outside a list of 3 items` |
| `main` returns a failure | `error: ` and the message of the failure, without a position |
| Calls nested too deep | `the program ran out of stack`, without a position |

The program never continues with a wrong value.

Before running:

- **No `main`:** `this file has no main function`, with the help "add `fn main() { ... }`".
- **`main` with parameters or another result:** `main takes nothing and returns nothing or Unit!`.
- **`kariri build` without `clang`:** `kariri build needs clang, and it was not found`, with how to install it on that system.
- **A mistake of the compiler itself** says so and asks for a report.

## Safety and limits

- Memory is freed without a garbage collector, and safe code cannot access freed memory. Until activity 2.6 is done, memory is freed only when the program ends.
- The compiler never runs code from the program or its packages while compiling.
- `clang` is called directly, without a shell, so a file name cannot become a command.
- Running out of stack ends the program at a guard page. Functions with large locals touch each page in order, so they cannot jump over it.

## Done when

- [ ] Five programs run in up to 1.3× the time of Rust with overflow checks on, on the same machine. The method and the times against Rust without the checks are published too:

  | Program | What it measures |
  | --- | --- |
  | Recursive Fibonacci | Calls |
  | Counting primes | `Int` and loops |
  | Movement of planets | `Float` and records |
  | Counting words | Text and maps |
  | Sorting and grouping orders | Lists and functions given to methods |

- [ ] A gate runs every test program on both back ends and compares the output.
- [ ] A memory checker finds no leak or invalid access in the test programs.
- [ ] Two builds of the same source give identical files.
- [ ] CI covers Linux on arm64 and x86-64.

## Open questions

- How does Cranelift pass the dependency gate? Version 0.139.1 brings two versions of `hashbrown`, `mach2` and `windows-sys`, and the Zlib license of `foldhash`. `deny.toml` refuses all of them. To be decided in activity 2.17, before 2.3.
- Does the released `kariri` command come with its own `clang`? It would remove the only thing to install, and make the download much larger. To be decided with activity 5.6.
