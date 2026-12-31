# Compiler view

The compiler is a library with a thin command on top. `src/main.rs` reads arguments and files, and `src/lib.rs` exposes the front end.

## From source to binary

```mermaid
flowchart TB
  source[".kri source"] --> lexer["Lexer"]
  lexer -->|tokens| parser["Parser"]
  parser -->|syntax tree| types["Type checker"]
  types -->|typed tree| ir["Intermediate representation"]
  ir -->|run, build| llvm["LLVM text and clang"]
  ir -.->|later| wasm["WebAssembly"]
  llvm --> binary["Native binary"]
  types --> check["kariri check"]
  types --> tools["context, fix, cost"]

  classDef planned stroke-dasharray: 5 4
  class wasm,tools planned
```

| Step | What it does | Status |
| --- | --- | --- |
| Lexer | Splits the text into tokens and tracks brackets, so that a line break inside `( )` is ignored | Works |
| Parser | Builds the syntax tree and stops at the first error | Works |
| Type checker | Resolves names, infers types and requires absences and failures to be handled. Each declaration reports its first error | Works |
| Intermediate representation | Writes every decision about meaning once, so that every step after it agrees. Later steps on it remove copies, choose stack or arena, and turn waiting tasks into state machines. See its [spec](../../specs/0012-intermediate-representation.md) | Works for functions, `Int`, `Float`, `Bool`, text, records, variants, lists, `if`, `match` and loops. `kariri run` and `kariri build` use it |
| LLVM | The compiler writes LLVM text, and `clang` turns it into machine code. The runtime goes inside each program | Works with what the step above covers |

`kariri run` and `kariri build` use the same path, with fewer or more optimizations. The reasons for using only LLVM are in [decision 11](../decisions.md#11-only-llvm-through-its-text-format-and-clang).

## Modules today

An arrow means "uses". The compiler has no dependencies outside the standard library. The runtime, in [`runtime/`](../../runtime/src/lib.rs), is a crate of its own that `build.rs` compiles and the command carries.

```mermaid
flowchart LR
  main["main.rs<br/>command"] --> check["check/<br/>names and types"]
  main --> parser["parser/<br/>grammar rules"]
  lower["lower/<br/>tree to IR"] --> check
  lower --> ir["ir/<br/>intermediate representation"]
  lower --> ast
  main --> lower
  main --> llvm["llvm/<br/>IR to LLVM text"]
  main --> clang["clang.rs<br/>arguments of clang"]
  llvm --> ir
  llvm --> diagnostic
  ir --> diagnostic
  check --> ast
  check --> token
  check --> diagnostic
  parser --> lexer["lexer.rs<br/>text to tokens"]
  parser --> ast["ast.rs<br/>syntax tree"]
  lexer --> token["token.rs<br/>words and symbols"]
  parser --> token
  ast --> token
  parser --> diagnostic["diagnostic.rs<br/>error messages"]
  lexer --> diagnostic
  token --> diagnostic
  ast --> diagnostic
```

Dependencies point to the right only. `diagnostic.rs` knows nothing about the rest, the checker and the parser do not know each other, and no module depends on the command. `main.rs` also uses `diagnostic.rs` to show errors.

## How a check runs

```mermaid
sequenceDiagram
  actor User as Developer or agent
  participant Main as main.rs
  participant Parser as parser
  participant Lexer as lexer
  participant Check as check
  User->>Main: kariri check file.kri
  Main->>Main: Verify the extension and read the file
  Main->>Parser: parse(source)
  Parser->>Lexer: tokenize(source)
  Lexer-->>Parser: Tokens or an error
  alt The syntax is wrong
    Parser-->>Main: First error
  else The syntax is right
    Parser-->>Main: Syntax tree
    Main->>Check: check(items)
    Check-->>Main: First error of each declaration, or the facts
  end
  Main-->>User: Errors with line and fix, or "no errors"
```

## From Rust to Kariri

The first compiler is written in Rust. The second is written in Kariri, and work on it starts only when the first is complete and stable. The reasons are in [decision 2](../decisions.md#2-write-the-first-compiler-in-rust-and-the-second-in-kariri).

```mermaid
flowchart LR
  rust["Compiler in Rust"] -->|compiles| first["Compiler in Kariri,<br/>first build"]
  source["Compiler source<br/>in Kariri"] --> first
  first -->|compiles the same source| second["Second build"]
  second -->|compiles the same source| third["Third build"]
  second --> compare{"Identical?"}
  third --> compare
  compare -->|yes| official["Becomes the official compiler"]
  compare -->|no| fix["Find the difference"]

  classDef planned stroke-dasharray: 5 4
  class rust,first,source,second,third,compare,official,fix planned
```

The parts move one at a time: parser, type checker, then code generator. Each must give the same result as the Rust version on the same tests. The Rust version stays in the repository, so that anyone can rebuild everything from scratch and confirm that the official binary was not tampered with.
