// SPDX-License-Identifier: GPL-3.0-or-later

//! Reads Claude Code's saved conversations (`~/.claude/projects/<project>/<session>.jsonl`)
//! and groups them into turns: one user prompt plus everything Claude produced in reply.

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::error::{Error, Result};

/// Claude Code's config dir (honours `CLAUDE_CONFIG_DIR`).
pub fn claude_dir() -> Option<PathBuf> {
    if let Ok(d) = std::env::var("CLAUDE_CONFIG_DIR") {
        if !d.is_empty() {
            return Some(PathBuf::from(d));
        }
    }
    home_dir().map(|h| h.join(".claude"))
}

pub fn home_dir() -> Option<PathBuf> {
    std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")).map(PathBuf::from)
}

pub fn projects_dir() -> Option<PathBuf> {
    claude_dir().map(|d| d.join("projects"))
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Step {
    pub tool: String,
    pub summary: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Turn {
    /// uuid of the prompt entry (stable across reloads).
    pub id: String,
    pub index: usize,
    pub prompt: String,
    /// Claude's whole reply: all text blocks of the turn, in order.
    pub output: String,
    pub steps: Vec<Step>,
    pub timestamp: String,
    pub model: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Session {
    pub id: String,
    pub title: String,
    pub cwd: String,
    pub project: String,
    pub turns: Vec<Turn>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionInfo {
    pub id: String,
    pub title: String,
    pub cwd: String,
    pub project: String,
    pub turns: usize,
    pub updated: u64,
    pub started: String,
}

fn str_of<'a>(v: &'a Value, key: &str) -> &'a str {
    v.get(key).and_then(Value::as_str).unwrap_or("")
}

/// The human-typed text of a user entry, or None for tool results / meta entries.
pub fn prompt_text(content: &Value) -> Option<String> {
    let text = match content {
        Value::String(s) => s.clone(),
        Value::Array(blocks) => {
            if blocks.iter().any(|b| str_of(b, "type") == "tool_result") {
                return None;
            }
            blocks.iter().filter(|b| str_of(b, "type") == "text").map(|b| str_of(b, "text")).collect::<Vec<_>>().join("\n")
        }
        _ => return None,
    };
    clean_prompt(&text)
}

fn between<'a>(s: &'a str, open: &str, close: &str) -> Option<&'a str> {
    let a = s.find(open)? + open.len();
    let b = s[a..].find(close)? + a;
    Some(s[a..b].trim())
}

/// Hide Claude Code's internal wrappers; turn `/command` invocations into readable text.
fn clean_prompt(text: &str) -> Option<String> {
    let t = text.trim();
    if t.is_empty()
        || t.starts_with("<local-command-stdout>")
        || t.starts_with("<local-command-stderr>")
        || t.starts_with("<local-command-caveat>")
        || t.starts_with("Caveat: The messages below")
        || t.starts_with("[Request interrupted")
    {
        return None;
    }
    if let Some(name) = between(t, "<command-name>", "</command-name>") {
        let args = between(t, "<command-args>", "</command-args>").unwrap_or("");
        let cmd = if name.starts_with('/') { name.to_string() } else { format!("/{name}") };
        return Some(if args.is_empty() { cmd } else { format!("{cmd} {args}") });
    }
    // Drop system reminders the harness appends to prompts.
    let mut out = t.to_string();
    while let (Some(a), Some(b)) = (out.find("<system-reminder>"), out.find("</system-reminder>")) {
        if b < a {
            break;
        }
        out.replace_range(a..b + "</system-reminder>".len(), "");
    }
    let out = out.trim().to_string();
    (!out.is_empty()).then_some(out)
}

fn truncate(s: &str, n: usize) -> String {
    let one_line = s.split_whitespace().collect::<Vec<_>>().join(" ");
    if one_line.chars().count() <= n {
        one_line
    } else {
        format!("{}…", one_line.chars().take(n).collect::<String>())
    }
}

/// One-line description of a tool call: the command, file or query it used.
pub fn step_summary(name: &str, input: &Value) -> String {
    for key in ["command", "file_path", "path", "pattern", "url", "query", "description", "prompt", "notebook_path"] {
        if let Some(s) = input.get(key).and_then(Value::as_str) {
            return truncate(s, 140);
        }
    }
    let _ = name;
    truncate(&input.to_string(), 100)
}

/// Accumulates entries into turns.
#[derive(Default)]
pub struct TurnBuilder {
    pub turns: Vec<Turn>,
    seen: HashSet<String>,
}

