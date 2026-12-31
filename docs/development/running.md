# How a program runs

This page is for people who change what comes after the intermediate representation, or IR. What must happen is in [spec 0005](../../specs/0005-native-binary.md).

```mermaid
flowchart LR
  ir["IR"] --> text["src/llvm/<br/>LLVM text"] --> clang["clang"]
  runtime["runtime/<br/>static library"] --> clang
  clang --> program["Executable in a<br/>temporary folder"]
  program -->|run| output["Output and code<br/>of the program"]
  program -->|build| kept["Executable in the<br/>current folder"]
```

| File | Subject |
| --- | --- |
| [`src/llvm/mod.rs`](../../src/llvm/mod.rs) | The text of a whole program |
| [`src/llvm/function.rs`](../../src/llvm/function.rs) | One function: instructions, checks and calls |
| [`src/llvm/records.rs`](../../src/llvm/records.rs) | The type of each record or variant, and how two are compared |
| [`src/llvm/places.rs`](../../src/llvm/places.rs) | How a function reaches a field or an item, and changes it |
| [`src/llvm/lists.rs`](../../src/llvm/lists.rs) | What every list uses, and how two are compared |
| [`src/clang.rs`](../../src/clang.rs) | The arguments for `clang` |
| [`src/main.rs`](../../src/main.rs) | The only part that writes files and starts programs |
| [`runtime/src/lib.rs`](../../runtime/src/lib.rs) | What every program carries: the start, `print` and the errors |
| [`runtime/src/list.rs`](../../runtime/src/list.rs) | The memory of lists |
| [`build.rs`](../../build.rs) | Compiles the runtime, so that the `kariri` command can carry it |

- **Each local is a place in the stack.** LLVM moves it to a register, so the text stays simple.
- **A record travels by its address.** Each function copies the ones it receives to a place of its own. Moving the values one by one made `clang` take more than a minute with 100 copies of a large record.
- **A variant is a record with a number first.** After the number of the case there is room for the largest one, and each case is a record of its own.
- **Copying a list copies one address.** The block it points to is marked as shared, and stays marked. A change to a shared block first makes a copy of it for the place that changes. The copy is not shared, so the next changes are made in it directly. Activity 2.6 replaces the mark with a count.
- **A check is two blocks.** After an operation that can fail, the program goes to `stop`, which calls the runtime, or to `go`, which continues.
- **The two sides agree by name.** `src/llvm/mod.rs` declares the functions of the runtime. A change in one needs the same change in the other, and only [`tests/run.rs`](../../tests/run.rs) notices the difference.

## Adding an instruction

1. Add it to [`src/ir/mod.rs`](../../src/ir/mod.rs), to its text and to the verifier.
2. Write it in `src/llvm/function.rs`.
3. Run a program that uses it in `tests/run.rs`, with a value at each limit.
