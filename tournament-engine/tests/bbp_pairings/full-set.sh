#!/bin/sh
# Runs every test of tests/bbp_pairings and tests/fide_tie_breaks, the full set included, optimised
# (hook bbp-pairings, and CI), with the bbpPairings BBP_PAIRINGS names, by default bbpPairings on the PATH, and the corpus of
# Gacrux in the directory GACRUX_CORPUS names, by default target/gacrux; refuses to run without
# either, since the tests would skip themselves. Arguments go to the test binaries (e.g. a filter);
# GACRUX_PART=1/2 compares only the first of two parts of the corpus' pairings. CI splits the full
# set over its runners by both.
set -eu

BBP_PAIRINGS=${BBP_PAIRINGS:-bbpPairings}
GACRUX_CORPUS=${GACRUX_CORPUS:-target/gacrux}
if ! command -v "$BBP_PAIRINGS" >/dev/null; then
    echo "no bbpPairings: BBP_PAIRINGS=$BBP_PAIRINGS is no program (a release of" \
        "https://github.com/BieremaBoyzProgramming/bbpPairings, or set BBP_PAIRINGS)" >&2
    exit 1
fi
if [ ! -f "$GACRUX_CORPUS/corpus.jsonl" ]; then
    echo "no corpus of Gacrux in GACRUX_CORPUS=$GACRUX_CORPUS: fetch it with" \
        "tournament-engine/tests/bbp_pairings/fetch-gacrux-corpus.sh, or set GACRUX_CORPUS" >&2
    exit 1
fi
# absolute, since the tests run in the directory of their crate
BBP_PAIRINGS=$(command -v "$BBP_PAIRINGS")
GACRUX_CORPUS=$(cd "$GACRUX_CORPUS" && pwd)
export BBP_PAIRINGS GACRUX_CORPUS
exec cargo test --profile release-checked -p tournament-engine --test bbp_pairings \
    --test fide_tie_breaks -- \
    --include-ignored --show-output "$@"
