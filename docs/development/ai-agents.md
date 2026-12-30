# Working with AI agents

Every agent follows the same rules and the same steps, whichever tool runs it.

```mermaid
flowchart TB
  rules["AGENTS.md<br/>rules for everyone"]
  skills[".agents/skills/<br/>steps for each kind of task"]
  claude["CLAUDE.md and .claude/skills/<br/>pointers only"]
  codex["Codex and others"] --> rules
  codex --> skills
  cc["Claude Code"] --> claude
  claude --> rules
  claude --> skills
  rules --> script["scripts/check.sh"]
  skills --> script
  script --> ci["CI has the last word"]
```

| File | Role |
| --- | --- |
| [`AGENTS.md`](../../AGENTS.md) | The rules. The only place to edit them |
| [`CLAUDE.md`](../../CLAUDE.md) | Imports `AGENTS.md`, because Claude Code looks for this name |
| [`.agents/skills/`](../../.agents/skills) | One folder per kind of task, with its steps |
| `.claude/skills/` | A pointer to each skill above, because Claude Code reads this folder |
| `.claude/settings.json` | Allows the gates to run and blocks reading secrets |

## What is guidance and what is enforced

An agent can ignore an instruction. It cannot ignore a failing gate. So whenever a rule can be verified by a program, it lives in `scripts/check.sh`, and `AGENTS.md` keeps only what needs judgment.

## Adding or changing a skill

1. Edit `.agents/skills/<name>/SKILL.md`. The `name` must match the folder.
2. For a new skill, create `.claude/skills/<name>/SKILL.md` with the same `name` and `description` and one line that points to the first file.
3. Run `cargo test --test project`, which compares the two.

Write a skill only for a task that repeats. Keep it to steps, and link to the documentation for the reasons.

## MCP

The project needs no MCP server today: the command line covers building, testing and reviewing. `kariri mcp` ([spec 0003](../../specs/0003-agent-tools.md)) will be optional, and will only be recommended if it solves more tasks or spends fewer tokens than the command line.

## Agents that write Kariri programs

This page is about working on the compiler. Someone who writes programs in Kariri needs other instructions: the [guide](../guide.md) today, and the file that `kariri init` will create.
