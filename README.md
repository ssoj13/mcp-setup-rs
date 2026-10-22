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
    // install / uninstall / status + results table. A client that is broken or unreachable
    // comes back as `Outcome::SomeFailed`, not an error: the table already said so, so turn
    // it into an exit code instead of printing an error chain over it.
    let outcome = mcp_setup::cli::run(cmd, &spec)?;
    std::process::exit(outcome.exit_code());
}
```

```
$ my-mcp install --scope user
$ my-mcp install --scope project --client claude --client codex
$ my-mcp status
$ my-mcp uninstall
```

## Supported clients

27 agents. `--client <id>` targets one; the default is all of them (an agent the user does not have
is skipped, never created).

| id | Client | Config | Servers key | Context file |
|---|---|---|---|---|
| `antigravity` | Antigravity | `~/.gemini/config/mcp_config.json` / `.agents/mcp_config.json` | `mcpServers` | `GEMINI.md` |
| `claude` | Claude Code | `~/.claude.json` / `<proj>/.mcp.json` | `mcpServers` | `CLAUDE.md` |
| `claude-desktop` | Claude Desktop | `claude_desktop_config.json` | `mcpServers` | — |
| `codex` | Codex | `~/.codex/config.toml` (or `codex mcp add`) | `mcp_servers` | `AGENTS.md` |
| `grok` | Grok Build (xAI) | `~/.grok/config.toml` | `mcp_servers` | `AGENTS.md` |
| `gemini` | Gemini CLI | `~/.gemini/settings.json` | `mcpServers` | `GEMINI.md` |
| `qwen` | Qwen Code | `~/.qwen/settings.json` | `mcpServers` | `QWEN.md` |
| `copilot` | GitHub Copilot CLI | `~/.copilot/mcp-config.json` | `mcpServers` | — |
| `vibe` | Mistral Vibe | `~/.vibe/config.toml` | `[[mcp_servers]]` | `AGENTS.md` |
| `opencode` | OpenCode | `~/.config/opencode/opencode.json` | `mcp` | `AGENTS.md` |
| `kilo` | Kilo CLI | `~/.config/kilo/kilo.jsonc` / `kilo.jsonc` | `mcp` | `AGENTS.md` |
| `augment` | Augment Code | `~/.augment/settings.json` | `mcpServers` | — |
| `amazonq` | Amazon Q | `~/.aws/amazonq/mcp.json` / `.amazonq/mcp.json` | `mcpServers` | — |
| `amp` | Amp | `~/.config/amp/settings.json` | `amp.mcpServers` | `AGENTS.md` |
| `crush` | Crush | `crush.json` | `mcp` | `CRUSH.md` |
| `cursor` | Cursor | `~/.cursor/mcp.json` | `mcpServers` | `AGENTS.md` |
| `vscode` | VS Code (Copilot) | `mcp.json` / `.vscode/mcp.json` | `servers` | — |
| `zed` | Zed | Zed `settings.json` | `context_servers` | `AGENTS.md` |
| `windsurf` | Windsurf | `~/.codeium/windsurf/mcp_config.json` | `mcpServers` | — |
| `trae` | Trae | `Trae/User/mcp.json` / `.trae/mcp.json` | `mcpServers` | — |
| `kiro` | Kiro | `~/.kiro/settings/mcp.json` | `mcpServers` | `AGENTS.md` |
| `junie` | JetBrains Junie | `~/.junie/mcp/mcp.json` | `mcpServers` | — |
| `cline` | Cline | `cline_mcp_settings.json` | `mcpServers` | — |
| `roo` | Roo Code | Roo `mcp_settings.json` / `.roo/mcp.json` | `mcpServers` | `AGENTS.md` |
| `kilocode` | Kilo Code | Kilo Code `mcp_settings.json` / `.kilocode/mcp.json` | `mcpServers` | `AGENTS.md` |
| `continue` | Continue | `~/.continue/mcpServers/mcp.json` / `.continue/mcpServers/mcp.json` | `mcpServers` | — |
| `warp` | Warp | `~/.warp/.mcp.json` | `mcpServers` | `WARP.md` |

Dialects differ, and the crate owns that knowledge: VS Code needs `"type": "stdio"`, OpenCode and
Kilo CLI want `command` as an argv array, GitHub Copilot CLI wants `"type": "local"` with
`"tools": ["*"]`, Zed marks local servers `"source": "custom"`, Amp nests everything under a single
dotted `amp.mcpServers` key, Codex/Grok are TOML tables, Mistral Vibe uses TOML `[[mcp_servers]]`
array-of-tables, and Antigravity automatically receives wildcard permission grants in
`~/.gemini/config/config.json`.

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

An agent is pure data: one `JsonClient` (or `TomlClient`) const in `src/clients/mod.rs`, plus one
line in `all()`. The roundtrip test walks the registry, so a new client is covered by the existing
suite automatically. Only a genuinely new config format needs an `impl McpClient`.

Not supported on purpose: **JetBrains AI Assistant** (MCP config lives in internal IDE storage —
there is no file to write), and YAML-only agents (Goose), whose format differs enough to need its
own engine.

## License

MIT
