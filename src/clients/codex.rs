//! Codex — the only non-JSON client.
//!
//! User scope prefers the official `codex mcp add` CLI so Codex's own registry stays in sync;
//! when that is unavailable or fails we fall back to writing `~/.codex/config.toml`
//! (`[mcp_servers.KEY]`) and report the fallback in `note`. Project scope always writes TOML.
//!
//! Set `MCP_SETUP_FORCE_CODEX_TOML=1` to skip the CLI (used by tests and by users who want the
//! file written deterministically).

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use toml_edit::{Array, DocumentMut, Item, Table, Value as TomlVal};

use crate::backup::backup_file_if_exists;
use crate::client::{ContextFile, McpClient};
use crate::error::{Result, SetupError};
use crate::hints::{self, ClientDoc};
use crate::json_merge::is_ours;
use crate::manifest::{InstallManifest, MANIFEST_SCHEMA};
use crate::types::{
    ApplyReport, INSTALL_ID_ENV_KEY, InstallPlan, RemoveReport, Scope, SetupContext, StatusReport,
    StdioMcpEntry, ensure_project_root,
};

pub const CODEX: Codex = Codex;

const ID: &str = "codex";
const LABEL: &str = "Codex";
const CONFIG_HINT: &str = "`mcp_servers` in `~/.codex/config.toml` / `codex mcp add`";
const FORCE_TOML_ENV: &str = "MCP_SETUP_FORCE_CODEX_TOML";

pub struct Codex;

pub fn codex_home_dir(home: &Path) -> PathBuf {
    home.join(".codex")
}

pub fn user_config_path(home: &Path) -> PathBuf {
    codex_home_dir(home).join("config.toml")
}

pub fn project_config_path(root: &Path) -> PathBuf {
    root.join(".codex").join("config.toml")
}

fn context() -> ContextFile {
    ContextFile {
        user: Some(|home| codex_home_dir(home).join("AGENTS.md")),
        project: Some(|root| root.join("AGENTS.md")),
    }
}

fn config_path(scope: &Scope, home: &Path) -> PathBuf {
    match scope {
        Scope::User => user_config_path(home),
        Scope::Project(root) => project_config_path(root),
    }
}

fn ensure_scope_ready(scope: &Scope, home: &Path) -> Result<()> {
    match scope {
        Scope::User => {
            if !codex_home_dir(home).exists() {
                return Err(SetupError::HostNotDetected {
                    client: LABEL,
                    hint: "~/.codex missing".to_string(),
                });
            }
            Ok(())
        }
        Scope::Project(root) => ensure_project_root(root),
    }
}

fn manifest_entry(plan: &InstallPlan) -> StdioMcpEntry {
    let mut s = plan.stdio.clone();
    s.env
        .insert(INSTALL_ID_ENV_KEY.to_string(), plan.install_id.clone());
    s
}

// --- `codex mcp add` -----------------------------------------------------------------------

#[derive(Debug)]
enum CliOutcome {
    SkippedForceToml,
    Succeeded,
    FailedOutput(std::process::Output),
    FailedSpawn(std::io::Error),
}

fn codex_command() -> Command {
    // On Windows `codex` is typically a .cmd shim, which CreateProcess cannot exec directly.
    if cfg!(windows) {
        let mut c = Command::new("cmd");
        c.arg("/C").arg("codex");
        c
    } else {
        Command::new("codex")
    }
}

fn run_codex_mcp_add(plan: &InstallPlan) -> CliOutcome {
    if std::env::var_os(FORCE_TOML_ENV).is_some() {
        return CliOutcome::SkippedForceToml;
    }
    let mut c = codex_command();
    c.arg("mcp")
        .arg("add")
        .arg(&plan.mcp_server_key)
        .arg("--")
        .arg(&plan.stdio.command);
    for a in &plan.stdio.args {
        c.arg(a);
    }
    c.stdin(Stdio::null());
    match c.output() {
        Ok(out) if out.status.success() => CliOutcome::Succeeded,
        Ok(out) => CliOutcome::FailedOutput(out),
        Err(e) => CliOutcome::FailedSpawn(e),
    }
}

fn try_cli_remove(key: &str) {
    let _ = codex_command()
        .arg("mcp")
        .arg("remove")
        .arg(key)
        .stdin(Stdio::null())
        .output();
}

