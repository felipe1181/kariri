# 0009. Low-level layer

**Status:** Draft\
**Activities:** 2.13

## Problem

Some code needs pointers, an exact memory layout, SIMD or a C library. Without a way to do that, people leave the language.

## Behavior

1. `struct Name packed { ... }` defines the exact layout.
2. `extern "C" fn` declares a C function.
3. `raw fn` can use pointers and call C.
4. The rest of the program calls a `raw fn` like any other function.

## Errors

Using a pointer or calling C outside `raw` does not compile. `raw` without permission in `kariri.toml` does not compile, and the message shows the line to add.

## Safety and limits

- `raw` is off by default and needs permission per project and per package.
- `kariri check` lists every `raw` block in the project and its packages.
- Inside `raw`, the guarantees about memory and contained failures do not apply.

## Done when

- [ ] A program calls a C function and gives the right result on Linux, macOS and Windows.
- [ ] There is a test for each refusal above.
- [ ] A package that uses `raw` without permission does not compile.

## Open questions

- Must each `raw fn` have a written reason?
