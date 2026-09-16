//! The plugin channel: installing a whole plugin instead of one MCP entry.
//!
//! Some hosts have grown a plugin system, and where one exists it is the better
//! channel by a wide margin. An MCP entry registers a server and nothing else; a
//! plugin carries its skills, its hooks, its agents and its commands as well, in
//! one artifact the host knows how to update and remove. For a server that ships
//! inside a plugin anyway, writing a separate MCP entry is not just redundant -
//! it registers the same server twice, and the model then sees every tool twice.
//!
//! # Why this is not a field on the client structs
//!
//! [`crate::json_client::JsonClient`] and [`crate::toml_client::TomlClient`]
//! describe a *config file*: where it lives, what dialect it speaks, which key
//! holds the servers. Whether the host also ships a plugin manager is a property
//! of the host *program*, not of its config file, and only two of the eighteen
//! have one. A table here keyed by client id says that without adding a field
//! that sixteen clients would have to spell `None`.
//!
//! # Ownership
//!
//! Nothing here writes a config file, so there is no install-id marker to plant
//! and none to look for. The host's own plugin manager records the installation
//! and is asked about it - `status` runs `plugin list` rather than guessing from
//! a file. Removing is likewise the host's job.

use std::process::Stdio;

use crate::agent_cli::agent_command;
use crate::error::{Result, SetupError};
use crate::types::Scope;

/// The plugin to install, and where the host should fetch it from.
#[derive(Debug, Clone)]
pub struct PluginSpec {
    /// Plugin name, as its manifest declares it.
    pub name: String,
    /// Marketplace id the host will file it under. For a single-plugin
    /// repository this is usually the same string as [`name`](Self::name).
    pub marketplace: String,
    /// What the host's `plugin marketplace add` is given: a Git URL (https or
    /// ssh), an `owner/repo` shorthand, or a local path.
    pub source: String,
}

/// How one host spells the three verbs. Everything else about the two known
/// plugin managers is identical, down to `plugin marketplace add <source>`.
#[derive(Debug, Clone, Copy)]
pub struct PluginCli {
    pub program: &'static str,
    /// `claude plugin **install**` but `codex plugin **add**`.
    pub install: &'static str,
    /// `claude plugin **uninstall**` but `codex plugin **remove**`.
    pub remove: &'static str,
}

/// Hosts with a plugin manager, by the client id used on `--client`.
///
/// Both read Claude Code plugin repositories, which is why one plugin can serve
/// them both without a second packaging step.
const CLIS: [(&str, PluginCli); 2] = [
    (
        "claude",
        PluginCli {
            program: "claude",
            install: "install",
            remove: "uninstall",
        },
    ),
    (
        "codex",
        PluginCli {
            program: "codex",
            install: "add",
            remove: "remove",
        },
    ),
];

/// The plugin manager for this client, if it has one.
pub fn cli_for(client_id: &str) -> Option<PluginCli> {
    CLIS.iter()
        .find(|(id, _)| *id == client_id)
        .map(|(_, cli)| *cli)
}

/// Whether the plugin channel applies at all.
///
/// Project scope is excluded deliberately: both plugin managers install for the
/// user, and pretending otherwise would report a project-scoped install that
/// does not exist. A project-scoped request falls through to the MCP entry,
/// which really is per project.
pub fn applies(client_id: &str, scope: &Scope, spec: Option<&PluginSpec>) -> Option<PluginCli> {
    if !matches!(scope, Scope::User) {
        return None;
    }
    spec?;
    cli_for(client_id)
}

/// `<plugin>@<marketplace>`, the selector both managers accept.
fn selector(spec: &PluginSpec) -> String {
    format!("{}@{}", spec.name, spec.marketplace)
}

fn failed(cli: &PluginCli, what: &str, detail: String) -> SetupError {
    SetupError::CodexConfigFailed {
        detail: format!("`{} plugin {what}` failed: {detail}", cli.program),
    }
}

