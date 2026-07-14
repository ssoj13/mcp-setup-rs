//! Sidecar manifest under `~/.mcp-setup/manifests/`: records what we installed, so `uninstall`
//! stays precise months later even if the user's config has drifted.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::error::{Result, SetupError};
use crate::types::{InstallPlan, StdioMcpEntry};

pub const MANIFEST_SCHEMA: u32 = 2;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct InstallManifest {
    pub schema: u32,
    pub client: String,
    pub scope: String,
    pub settings_path: PathBuf,
    pub mcp_server_key: String,
    pub install_id: String,
    pub entry: StdioMcpEntry,
    /// Project root when `scope` starts with `project_`.
    #[serde(default)]
    pub project_root: Option<PathBuf>,
    /// Context file that received our managed Markdown block, if any.
    /// The alias keeps manifests written by pre-crate versions readable.
    #[serde(default, alias = "second_level_qwen_md")]
    pub hints_file: Option<PathBuf>,
    /// Marker token of that block (derived from key + install id).
    #[serde(default, alias = "second_level_marker_token")]
    pub hints_marker: Option<String>,
}

impl InstallManifest {
    pub fn manifest_path_for(
        home: &Path,
        client: &str,
        scope: &str,
        mcp_server_key: &str,
        install_id: &str,
    ) -> PathBuf {
        let safe: String = install_id
            .chars()
            .map(|c| {
                if c.is_alphanumeric() || c == '-' || c == '_' {
                    c
                } else {
                    '_'
                }
            })
            .collect();
        home.join(".mcp-setup")
            .join("manifests")
            .join(format!("{client}__{scope}__{mcp_server_key}__{safe}.json"))
    }

    /// A manifest that points somewhere else than the plan means the caller is about to delete
    /// the wrong thing — refuse rather than guess.
    pub fn ensure_matches(&self, settings_path: &Path, plan: &InstallPlan) -> Result<()> {
        if self.settings_path != settings_path {
            return Err(SetupError::ManifestConflict(format!(
                "manifest targets {:?}, but current settings path is {settings_path:?}",
                self.settings_path
            )));
        }
        if self.mcp_server_key != plan.mcp_server_key {
            return Err(SetupError::ManifestConflict(format!(
                "manifest key {:?} differs from plan {:?}",
                self.mcp_server_key, plan.mcp_server_key
            )));
        }
        if self.install_id != plan.install_id {
            return Err(SetupError::ManifestConflict(format!(
                "manifest install_id {:?} differs from plan {:?}",
                self.install_id, plan.install_id
            )));
        }
        Ok(())
    }

    pub fn load(path: &Path) -> Result<Option<Self>> {
        if !path.exists() {
            return Ok(None);
        }
        let raw =
            std::fs::read_to_string(path).map_err(|e| SetupError::io(path.to_path_buf(), e))?;
        let m: Self = serde_json::from_str(&raw).map_err(|e| SetupError::InvalidJson {
            path: path.to_path_buf(),
            source: e,
        })?;
        if m.schema != 1 && m.schema != MANIFEST_SCHEMA {
            return Err(SetupError::ManifestConflict(format!(
                "unsupported manifest schema {} (expected 1 or {MANIFEST_SCHEMA})",
                m.schema
            )));
        }
        Ok(Some(m))
    }

    pub fn save(&self, path: &Path) -> Result<()> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| SetupError::io(parent.to_path_buf(), e))?;
        }
        let raw = serde_json::to_string_pretty(self).map_err(|e| SetupError::InvalidJson {
            path: path.to_path_buf(),
            source: e,
        })?;
        std::fs::write(path, raw).map_err(|e| SetupError::io(path.to_path_buf(), e))?;
        Ok(())
    }

    pub fn remove_file(path: &Path) -> Result<()> {
        if path.exists() {
            std::fs::remove_file(path).map_err(|e| SetupError::io(path.to_path_buf(), e))?;
        }
        Ok(())
    }
}
