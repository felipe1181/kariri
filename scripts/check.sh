#!/usr/bin/env bash
# The quality gates. CI, the git hooks and every contributor run this same file.
#
#   scripts/check.sh               format, lints, documentation and tests
#   scripts/check.sh coverage      tested lines and regions, and CRAP per function
#   scripts/check.sh duplication   repeated and nearly equal code
#   scripts/check.sh mutation      whether the tests notice errors in the changed code
#   scripts/check.sh dependencies  advisories, licenses and origins
#   scripts/check.sh all           everything above
#
# The limits are explained in docs/development/quality-gates.md.
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."

step() {
  printf '\n> %s\n' "$*"
  "$@"
}

code() {
  step cargo fmt --all --check
  step cargo clippy --workspace --all-targets --locked -- -D warnings
  RUSTDOCFLAGS="-D warnings" step cargo doc --workspace --no-deps --locked
  step cargo test --workspace --locked
}

coverage() {
  step cargo llvm-cov --locked --package kariri --package kariri-runtime --fail-under-lines 90 --fail-under-regions 90
  step cargo llvm-cov report --package kariri --package kariri-runtime --lcov --output-path target/coverage.info
  step cargo run --quiet --locked --package crap -- target/coverage.info src
  step cargo run --quiet --locked --package crap -- target/coverage.info runtime/src
}

duplication() {
  step jscpd src runtime tools tests --similarity=0.8 --threshold 3 --reporters console
}

# Plants small errors in the changed code. At least 85% must make a test fail.
mutation() {
  local base results=target/mutation/mutants.out caught missed total
  base=$(git merge-base origin/main HEAD)
  mkdir -p target/mutation
  rm -rf "$results"
  git diff "$base" -- '*.rs' >target/mutation/change.diff
  if [[ ! -s target/mutation/change.diff ]]; then
    echo "no Rust code changed"
    return
  fi
  # Exit codes 2 and 3 mean that errors went unnoticed or a test never ended.
  step cargo mutants --jobs 2 --cap-lints=true --workspace --in-diff target/mutation/change.diff --output target/mutation ||
    [[ $? == 2 || $? == 3 ]]
  if [[ ! -d "$results" ]]; then
    echo "the change has nothing to mutate"
    return
  fi
  caught=$(cat "$results/caught.txt" "$results/timeout.txt" | wc -l)
  missed=$(wc -l <"$results/missed.txt")
  total=$((caught + missed))
  echo "the tests noticed $caught of $total errors"
  if ((caught * 100 < total * 85)); then
    echo "error: below 85%. Test what these change:" >&2
    cat "$results/missed.txt" >&2
    return 1
  fi
}

dependencies() {
  step cargo deny check
}

case "${1:-code}" in
  code) code ;;
  coverage) coverage ;;
  duplication) duplication ;;
  mutation) mutation ;;
  dependencies) dependencies ;;
  all)
    code
    coverage
    duplication
    dependencies
    mutation
    ;;
  *)
    echo "unknown gate: $1. See the top of scripts/check.sh" >&2
    exit 2
    ;;
esac
