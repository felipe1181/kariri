---
name: review-change
description: Review a diff or pull request for correctness, simplicity and agreement with its spec. Use when asked for a review or before opening a pull request.
---

# Review a change

A review changes no file. Fix something only if the person asks for it.

1. Read the activity, the spec and the whole diff. Open the code around each change.
2. Run `scripts/check.sh all`. Do not spend the review on what the gates already verify.
3. Answer each question with evidence from the code:
   - Does it do what the spec says, including the errors?
   - Which input breaks it? Try empty, huge, repeated, nested and non-ASCII.
   - Would each new test fail without the change, for the reason it names?
   - Is each limit in the spec tested on both sides?
   - Does a refactor also change behavior?
   - Can someone understand each function without opening five others?
   - Is there an abstraction with a single use, repeated code, or a change nobody asked for?
   - Do the documentation, the plan and the spec match?
4. Confirm each problem before you report it, with an input that shows it or the path through the code.
5. Report the most serious first: file and line, what happens, and the fix. Separate what blocks from what is a suggestion.
6. Say what a person must look at with more care: memory, money, access between customers, migrations, retries.
7. If you found nothing, say what you checked.

Do not approve or merge. A person does that.
