//! Helpers to register **this** MCP server (stdio) into hosts from caller-supplied metadata.
//!
//! The embedding binary passes `command`, `args`, `env`, `install_id`, and `mcp_server_key`;
//! this module builds an [`InstallPlan`] and runs built-in clients (Qwen, Gemini, Cursor, Claude, OpenCode, Codex).

use std::collections::BTreeMap;
use std::path::PathBuf;

use crate::clients::claude::{self, ClaudeScope};
use crate::clients::codex::{self, CodexScope};
use crate::clients::cursor::{self, CursorScope};
use crate::clients::gemini::{self, GeminiScope};
use crate::clients::opencode::{self, OpencodeScope};
use crate::clients::qwen::{self, QwenScope};
use crate::error::{Result, SetupError};
use crate::types::{
    ApplyReport, InstallPlan, RemoveReport, HintsConfig, SetupContext, StatusReport, StdioMcpEntry,
};

/// Metadata supplied by the filesystem MCP binary (or another host).
#[derive(Debug, Clone)]
pub struct BundleMeta {
    pub install_id: String,
    pub mcp_server_key: String,
    pub command: String,
    pub args: Vec<String>,
    pub env: BTreeMap<String, String>,
    pub hints: HintsConfig,
}

/// Built-in MCP client integrations supported by this crate.
#[derive(Debug, Clone, Copy, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub enum BundleClient {
    Qwen,
    Gemini,
    Cursor,
    Claude,
    Opencode,
    Codex,
}

impl BundleClient {
    pub const USER_DEFAULTS: &'static [Self] = &[
        Self::Qwen,
        Self::Gemini,
        Self::Cursor,
        Self::Claude,
        Self::Opencode,
        Self::Codex,
    ];
    pub const PROJECT_DEFAULTS: &'static [Self] = Self::USER_DEFAULTS;

    #[allow(dead_code)]
    pub fn id(self) -> &'static str {
        match self {
            Self::Qwen => "qwen",
            Self::Gemini => "gemini",
            Self::Cursor => "cursor",
            Self::Claude => "claude",
            Self::Opencode => "opencode",
            Self::Codex => "codex",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Qwen => "Qwen Code",
            Self::Gemini => "Gemini CLI",
            Self::Cursor => "Cursor",
            Self::Claude => "Claude Code",
            Self::Opencode => "OpenCode",
            Self::Codex => "Codex",
        }
    }

    pub fn supports_scope(self, _scope: &BundleScope) -> bool {
        true
    }
}

/// Target scope for a bundled client operation.
#[derive(Debug, Clone)]
pub enum BundleScope {
    User,
    Project(PathBuf),
}

impl BundleScope {
    pub fn name(&self) -> &'static str {
        match self {
            Self::User => "user",
            Self::Project(_) => "project",
        }
    }

    pub fn default_clients(&self) -> &'static [BundleClient] {
        match self {
            Self::User => BundleClient::USER_DEFAULTS,
            Self::Project(_) => BundleClient::PROJECT_DEFAULTS,
        }
    }
}

impl BundleMeta {
    pub fn to_plan(&self) -> InstallPlan {
        InstallPlan {
            install_id: self.install_id.clone(),
            mcp_server_key: self.mcp_server_key.clone(),
            stdio: StdioMcpEntry {
                command: self.command.clone(),
                args: self.args.clone(),
                env: self.env.clone(),
            },
            hints: self.hints.clone(),
        }
    }
}

fn ensure_nonempty_command(meta: &BundleMeta) -> Result<()> {
    if meta.command.trim().is_empty() {
        return Err(SetupError::InvalidBundle(
            "command (path to MCP server binary) is empty".to_string(),
        ));
    }
    Ok(())
}

/// Install into Qwen settings for the given scope.
pub fn install_qwen(
    ctx: &SetupContext,
    scope: QwenScope,
    meta: &BundleMeta,
) -> Result<ApplyReport> {
    ensure_nonempty_command(meta)?;
    let plan = meta.to_plan();
    qwen::apply(ctx, scope, &plan)
}

/// Remove our Qwen entry for the given scope (ids must match the install).
pub fn uninstall_qwen(
    ctx: &SetupContext,
    scope: QwenScope,
    meta: &BundleMeta,
) -> Result<RemoveReport> {
    let plan = meta.to_plan();
    qwen::remove(ctx, scope, &plan)
}

/// Install into Gemini CLI settings for the given scope.
pub fn install_gemini(
    ctx: &SetupContext,
    scope: GeminiScope,
    meta: &BundleMeta,
) -> Result<ApplyReport> {
    ensure_nonempty_command(meta)?;
    let plan = meta.to_plan();
    gemini::apply(ctx, scope, &plan)
}