/// Run one `<program> plugin ...` invocation and return its stderr on failure.
fn run(cli: &PluginCli, args: &[&str]) -> std::result::Result<(), String> {
    let mut command = agent_command(cli.program);
    command.arg("plugin");
    for arg in args {
        command.arg(arg);
    }
    // No stdin: a manager that decides to prompt must fail rather than hang a
    // non-interactive install forever.
    command.stdin(Stdio::null());

    match command.output() {
        Ok(out) if out.status.success() => Ok(()),
        Ok(out) => {
            let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
            Err(if stderr.is_empty() {
                format!("exited with {}", out.status)
            } else {
                stderr
            })
        }
        Err(error) => Err(format!("could not run `{}`: {error}", cli.program)),
    }
}

/// Register the marketplace, then install the plugin from it.
///
/// Adding a marketplace that is already registered is not treated as a failure:
/// both managers refuse the duplicate, and on a second `install` that refusal is
/// the expected answer, not a problem. Only the install itself is required to
/// succeed - if the marketplace really is missing, that is what it will say.
pub fn apply(cli: &PluginCli, spec: &PluginSpec) -> Result<String> {
    let marketplace = run(cli, &["marketplace", "add", &spec.source]);
    let selector = selector(spec);

    run(cli, &[cli.install, &selector]).map_err(|detail| {
        let detail = match &marketplace {
            Err(first) => format!("{detail}; adding the marketplace also failed: {first}"),
            Ok(()) => detail,
        };
        failed(cli, cli.install, detail)
    })?;

    Ok(format!("plugin {selector} via `{} plugin`", cli.program))
}

/// Uninstall the plugin. The marketplace is left registered: the user may have
/// other plugins from it, and removing it would take those with it.
pub fn remove(cli: &PluginCli, spec: &PluginSpec) -> Result<bool> {
    match run(cli, &[cli.remove, &spec.name]) {
        Ok(()) => Ok(true),
        // Not installed is the same end state the caller asked for, and both
        // managers report it as a failure. Distinguishing it from a real error
        // by parsing prose would break on the next wording change, so this
        // reports "nothing was removed" instead of inventing a certainty.
        Err(_) => Ok(false),
    }
}

/// Ask the host whether the plugin is installed.
///
/// `plugin list` prints the installed plugins; a `None` answer means the manager
/// itself could not be run, which is not the same as "not installed" and must
/// not be reported as one.
pub fn installed(cli: &PluginCli, spec: &PluginSpec) -> Option<bool> {
    let output = agent_command(cli.program)
        .arg("plugin")
        .arg("list")
        .stdin(Stdio::null())
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let listing = String::from_utf8_lossy(&output.stdout);
    Some(listing.contains(&selector(spec)) || listing.contains(&spec.name))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_hosts_with_a_plugin_manager_have_one() {
        assert!(cli_for("claude").is_some());
        assert!(cli_for("codex").is_some());
        assert!(cli_for("cursor").is_none());
        assert!(cli_for("zed").is_none());
    }

    #[test]
    fn the_two_managers_spell_the_verbs_differently() {
        assert_eq!(cli_for("claude").expect("claude").install, "install");
        assert_eq!(cli_for("codex").expect("codex").install, "add");
    }

    #[test]
    fn the_channel_is_user_scope_only() {
        let spec = PluginSpec {
            name: "p".into(),
            marketplace: "m".into(),
            source: "o/r".into(),
        };
        assert!(applies("codex", &Scope::User, Some(&spec)).is_some());
        assert!(applies("codex", &Scope::Project("/tmp".into()), Some(&spec)).is_none());
        // No plugin in the spec: the MCP entry remains the only channel.
        assert!(applies("codex", &Scope::User, None).is_none());
    }

    #[test]
    fn the_selector_is_what_both_managers_accept() {
        let spec = PluginSpec {
            name: "oh-my-harness".into(),
            marketplace: "oh-my-harness".into(),
            source: "ssoj13/oh-my-harness".into(),
        };
        assert_eq!(selector(&spec), "oh-my-harness@oh-my-harness");
    }
}
