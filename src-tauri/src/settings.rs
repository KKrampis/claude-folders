// SPDX-License-Identifier: GPL-3.0-or-later

use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::error::Result;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    /// Where folders and notes live (can be inside an Obsidian vault).
    pub library_root: String,
    /// Path to the `claude` executable; empty = find it automatically.
    pub claude_path: String,
    /// default | acceptEdits | plan | bypassPermissions
    pub permission_mode: String,
    /// Model alias or id for new chats; empty = Claude Code's default.
    pub model: String,
    /// Extra tools allowed without asking, e.g. "Read Grep Glob WebSearch".
    pub allowed_tools: String,
    pub default_cwd: String,
    /// Add a "Steps" list (tool calls) to filed notes.
    pub include_steps: bool,
    /// Link notes filed together from the same conversation.
    pub link_filed: bool,
    pub obsidian: ObsidianSettings,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ObsidianSettings {
    /// copy | rest | mcp
    pub method: String,
    /// Vault folder on disk (for "copy" and for opening notes in Obsidian).
    pub vault_path: String,
    /// Folder inside the vault that receives transferred notes.
    pub subfolder: String,
    /// Local REST API plugin.
    pub rest_url: String,
    pub rest_key: String,
    /// MCP server launch command, e.g. `npx -y @mauricio.wolff/mcp-obsidian /path/to/vault`.
    pub mcp_command: String,
    /// Tool to call; empty = detect a note-writing tool automatically.
    pub mcp_tool: String,
}

impl Default for ObsidianSettings {
    fn default() -> Self {
        Self {
            method: "copy".into(),
            vault_path: String::new(),
            subfolder: "Claude".into(),
            rest_url: "https://127.0.0.1:27124".into(),
            rest_key: String::new(),
            mcp_command: String::new(),
            mcp_tool: String::new(),
        }
    }
}

impl Default for Settings {
    fn default() -> Self {
        let docs = crate::sessions::home_dir().map(|h| h.join("Documents").join("Claude Folders")).unwrap_or_else(|| PathBuf::from("Claude Folders"));
        Self {
            library_root: docs.to_string_lossy().to_string(),
            claude_path: String::new(),
            permission_mode: "default".into(),
            model: String::new(),
            allowed_tools: "Read Grep Glob WebSearch WebFetch".into(),
            default_cwd: crate::sessions::home_dir().map(|h| h.to_string_lossy().to_string()).unwrap_or_default(),
            include_steps: false,
            link_filed: true,
            obsidian: ObsidianSettings::default(),
        }
    }
}

pub fn load(path: &Path) -> Settings {
    fs::read_to_string(path).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}

pub fn save(path: &Path, s: &Settings) -> Result<()> {
    if let Some(d) = path.parent() {
        fs::create_dir_all(d)?;
    }
    let tmp = path.with_extension("json.tmp");
    fs::write(&tmp, serde_json::to_string_pretty(s)?)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&tmp, fs::Permissions::from_mode(0o600));
    }
    fs::rename(tmp, path)?;
    Ok(())
}
