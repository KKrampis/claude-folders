// SPDX-License-Identifier: GPL-3.0-or-later

//! Transfer notes to an Obsidian vault: plain file copy, the Local REST API plugin, or
//! any Obsidian MCP server (spoken to over stdio JSON-RPC).

use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::time::Duration;

use serde::Serialize;
use serde_json::{json, Value};

use crate::error::{Error, Result};
use crate::library::{copy_dir, Library};
use crate::settings::ObsidianSettings;

/// Expand selected library paths (notes and folders) to (relative path, absolute path) of every note.
pub fn collect_notes(lib: &Library, paths: &[String]) -> Result<Vec<(String, PathBuf)>> {
    let mut out = Vec::new();
    for p in paths {
        let abs = lib.abs(p)?;
        if abs.is_dir() {
            let mut v = Vec::new();
            collect_dir(&abs, &mut v);
            for f in v {
                let rel = f.strip_prefix(&lib.root).unwrap_or(&f).to_string_lossy().replace('\\', "/");
                out.push((rel, f));
            }
        } else if abs.is_file() {
            out.push((p.clone(), abs));
        }
    }
    Ok(out)
}

fn collect_dir(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(rd) = fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let p = e.path();
        if e.file_name().to_string_lossy().starts_with('.') {
            continue;
        }
        if p.is_dir() {
            collect_dir(&p, out);
        } else if p.extension().and_then(|x| x.to_str()) == Some("md") {
            out.push(p);
        }
    }
}

fn target_path(subfolder: &str, rel: &str) -> String {
    let sub = subfolder.trim().trim_matches('/');
    if sub.is_empty() {
        rel.to_string()
    } else {
        format!("{sub}/{rel}")
    }
}

/// Is the library already inside the vault? (Then there is nothing to transfer.)
pub fn library_in_vault(lib: &Library, vault: &str) -> bool {
    !vault.is_empty() && lib.root.starts_with(Path::new(vault))
}

// ------------------------------------------------------------------ copy

pub fn copy_to_vault(lib: &Library, paths: &[String], o: &ObsidianSettings) -> Result<usize> {
    let vault = PathBuf::from(o.vault_path.trim());
    if !vault.is_dir() {
        return Err(Error::msg("Set your Obsidian vault folder in Settings first."));
    }
    let dest_root = vault.join(o.subfolder.trim().trim_matches('/'));
    let mut n = 0;
    for p in paths {
        let abs = lib.abs(p)?;
        let to = dest_root.join(p);
        if abs.is_dir() {
            copy_dir(&abs, &to)?;
            let mut v = Vec::new();
            collect_dir(&abs, &mut v);
            n += v.len();
        } else {
            if let Some(d) = to.parent() {
                fs::create_dir_all(d)?;
            }
            fs::copy(&abs, &to)?;
            n += 1;
        }
    }
    Ok(n)
}

// ------------------------------------------------------- Local REST API

fn rest_client(url: &str) -> Result<reqwest::blocking::Client> {
    let local = url.contains("://127.0.0.1") || url.contains("://localhost") || url.contains("://[::1]");
    reqwest::blocking::Client::builder()
        // The plugin serves a self-signed certificate on localhost.
        .danger_accept_invalid_certs(local)
        .timeout(Duration::from_secs(20))
        .build()
        .map_err(|e| Error::msg(e.to_string()))
}

fn encode_path(p: &str) -> String {
    p.split('/').map(|s| urlencoding::encode(s).into_owned()).collect::<Vec<_>>().join("/")
}

pub fn rest_test(o: &ObsidianSettings) -> Result<String> {
    let base = o.rest_url.trim().trim_end_matches('/');
    let r = rest_client(base)?
        .get(format!("{base}/"))
        .bearer_auth(o.rest_key.trim())
        .send()
        .map_err(|e| Error::msg(format!("Could not reach Obsidian ({e}). Is the Local REST API plugin enabled?")))?;
    let v: Value = r.json().unwrap_or(Value::Null);
    if v.get("authenticated").and_then(Value::as_bool) == Some(true) {
        Ok(format!("Connected to Obsidian {}", v.pointer("/versions/obsidian").and_then(Value::as_str).unwrap_or("")))
    } else {
        Err(Error::msg("Obsidian answered, but the API key was not accepted."))
    }
}

