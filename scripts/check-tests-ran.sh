#!/usr/bin/env bash
# Fails unless every test suite in a `cargo test` / `wasm-pack test` log ran at least one test.
#
#   scripts/check-tests-ran.sh LOG
#
# Each cargo `Running <suite> (<binary>)` line must be followed, before the next suite, by `test result: ok. N passed`
# with N > 0, and at least one suite must have run. Doc-tests (all ignored here) are not checked.
# It guards against a runner that skips every suite and still exits 0, as wasm-bindgen-test does
# for node-configured suites under `wasm-pack test --headless` unless WASM_BINDGEN_USE_BROWSER=1.
set -euo pipefail

log=${1:?usage: scripts/check-tests-ran.sh LOG}

# Strip ANSI colours (CI sets CARGO_TERM_COLOR=always), then check suite by suite.
sed 's/\x1b\[[0-9;]*m//g' "$log" | awk '
  function close_suite() {
    if (suite != "") { print "error: no test result for " suite; bad++ }
    suite = ""
  }
  # The indented cargo line "Running SUITE (BINARY)", not the runner line "Running headless tests".
  /^ +Running .*\)$/ { close_suite(); suite = ($2 == "unittests" ? $3 : $2); next }
  /^ *Doc-tests / { close_suite(); next }
  /test result:/ && suite != "" {
    if ($0 ~ /test result: ok\. [1-9][0-9]* passed/) { print suite ": " $0; ran++ }
    else { print "error: no tests passed in " suite ": " $0; bad++ }
    suite = ""
  }
  END {
    close_suite()
    if (ran == 0) { print "error: no test suite ran"; bad++ }
    exit bad > 0
  }'
