---
name: review-security
description: Look for security failures in a change to the compiler, runtime or CI. Use when a change reads input, manages memory, adds a dependency, or touches network, SQL, secrets or workflows.
---

# Review security

Read the [security view](../../../docs/architecture/security.md) first.

1. List every input the change reads and who controls it.
2. For each one, look for:
   - **Exhaustion:** a loop, recursion or allocation that grows with the input and has no limit.
   - **Crash:** an overflow, a slice of text in the middle of a character, an absence that was not handled.
   - **Injection:** outside text that becomes SQL, a command, HTML, a path or a prompt.
   - **Exposure:** a secret or an internal detail in an error, log or test.
   - **Access:** a route, tool or permission that is open without saying so.
3. For a dependency, see who maintains it, whether it has a `build.rs` or `unsafe`, and whether the standard library is enough.
4. For CI, confirm that actions are pinned by commit, permissions are minimal and outside text never enters a `run` line.
5. Turn each confirmed failure into a test with the hostile input.
6. Report the severity, how to reproduce it and the fix.

If the failure already exists in `main`, do not describe it in a public issue or pull request. Tell the person and follow `SECURITY.md`.