impl TurnBuilder {
    pub fn push(&mut self, entry: &Value) {
        let kind = str_of(entry, "type");
        if kind != "user" && kind != "assistant" {
            return;
        }
        if entry.get("isSidechain").and_then(Value::as_bool).unwrap_or(false) || entry.get("isMeta").and_then(Value::as_bool).unwrap_or(false) {
            return;
        }
        let uuid = str_of(entry, "uuid").to_string();
        if !uuid.is_empty() && !self.seen.insert(uuid.clone()) {
            return;
        }
        let Some(msg) = entry.get("message") else { return };
        let content = msg.get("content").unwrap_or(&Value::Null);

        if kind == "user" {
            if let Some(prompt) = prompt_text(content) {
                let index = self.turns.len();
                self.turns.push(Turn {
                    id: if uuid.is_empty() { format!("turn-{index}") } else { uuid },
                    index,
                    prompt,
                    output: String::new(),
                    steps: Vec::new(),
                    timestamp: str_of(entry, "timestamp").to_string(),
                    model: String::new(),
                });
            }
            return;
        }

        // assistant
        if entry.get("isApiErrorMessage").and_then(Value::as_bool).unwrap_or(false) && self.turns.is_empty() {
            return;
        }
        let Some(turn) = self.turns.last_mut() else { return };
        let model = str_of(msg, "model");
        if !model.is_empty() && !model.starts_with('<') {
            turn.model = model.to_string();
        }
        let blocks: Vec<&Value> = match content {
            Value::Array(a) => a.iter().collect(),
            Value::String(_) => vec![content],
            _ => vec![],
        };
        for b in blocks {
            if let Value::String(s) = b {
                append_text(&mut turn.output, s);
                continue;
            }
            match str_of(b, "type") {
                "text" => append_text(&mut turn.output, str_of(b, "text")),
                "tool_use" | "server_tool_use" => {
                    let name = str_of(b, "name").to_string();
                    let summary = step_summary(&name, b.get("input").unwrap_or(&Value::Null));
                    turn.steps.push(Step { tool: name, summary });
                }
                _ => {}
            }
        }
    }
}

fn append_text(out: &mut String, text: &str) {
    let t = text.trim();
    if t.is_empty() {
        return;
    }
    if !out.is_empty() {
        out.push_str("\n\n");
    }
    out.push_str(t);
}

struct Parsed {
    turns: Vec<Turn>,
    cwd: String,
    title: String,
}

fn parse_file(path: &Path) -> Result<Parsed> {
    let data = fs::read_to_string(path)?;
    let mut b = TurnBuilder::default();
    let mut cwd = String::new();
    let mut title = String::new();
    let mut summary = String::new();
    for line in data.lines() {
        let Ok(v) = serde_json::from_str::<Value>(line) else { continue };
        if cwd.is_empty() {
            cwd = str_of(&v, "cwd").to_string();
        }
        match str_of(&v, "type") {
            "summary" => summary = str_of(&v, "summary").to_string(),
            t if t.contains("title") => {
                for k in ["customTitle", "title", "aiTitle", "value"] {
                    if let Some(s) = v.get(k).and_then(Value::as_str) {
                        if !s.trim().is_empty() {
                            title = s.trim().to_string();
                            break;
                        }
                    }
                }
            }
            _ => b.push(&v),
        }
    }
    if title.is_empty() {
        title = summary;
    }
    if title.is_empty() {
        title = b.turns.first().map(|t| truncate(&t.prompt, 80)).unwrap_or_default();
    }
    Ok(Parsed { turns: b.turns, cwd, title })
}

fn project_label(dir_name: &str, cwd: &str) -> String {
    if !cwd.is_empty() {
        return cwd.to_string();
    }
    dir_name.replace('-', "/")
}

fn mtime(p: &Path) -> u64 {
    fs::metadata(p).and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map(|d| d.as_secs()).unwrap_or(0)
}

/// All saved sessions, newest first. Sessions without any prompt are skipped.
pub fn list_sessions(limit: usize) -> Result<Vec<SessionInfo>> {
    let Some(root) = projects_dir() else { return Ok(vec![]) };
    let Ok(projects) = fs::read_dir(&root) else { return Ok(vec![]) };
    let mut files: Vec<(u64, PathBuf, String)> = Vec::new();
    for p in projects.flatten() {
        let dir = p.path();
        if !dir.is_dir() {
            continue;
        }
        let dir_name = p.file_name().to_string_lossy().to_string();
        let Ok(entries) = fs::read_dir(&dir) else { continue };
        for e in entries.flatten() {
            let f = e.path();
            if f.extension().and_then(|x| x.to_str()) == Some("jsonl") {
                files.push((mtime(&f), f, dir_name.clone()));
            }
        }
    }
    files.sort_by(|a, b| b.0.cmp(&a.0));
    let mut out = Vec::new();
    for (updated, f, dir_name) in files {
        if out.len() >= limit {
            break;
        }
        let Ok(p) = parse_file(&f) else { continue };
        if p.turns.is_empty() {
            continue;
        }
        out.push(SessionInfo {
            id: f.file_stem().unwrap_or_default().to_string_lossy().to_string(),
            title: p.title,
            project: project_label(&dir_name, &p.cwd),
            cwd: p.cwd,
            turns: p.turns.len(),
            updated,
            started: p.turns.first().map(|t| t.timestamp.clone()).unwrap_or_default(),
        });
    }
    Ok(out)
}