fn trim_diagnostic(s: &str, max_chars: usize) -> String {
    let t = s.trim();
    if t.chars().count() <= max_chars {
        return t.to_string();
    }
    format!(
        "{}…",
        t.chars().take(max_chars.saturating_sub(1)).collect::<String>()
    )
}

fn fallback_note(outcome: &CliOutcome) -> String {
    match outcome {
        CliOutcome::SkippedForceToml => {
            format!("MCP via ~/.codex/config.toml ({FORCE_TOML_ENV})")
        }
        CliOutcome::Succeeded => String::new(),
        CliOutcome::FailedOutput(out) => format!(
            "MCP via ~/.codex/config.toml (`codex mcp add` exited with {})",
            out.status
        ),
        CliOutcome::FailedSpawn(e) => {
            format!("MCP via ~/.codex/config.toml (could not run `codex`: {e})")
        }
    }
}

/// Both paths failed: surface the TOML error *and* why the CLI could not help, so the user is
/// not left guessing which half broke.
fn apply_error(toml_err: SetupError, cli: &CliOutcome) -> SetupError {
    let mut detail = format!("could not update ~/.codex/config.toml: {toml_err}");
    match cli {
        CliOutcome::FailedOutput(out) => {
            let stderr = trim_diagnostic(&String::from_utf8_lossy(&out.stderr), 600);
            if stderr.is_empty() {
                detail.push_str(&format!("; `codex mcp add` exited {}", out.status));
            } else {
                detail.push_str("; `codex mcp add` stderr: ");
                detail.push_str(&stderr);
            }
        }
        CliOutcome::FailedSpawn(e) => detail.push_str(&format!("; `codex` spawn error: {e}")),
        CliOutcome::SkippedForceToml | CliOutcome::Succeeded => {}
    }
    SetupError::CodexConfigFailed { detail }
}

// --- TOML ----------------------------------------------------------------------------------

fn read_install_id(entry: &Table) -> Option<String> {
    entry
        .get("env")?
        .as_table()?
        .get(INSTALL_ID_ENV_KEY)?
        .as_str()
        .map(ToString::to_string)
}

fn parse_doc(path: &Path, raw: &str) -> Result<DocumentMut> {
    raw.parse::<DocumentMut>().map_err(|e| {
        SetupError::InvalidBundle(format!(
            "Codex config.toml at {} is not valid TOML: {e}",
            path.display()
        ))
    })
}

fn ensure_key_available(doc: &DocumentMut, plan: &InstallPlan) -> Result<()> {
    let existing = doc
        .get("mcp_servers")
        .and_then(Item::as_table)
        .and_then(|t| t.get(&plan.mcp_server_key))
        .and_then(Item::as_table);
    let Some(entry) = existing else {
        return Ok(());
    };
    match read_install_id(entry) {
        Some(id) if is_ours(&id, &plan.mcp_server_key) => Ok(()),
        found => Err(SetupError::McpKeyConflict {
            key: plan.mcp_server_key.clone(),
            expected: Some(plan.install_id.clone()),
            found,
        }),
    }
}

fn upsert_toml(path: &Path, plan: &InstallPlan) -> Result<bool> {
    let raw = if path.exists() {
        std::fs::read_to_string(path).map_err(|e| SetupError::io(path.to_path_buf(), e))?
    } else {
        String::new()
    };
    let mut doc = if raw.trim().is_empty() {
        DocumentMut::new()
    } else {
        parse_doc(path, &raw)?
    };
    ensure_key_available(&doc, plan)?;

    let mut entry = Table::new();
    entry.insert(
        "command",
        Item::Value(TomlVal::String(toml_edit::Formatted::new(
            plan.stdio.command.clone(),
        ))),
    );
    let mut args = Array::new();
    for a in &plan.stdio.args {
        args.push(TomlVal::String(toml_edit::Formatted::new(a.clone())));
    }
    entry.insert("args", Item::Value(TomlVal::Array(args)));

    let mut env = Table::new();
    env.insert(
        INSTALL_ID_ENV_KEY,
        Item::Value(TomlVal::String(toml_edit::Formatted::new(
            plan.install_id.clone(),
        ))),
    );
    for (k, v) in &plan.stdio.env {
        env.insert(
            k.as_str(),
            Item::Value(TomlVal::String(toml_edit::Formatted::new(v.clone()))),
        );
    }
    entry.insert("env", Item::Table(env));

    let servers = doc
        .entry("mcp_servers")
        .or_insert(Item::Table(Table::new()))
        .as_table_mut()
        .ok_or_else(|| {
            SetupError::InvalidBundle("Codex config.toml: `mcp_servers` is not a table".to_string())
        })?;

    let changed = match servers.get(&plan.mcp_server_key) {
        Some(prev) => prev.to_string() != Item::Table(entry.clone()).to_string(),
        None => true,
    };
    servers.insert(&plan.mcp_server_key, Item::Table(entry));

    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| SetupError::io(parent.to_path_buf(), e))?;
    }
    std::fs::write(path, doc.to_string()).map_err(|e| SetupError::io(path.to_path_buf(), e))?;
    Ok(changed)
}

