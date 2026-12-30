# Architecture

Each page answers one question. Start with the overview below.

| View | Question it answers |
| --- | --- |
| [Overview](#overview) | What surrounds Kariri, and what goes into a binary? |
| [Compiler](compiler.md) | How does source text become a binary, and how will the compiler move to Kariri? |
| [Runtime](runtime.md) | How does a service handle many users, memory and failures? |
| [Security](security.md) | What is trusted, and which failures are ruled out? |
| [Deployment](deployment.md) | How does a service run on AWS? |

In the diagrams, **solid** boxes exist today and **dashed** boxes are planned.

## Overview

People and AI agents use the same command. The command turns `.kri` files into one native binary, which talks to the database and the model provider.

```mermaid
flowchart LR
  dev["Developer"]
  agent["AI agent"]
  source[".kri files"]
  config["kariri.toml"]
  cli["kariri command"]
  binary["Native binary"]
  users["Users of the service"]
  db[("Postgres")]
  model["AI provider"]

  dev --> source
  agent --> source
  dev --> cli
  agent --> cli
  source --> cli
  config --> cli
  cli --> binary
  users --> binary
  binary --> db
  binary --> model

  classDef planned stroke-dasharray: 5 4
  class config,binary,users,db,model planned
```

## What goes into the binary

```mermaid
flowchart TB
  subgraph binary["One native binary"]
    direction LR
    code["Compiled program"]
    subgraph runtime["Runtime"]
      loops["One event loop per core"]
      actors["Actors and supervision"]
      limits["Deadlines and load limits"]
    end
    subgraph service["Service modules"]
      http["HTTP, TLS and JSON"]
      data["Postgres, queues and schedule"]
      metrics["Metrics and tracing"]
    end
    subgraph ai["AI module"]
      typed["Typed answers"]
      tools["Allowed tools"]
      budget["Budget and cache"]
    end
    code --> runtime
    code --> service
    code --> ai
    service --> runtime
    ai --> runtime
  end

  classDef planned stroke-dasharray: 5 4
  class code,loops,actors,limits,http,data,metrics,typed,tools,budget planned
```

## Principles

1. **The language absorbs what every service repeats:** validation, routes, database, queues, deadlines and model calls.
2. **Familiar forms.** Kariri reuses shapes from Rust, TypeScript and Go, because AI models already know them.
3. **One way to write each thing,** with a single formatter.
4. **Closed by default.** Whatever the compiler cannot prove safe needs an explicit permission.
5. **Measure before optimizing.** A performance claim comes with a benchmark.