fn valid_id(id: &str) -> bool {
    !id.is_empty() && id.len() < 100 && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

pub fn find_session_file(id: &str) -> Result<PathBuf> {
    if !valid_id(id) {
        return Err(Error::msg("Invalid session id"));
    }
    let root = projects_dir().ok_or_else(|| Error::msg("Claude Code folder not found"))?;
    for p in fs::read_dir(&root)?.flatten() {
        let f = p.path().join(format!("{id}.jsonl"));
        if f.is_file() {
            return Ok(f);
        }
    }
    Err(Error::msg("Session not found — it may not have been saved yet."))
}

pub fn load_session(id: &str) -> Result<Session> {
    let f = find_session_file(id)?;
    let dir_name = f.parent().and_then(|p| p.file_name()).map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    let p = parse_file(&f)?;
    Ok(Session { id: id.to_string(), title: p.title, project: project_label(&dir_name, &p.cwd), cwd: p.cwd, turns: p.turns })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn groups_entries_into_turns() {
        let entries = vec![
            json!({"type":"user","uuid":"u1","timestamp":"t1","message":{"role":"user","content":"Explain X"}}),
            json!({"type":"assistant","uuid":"a1","message":{"model":"claude-opus","content":[{"type":"thinking","thinking":"hmm"},{"type":"text","text":"Let me look."}]}}),
            json!({"type":"assistant","uuid":"a2","message":{"content":[{"type":"tool_use","name":"Bash","input":{"command":"ls -la"}}]}}),
            json!({"type":"user","uuid":"r1","message":{"content":[{"type":"tool_result","tool_use_id":"x","content":"files"}]}}),
            json!({"type":"assistant","uuid":"a3","message":{"content":[{"type":"text","text":"X is a thing."}]}}),
            json!({"type":"assistant","uuid":"a3","message":{"content":[{"type":"text","text":"X is a thing."}]}}),
            json!({"type":"user","uuid":"m1","isMeta":true,"message":{"content":"meta"}}),
            json!({"type":"user","uuid":"c1","message":{"content":"<command-name>/review</command-name><command-args>pr 3</command-args>"}}),
            json!({"type":"user","uuid":"c2","message":{"content":"<local-command-stdout>ok</local-command-stdout>"}}),
            json!({"type":"assistant","uuid":"s1","isSidechain":true,"message":{"content":[{"type":"text","text":"subagent"}]}}),
            json!({"type":"assistant","uuid":"a4","message":{"content":[{"type":"text","text":"Reviewed."}]}}),
        ];
        let mut b = TurnBuilder::default();
        entries.iter().for_each(|e| b.push(e));
        assert_eq!(b.turns.len(), 2);
        let t = &b.turns[0];
        assert_eq!(t.prompt, "Explain X");
        assert_eq!(t.output, "Let me look.\n\nX is a thing.");
        assert_eq!(t.steps.len(), 1);
        assert_eq!(t.steps[0].summary, "ls -la");
        assert_eq!(t.model, "claude-opus");
        assert_eq!(b.turns[1].prompt, "/review pr 3");
        assert_eq!(b.turns[1].output, "Reviewed.");
    }

    #[test]
    fn strips_system_reminders() {
        assert_eq!(clean_prompt("hello <system-reminder>secret</system-reminder> world").as_deref(), Some("hello  world"));
        assert_eq!(clean_prompt("<system-reminder>only</system-reminder>"), None);
    }

    #[test]
    fn parses_a_session_file() {
        let dir = tempfile::tempdir().unwrap();
        let f = dir.path().join("abc.jsonl");
        fs::write(
            &f,
            [
                r#"{"type":"queue-operation"}"#,
                r#"{"type":"user","uuid":"u1","cwd":"/work/app","timestamp":"2026-01-01T00:00:00Z","message":{"content":"Write a haiku about rust"}}"#,
                r#"{"type":"assistant","uuid":"a1","message":{"content":[{"type":"text","text":"Ferris crabs..."}]}}"#,
                "not json",
                r#"{"type":"ai-title","title":"Rust haiku"}"#,
            ]
            .join("\n"),
        )
        .unwrap();
        let p = parse_file(&f).unwrap();
        assert_eq!(p.cwd, "/work/app");
        assert_eq!(p.title, "Rust haiku");
        assert_eq!(p.turns.len(), 1);
        assert_eq!(p.turns[0].output, "Ferris crabs...");
    }
}
