# AGENTS.md — mcp-setup-rs

Working notes for this crate. Keep them current when architecture, client
dialects, or traps change.

## What this is

A Rust library (with optional `clap` CLI feature) that registers and cleanly
removes a **local stdio MCP server** across 27 AI coding agents. Extracted from
`filesystem-mcp-rs` (`src/mcp_setup/`) so multiple MCP servers share one
authoritative install matrix.

## Layout

```text
src/mcp_setup.rs   lib root (configured via [lib] path)
  types.rs         Scope / SetupContext / InstallPlan / reports
  host.rs          HostSpec + install / uninstall / status
  client.rs        trait McpClient + ContextFile
  json_client.rs   Single engine for JSON/JSONC clients: merge / backup / unmerge
  json_merge.rs    JSON primitives + EntryStyle dialects + nested parent_path
  toml_client.rs   TOML engine (Codex, Grok Build, Mistral Vibe)
  clients/mod.rs   Data-only registry of all 27 clients (const + line in all())
  hints.rs         Managed markdown block in CLAUDE.md / AGENTS.md / GEMINI.md / ...
  marked_md.rs     Begin/end markers preserving user-written notes
  manifest.rs      ~/.mcp-setup/manifests/* ownership records
  docs.rs          HintDocs supplied by the host server
  cli.rs           Optional clap install/uninstall/status subcommands + table
  plugin.rs        Native plugin-manager channel (Claude Code, Codex)
```

## Key invariants

- **Ownership:** every managed entry carries `env.MCP_SETUP_INSTALL_ID` plus a
  manifest under `~/.mcp-setup/manifests/`. Uninstall removes only our own
  entries; a foreign entry under the same key yields `McpKeyConflict`.
- **Skip absent agents:** never create `~/.<agent>/` for an agent that is not
  installed.
- **Back up before writing:** timestamped backup beside every modified config.
- **Preserve user notes:** rewrite only our marked block inside context files.
- **Empty `HintDocs`:** do not touch context files at all.
- **Idempotency:** re-running `install` with identical settings writes nothing
  (`changed = false`).

## Traps

- Rust edition 2024 (`let`-chains inside `if`/`while` conditions only).
- On Windows, `codex` is a `.cmd` shim and must be launched via `cmd /C codex`.
- `MCP_SETUP_FORCE_CODEX_TOML=1` skips invoking the `codex` CLI (used in tests
  and deterministic writes).
- Legacy manifests remain readable via `#[serde(alias)]` on `hints_file` and
  `hints_marker` (`second_level_qwen_md` / `second_level_marker_token`).

## Deliberately unsupported clients

- **JetBrains AI Assistant:** MCP config lives in internal IDE storage rather
  than a standalone config file.
- **Goose:** YAML format with different field names (`cmd`/`envs`); requires a
  dedicated YAML engine.
- **LM Studio:** documented path conflicts with an upstream bug report.

## TODO

- [ ] Spot-check config paths on live machines (especially Windows VS Code, Zed,
  and Crush).
- [ ] Consider publishing to crates.io.