pub fn rest_push(lib: &Library, paths: &[String], o: &ObsidianSettings) -> Result<usize> {
    let base = o.rest_url.trim().trim_end_matches('/');
    let client = rest_client(base)?;
    let notes = collect_notes(lib, paths)?;
    for (rel, abs) in &notes {
        let body = fs::read_to_string(abs)?;
        let url = format!("{base}/vault/{}", encode_path(&target_path(&o.subfolder, rel)));
        let r = client
            .put(url)
            .bearer_auth(o.rest_key.trim())
            .header("Content-Type", "text/markdown")
            .body(body)
            .send()
            .map_err(|e| Error::msg(format!("Could not reach Obsidian: {e}")))?;
        if !r.status().is_success() {
            return Err(Error::msg(format!("Obsidian refused {rel}: HTTP {}", r.status())));
        }
    }
    Ok(notes.len())
}

// ------------------------------------------------------------------ MCP

/// Split a command line into words, honouring single and double quotes.
pub fn split_command(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut quote: Option<char> = None;
    let mut has = false;
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        match (quote, c) {
            (Some(q), c) if c == q => quote = None,
            (None, '"' | '\'') => {
                quote = Some(c);
                has = true;
            }
            (None, '\\') => {
                if let Some(n) = chars.next() {
                    cur.push(n);
                    has = true;
                }
            }
            (None, c) if c.is_whitespace() => {
                if has {
                    out.push(std::mem::take(&mut cur));
                    has = false;
                }
            }
            (_, c) => {
                cur.push(c);
                has = true;
            }
        }
    }
    if has {
        out.push(cur);
    }
    out
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct McpTool {
    pub name: String,
    pub description: String,
    pub path_arg: Option<String>,
    pub content_arg: Option<String>,
}

const PATH_KEYS: [&str; 9] = ["path", "filepath", "file_path", "filePath", "notePath", "note_path", "filename", "file", "name"];
const CONTENT_KEYS: [&str; 6] = ["content", "text", "body", "contents", "markdown", "data"];

fn describe_tool(t: &Value) -> McpTool {
    let props = t.pointer("/inputSchema/properties").and_then(Value::as_object);
    let find = |keys: &[&str]| props.and_then(|p| keys.iter().find(|k| p.contains_key(**k)).map(|k| k.to_string()));
    McpTool {
        name: t.get("name").and_then(Value::as_str).unwrap_or("").to_string(),
        description: t.get("description").and_then(Value::as_str).unwrap_or("").chars().take(200).collect(),
        path_arg: find(&PATH_KEYS),
        content_arg: find(&CONTENT_KEYS),
    }
}

/// Pick the tool most likely to create/overwrite a note.
pub fn pick_write_tool<'a>(tools: &'a [McpTool], preferred: &str) -> Option<&'a McpTool> {
    if !preferred.trim().is_empty() {
        return tools.iter().find(|t| t.name == preferred.trim());
    }
    let score = |t: &McpTool| -> i32 {
        if t.path_arg.is_none() || t.content_arg.is_none() {
            return -1;
        }
        let n = t.name.to_lowercase();
        let mut s = 0;
        for (w, v) in [("write", 6), ("create", 5), ("put", 4), ("save", 4), ("update", 2), ("note", 2), ("file", 1)] {
            if n.contains(w) {
                s += v;
            }
        }
        for w in ["append", "patch", "insert", "delete", "move", "rename"] {
            if n.contains(w) {
                s -= 6;
            }
        }
        s
    };
    tools.iter().filter(|t| score(t) > 0).max_by_key(|t| score(t))
}

