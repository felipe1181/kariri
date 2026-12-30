# 0004. Trial with AI

**Status:** In progress\
**Activities:** 1.6, 1.13 and 4.8

## Problem

We believe that AI models can write Kariri from a short guide. If that is wrong, the syntax must change before a code generator depends on it.

## Behavior

1. There are 50 tasks, from pure algorithms to complete services, each with a description that does not mention Kariri syntax.
2. The model receives only the guide and the task.
3. Each answer goes through `kariri check`. An error goes back to the model, for up to 3 attempts.
4. The report states, per task and model: success, attempts and total tokens, including repaired attempts.
5. [`evals/grade.py`](../evals/grade.py) verifies the answers. The [tasks](../evals/tasks.md) and the [results](../evals/results.md) are in the repository.

## Errors

A network failure repeats the task and is not counted as an attempt. A task without a result appears as such in the report.

## Safety and limits

- The spending limit is set before the run, and the run stops when it is reached.
- Keys come from the environment and never appear in the report.
- Generated programs are checked, not executed.

## Done when

- [x] A large model solves 80% of the tasks in up to 3 attempts. It solved all of them in 2.
- [ ] The report names the model and its version, and counts the tokens.
- [ ] Smaller models went through the same tasks.
- [ ] The tokens per solved task are compared with TypeScript, with programs that run.

## Open questions

- Which smaller models, and with what budget?
- Should the trial also compare braces with indentation?
