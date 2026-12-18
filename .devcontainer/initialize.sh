#!/bin/sh
# Runs on the host before the dev container starts (`initializeCommand`): writes .env with what
# compose.yaml needs to know about this checkout.
set -eu

# names the containers, the volumes every checkout shares and the token's directory
project=tournamo

cd "$(dirname "$0")/.."
workspace=$(pwd -P)
git_common_dir=$(git rev-parse --path-format=absolute --git-common-dir)
# mounted read-only, so it has to exist
mkdir -p "$git_common_dir/hooks"
hash=$(printf '%s' "$workspace" | sha256sum | cut -c1-8)
# the read-only GitHub token for gh (README.md, "GitHub CLI"); the secret's file has to exist
gh_token_file=${XDG_CONFIG_HOME:-$HOME/.config}/$project/gh-token
if [ ! -e "$gh_token_file" ]; then
  mkdir -p "$(dirname "$gh_token_file")"
  (umask 077 && : > "$gh_token_file")
fi
# hosts the proxy lets through on this machine only (README.md, "Hosts of this machine"): outside the
# checkout, so that nothing in the container can add to it
local_domains_file=${XDG_CONFIG_HOME:-$HOME/.config}/$project/allowed-domains.txt
if [ ! -e "$local_domains_file" ]; then
  mkdir -p "$(dirname "$local_domains_file")"
  cat > "$local_domains_file" <<'HOSTS'
# Hosts the proxies of the dev containers let through on this machine only, besides the
# repository's .devcontainer/proxy/allowed-domains.txt, in its format. A proxy takes changes once
# restarted: `docker restart <project>-proxy-1`.
HOSTS
fi

cat > .devcontainer/.env <<EOF
PROJECT=$project
COMPOSE_NAME=$project-$hash
USER_ID=$(id -u)
WORKSPACE=$workspace
GIT_COMMON_DIR=$git_common_dir
GH_TOKEN_FILE=$gh_token_file
LOCAL_DOMAINS_FILE=$local_domains_file
GIT_NAME='$(git config user.name)'
GIT_EMAIL='$(git config user.email)'
EOF
