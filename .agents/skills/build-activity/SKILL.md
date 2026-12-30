---
name: build-activity
description: Build one activity from docs/plan.md, from the spec to a tested change. Use when asked to implement a feature or take an activity.
---

# Build an activity

1. Find the activity in `docs/plan.md`. Stop and say so if a dependency is not Done, if someone else owns it, or if its spec is still a draft.
2. Set the owner and **In progress** in the plan.
3. Read the spec. List each rule and each item in "Done when" that belongs to this activity.
4. For each rule, write a test and see it fail. Then write the least code that makes it pass.
5. Follow the rules in `AGENTS.md`. For syntax, use the `change-syntax` skill.
6. If the code shows that the spec is wrong, change the spec in the same pull request and say why.
7. Use `write-docs` to update what changed for the reader, then `pass-gates`.
8. Use `review-change` on your own diff, and `review-security` if it reads input, uses memory or calls the outside.
9. Mark the activity **Done** in the plan, and check the proven items in the spec.

If the change grows past about 400 lines, split the activity in the plan and deliver the first part.
