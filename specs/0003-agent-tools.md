# 0003. Tools for agents

**Status:** In progress\
**Activities:** 1.5, 1.7, 1.8, 2.12, 2.14, 2.15, 4.6 and 4.7

## Problem

Most of what an agent spends is context read again at each step and attempts to repair errors. The tools must give it only what it needs.

## Behavior

1. **`kariri guide`** prints the whole language in up to 2,000 tokens, for the installed version. `kariri guide <topic>` shows one subject, such as `table` or `List`, with members taken from the checker.
2. **`kariri init`** creates a project with short instructions that send the agent to the guide before it writes code.
3. **`kariri check --json`** prints one JSON object per error, with `file`, `line`, `column`, `message` and `help`. With no error, it prints nothing.
4. **`kariri context`** prints the types and signatures of the project, without bodies.
5. **`kariri fix`** applies only corrections that cannot change the meaning of a correct program.
6. **`kariri cost`** lists allocations, copies and binary size per function.
7. **`kariri mcp`** is optional and has three tools: read the guide, check code and see signatures.

## Errors

In JSON mode, errors go to standard output and the exit code stays the same as in text mode. A failure of the command itself, such as a missing file, goes to standard error.

## Safety and limits

- `mcp` reads only files inside the project folder.
- `init` never replaces a file that exists.
- `mcp` never runs a program by itself.
- `fix` changes only the files it was given.

## Done when

- [x] CI fails when the guide passes 7,000 bytes, about 2,000 tokens.
- [x] Every program in the guide passes `kariri check`.
- [ ] Every member the checker knows appears in the guide of its topic.
- [ ] Each JSON error has the same content as its text version.
- [ ] `context` never shows a function body.
- [ ] `fix` leaves a correct file untouched.
- [ ] The 50 tasks compare the command line with `mcp`.

## Open questions

- Which topics does the guide have?
- Which corrections are safe enough for `fix`?