/// Remove our Gemini CLI entry for the given scope (ids must match the install).
pub fn uninstall_gemini(
    ctx: &SetupContext,
    scope: GeminiScope,
    meta: &BundleMeta,
) -> Result<RemoveReport> {
    let plan = meta.to_plan();
    gemini::remove(ctx, scope, &plan)
}

/// Install one built-in client selected at runtime.
pub fn install_client(
    ctx: &SetupContext,
    client: BundleClient,
    scope: BundleScope,
    meta: &BundleMeta,
) -> Result<ApplyReport> {
    if !client.supports_scope(&scope) {
        return Err(SetupError::UnsupportedScope {
            client: client.label(),
            scope: scope.name(),
        });
    }

    match (client, scope) {
        (BundleClient::Qwen, BundleScope::User) => install_qwen(ctx, QwenScope::User, meta),
        (BundleClient::Qwen, BundleScope::Project(root)) => {
            install_qwen(ctx, QwenScope::Project(root), meta)
        }
        (BundleClient::Gemini, BundleScope::User) => install_gemini(ctx, GeminiScope::User, meta),
        (BundleClient::Gemini, BundleScope::Project(root)) => {
            install_gemini(ctx, GeminiScope::Project(root), meta)
        }
        (BundleClient::Cursor, BundleScope::User) => {
            install_cursor(ctx, CursorScope::User, meta)
        }
        (BundleClient::Cursor, BundleScope::Project(root)) => {
            install_cursor(ctx, CursorScope::Project(root), meta)
        }
        (BundleClient::Claude, BundleScope::User) => {
            install_claude(ctx, ClaudeScope::User, meta)
        }
        (BundleClient::Claude, BundleScope::Project(root)) => {
            install_claude(ctx, ClaudeScope::Project(root), meta)
        }
        (BundleClient::Opencode, BundleScope::User) => {
            install_opencode(ctx, OpencodeScope::User, meta)
        }
        (BundleClient::Opencode, BundleScope::Project(root)) => {
            install_opencode(ctx, OpencodeScope::Project(root), meta)
        }
        (BundleClient::Codex, BundleScope::User) => install_codex(ctx, CodexScope::User, meta),
        (BundleClient::Codex, BundleScope::Project(root)) => {
            install_codex(ctx, CodexScope::Project(root), meta)
        }
    }
}

/// Uninstall one built-in client selected at runtime.
pub fn uninstall_client(
    ctx: &SetupContext,
    client: BundleClient,
    scope: BundleScope,
    meta: &BundleMeta,
) -> Result<RemoveReport> {
    if !client.supports_scope(&scope) {
        return Err(SetupError::UnsupportedScope {
            client: client.label(),
            scope: scope.name(),
        });
    }

    match (client, scope) {
        (BundleClient::Qwen, BundleScope::User) => uninstall_qwen(ctx, QwenScope::User, meta),
        (BundleClient::Qwen, BundleScope::Project(root)) => {
            uninstall_qwen(ctx, QwenScope::Project(root), meta)
        }
        (BundleClient::Gemini, BundleScope::User) => uninstall_gemini(ctx, GeminiScope::User, meta),
        (BundleClient::Gemini, BundleScope::Project(root)) => {
            uninstall_gemini(ctx, GeminiScope::Project(root), meta)
        }
        (BundleClient::Cursor, BundleScope::User) => {
            uninstall_cursor(ctx, CursorScope::User, meta)
        }
        (BundleClient::Cursor, BundleScope::Project(root)) => {
            uninstall_cursor(ctx, CursorScope::Project(root), meta)
        }
        (BundleClient::Claude, BundleScope::User) => {
            uninstall_claude(ctx, ClaudeScope::User, meta)
        }
        (BundleClient::Claude, BundleScope::Project(root)) => {
            uninstall_claude(ctx, ClaudeScope::Project(root), meta)
        }
        (BundleClient::Opencode, BundleScope::User) => {
            uninstall_opencode(ctx, OpencodeScope::User, meta)
        }
        (BundleClient::Opencode, BundleScope::Project(root)) => {
            uninstall_opencode(ctx, OpencodeScope::Project(root), meta)
        }
        (BundleClient::Codex, BundleScope::User) => {
            uninstall_codex(ctx, CodexScope::User, meta)
        }
        (BundleClient::Codex, BundleScope::Project(root)) => {
            uninstall_codex(ctx, CodexScope::Project(root), meta)
        }
    }
}

