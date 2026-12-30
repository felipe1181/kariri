# 0011. Compiler in Kariri

**Status:** Draft\
**Activities:** 6.1 to 6.5

## Problem

A language proves itself in a large program. A compiler written in Kariri tests the language and lets those who use it also build it.

## Behavior

1. Work starts only when the Rust version is complete and stable.
2. The parts move in this order: lexer and parser, type checker, code generator.
3. Each part gives the same result as the Rust version for every test.
4. The compiler in Rust compiles the one in Kariri, which then compiles itself.
5. The Rust version stays in the repository, able to rebuild everything.

## Errors

Error messages are the same in both versions, word for word. A difference is a failure of the new version until someone decides otherwise.

## Safety and limits

- The limits against hostile input are the same.
- Rebuilding from the Rust version confirms that the official binary was not tampered with.

## Done when

- [ ] The compiler in Kariri compiles itself.
- [ ] It passes the same tests as the Rust version.
- [ ] Two builds in a row give identical binaries.
- [ ] CI repeats the whole path, starting from Rust.

## Open questions

- After the change, do new features enter both versions?
- Does the new version call LLVM through `extern "C"`?
