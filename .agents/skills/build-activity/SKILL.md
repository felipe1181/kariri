---
name: build-activity
description: Build one activity from docs/plan.md, from the spec to a tested change. Use when asked to implement a feature or take an activity.
---

# Build an activity

1. Find the activity in `docs/plan.md`. Stop and say so if a dependency is not Done, if someone else owns it, or if its spec is still a draft.
2. Set the owner and **In progress** in the plan.
3. Read the spec. List each rule and each item in "Done when" that belongs to this activity.
4. For each rule, write examples that work, that fail and at the limit. With a maximum of 100, test 100 and 101.
5. For each example, write a test and see it fail for the expected reason. Then write the least code that makes it pass, and only then improve its shape.
6. Follow the rules in `AGENTS.md`. For syntax, use the `change-syntax` skill.
7. If the code shows that the spec is wrong, change the spec in the same pull request and say why.
8. Use `write-docs` to update what changed for the reader, then `pass-gates`.
9. Use `review-change` on your own diff, and `review-security` if it reads input, uses memory or calls the outside.
10. Mark the activity **Done** in the plan, and check the proven items in the spec.

To fix a bug, start with a test that reproduces it. To refactor, first add the tests that pin today's behavior, and keep the refactor in a commit of its own.

If the change grows past about 400 lines, split the activity in the plan and deliver the first part.