/// Read-only status for one built-in client selected at runtime.
pub fn status_client(
    ctx: &SetupContext,
    client: BundleClient,
    scope: BundleScope,
    meta: &BundleMeta,
) -> Result<StatusReport> {
    if !client.supports_scope(&scope) {
        return Err(SetupError::UnsupportedScope {
            client: client.label(),
            scope: scope.name(),
        });
    }

    let plan = meta.to_plan();
    match (client, scope) {
        (BundleClient::Qwen, BundleScope::User) => qwen::status(ctx, QwenScope::User, &plan),
        (BundleClient::Qwen, BundleScope::Project(root)) => {
            qwen::status(ctx, QwenScope::Project(root), &plan)
        }
        (BundleClient::Gemini, BundleScope::User) => gemini::status(ctx, GeminiScope::User, &plan),
        (BundleClient::Gemini, BundleScope::Project(root)) => {
            gemini::status(ctx, GeminiScope::Project(root), &plan)
        }
        (BundleClient::Cursor, BundleScope::User) => {
            cursor::status(ctx, CursorScope::User, &plan)
        }
        (BundleClient::Cursor, BundleScope::Project(root)) => {
            cursor::status(ctx, CursorScope::Project(root), &plan)
        }
        (BundleClient::Claude, BundleScope::User) => {
            claude::status(ctx, ClaudeScope::User, &plan)
        }
        (BundleClient::Claude, BundleScope::Project(root)) => {
            claude::status(ctx, ClaudeScope::Project(root), &plan)
        }
        (BundleClient::Opencode, BundleScope::User) => {
            opencode::status(ctx, OpencodeScope::User, &plan)
        }
        (BundleClient::Opencode, BundleScope::Project(root)) => {
            opencode::status(ctx, OpencodeScope::Project(root), &plan)
        }
        (BundleClient::Codex, BundleScope::User) => {
            codex::status(ctx, CodexScope::User, &plan)
        }
        (BundleClient::Codex, BundleScope::Project(root)) => {
            codex::status(ctx, CodexScope::Project(root), &plan)
        }
    }
}

pub fn install_cursor(
    ctx: &SetupContext,
    scope: CursorScope,
    meta: &BundleMeta,
) -> Result<ApplyReport> {
    ensure_nonempty_command(meta)?;
    cursor::apply(ctx, scope, &meta.to_plan())
}

pub fn uninstall_cursor(
    ctx: &SetupContext,
    scope: CursorScope,
    meta: &BundleMeta,
) -> Result<RemoveReport> {
    cursor::remove(ctx, scope, &meta.to_plan())
}

pub fn install_claude(
    ctx: &SetupContext,
    scope: ClaudeScope,
    meta: &BundleMeta,
) -> Result<ApplyReport> {
    ensure_nonempty_command(meta)?;
    claude::apply(ctx, scope, &meta.to_plan())
}

pub fn uninstall_claude(
    ctx: &SetupContext,
    scope: ClaudeScope,
    meta: &BundleMeta,
) -> Result<RemoveReport> {
    claude::remove(ctx, scope, &meta.to_plan())
}

pub fn install_opencode(
    ctx: &SetupContext,
    scope: OpencodeScope,
    meta: &BundleMeta,
) -> Result<ApplyReport> {
    ensure_nonempty_command(meta)?;
    opencode::apply(ctx, scope, &meta.to_plan())
}

pub fn uninstall_opencode(
    ctx: &SetupContext,
    scope: OpencodeScope,
    meta: &BundleMeta,
) -> Result<RemoveReport> {
    opencode::remove(ctx, scope, &meta.to_plan())
}

pub fn install_codex(
    ctx: &SetupContext,
    scope: CodexScope,
    meta: &BundleMeta,
) -> Result<ApplyReport> {
    ensure_nonempty_command(meta)?;
    codex::apply(ctx, scope, &meta.to_plan())
}

pub fn uninstall_codex(
    ctx: &SetupContext,
    scope: CodexScope,
    meta: &BundleMeta,
) -> Result<RemoveReport> {
    codex::remove(ctx, scope, &meta.to_plan())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn user_scope_defaults_cover_all_builtin_clients() {
        let scope = BundleScope::User;
        assert_eq!(
            scope.default_clients(),
            &[
                BundleClient::Qwen,
                BundleClient::Gemini,
                BundleClient::Cursor,
                BundleClient::Claude,
                BundleClient::Opencode,
                BundleClient::Codex,
            ]
        );
    }

    #[test]
    fn project_scope_defaults_match_user_defaults() {
        let scope = BundleScope::Project(PathBuf::from("repo"));
        assert_eq!(scope.default_clients(), BundleClient::USER_DEFAULTS);
        for client in BundleClient::USER_DEFAULTS {
            assert!(client.supports_scope(&scope));
        }
    }
}
