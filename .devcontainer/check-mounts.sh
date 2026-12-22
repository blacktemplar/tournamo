#!/bin/sh
# Fails in the dev container when a mount of compose.yaml inside the checkout is gone: the host
# deleting or replacing a mount point (removing target/, git rewriting .git/config) unmounts it from
# the running container (README.md, "Mounts the host can undo"). Does nothing elsewhere (hook
# `dev-container-mounts`).
set -eu

[ -n "${TOURNAMO_DEV_CONTAINER:-}" ] || exit 0

top=$(git rev-parse --show-toplevel)
common=$(git rev-parse --path-format=absolute --git-common-dir)
missing=
for path in "$top/target" "$common/config"; do
    # the fifth field of mountinfo is the mount point
    if ! awk -v p="$path" '$5 == p { found = 1 } END { exit !found }' /proc/self/mountinfo; then
        missing="$missing $path"
    fi
done
if [ -n "$missing" ]; then
    echo "the dev container lost its mounts of:$missing" >&2
    echo "(the host deleted or replaced them; without them builds fail and .git/config is writable" \
        "here): recreate the container on the host, see .devcontainer/README.md" >&2
    exit 1
fi
