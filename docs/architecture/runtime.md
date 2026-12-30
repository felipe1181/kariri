# Runtime view

> **Planned.** Nothing on this page exists yet. It is the design that specs [0006](../../specs/0006-services-and-data.md) to [0008](../../specs/0008-concurrency.md) build on.

## Many users at once

There is one event loop per core. A task stays on the core where it was born, so almost nothing needs a lock.

```mermaid
flowchart TB
  net["Incoming connections"] --> gate{"Below the limit?"}
  gate -->|no| refuse["Answer 503"]
  gate -->|yes| spread["Hand to a core"]
  spread --> core1
  spread --> core2
  subgraph core1["Core 1"]
    loop1["Event loop"] --> tasks1["Tasks and actors"]
  end
  subgraph core2["Core 2"]
    loop2["Event loop"] --> tasks2["Tasks and actors"]
  end
  tasks1 -->|heavy computation| pool["Separate thread group"]
  tasks2 -->|heavy computation| pool

  classDef planned stroke-dasharray: 5 4
  class net,gate,refuse,spread,loop1,tasks1,loop2,tasks2,pool planned
```

The price is that one core can be busy while another is idle. That is why heavy computation goes to a separate group of threads.

A task that waits for the network becomes a small state machine without its own stack. The compiler finds the waiting points, so there is no `async` to write.

## One request, from start to end

```mermaid
sequenceDiagram
  actor Client
  participant Server as HTTP module
  participant Route as Compiled route
  participant AI as AI module
  participant DB as Postgres
  Client->>Server: POST /tickets
  Server->>Server: Check size, deadline and access
  Server->>Server: Validate fields against their types
  alt Invalid input
    Server-->>Client: 400 and the field that failed
  else Valid input
    Server->>Route: Call, with a new arena
    Route->>AI: triage(text)
    AI-->>Route: Priority or a failure
    Route->>DB: INSERT with parameters
    DB-->>Route: Ticket
    Route-->>Server: Ticket or a failure
    Server-->>Client: 200 and JSON, or an error
    Server->>Server: Free the arena at once
  end
```

## Where a value lives

Each value has one owner, found by the compiler. The programmer does not write lifetimes.

```mermaid
flowchart TD
  value["New value"] --> small{"Fixed size and<br/>used only here?"}
  small -->|yes| stack["Stack"]
  small -->|no| request{"Ends with<br/>the request?"}
  request -->|yes| arena["Request arena,<br/>freed at once"]
  request -->|no| counted["Reference counting,<br/>with reuse in place"]

  classDef planned stroke-dasharray: 5 4
  class value,small,stack,request,arena,counted planned
```

References are not stored in fields, so cycles cannot form. `kariri cost` will show where a copy or an allocation remains.

## Failures stay contained

An actor holds state and handles one message at a time. If it fails, it restarts without taking the service down.

```mermaid
stateDiagram-v2
  [*] --> Starting
  Starting --> Waiting: initial state ready
  Waiting --> Working: message arrives
  Working --> Waiting: message done
  Working --> Failed: error
  Failed --> Starting: restart within the limit
  Failed --> Stopped: too many restarts
  Waiting --> Stopped: service shuts down
  Stopped --> [*]
```

`raw` code and C libraries are outside this guarantee, because they can corrupt memory.

## First version

The first runtime uses proven Rust libraries for network, TLS and Postgres, with one Tokio instance per core. Moving to `io_uring` needs a measurement that justifies it.
