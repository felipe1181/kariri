# Contributing

All help is welcome: code, documentation, tests, ideas and bug reports. Please write issues and pull requests in English so that everyone can follow along.

## Before you start

- To build something, choose a free activity in the [development plan](docs/plan.md). It explains how to take one.
- For a small fix, open a pull request directly.
- For a change to the syntax or behavior of the language, open a proposal issue first. An accepted proposal becomes a [spec](specs/README.md).

## Steps

1. Fork the repository, or create a branch if you have access. Name it after the work, such as `check-json`.
2. Turn on the hooks and install the tools, as described in [Set up once](docs/development/quality-gates.md#set-up-once).
3. Make your change, and include tests when it affects behavior.
4. Run the gates:

   ```sh
   scripts/check.sh all
   ```

5. Open a pull request explaining what changed and why.

## Code quality

The rules for code and security are in [AGENTS.md](AGENTS.md#code). They apply equally to people and to AI agents. The checks that block a pull request are in [Quality gates](docs/development/quality-gates.md).

If you use an AI tool, you answer for the result. Do not credit the tool in commits or pull requests.

By contributing, you agree to license your contribution under the [MIT license](LICENSE) and to follow the [code of conduct](CODE_OF_CONDUCT.md).