/// `trust_manifest` allows removing an entry written by `codex mcp add` (which strips our env
/// marker) — but only when our manifest proves we are the ones who put it there.
fn remove_toml(path: &Path, plan: &InstallPlan, trust_manifest: bool) -> Result<bool> {
    if !path.exists() {
        return Ok(false);
    }
    let raw = std::fs::read_to_string(path).map_err(|e| SetupError::io(path.to_path_buf(), e))?;
    let mut doc = parse_doc(path, &raw)?;

    let Some(servers) = doc.get_mut("mcp_servers").and_then(Item::as_table_mut) else {
        return Ok(false);
    };
    let Some(entry) = servers.get(&plan.mcp_server_key).and_then(Item::as_table) else {
        return Ok(false);
    };

    match (read_install_id(entry), trust_manifest) {
        (Some(id), _) if is_ours(&id, &plan.mcp_server_key) => {}
        (None, true) => {}
        (Some(id), _) => {
            return Err(SetupError::ManifestConflict(format!(
                "refusing remove: codex key {:?} is owned by {id}, not by {}",
                plan.mcp_server_key, plan.install_id
            )));
        }
        (None, false) => {
            return Err(SetupError::NotOurInstall {
                key: plan.mcp_server_key.clone(),
                install_id_key: INSTALL_ID_ENV_KEY,
            });
        }
    }

    servers.remove(&plan.mcp_server_key);
    std::fs::write(path, doc.to_string()).map_err(|e| SetupError::io(path.to_path_buf(), e))?;
    Ok(true)
}

fn read_toml_status(path: &Path, key: &str) -> Result<(bool, Option<String>)> {
    if !path.exists() {
        return Ok((false, None));
    }
    let raw = std::fs::read_to_string(path).map_err(|e| SetupError::io(path.to_path_buf(), e))?;
    if raw.trim().is_empty() {
        return Ok((false, None));
    }
    let doc = parse_doc(path, &raw)?;
    let entry = doc
        .get("mcp_servers")
        .and_then(Item::as_table)
        .and_then(|t| t.get(key))
        .and_then(Item::as_table);
    Ok((entry.is_some(), entry.and_then(read_install_id)))
}

// --- client --------------------------------------------------------------------------------

