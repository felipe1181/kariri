---
name: pass-gates
description: Run the quality gates and fix what fails. Use before every commit, before saying work is done, or when CI fails.
---

# Pass the gates

1. Run `scripts/check.sh all`. If `cargo llvm-cov` or `cargo deny` is missing, install it with the commands in [Quality gates](../../../docs/development/quality-gates.md).
2. Take the first failure and find its cause before changing anything.
3. Fix the cause:

   | Failure | Do |
   | --- | --- |
   | Function too long or complex | Separate the parts that have their own name |
   | `unwrap`, `expect` or indexing | Handle the absence, or return a `Diagnostic` |
   | `as` | Use `try_from` or `from` |
   | Low coverage | Test the behavior that is missing, not the line |
   | Refused dependency | Remove it, or choose another |
   | Failing test | Find out whether the code or the test is wrong, and say which |

4. Run only the gate that failed until it passes. Then run `scripts/check.sh all` once more.
5. Report each gate and its result. If one did not run, say so.

Never raise a limit, add `#[allow]`, remove a test or skip the hook. If a rule seems wrong, stop and explain why to the person.
