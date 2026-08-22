# Changelog

All notable changes to `mcp-setup-rs`. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/). This crate is vendored into
`filesystem-mcp-rs`, `shotgrid-mcp-rs`, `blender-mcp-rs` and `gitnexus-rs`, so every entry here
is a resync those hosts need to pick up.

## [Unreleased]

### Fixed

- **`HostSpec::from_current_exe` registers the installed binary, not the running one.** It used to
  record whatever executable happened to be running, so a server registering itself from
  `target/release` baked a build-tree path into every agent config — a path that dies on the next
  `cargo clean`, branch switch or repo move. Resolution is now `$CARGO_HOME/bin` → `PATH` → the
  running binary, the last only as a fallback for a checkout with nothing installed.
- **`status` can tell a dead entry from a healthy one.** `StatusReport` gained `stored_command`
  and `command_resolves`, filled in by both the JSON and TOML clients; an entry we own whose
  command cannot be launched now renders as `broken` rather than `installed`, and says to re-run
  `install` (which already rewrites a differing entry, so it is also the repair). Found live: a
  `~/.claude.json` entry had pointed at a moved repo's build tree for weeks and reported as
  healthy the whole time, because the key and the install id were both present.
- **`normalize_path` strips Windows' `\?\` verbatim prefix** that `canonicalize` adds
  (`\?\UNC\server\share` folds back to `\server\share`). Two live configs carried it; it is
  legal for `CreateProcess` but not universally understood by the Node / Python launchers that
  read these files.

### Added

- **`install --force` takes over an entry we do not own.** Without it, `install` refuses when the
  key already holds a hand-written entry (what `status` calls `conflict`) — silently replacing
  someone's own configuration is worse than failing loudly, so the refusal stays the default.
  `--force` is the explicit "this key is mine now": the previous content goes to a timestamped
  backup first, and the apply report carries `overwrote an unmanaged entry (--force)` so the
  takeover is never silent. Both the JSON and TOML ownership guards honour it. Library callers
  use `HostSpec::with_force(true)`.
  `uninstall` is deliberately *not* covered: refusing to delete an entry we never created is a
  different risk from refusing to overwrite one.

### Changed

- **`cli::run` returns `CliResult<Outcome>` instead of `CliResult<()>`.** *Breaking for
  embedders.* A broken or unreachable client is a result the table already reported, not an
  internal failure; raising it made hosts print an error chain — and under `RUST_BACKTRACE=1`, a
  full backtrace — over a readable table. `Outcome::{AllOk, SomeFailed}` carries `exit_code()`, so
  a host turns it into an exit status quietly. Genuine failures (unknown client, malformed
  `--env`, no resolvable home) still come back as `Err`.
- PATH lookup walks `PATH` directly, honouring `PATHEXT` on Windows, rather than shelling out to
  `where` / `which`: no subprocess, nothing locale-dependent to parse.
- The tree is rustfmt-clean. It never had been, so every host that vendors these sources and runs
  its own `cargo fmt` reformatted the copy on import, turning a byte-identical vendored tree into
  a diff-noisy one and making each resync harder to verify.
