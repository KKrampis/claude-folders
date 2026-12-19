// SPDX-License-Identifier: GPL-3.0-or-later

//! Runs the Claude Code CLI (`claude -p … --output-format stream-json`) and forwards its
//! events to the UI. Each prompt is one process; follow-ups use `--resume <session>`.

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use serde::Serialize;
use serde_json::Value;
use tauri::{AppHandle, Emitter};

use crate::error::{Error, Result};
use crate::settings::Settings;

/// PATH from the user's login shell. Apps launched from Finder get a minimal PATH that
/// usually lacks Homebrew, nvm or npm-global, where `claude` and `node` live.
pub fn login_path() -> String {
    static CACHE: OnceLock<String> = OnceLock::new();
    CACHE
        .get_or_init(|| {
            let current = std::env::var("PATH").unwrap_or_default();
            let mut parts: Vec<String> = Vec::new();
            #[cfg(unix)]
            {
                let shell = std::env::var("SHELL").unwrap_or_else(|_| "/bin/zsh".into());
                if let Ok(mut child) = Command::new(&shell)
                    .args(["-l", "-c", "printf '%s' \"$PATH\""])
                    .stdin(Stdio::null())
                    .stdout(Stdio::piped())
                    .stderr(Stdio::null())
                    .spawn()
                {
                    let (tx, rx) = std::sync::mpsc::channel();
                    let mut out = child.stdout.take();
                    std::thread::spawn(move || {
                        let mut s = String::new();
                        if let Some(o) = out.as_mut() {
                            let _ = o.read_to_string(&mut s);
                        }
                        let _ = tx.send(s);
                    });
                    if let Ok(s) = rx.recv_timeout(Duration::from_secs(5)) {
                        parts.extend(s.trim().split(':').map(str::to_string));
                    }
                    let _ = child.kill();
                    let _ = child.wait();
                }
            }
            parts.extend(current.split(if cfg!(windows) { ';' } else { ':' }).map(str::to_string));
            if let Some(h) = crate::sessions::home_dir() {
                for d in [".claude/local", ".local/bin", ".npm-global/bin", ".bun/bin", ".volta/bin", "bin"] {
                    parts.push(h.join(d).to_string_lossy().to_string());
                }
            }
            parts.extend(["/opt/homebrew/bin", "/usr/local/bin", "/usr/bin", "/bin"].map(String::from));
            let mut seen = std::collections::HashSet::new();
            parts.retain(|p| !p.is_empty() && seen.insert(p.clone()));
            parts.join(if cfg!(windows) { ";" } else { ":" })
        })
        .clone()
}

