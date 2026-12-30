---
name: open-pull-request
description: Commit, push a branch and prepare a pull request with the right author and description. Use when a change is ready to be delivered.
---

# Open a pull request

1. Use `pass-gates`. Continue only when everything passes.
2. Read the whole diff. Remove what the activity does not need, and look for secrets.
3. Name the branch after the work, such as `check-json`, without the name of a tool.
4. Confirm with `git config user.name` and `git config user.email` that the author is the person you work for.
5. Write the commit title as an order, up to 72 characters, such as `Add JSON output to kariri check`. Explain why in the body, when it is not obvious.
6. Do not credit a tool: no `Co-Authored-By`, "Generated with" or session link, in the commit or in the pull request.
7. Check the author, committer and message with `git log --format=fuller origin/main..`.
8. Fill in `.github/PULL_REQUEST_TEMPLATE.md`. Give each check its real result, and list what is pending.
9. Deliver one activity per pull request. Do not merge.