pub struct McpClient {
    child: Child,
    stdin: ChildStdin,
    rx: Receiver<Value>,
    next_id: u64,
}

impl McpClient {
    pub fn spawn(command: &str, path_env: &str) -> Result<Self> {
        let words = split_command(command);
        let (exe, args) = words.split_first().ok_or_else(|| Error::msg("Set the MCP server command in Settings."))?;
        let mut child = Command::new(exe)
            .args(args)
            .env("PATH", path_env)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| Error::msg(format!("Could not start the MCP server `{exe}`: {e}")))?;
        let stdin = child.stdin.take().ok_or_else(|| Error::msg("no stdin"))?;
        let stdout = child.stdout.take().ok_or_else(|| Error::msg("no stdout"))?;
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            for line in BufReader::new(stdout).lines() {
                let Ok(line) = line else { break };
                if let Ok(v) = serde_json::from_str::<Value>(&line) {
                    if tx.send(v).is_err() {
                        break;
                    }
                }
            }
        });
        let mut c = Self { child, stdin, rx, next_id: 1 };
        c.request(
            "initialize",
            json!({"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "claude-folders", "version": env!("CARGO_PKG_VERSION")}}),
            Duration::from_secs(60), // first run of `npx -y …` downloads the package
        )?;
        c.notify("notifications/initialized", json!({}))?;
        Ok(c)
    }

    fn send(&mut self, v: &Value) -> Result<()> {
        let mut line = serde_json::to_string(v)?;
        line.push('\n');
        self.stdin.write_all(line.as_bytes())?;
        self.stdin.flush()?;
        Ok(())
    }

    fn notify(&mut self, method: &str, params: Value) -> Result<()> {
        self.send(&json!({"jsonrpc": "2.0", "method": method, "params": params}))
    }

    pub fn request(&mut self, method: &str, params: Value, timeout: Duration) -> Result<Value> {
        let id = self.next_id;
        self.next_id += 1;
        self.send(&json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}))?;
        let deadline = std::time::Instant::now() + timeout;
        loop {
            let left = deadline.saturating_duration_since(std::time::Instant::now());
            let msg = self.rx.recv_timeout(left).map_err(|_| Error::msg(format!("The MCP server did not answer `{method}`.")))?;
            if msg.get("id").and_then(Value::as_u64) != Some(id) {
                continue; // notifications / logs
            }
            if let Some(e) = msg.get("error") {
                return Err(Error::msg(format!("MCP error: {}", e.get("message").and_then(Value::as_str).unwrap_or("unknown"))));
            }
            return Ok(msg.get("result").cloned().unwrap_or(Value::Null));
        }
    }

    pub fn tools(&mut self) -> Result<Vec<McpTool>> {
        let r = self.request("tools/list", json!({}), Duration::from_secs(20))?;
        Ok(r.get("tools").and_then(Value::as_array).map(|a| a.iter().map(describe_tool).collect()).unwrap_or_default())
    }

    pub fn call(&mut self, name: &str, args: Value) -> Result<()> {
        let r = self.request("tools/call", json!({"name": name, "arguments": args}), Duration::from_secs(30))?;
        if r.get("isError").and_then(Value::as_bool) == Some(true) {
            let text = r.pointer("/content/0/text").and_then(Value::as_str).unwrap_or("tool reported an error");
            return Err(Error::msg(format!("{name}: {text}")));
        }
        Ok(())
    }
}

