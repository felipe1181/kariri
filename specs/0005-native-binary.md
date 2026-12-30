# 0005. Native binary

**Status:** Draft\
**Activities:** 2.1 to 2.9 and 2.11

## Problem

Kariri must run as fast as C and Rust, with nothing to install on the server.

## Behavior

1. `kariri run file.kri` compiles with Cranelift and runs the program.
2. `kariri build file.kri` creates one executable with LLVM.
3. Both give the same output for the same program.
4. Assigning a value copies it. The compiler removes the copy when nobody can notice.
5. The last expression of a function is its result.
6. `test` blocks run, and a failed `assert` shows both values.

## Errors

- Integer overflow, division by zero and access out of bounds end the current request or program with the source line. They never continue with a wrong value.
- An error in the compiler itself says so and asks for a report.

## Safety and limits

- Memory is freed without a garbage collector, and safe code cannot access freed memory.
- The compiler never runs code from the program or its packages while compiling.

## Done when

- [ ] Five programs run in up to 1.3× the time of Rust, on the same machine, with the method published.
- [ ] A gate runs every test program on both back ends and compares the output.
- [ ] A memory checker finds no leak or invalid access in the test programs.
- [ ] Two builds of the same source give identical files.
- [ ] CI covers Linux on arm64 and x86-64.

## Open questions

- Which five programs?
- Is LLVM linked into the command or installed separately?
