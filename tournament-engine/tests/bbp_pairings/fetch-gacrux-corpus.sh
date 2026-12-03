#!/bin/sh
# Fetches the corpus of Gacrux at the commit pinned here into the directory given (by default
# target/gacrux), its files checked by their checksums and uncompressed, and prints the line to
# export for the tests: GACRUX_CORPUS=<directory>. The CI workflow runs it; so can anyone
# running the full set of tests/bbp_pairings. A directory fetched before is fetched anew.
set -eu

commit=49b01e67ccb2f94945fa97b97ade66a35584b341
dir=${1:-target/gacrux}

rm -rf "$dir"
mkdir -p "$dir/fixture_overlays"
dir=$(cd "$dir" && pwd)
while read -r sha file; do
    curl -fsSL -o "$dir/$file" \
        "https://raw.githubusercontent.com/OttoMilvang/TieBreakServer/$commit/tests/corpus/$file"
    echo "$sha  $dir/$file" | sha256sum --check --quiet
    gunzip "$dir/$file"
done <<'EOF'
cd244338580861e5aef25e966d82044f6f9fa71f5a1e35df89bc9f7a43493a5e corpus.jsonl.gz
f81e9451fd24a6b2fca7cbe7604764ae233bd1ec33fed9d8cc5cd84b3b8f0d11 fixture_overlays/00-status-codes.jsonl.gz
ca467a4235f6c3b9e125cc133c5e90bc140a30d927b14466f36d2e5093ac711c fixture_overlays/02-tiebreak.jsonl.gz
ed642832e5dafc916e83458503a9a52d9749a2e86d19b2ec8cafd8c85e825cb6 fixture_overlays/05-c046-team.jsonl.gz
EOF
echo "GACRUX_CORPUS=$dir"