impl Drop for McpClient {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

pub fn mcp_tools(o: &ObsidianSettings, path_env: &str) -> Result<Vec<McpTool>> {
    McpClient::spawn(&o.mcp_command, path_env)?.tools()
}

pub fn mcp_push(lib: &Library, paths: &[String], o: &ObsidianSettings, path_env: &str) -> Result<usize> {
    let mut c = McpClient::spawn(&o.mcp_command, path_env)?;
    let tools = c.tools()?;
    let tool = pick_write_tool(&tools, &o.mcp_tool)
        .ok_or_else(|| Error::msg("No note-writing tool found on that MCP server. Pick one in Settings."))?
        .clone();
    let (Some(pk), Some(ck)) = (tool.path_arg.clone(), tool.content_arg.clone()) else {
        return Err(Error::msg(format!("Tool `{}` has no path/content arguments.", tool.name)));
    };
    let notes = collect_notes(lib, paths)?;
    for (rel, abs) in &notes {
        let content = fs::read_to_string(abs)?;
        c.call(&tool.name, json!({ pk.clone(): target_path(&o.subfolder, rel), ck.clone(): content }))?;
    }
    Ok(notes.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_splitting() {
        assert_eq!(split_command(r#"npx -y pkg "/Users/me/My Vault""#), vec!["npx", "-y", "pkg", "/Users/me/My Vault"]);
        assert_eq!(split_command(r"uvx mcp-obsidian a\ b ''"), vec!["uvx", "mcp-obsidian", "a b", ""]);
    }

    #[test]
    fn picks_a_write_tool() {
        let t = |name: &str, props: Value| describe_tool(&json!({"name": name, "inputSchema": {"properties": props}}));
        let tools = vec![
            t("read_note", json!({"path": {}})),
            t("append_content", json!({"filepath": {}, "content": {}})),
            t("write_note", json!({"path": {}, "content": {}})),
            t("search", json!({"query": {}})),
        ];
        let w = pick_write_tool(&tools, "").unwrap();
        assert_eq!(w.name, "write_note");
        assert_eq!(w.path_arg.as_deref(), Some("path"));
        assert_eq!(pick_write_tool(&tools, "append_content").unwrap().name, "append_content");
        assert!(pick_write_tool(&tools[..1], "").is_none());
    }

    #[test]
    fn mcp_round_trip_with_fake_server() {
        // A tiny MCP server in Python that records write_note calls.
        if Command::new("python3").arg("--version").output().is_err() {
            return;
        }
        let dir = tempfile::tempdir().unwrap();
        let log = dir.path().join("calls.jsonl");
        let script = dir.path().join("server.py");
        fs::write(
            &script,
            format!(
                r#"
import sys, json
for line in sys.stdin:
    m = json.loads(line)
    if "id" not in m: continue
    if m["method"] == "initialize": r = {{"protocolVersion": "2025-06-18", "capabilities": {{"tools": {{}}}}, "serverInfo": {{"name": "fake"}}}}
    elif m["method"] == "tools/list": r = {{"tools": [{{"name": "write_note", "inputSchema": {{"properties": {{"path": {{}}, "content": {{}}}}}}}}]}}
    elif m["method"] == "tools/call":
        open({log:?}, "a").write(json.dumps(m["params"]) + "\n"); r = {{"content": [{{"type": "text", "text": "ok"}}]}}
    print(json.dumps({{"jsonrpc": "2.0", "id": m["id"], "result": r}}), flush=True)
"#,
                log = log.to_string_lossy()
            ),
        )
        .unwrap();
        let lib = Library::new(dir.path().join("lib")).unwrap();
        fs::create_dir_all(lib.root.join("A")).unwrap();
        fs::write(lib.root.join("A/n1.md"), "hello").unwrap();
        let o = ObsidianSettings { mcp_command: format!("python3 {}", script.to_string_lossy()), subfolder: "Claude".into(), ..Default::default() };
        let n = mcp_push(&lib, &["A".into()], &o, &std::env::var("PATH").unwrap()).unwrap();
        assert_eq!(n, 1);
        let call: Value = serde_json::from_str(fs::read_to_string(&log).unwrap().trim()).unwrap();
        assert_eq!(call["name"], "write_note");
        assert_eq!(call["arguments"]["path"], "Claude/A/n1.md");
        assert_eq!(call["arguments"]["content"], "hello");
    }
}
