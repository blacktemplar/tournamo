#!/usr/bin/env sh
# Builds the manual into the directory $1: a book per language in `<language>/`, and `index.html`
# sending a reader to the one of their browser's language. Needs mdBook.
set -eu
dest=$(mkdir -p "$1" && cd "$1" && pwd)
here=$(dirname "$0")
for language in en de; do
  mdbook build "$here/$language" --dest-dir "$dest/$language"
done
cp "$here/index.html" "$dest/"
