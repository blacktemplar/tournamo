#!/usr/bin/env bash
# Runs the tests of the crates that also run in the browser, compiled to wasm (hook `wasm-test`).
#
# Preparing a test binary for its runner takes seconds on one core, and there are dozens of them, so
# they run in parts at the same time. Every part names all the crates, even those it has no tests
# of: another selection has other features, for which cargo would compile the crates again.
#
# Tests that need a browser are only run where they are unit tests, as all are: in `tests/` of a
# crate they would be skipped without a failure, until a part runs them (`--headless --chrome`).
set -euo pipefail
cd "$(dirname "$0")/.."

crates=(--profile wasm-test --no-default-features -p plugin-factory -p tournament-engine
  -p tournament-app -p tournament-cli -p tournament-web -p tournament-browser)
logs=$(mktemp -d)
trap 'rm -rf "$logs"' EXIT

# wasm-pack wants the directory of a crate first; which one makes no difference
wasm-pack test --node plugin-factory "${crates[@]}" --lib &> "$logs/unit" &
unit=$!
wasm-pack test --node plugin-factory "${crates[@]}" --test '*' &> "$logs/integration" &
integration=$!
wasm-pack test --headless --chrome plugin-factory "${crates[@]}" --lib &> "$logs/browser" &
browser=$!
# only compiled: they run natively
CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUNNER=true \
  cargo test --target wasm32-unknown-unknown "${crates[@]}" --doc &> "$logs/doc" &
doc=$!

failed=0
for part in unit integration browser doc; do
  wait "${!part}" || failed=1
  cat "$logs/$part"
done
exit "$failed"
