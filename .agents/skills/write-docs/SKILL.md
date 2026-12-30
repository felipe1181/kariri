---
name: write-docs
description: Write or update documentation, diagrams, the plan or decisions. Use when behavior, structure or a decision changes.
---

# Write documentation

1. Choose the one place for the fact, using the list in [docs/README.md](../../../docs/README.md). Link to it from elsewhere instead of repeating it.
2. Say what works today and what is planned. In diagrams, planned boxes use the `planned` class, with a dashed border.
3. Write for someone who has just arrived: short sentences, common words, the conclusion first.
4. Give the source or the method for every number. A target is called a target.
5. Draw a Mermaid diagram when there are parts that connect, steps in order or states. Show one idea in each, with up to about 15 boxes.
6. For a decision, add a section to `docs/decisions.md` with the reason, the result and the cost.
7. Run `cargo test --test project`, which checks the links. Look at each changed diagram rendered, because the gate does not check drawings.