impl McpClient for Codex {
    fn id(&self) -> &'static str {
        ID
    }

    fn label(&self) -> &'static str {
        LABEL
    }

    fn config_hint(&self) -> &'static str {
        CONFIG_HINT
    }

    fn apply(&self, ctx: &SetupContext, scope: &Scope, plan: &InstallPlan) -> Result<ApplyReport> {
        let home = ctx.home_dir();
        ensure_scope_ready(scope, home)?;
        let settings_path = config_path(scope, home);
        let manifest_path =
            InstallManifest::manifest_path_for(home, ID, &scope.slug()?, &plan.mcp_server_key);

        let (changed, backup_path, note) = match scope {
            Scope::User => match run_codex_mcp_add(plan) {
                CliOutcome::Succeeded => (true, None, None),
                other => {
                    let backup_path = backup_file_if_exists(&settings_path)?;
                    let note = Some(fallback_note(&other));
                    match upsert_toml(&settings_path, plan) {
                        Ok(changed) => (changed, backup_path, note),
                        Err(e) => return Err(apply_error(e, &other)),
                    }
                }
            },
            Scope::Project(_) => {
                let backup_path = backup_file_if_exists(&settings_path)?;
                let changed = upsert_toml(&settings_path, plan)?;
                (
                    changed,
                    backup_path,
                    Some("MCP via project .codex/config.toml".to_string()),
                )
            }
        };

        let mut manifest = InstallManifest {
            schema: MANIFEST_SCHEMA,
            client: ID.to_string(),
            scope: scope.slug()?,
            settings_path: settings_path.clone(),
            mcp_server_key: plan.mcp_server_key.clone(),
            install_id: plan.install_id.clone(),
            entry: manifest_entry(plan),
            project_root: scope.project_root().map(Path::to_path_buf),
            hints_file: None,
            hints_marker: None,
        };
        let mut report = ApplyReport {
            client: ID,
            settings_path,
            backup_path,
            manifest_path: manifest_path.clone(),
            changed,
            note,
            ..ApplyReport::default()
        };

        hints::apply_to_manifest_and_report(
            plan,
            &mut manifest,
            &mut report,
            &context(),
            ClientDoc {
                label: LABEL,
                config_hint: CONFIG_HINT,
            },
            scope,
            home,
        )?;
        manifest.save(&manifest_path)?;
        Ok(report)
    }

    fn remove(
        &self,
        ctx: &SetupContext,
        scope: &Scope,
        plan: &InstallPlan,
    ) -> Result<RemoveReport> {
        let home = ctx.home_dir();
        ensure_scope_ready(scope, home)?;
        let settings_path = config_path(scope, home);
        let scope_slug = scope.slug()?;
        let manifest_path =
            InstallManifest::manifest_path_for(home, ID, &scope_slug, &plan.mcp_server_key);
        let manifest = InstallManifest::load_for(home, ID, &scope_slug, &plan.mcp_server_key)?;
        if let Some(ref m) = manifest {
            m.ensure_matches(&settings_path, plan)?;
        }

        if matches!(scope, Scope::User) {
            try_cli_remove(&plan.mcp_server_key);
        }

        let backup_path = backup_file_if_exists(&settings_path)?;
        let removed = remove_toml(&settings_path, plan, manifest.is_some())?;

        let mut report = RemoveReport {
            client: ID,
            settings_path,
            manifest_path: manifest_path.clone(),
            backup_path,
            removed,
            ..RemoveReport::default()
        };
        hints::merge_remove_report(manifest.as_ref(), &mut report)?;
        InstallManifest::remove_for(home, ID, &scope_slug, &plan.mcp_server_key)?;
        Ok(report)
    }

    fn status(
        &self,
        ctx: &SetupContext,
        scope: &Scope,
        plan: &InstallPlan,
    ) -> Result<StatusReport> {
        let home = ctx.home_dir();
        let settings_path = config_path(scope, home);
        let scope_slug = scope.slug()?;
        let manifest_path =
            InstallManifest::manifest_path_for(home, ID, &scope_slug, &plan.mcp_server_key);
        let manifest =
            InstallManifest::load_for(home, ID, &scope_slug, &plan.mcp_server_key)?.is_some();
        let host_detected = match scope {
            Scope::User => codex_home_dir(home).exists(),
            Scope::Project(root) => root.is_dir(),
        };

        let mut report = StatusReport {
            client: LABEL,
            scope: match scope {
                Scope::User => "user".to_string(),
                Scope::Project(root) => format!("project:{}", root.display()),
            },
            settings_path: settings_path.clone(),
            manifest_path,
            host_detected,
            manifest,
            ..StatusReport::default()
        };
        if !host_detected {
            report.note = Some(match scope {
                Scope::User => "~/.codex missing".to_string(),
                Scope::Project(root) => format!("project root not found: {}", root.display()),
            });
            return Ok(report);
        }

        let (entry_present, found) = read_toml_status(&settings_path, &plan.mcp_server_key)?;
        report.config_entry = entry_present;
        report.found_install_id = found.clone();
        // A manifest with no TOML entry means `codex mcp add` took it into Codex's own registry.
        report.installed = found
            .as_deref()
            .is_some_and(|id| is_ours(id, &plan.mcp_server_key))
            || (manifest && !entry_present);
        report.note = match found {
            Some(id) if id == plan.install_id => {
                (!manifest).then(|| "config entry present, manifest missing".to_string())
            }
            Some(id) if is_ours(&id, &plan.mcp_server_key) => Some(format!(
                "installed by {id:?} (this build is {:?})",
                plan.install_id
            )),
            Some(id) => Some(format!(
                "key exists but is owned by {id:?}, not by {:?}",
                plan.install_id
            )),
            None if entry_present => {
                Some(format!("key exists but {INSTALL_ID_ENV_KEY} marker is missing"))
            }
            None if manifest => {
                Some("manifest present; Codex CLI registry may hold the entry".to_string())
            }
            None => None,
        };
        Ok(report)
    }
}
