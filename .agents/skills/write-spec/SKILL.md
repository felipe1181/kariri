---
name: write-spec
description: Write or change a feature spec in specs/. Use before building any new feature or changing how one behaves.
---

# Write a spec

1. Read the [plan](../../../docs/plan.md), the [decisions](../../../docs/decisions.md) and the specs this one depends on.
2. Copy `specs/TEMPLATE.md` to `specs/NNNN-short-name.md`, with the next number. To change a feature, edit its spec instead.
3. Fill in every section:
   - **Behavior:** each rule can be tested by someone who has not talked to you.
   - **Errors:** the exact message the user sees.
   - **Safety and limits:** what hostile input could do, and what stops it.
   - **Done when:** only facts that a test or a measurement proves.
4. If there is new syntax, show a `.kri` example and compare it with the closest form in Rust, TypeScript or Go. Prefer the form models already know.
5. Put what you do not know in **Open questions**. Do not decide in silence.
6. Add the spec to the table in `specs/README.md`, and its activities to `docs/plan.md`.
7. Run `cargo test --test project`.

Leave the status as **Draft**. A person approves it.
