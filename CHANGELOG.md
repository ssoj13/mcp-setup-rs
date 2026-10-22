# Changelog

All notable changes to `mcp-setup-rs`. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/). This crate is vendored into
`filesystem-mcp-rs`, `shotgrid-mcp-rs`, `blender-mcp-rs` and `gitnexus-rs`, so every entry here
is a resync those hosts need to pick up.

## [Unreleased]

### Added

- **9 new CLI/GUI agents (27 total):** `antigravity` (Google Antigravity, with automatic
  `userSettings.globalPermissionGrants.allow` wildcard grants in `~/.gemini/config/config.json`),
  `copilot` (GitHub Copilot CLI, `EntryStyle::TypedLocalWithTools`), `vibe` (Mistral Vibe,
  `TomlStyle::ArrayOfTables` `[[mcp_servers]]` with automatic conversion from default empty
  `mcp_servers = []`), `kilo` (Kilo CLI), `augment` (Augment Code), `amazonq` (Amazon Q Developer),
  `trae` (Trae IDE), `kilocode` (Kilo Code VS Code extension), and `continue` (Continue
  `mcpServers/mcp.json`).
- **`install --force` takes over an entry we do not own.** Without it, `install` refuses when the
  key already holds a hand-written entry (what `status` calls `conflict`) — silently replacing
  someone's own configuration is worse than failing loudly, so the refusal stays the default.
  `--force` is the explicit "this key is mine now": the previous content goes to a timestamped
  backup first, and the apply report carries `overwrote an unmanaged entry (--force)` so the
  takeover is never silent. Both the JSON and TOML ownership guards honour it. Library callers
  use `HostSpec::with_force(true)`.
  `uninstall` is deliberately *not* covered: refusing to delete an entry we never created is a
  different risk from refusing to overwrite one.

### Fixed

- **`marked_md`: version-bump upgrades no longer leave duplicate context blocks behind.** When a
  server bumped its version (`0.2.0` -> `0.2.1`), the marker token changed (`<key>__<slug>_0_2_0` ->
  `<key>__<slug>_0_2_1`), causing `upsert` to append a second block instead of replacing the older
  version's block. `find_block` now matches the `<key>__` prefix and deduplicates any leftover blocks
  for the same server while preserving user notes outside the managed section.
- **`toml_client`: `codex mcp add` no longer strips `env` and `MCP_SETUP_INSTALL_ID`.** After the
  `codex` CLI succeeds, `upsert_toml` always runs to enrich the entry with the full `env` map and
  `MCP_SETUP_INSTALL_ID`, preventing false `conflict` statuses on subsequent `status`/`install` runs.
- **`types::Scope::slug` uses deterministic 64-bit FNV-1a** instead of `DefaultHasher` so project
  manifest filenames are stable across Rust compiler versions and platforms.
- **`HostSpec::new` strips Windows `\\?\` verbatim prefixes** consistently with `from_current_exe`.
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
