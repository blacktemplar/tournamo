# The dev container

A container for working on Tournamo, made for letting Claude Code work without asking
(`bypassPermissions`). It has everything the hooks need, including the
manual ones (`prek run --all-files --stage manual`): Rust stable with the wasm target, nightly
rustfmt, cargo-nextest, wasm-pack, trunk, dx, mdBook, Chromium and chromedriver, Node. Also
cargo-warloc, to count lines of code, perf, to profile (*Profiling* below), and gh, reading GitHub
with a read-only token (*GitHub CLI* below).

## Using it

1. Open the checkout (or a worktree of it) in the container with an editor or tool that supports dev
   containers. The first build takes a while.
2. Sign in once: run `claude` in the container and then `/login`. The sign-in is kept in the volume
   `tournamo-claude`, which every checkout shares.

Claude starts in `bypassPermissions` there, set by `/etc/claude-code/managed-settings.json` of the
image, so it applies only inside the container.

After a change to these files, remove the containers (`docker compose -p tournamo-<hash> down`, the
name is in `.env`) and open the project again.

## GitHub CLI

`gh` reads issues, pull requests and CI runs with a token from the host, which must not be able to
write: the container must stay unable to change anything on GitHub. Make a *fine-grained* personal
access token (Settings → Developer settings → Personal access tokens → Fine-grained tokens):

- *Repository access*: only `blacktemplar/tournamo`.
- *Permissions*, all *Read-only*: Actions, Contents, Issues, Pull requests (Metadata comes with
  them). No account permissions.

Put it into `~/.config/tournamo/gh-token` on the host (`initialize.sh` creates the file empty, mode
600), then remove the containers and open the project again. `gh` refuses classic tokens
(`ghp_...`), whose `repo` scope cannot be read-only; whether a fine-grained one only reads, it
cannot tell, so give it no write permission. Without a token, `gh` says so and stops.

## Hosts of this machine

Besides `proxy/allowed-domains.txt`, which every checkout of the repository gets, the proxy lets
through the hosts in `~/.config/tournamo/allowed-domains.txt` on the host. These are hosts for your
own work that need not be published, such as the sites of other tournament software. It has the
same format; `initialize.sh` creates it with only a comment. Edit it on the host, then restart the
proxies that should take it (`docker restart tournamo-<hash>-proxy-1`). It lies outside the checkout,
so nothing in the container can add to it.

## Mounts the host can undo

`target/` (the container's volume) and `.git/config` (read-only) are mounted inside other mounts.
When the host deletes or replaces one of them, the kernel unmounts it from the running container:
then `target/` there is the host's directory, where builds fail or, worse, the host would run what
the container builds, and `.git/config` is writable. The host replaces `.git/config` whenever git
writes it (`git config`, `git push -u`, deleting a branch), and removed `target/` with `cargo clean`
until `.cargo/config.toml` moved cargo's output into `target/cargo`, so do not delete `target/`
itself on the host. Inside, the hook `dev-container-mounts` (`check-mounts.sh`) refuses a commit
while a mount is gone; recreate the container then (`docker compose -p tournamo-<hash> up -d
--force-recreate dev` in `.devcontainer/`), which stops whatever runs in it; the volume keeps its
builds.

## Profiling

`perf` profiles what runs in the container, in user space only. Docker's seccomp profile lets its
system call (`perf_event_open`) through only for a container with the capability `PERFMON`, which
`compose.yaml` adds; the user `dev` holds no capability itself, so the kernel lets it profile only
its own processes, and only while the host's `kernel.perf_event_paranoid` is at most 2 (Arch's
default; Debian and Ubuntu raise it). Check on the host with `sysctl kernel.perf_event_paranoid`.

So `perf record` must ask for user space alone: the event with `:u` (`-e cycles:u`) and, for call
graphs, `--user-callchains`. perf does not demangle Rust's symbols; pipe `perf report` through
`rustfilt`.

## What it protects

Claude can do anything the user `dev` can do in the container. What it cannot do:

- **Reach the network freely.** The container sits on an internal Docker network without a route
  out; the only way out is the proxy (squid), which tunnels HTTPS to the hosts in
  `proxy/allowed-domains.txt` and those of this machine (*Hosts of this machine*) and refuses
  everything else. Neither DNS nor any other protocol gets
  out, and since it is enforced outside the container, even root inside could not bypass it. Every
  request is logged: `docker logs tournamo-<hash>-proxy-1`. Claude's WebSearch runs on Anthropic's
  side and still works; WebFetch reaches the allowed hosts only.
- **Become root or change the tools.** No sudo, no capabilities (the container's only one,
  `PERFMON`, is held by no process of `dev`), `no-new-privileges`; the toolchains and Claude Code
  itself are owned by root.
- **Touch the host beyond the checkout.** Mounted are the checkout, the git repository it belongs
  to (for a worktree, the main repository's `.git`), and volumes. No home directory, no SSH keys, no
  git credentials (so no `git push`: push from the host), no Docker socket. `git fetch` does work:
  the image's git config turns GitHub's SSH URLs into HTTPS ones, the only way through the proxy.
- **Plant code the host runs by itself.** Read-only: `.git/hooks` and `.git/config` (it can name
  commands, e.g. `core.fsmonitor`), which any git command on the host runs without asking.
  `target/` is a volume of the container, so the host never runs what was built inside.

## What remains

- **Everything in the checkout is Claude's output.** Code you build or run on the host (`build.rs`,
  proc macros, tests, `.pre-commit-config.yaml`, which your hook runs on every commit) can do
  anything you can. Read the diff before running anything on the host, or run it in the container
  only.
- **`.devcontainer` is writable.** Its `initializeCommand` runs on the host and its mounts and
  proxy allowlist take effect whenever the container is reopened, which often happens without a
  deliberate step (an editor restart, "reopen in container"). Review `git status` and
  `git diff -- .devcontainer` (uncommitted changes and commits Claude made) before every reopen.
- **The repository is writable.** Claude can rewrite branches and other worktrees' refs in the
  shared `.git` (the reflog keeps the old commits) and delete files of the checkout. Keep pushed
  backups.
- **The allowed hosts are channels.** Data can leave to them: to the Anthropic API (inherent), or
  to GitHub only with credentials that can write, which the container has none of (`gh`'s token
  only reads, if you made it so). Its own credentials are the sign-in of Claude Code and that
  token, readable in the container; the token reads no more than the repository, which is public. Anything Claude reads from the allowed hosts
  (a repository, a crate, docs) may try to instruct it (prompt injection); with no secrets and a
  closed network, the damage is limited to the checkout.
- **claude.ai connectors** (Gmail, Drive, ...) would be a way out the proxy cannot see, since they
  run through Anthropic; the managed settings turn them off, and `mcp-proxy.anthropic.com` is not
  allowed either.
- **Containers are not VMs.** The kernel is shared; a kernel exploit escapes. `perf_event_open`,
  open for perf (*Profiling*), is a part of the kernel with a history of such exploits; drop
  `cap_add: [PERFMON]` from `compose.yaml` to close it. For a stronger
  boundary run Docker in a VM, or use gVisor (`runtime: runsc` in `compose.yaml`).
