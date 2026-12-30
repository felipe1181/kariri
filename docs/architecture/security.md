# Security view

The goal is to rule out, at compile time, the most common failures of C, Rust and Go, and to close by default what the compiler cannot prove. No language prevents every failure: a wrong business rule or a defect in the compiler itself is still possible.

To report a vulnerability, follow [SECURITY.md](../../SECURITY.md).

## What is trusted

```mermaid
flowchart LR
  subgraph outside["Not trusted"]
    file["Any .kri file"]
    request["Requests"]
    answer["Model answers"]
    package["Packages"]
  end
  subgraph checks["Checks"]
    limits["Size and nesting limits"]
    types["Types and limits"]
    schema["Answer schema and<br/>allowed tools"]
    permission["Permissions in kariri.toml"]
  end
  subgraph inside["Trusted"]
    compiler["Compiler"]
    program["Compiled program"]
  end
  file --> limits --> compiler
  request --> types --> program
  answer --> schema --> program
  package --> permission --> program

  classDef planned stroke-dasharray: 5 4
  class request,answer,package,types,schema,permission,program planned
```

Today only the first path exists: a hostile source file cannot crash the compiler. Code nested more than 64 levels deep, or with more than 128 operators or calls hanging from each other, is refused, and [tests](../../tests/syntax.rs) damage every example at every character.

`kariri run` writes the program in a new folder that only the user can open, and calls `clang` without a shell. The name of the file is written in the program byte by byte, so it cannot become code.

## Failures the language rules out

`kariri check` already refuses an absence, a failure or a mixed type that was not handled. The other guarantees depend on the code generator and the runtime, and are planned.

| Failure | Where it happens | What Kariri does |
| --- | --- | --- |
| Access out of bounds, use after free | C, and Rust with `unsafe` | Owner found by the compiler and bounds verified |
| Data race | C and Go | Tasks do not share memory that can change |
| Null pointer | C and Go | There is no null. `T?` must be handled |
| Silent integer overflow | C, Go and Rust in release mode | It is an error. Wrapping needs its own function |
| Conversion that loses data | C, Go and Rust's `as` | It can fail, and the failure must be handled |
| Ignored error | C and Go | Ignoring a `T!` does not compile |
| Crash from `unwrap` | Rust | `unwrap` does not exist |
| Forgotten background task | Go | Every task belongs to a block and ends with it |
| Malicious code when installing a package | Rust, with `build.rs` | A package runs nothing during compilation |

`raw` is the known weak point. It is off by default, needs permission per project and is listed by `kariri check`.

## Rules for every service

1. **Routes are closed.** An `api` says `auth` or `public`, or it does not compile. The parser already requires this.
2. **Injection is stopped by types.** SQL, commands, HTML and file paths do not accept text built from outside data.
3. **Secrets have a type.** `Secret` never appears in logs, JSON or errors, and is compared in constant time.
4. **Packages ask for permission** to use the network, the disk or `raw`.
5. **The internal network is protected.** Calls to an address that came from a user refuse internal IPs, including the AWS metadata address.
6. **Limits are always on** for body size, time, connections and memory.
7. **AI is outside input.** Instructions and user text travel separately, the answer goes through its type, and the model reaches only the listed tools. This reduces prompt injection and does not eliminate it.

## Safety of the project itself

```mermaid
flowchart LR
  change["Change"] --> hook["Local gates"] --> pr["Pull request"]
  pr --> ci["CI: Linux, macOS and Windows"]
  pr --> deps["Dependency check"]
  pr --> review["Human review"]
  ci --> main["main"]
  deps --> main
  review --> main
  main --> release["Signed release"]

  classDef planned stroke-dasharray: 5 4
  class release planned
```

CI actions are pinned by commit, CI can only read the repository, and the project has no dependencies so far.
