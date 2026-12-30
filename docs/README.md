# Documentation

Kariri is in pre-alpha. Every page says what works today and what is only planned.

| You want to | Read |
| --- | --- |
| Know what Kariri offers and why | [Features](features.md) |
| Pick something to build | [Development plan](plan.md) |
| Learn to write Kariri | [Guide](guide.md) |
| Look up the grammar | [Syntax](syntax.md) |
| See how the pieces fit together | [Architecture](architecture/README.md) |
| Know why something was decided | [Decisions](decisions.md) |
| Know exactly how a feature must behave | [Specs](../specs/README.md) |
| Change the compiler | [How the front end works](development/front-end.md) |
| Change what comes after the checks | [How lowering works](development/lowering.md), and [how a program runs](development/running.md) |
| Know what blocks a pull request | [Quality gates](development/quality-gates.md) |
| Use an AI agent in this repository | [Working with AI agents](development/ai-agents.md) |

The results of the trial with AI models are in [`evals/`](../evals/results.md).

## Where each thing is written

Each fact has one home. Other pages link to it.

- **`docs/plan.md`** says who does what, and in which order.
- **`specs/`** says how one feature must behave and how to prove it.
- **`docs/architecture/`** says how the parts work together.
- **`docs/decisions.md`** says why we chose one way over another.
- **`docs/guide.md`** teaches the language in one page, and `kariri guide` prints it.
- **`docs/syntax.md`** is the grammar the parser accepts today.
