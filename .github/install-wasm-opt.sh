#!/bin/sh
# Installs the wasm-opt that dx runs for a release build where dx looks for it, before dx downloads
# it itself: dx checks neither the response nor the archive, so a download failing on the way
# leaves no wasm-opt, and the build fails with "Failed to run wasm-opt: No such file or directory".
# Here it is downloaded with retries and checked against its SHA-256.
#
# The versions are those of dioxus-cli 0.7.10 (src/wasm_opt.rs): it downloads binaryen
# version_127, into a directory named after BINARYEN_VERSION, 129. Should a newer dx look
# elsewhere, it downloads wasm-opt itself again, as before.
set -eu

version=127
dir_version=129
sha256=c8ebe5d00c978601086bcad33b2c80fcfe33d6a8b87b754ba4ea86a9a16cc316

# dx's data directory (Workspace::dioxus_data_dir on Linux)
dx_home=${DX_HOME:-${XDG_DATA_HOME:-$HOME/.local/share}/.dx}
bin="$dx_home/tools/binaryen-$dir_version/bin"

archive="binaryen-version_$version-x86_64-linux.tar.gz"
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
curl -fsSL --retry 5 --retry-all-errors -o "$tmp/$archive" \
    "https://github.com/WebAssembly/binaryen/releases/download/version_$version/$archive"
echo "$sha256  $tmp/$archive" | sha256sum --check
# a static binary, which needs nothing from the archive's lib/
tar -xzf "$tmp/$archive" -C "$tmp" "binaryen-version_$version/bin/wasm-opt"
mkdir -p "$bin"
mv "$tmp/binaryen-version_$version/bin/wasm-opt" "$bin/"
"$bin/wasm-opt" --version
