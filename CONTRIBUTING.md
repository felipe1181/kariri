# Contributing

All help is welcome: code, documentation, tests, ideas and bug reports. Please write issues and pull requests in English so that everyone can follow along.

## Before you start

- For small fixes, open a pull request directly.
- For changes to the syntax or behavior of the language, open a proposal issue first.

## Steps

1. Fork the repository and create a branch.
2. Make your change, and include tests when it affects behavior.
3. Run the checks:

   ```sh
   cargo fmt --check
   cargo clippy --all-targets -- -D warnings
   cargo test
   ```

4. Open a pull request explaining what changed and why.

## Code quality

Code is read more than it is written. Keep it direct:

- Each module has one responsibility and each function does one thing.
- Take the shortest clear path. Add an abstraction only when it has two real uses.
- Names say what a thing is. Comments say why, not what.
- Handle an error where it happens, or pass it on with context.
- Explain in the pull request why a new dependency is needed.

A pull request cannot pass with a warning, a function over 60 lines or with cognitive complexity above 15, `unwrap`, `panic` or unchecked indexing outside tests, `unsafe`, line coverage below 85%, or a dependency refused by [deny.toml](deny.toml).

By contributing, you agree to license your contribution under the [MIT license](LICENSE) and to follow the [code of conduct](CODE_OF_CONDUCT.md).