pub fn find_claude(custom: &str) -> Option<PathBuf> {
    if !custom.trim().is_empty() {
        let p = PathBuf::from(custom.trim());
        return p.is_file().then_some(p);
    }
    let exe = if cfg!(windows) { "claude.exe" } else { "claude" };
    login_path().split(if cfg!(windows) { ';' } else { ':' }).map(|d| Path::new(d).join(exe)).find(|p| p.is_file())
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ClaudeStatus {
    pub path: Option<String>,
    pub version: Option<String>,
}

pub fn status(custom: &str) -> ClaudeStatus {
    let Some(p) = find_claude(custom) else { return ClaudeStatus { path: None, version: None } };
    let version = Command::new(&p)
        .arg("--version")
        .env("PATH", login_path())
        .stdin(Stdio::null())
        .output()
        .ok()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .filter(|s| !s.is_empty());
    ClaudeStatus { path: Some(p.to_string_lossy().to_string()), version }
}

/// Build the CLI arguments for one prompt.
pub fn build_args(settings: &Settings, resume: Option<&str>) -> Vec<String> {
    let mut a: Vec<String> = ["-p", "--output-format", "stream-json", "--verbose", "--include-partial-messages"].map(String::from).to_vec();
    if let Some(id) = resume.filter(|s| !s.is_empty()) {
        a.push("--resume".into());
        a.push(id.into());
    }
    let mode = settings.permission_mode.trim();
    if !mode.is_empty() && mode != "default" {
        a.push("--permission-mode".into());
        a.push(mode.into());
    }
    if !settings.model.trim().is_empty() {
        a.push("--model".into());
        a.push(settings.model.trim().into());
    }
    let tools: Vec<&str> = settings.allowed_tools.split([' ', ',']).filter(|t| !t.is_empty()).collect();
    if !tools.is_empty() {
        a.push("--allowedTools".into());
        a.extend(tools.iter().map(|t| t.to_string()));
    }
    a
}

#[derive(Default)]
pub struct Runs {
    children: Mutex<HashMap<String, Arc<Mutex<Child>>>>,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct EventPayload {
    run_id: String,
    event: Value,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct DonePayload {
    run_id: String,
    code: Option<i32>,
    stderr: String,
}

impl Runs {
    pub fn start(&self, app: AppHandle, run_id: String, prompt: String, cwd: String, resume: Option<String>, settings: &Settings) -> Result<()> {
        let exe = find_claude(&settings.claude_path)
            .ok_or_else(|| Error::msg("Claude Code (the `claude` command) was not found. Install it, or set its path in Settings."))?;
        let dir = PathBuf::from(&cwd);
        if !dir.is_dir() {
            return Err(Error::msg(format!("Working folder does not exist: {cwd}")));
        }
        let mut child = Command::new(exe)
            .args(build_args(settings, resume.as_deref()))
            .current_dir(&dir)
            .env("PATH", login_path())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| Error::msg(format!("Could not start Claude Code: {e}")))?;

        // The prompt goes in on stdin (no argument-length limits, no shell quoting).
        if let Some(mut stdin) = child.stdin.take() {
            stdin.write_all(prompt.as_bytes())?;
        }
        let stdout = child.stdout.take().ok_or_else(|| Error::msg("no stdout"))?;
        let stderr = child.stderr.take();
        let child = Arc::new(Mutex::new(child));
        self.children.lock().unwrap().insert(run_id.clone(), child.clone());

        let err_buf = Arc::new(Mutex::new(String::new()));
        if let Some(mut se) = stderr {
            let buf = err_buf.clone();
            std::thread::spawn(move || {
                let mut s = String::new();
                let _ = se.read_to_string(&mut s);
                *buf.lock().unwrap() = s;
            });
        }

        std::thread::spawn(move || {
            for line in BufReader::new(stdout).lines() {
                let Ok(line) = line else { break };
                if line.trim().is_empty() {
                    continue;
                }
                if let Ok(event) = serde_json::from_str::<Value>(&line) {
                    let _ = app.emit("claude-event", EventPayload { run_id: run_id.clone(), event });
                }
            }
            let code = child.lock().unwrap().wait().ok().and_then(|s| s.code());
            std::thread::sleep(Duration::from_millis(50));
            let stderr = err_buf.lock().unwrap().chars().rev().take(4000).collect::<String>().chars().rev().collect();
            let _ = app.emit("claude-done", DonePayload { run_id, code, stderr });
        });
        Ok(())
    }

    pub fn cancel(&self, run_id: &str) {
        if let Some(c) = self.children.lock().unwrap().remove(run_id) {
            let _ = c.lock().unwrap().kill();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn args() {
        let mut s = Settings::default();
        s.permission_mode = "acceptEdits".into();
        s.model = "opus".into();
        s.allowed_tools = "Read, Grep".into();
        let a = build_args(&s, Some("abc"));
        assert_eq!(&a[..5], &["-p", "--output-format", "stream-json", "--verbose", "--include-partial-messages"]);
        let joined = a.join(" ");
        assert!(joined.contains("--resume abc"));
        assert!(joined.contains("--permission-mode acceptEdits"));
        assert!(joined.contains("--model opus"));
        assert!(joined.ends_with("--allowedTools Read Grep"));
        s.permission_mode = "default".into();
        s.allowed_tools.clear();
        assert!(!build_args(&s, None).join(" ").contains("permission"));
    }
}
