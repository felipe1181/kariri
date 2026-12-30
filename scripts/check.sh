#!/usr/bin/env bash
# The quality gates. CI, the git hooks and every contributor run this same file.
#
#   scripts/check.sh               format, lints, documentation and tests
#   scripts/check.sh coverage      line coverage of at least 85%
#   scripts/check.sh dependencies  advisories, licenses and origins
#   scripts/check.sh all           everything above
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."

step() {
  printf '\n> %s\n' "$*"
  "$@"
}

code() {
  step cargo fmt --check
  step cargo clippy --all-targets --locked -- -D warnings
  RUSTDOCFLAGS="-D warnings" step cargo doc --no-deps --locked
  step cargo test --locked
}

coverage() {
  step cargo llvm-cov --locked --fail-under-lines 85
}

dependencies() {
  step cargo deny check
}

case "${1:-code}" in
  code) code ;;
  coverage) coverage ;;
  dependencies) dependencies ;;
  all)
    code
    coverage
    dependencies
    ;;
  *)
    echo "unknown gate: $1. See the top of scripts/check.sh" >&2
    exit 2
    ;;
esac
