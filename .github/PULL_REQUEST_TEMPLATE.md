## What changes and why



Activity: <!-- from docs/plan.md, such as 1.7 -->
Spec: <!-- such as specs/0002-type-checker.md, or "none" for a small fix -->

## Result of the checks

<!-- Before is `main`, measured with the same tool. Write "not measured" when it was not. -->

| Check | Scope | Before | After | Status |
| --- | --- | --- | --- | --- |
| `scripts/check.sh` | everything | | | |
| Lines and regions tested | `src/` | | | |
| Functions with CRAP of 10 or more, or complexity above 8 | `src/` | | | |
| Repeated code | `src/`, `tools/`, `tests/` | | | |
| Errors noticed by the tests | changed code | | | |
| Dependencies | everything | | | |

## Pending, and what a person must look at



## Checklist

- [ ] `scripts/check.sh all` passes, with no gate loosened
- [ ] New behavior has a test that fails without the change
- [ ] Spec, documentation and examples match the change
- [ ] Hostile input was considered, and the diff has no secret
