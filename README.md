# mcp-setup-rs

Install a local **stdio MCP server** into AI coding agents — and remove it again, precisely.

Every agent stores MCP servers in its own file, under its own key, in its own dialect. Shipping an
MCP server means either writing that matrix by hand in every project, or telling users to hand-edit
JSON. This crate is that matrix, once.

```rust
use mcp_setup::{clients, docs::HintDocs, host::{self, HostSpec}, types::{Scope, SetupContext}};

let spec = HostSpec::from_current_exe("my-mcp", concat!("my-mcp:", env!("CARGO_PKG_VERSION")))?
    .with_env([("MY_TOKEN", "abc")])
    .with_docs(HintDocs::new(["## my-mcp\n\nUse `my_tool` for X."]));

let ctx = SetupContext::from_user_dirs()?;
for client in clients::all() {
    let _ = host::install(&ctx, client, &Scope::User, &spec);
}
```

Or take the whole CLI (feature `cli`, on by default):

```rust
#[derive(clap::Parser)]
struct Cli {
    #[command(subcommand)]
    setup: Option<mcp_setup::cli::SetupCommand>,
}

if let Some(cmd) = &cli.setup {
    mcp_setup::cli::run(cmd, &spec)?;   // install / uninstall / status + results table
    return Ok(());
}
```

```
$ my-mcp install --scope user
$ my-mcp install --scope project --client claude --client codex
$ my-mcp status
$ my-mcp uninstall
```

## Supported clients

| Client | Config | Servers key | Context file |
|---|---|---|---|
| Claude Code | `~/.claude.json` / `<proj>/.mcp.json` | `mcpServers` | `CLAUDE.md` |
| Codex | `~/.codex/config.toml` (or `codex mcp add`) | `mcp_servers` | `AGENTS.md` |
| Cursor | `~/.cursor/mcp.json` | `mcpServers` | `AGENTS.md` |
| Gemini CLI | `~/.gemini/settings.json` | `mcpServers` | `GEMINI.md` |
| Qwen Code | `~/.qwen/settings.json` | `mcpServers` | `QWEN.md` |
| OpenCode | `~/.config/opencode/opencode.json` | `mcp` | `AGENTS.md` |

## Two levels

1. **The MCP entry** — points the agent at your binary.
2. **The hints** — an optional managed Markdown block in the agent's context file, so the agent
   learns *how* to use your server. You supply the Markdown (`HintDocs`); the crate knows where
   each agent reads it from. Supply no docs and no context file is touched.

## Ownership, not guessing

- Every managed entry carries `env.MCP_SETUP_INSTALL_ID`; every install writes a manifest under
  `~/.mcp-setup/manifests/`.
- `uninstall` only removes entries that prove they are ours. A hand-written entry under the same
  key is a **conflict**, never a silent overwrite.
- Config files are backed up (timestamped, beside the original) before any modification.
- Inside the context file only our marked block is rewritten; the user's own notes survive.
- A client the user does not have installed is **skipped**, not created.

## Adding a client

A JSON-config agent is pure data — one `JsonClient` const in `src/clients/mod.rs` plus one line in
`all()`. Only a non-JSON config (like Codex's TOML) needs an `impl McpClient`.

## License

MIT
