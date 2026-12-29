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

By contributing, you agree to license your contribution under the [MIT license](LICENSE) and to follow the [code of conduct](CODE_OF_CONDUCT.md).
