//! The client registry.
//!
//! Every JSON-config agent is a `const JsonClient` — a description of where its config lives and
//! which dialect it speaks. Codex is the one exception (TOML + its own CLI), so it gets a real
//! `impl McpClient` in [`codex`]. To support a new agent, add a const here and list it in [`ALL`].

use std::path::{Path, PathBuf};

use crate::client::{ContextFile, McpClient};
use crate::json_client::JsonClient;
use crate::json_merge::EntryStyle;

pub mod codex;

/// Every built-in client, in the order they are shown and installed.
pub fn all() -> Vec<&'static dyn McpClient> {
    vec![
        &QWEN,
        &GEMINI,
        &CURSOR,
        &CLAUDE_CODE,
        &OPENCODE,
        &codex::CODEX,
    ]
}

pub fn by_id(id: &str) -> Option<&'static dyn McpClient> {
    all().into_iter().find(|c| c.id().eq_ignore_ascii_case(id))
}

/// Ids accepted by `--client`, for help text and error messages.
pub fn ids() -> Vec<&'static str> {
    all().iter().map(|c| c.id()).collect()
}

// --- Qwen Code -----------------------------------------------------------------------------

fn qwen_dir(home: &Path) -> PathBuf {
    home.join(".qwen")
}

pub static QWEN: JsonClient = JsonClient {
    id: "qwen",
    label: "Qwen Code",
    config_hint: "`mcpServers` in `~/.qwen/settings.json`",
    parent_path: &["mcpServers"],
    user_config: Some(|home| qwen_dir(home).join("settings.json")),
    project_config: Some(|root| root.join(".qwen").join("settings.json")),
    user_marker: qwen_dir,
    user_missing_hint: "~/.qwen missing",
    context: ContextFile {
        user: Some(|home| qwen_dir(home).join("QWEN.md")),
        project: Some(|root| root.join("QWEN.md")),
    },
    entry: EntryStyle::Plain,
};

// --- Gemini CLI ----------------------------------------------------------------------------

fn gemini_dir(home: &Path) -> PathBuf {
    home.join(".gemini")
}

pub static GEMINI: JsonClient = JsonClient {
    id: "gemini",
    label: "Gemini CLI",
    config_hint: "`mcpServers` in `~/.gemini/settings.json`",
    parent_path: &["mcpServers"],
    user_config: Some(|home| gemini_dir(home).join("settings.json")),
    project_config: Some(|root| root.join(".gemini").join("settings.json")),
    user_marker: gemini_dir,
    user_missing_hint: "~/.gemini missing",
    context: ContextFile {
        user: Some(|home| gemini_dir(home).join("GEMINI.md")),
        project: Some(|root| root.join("GEMINI.md")),
    },
    entry: EntryStyle::Plain,
};

// --- Cursor --------------------------------------------------------------------------------

fn cursor_dir(home: &Path) -> PathBuf {
    home.join(".cursor")
}

pub static CURSOR: JsonClient = JsonClient {
    id: "cursor",
    label: "Cursor",
    config_hint: "`mcpServers` in `~/.cursor/mcp.json`",
    parent_path: &["mcpServers"],
    user_config: Some(|home| cursor_dir(home).join("mcp.json")),
    project_config: Some(|root| root.join(".cursor").join("mcp.json")),
    user_marker: cursor_dir,
    user_missing_hint: "~/.cursor missing",
    context: ContextFile {
        user: Some(|home| cursor_dir(home).join("AGENTS.md")),
        project: Some(|root| root.join("AGENTS.md")),
    },
    entry: EntryStyle::Plain,
};

// --- Claude Code ---------------------------------------------------------------------------

fn claude_dir(home: &Path) -> PathBuf {
    home.join(".claude")
}

pub static CLAUDE_CODE: JsonClient = JsonClient {
    id: "claude",
    label: "Claude Code",
    config_hint: "`mcpServers` in `~/.claude.json`",
    parent_path: &["mcpServers"],
    user_config: Some(|home| home.join(".claude.json")),
    project_config: Some(|root| root.join(".mcp.json")),
    user_marker: claude_dir,
    user_missing_hint: "~/.claude missing",
    context: ContextFile {
        user: Some(|home| claude_dir(home).join("CLAUDE.md")),
        project: Some(|root| root.join("CLAUDE.md")),
    },
    entry: EntryStyle::Plain,
};

// --- OpenCode ------------------------------------------------------------------------------

fn opencode_dir(home: &Path) -> PathBuf {
    home.join(".config").join("opencode")
}

pub static OPENCODE: JsonClient = JsonClient {
    id: "opencode",
    label: "OpenCode",
    config_hint: "`mcp.<key>` in `~/.config/opencode/opencode.json`",
    parent_path: &["mcp"],
    user_config: Some(|home| opencode_dir(home).join("opencode.json")),
    project_config: Some(|root| root.join("opencode.json")),
    user_marker: opencode_dir,
    user_missing_hint: "~/.config/opencode missing",
    context: ContextFile {
        user: Some(|home| opencode_dir(home).join("AGENTS.md")),
        project: Some(|root| root.join("AGENTS.md")),
    },
    entry: EntryStyle::LocalCommandArray,
};
