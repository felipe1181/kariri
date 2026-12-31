# 0005. Native binary

**Status:** In progress\
**Activities:** 2.3 to 2.9, 2.11, 2.17 to 2.20 and 2.22 to 2.24

## Problem

Kariri must run as fast as C and Rust, with nothing to install on the server.

## Behavior

### Commands

1. `kariri run file.kri` compiles the program to a temporary folder, runs it, removes the folder and ends with the code of the program.
2. `kariri build file.kri` creates one executable in the current folder, with the name of the file and all the optimizations of LLVM. It replaces an executable that was there, only when the new one is ready. It refuses a name that would replace a `.kri` file.
3. Both check the file first, and show the same errors as `kariri check`.
4. Both write the program as LLVM text and call `clang`, which must be installed on the machine that compiles and not on the one that only runs the executable. They start from the same [intermediate representation](0012-intermediate-representation.md) and use the same runtime, so they give the same output.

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
| No memory left for a new text or list | `the program ran out of memory`, without a position |
| Calls nested too deep | `the program ran out of stack`, without a position |

The program never continues with a wrong value.

Before running:

- **No `main`:** `this file has no main function`, with the help "add `fn main() { ... }`".
- **`main` with parameters or another result:** `main takes nothing and returns nothing or Unit!`.
- **No `clang`:** `kariri run needs clang, and it was not found`, or the same for `build`, with how to install it on that system.
- **A mistake of the compiler itself** says so and asks for a report.

## Safety and limits

- Memory is freed without a garbage collector, and safe code cannot access freed memory. Until activity 2.6 is done, memory is freed only when the program ends.
- Copying a list takes the same time for any length. The first change after a copy copies the items, and the next ones do not.
- Comparing lists inside lists also confirms that there is stack left.
- The compiler never runs code from the program or its packages while compiling.
- `clang` is called directly, without a shell, so a file name cannot become a command.
- Each function that calls another first confirms that there is stack left, of 64 MB. In recursive Fibonacci, made only of calls, this costs about 25% of the time. Functions with large locals touch each page in order, so they cannot jump over the guard page after it. A single function with more than 256 KB of locals can reach that page first, and then the system ends the program without a message.
- The temporary folder of `kariri run` is new, and only the user can open it.

## Done when

- [ ] Five programs run in up to 1.3× the time of Rust with overflow checks on, on the same machine. The method and the times against Rust without the checks are published too:

  | Program | What it measures |
  | --- | --- |
  | Recursive Fibonacci | Calls |
  | Counting primes | `Int` and loops |
  | Movement of planets | `Float` and records |
  | Counting words | Text and maps |
  | Sorting and grouping orders | Lists and functions given to methods |

- [x] A gate runs every test program with `run` and with `build`, and compares the output.
- [ ] A memory checker finds no leak or invalid access in the test programs.
- [ ] Two builds of the same source give identical files.
- [ ] CI covers Linux on arm64 and x86-64.

## Open questions

- Which versions of `clang` do we accept? Today, the ones that CI has. To be decided with activity 2.10.
- Does the released `kariri` command come with its own `clang`? It would remove the only thing to install, and make the download much larger. To be decided with activity 5.6.
