// SPDX-License-Identifier: GPL-3.0-or-later

//! The library: real folders on disk with one Markdown note per filed turn.
//! Notes link to each other with Obsidian `[[wikilinks]]`; file names (stems) are kept
//! unique across the library so a bare `[[name]]` always resolves.

use std::collections::HashSet;
use std::fs;
use std::path::{Component, Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};
use crate::sessions::Turn;

pub const RELATED_HEADING: &str = "## Related";

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NoteInfo {
    pub name: String,
    pub path: String,
    pub title: String,
    pub created: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FolderNode {
    pub name: String,
    pub path: String,
    pub folders: Vec<FolderNode>,
    pub notes: Vec<NoteInfo>,
    /// Notes in this folder and all subfolders.
    pub total: usize,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Note {
    pub path: String,
    pub name: String,
    pub title: String,
    pub content: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TurnToFile {
    pub session_id: String,
    pub session_title: String,
    pub project: String,
    pub turn: Turn,
}

pub struct Library {
    pub root: PathBuf,
}

/// Characters Obsidian does not allow in note names (plus path separators).
pub fn safe_name(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars() {
        if "*\"\\/<>:|?#^[]".contains(c) || c.is_control() {
            out.push(' ');
        } else {
            out.push(c);
        }
    }
    let collapsed = out.split_whitespace().collect::<Vec<_>>().join(" ");
    let trimmed = collapsed.trim_matches(|c: char| c == '.' || c == ' ').to_string();
    let short: String = trimmed.chars().take(80).collect();
    let short = short.trim_end().to_string();
    if short.is_empty() {
        "Untitled".into()
    } else {
        short
    }
}

/// A note title from a prompt: its first meaningful line.
pub fn title_from_prompt(prompt: &str) -> String {
    let line = prompt.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or("Untitled");
    let words: Vec<&str> = line.split_whitespace().collect();
    let mut t = String::new();
    for w in words {
        if t.chars().count() + w.chars().count() > 70 {
            break;
        }
        if !t.is_empty() {
            t.push(' ');
        }
        t.push_str(w);
    }
    if t.is_empty() {
        line.chars().take(70).collect()
    } else {
        t
    }
}

fn yaml_str(s: &str) -> String {
    serde_json::to_string(s).unwrap_or_else(|_| "\"\"".into())
}

/// Read `title:` from YAML front matter, if present.
pub fn front_matter_field(content: &str, key: &str) -> Option<String> {
    let rest = content.strip_prefix("---\n").or_else(|| content.strip_prefix("---\r\n"))?;
    let end = rest.find("\n---")?;
    for line in rest[..end].lines() {
        if let Some(v) = line.strip_prefix(&format!("{key}:")) {
            let v = v.trim();
            if v.starts_with('"') {
                if let Ok(s) = serde_json::from_str::<String>(v) {
                    return Some(s);
                }
            }
            return Some(v.trim_matches('\'').to_string());
        }
    }
    None
}

fn set_front_matter_title(content: &str, title: &str) -> String {
    if front_matter_field(content, "title").is_some() {
        let mut out = String::new();
        let mut done = false;
        for line in content.split_inclusive('\n') {
            if !done && line.starts_with("title:") {
                out.push_str(&format!("title: {}\n", yaml_str(title)));
                done = true;
            } else {
                out.push_str(line);
            }
        }
        out
    } else {
        content.to_string()
    }
}

/// Render a filed turn as Markdown with front matter.
pub fn render_turn(t: &TurnToFile, title: &str, include_steps: bool, created: &str) -> String {
    let mut s = String::new();
    s.push_str("---\n");
    s.push_str(&format!("title: {}\n", yaml_str(title)));
    s.push_str(&format!("created: {}\n", yaml_str(created)));
    if !t.turn.timestamp.is_empty() {
        s.push_str(&format!("turn_time: {}\n", yaml_str(&t.turn.timestamp)));
    }
    s.push_str("source: claude-code\n");
    s.push_str(&format!("session: {}\n", yaml_str(&t.session_id)));
    if !t.session_title.is_empty() {
        s.push_str(&format!("session_title: {}\n", yaml_str(&t.session_title)));
    }
    if !t.project.is_empty() {
        s.push_str(&format!("project: {}\n", yaml_str(&t.project)));
    }
    if !t.turn.model.is_empty() {
        s.push_str(&format!("model: {}\n", yaml_str(&t.turn.model)));
    }
    s.push_str("tags: [claude-code]\n---\n\n");
    s.push_str("> [!question] Prompt\n");
    for line in t.turn.prompt.lines() {
        s.push_str("> ");
        s.push_str(line);
        s.push('\n');
    }
    s.push('\n');
    s.push_str(if t.turn.output.trim().is_empty() { "_(no text output)_" } else { t.turn.output.trim() });
    s.push('\n');
    if include_steps && !t.turn.steps.is_empty() {
        s.push_str("\n## Steps\n\n");
        for st in &t.turn.steps {
            s.push_str(&format!("- **{}** — `{}`\n", st.tool, st.summary.replace('`', "'")));
        }
    }
    s
}

/// Parse the wikilink targets listed under `## Related`.
pub fn related_links(content: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut inside = false;
    for line in content.lines() {
        let t = line.trim();
        if t.starts_with("## ") || t.starts_with("# ") {
            inside = t == RELATED_HEADING;
            continue;
        }
        if inside {
            if let Some(target) = t.strip_prefix("- [[").and_then(|r| r.split(['|', ']', '#']).next()) {
                out.push(target.to_string());
            }
        }
    }
    out
}

/// Make sure the note's `## Related` section lists every name in `links` (idempotent).
pub fn add_related(content: &str, links: &[String]) -> String {
    let existing: HashSet<String> = related_links(content).into_iter().collect();
    let missing: Vec<&String> = links.iter().filter(|l| !existing.contains(*l)).collect();
    if missing.is_empty() {
        return content.to_string();
    }
    let new_lines: String = missing.iter().map(|l| format!("- [[{l}]]\n")).collect();
    let lines: Vec<&str> = content.split_inclusive('\n').collect();
    if let Some(h) = lines.iter().position(|l| l.trim() == RELATED_HEADING) {
        // Insert after the last list line of the section.
        let mut end = h + 1;
        let mut last_item = h;
        while end < lines.len() && !lines[end].trim_start().starts_with("#") {
            if lines[end].trim_start().starts_with("- ") {
                last_item = end;
            }
            end += 1;
        }
        let at = if last_item == h { (h + 1).min(lines.len()) } else { last_item + 1 };
        let mut out: String = lines[..at].concat();
        if !out.ends_with('\n') {
            out.push('\n');
        }
        if last_item == h {
            out.push('\n');
        }
        out.push_str(&new_lines);
        out.push_str(&lines[at..].concat());
        out
    } else {
        let mut out = content.trim_end().to_string();
        out.push_str(&format!("\n\n{RELATED_HEADING}\n\n{new_lines}"));
        out
    }
}

/// Rewrite `[[old]]`, `[[old|alias]]` and `[[old#heading]]` to point at `new`.
pub fn rename_links(content: &str, old: &str, new: &str) -> String {
    let mut out = content.to_string();
    for suffix in ["]]", "|", "#"] {
        out = out.replace(&format!("[[{old}{suffix}"), &format!("[[{new}{suffix}"));
    }
    out
}

fn now_local_iso() -> String {
    // Seconds precision, UTC (Obsidian reads ISO dates fine).
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
    let days = secs.div_euclid(86_400);
    let rem = secs.rem_euclid(86_400);
    let (y, m, d) = civil_from_days(days);
    format!("{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z", rem / 3600, rem % 3600 / 60, rem % 60)
}

fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

impl Library {
    pub fn new(root: PathBuf) -> Result<Self> {
        fs::create_dir_all(&root)?;
        Ok(Self { root })
    }

    /// Resolve a library-relative path, refusing anything that escapes the root.
    pub fn abs(&self, rel: &str) -> Result<PathBuf> {
        let p = Path::new(rel);
        if p.components().any(|c| !matches!(c, Component::Normal(_))) && !rel.is_empty() {
            return Err(Error::msg("Invalid path"));
        }
        Ok(self.root.join(p))
    }

    fn rel(&self, abs: &Path) -> String {
        abs.strip_prefix(&self.root).unwrap_or(abs).to_string_lossy().replace('\\', "/")
    }

    fn walk_notes(&self, dir: &Path, out: &mut Vec<PathBuf>) {
        let Ok(rd) = fs::read_dir(dir) else { return };
        for e in rd.flatten() {
            let p = e.path();
            let name = e.file_name().to_string_lossy().to_string();
            if name.starts_with('.') {
                continue;
            }
            if p.is_dir() {
                self.walk_notes(&p, out);
            } else if p.extension().and_then(|x| x.to_str()) == Some("md") {
                out.push(p);
            }
        }
    }

    pub fn all_notes(&self) -> Vec<PathBuf> {
        let mut v = Vec::new();
        self.walk_notes(&self.root, &mut v);
        v
    }

    fn stems(&self) -> HashSet<String> {
        self.all_notes().iter().filter_map(|p| p.file_stem().map(|s| s.to_string_lossy().to_lowercase())).collect()
    }

    fn unique_stem(&self, base: &str, taken: &mut HashSet<String>) -> String {
        let mut name = base.to_string();
        let mut i = 2;
        while taken.contains(&name.to_lowercase()) {
            name = format!("{base} {i}");
            i += 1;
        }
        taken.insert(name.to_lowercase());
        name
    }

    fn note_info(&self, p: &Path) -> NoteInfo {
        let head = read_head(p, 1024);
        let name = p.file_stem().unwrap_or_default().to_string_lossy().to_string();
        NoteInfo {
            title: front_matter_field(&head, "title").unwrap_or_else(|| name.clone()),
            created: front_matter_field(&head, "created").unwrap_or_default(),
            path: self.rel(p),
            name,
        }
    }

    fn node(&self, dir: &Path) -> FolderNode {
        let mut folders = Vec::new();
        let mut notes = Vec::new();
        if let Ok(rd) = fs::read_dir(dir) {
            for e in rd.flatten() {
                let p = e.path();
                let name = e.file_name().to_string_lossy().to_string();
                if name.starts_with('.') {
                    continue;
                }
                if p.is_dir() {
                    folders.push(self.node(&p));
                } else if p.extension().and_then(|x| x.to_str()) == Some("md") {
                    notes.push(self.note_info(&p));
                }
            }
        }
        folders.sort_by_key(|f| f.name.to_lowercase());
        notes.sort_by(|a, b| b.created.cmp(&a.created).then(a.name.cmp(&b.name)));
        let total = notes.len() + folders.iter().map(|f| f.total).sum::<usize>();
        FolderNode {
            name: if dir == self.root { String::new() } else { dir.file_name().unwrap_or_default().to_string_lossy().to_string() },
            path: self.rel(dir),
            folders,
            notes,
            total,
        }
    }

    pub fn tree(&self) -> FolderNode {
        self.node(&self.root)
    }

    pub fn create_folder(&self, parent: &str, name: &str) -> Result<String> {
        let parent_abs = self.abs(parent)?;
        let base = safe_name(name);
        let mut p = parent_abs.join(&base);
        let mut i = 2;
        while p.exists() {
            p = parent_abs.join(format!("{base} {i}"));
            i += 1;
        }
        fs::create_dir_all(&p)?;
        Ok(self.rel(&p))
    }

    pub fn rename_folder(&self, path: &str, new_name: &str) -> Result<String> {
        if path.is_empty() {
            return Err(Error::msg("The library root cannot be renamed here."));
        }
        let from = self.abs(path)?;
        let to = from.with_file_name(safe_name(new_name));
        if to == from {
            return Ok(path.to_string());
        }
        if to.exists() {
            return Err(Error::msg("A folder with that name already exists."));
        }
        fs::rename(&from, &to)?;
        Ok(self.rel(&to))
    }

    /// Move a note or folder into `dest_folder`.
    pub fn move_item(&self, path: &str, dest_folder: &str) -> Result<String> {
        let from = self.abs(path)?;
        let dest = self.abs(dest_folder)?;
        if dest.starts_with(&from) {
            return Err(Error::msg("A folder cannot be moved into itself."));
        }
        let to = dest.join(from.file_name().ok_or_else(|| Error::msg("Invalid path"))?);
        if to == from {
            return Ok(path.to_string());
        }
        if to.exists() {
            return Err(Error::msg("Something with that name is already there."));
        }
        fs::rename(&from, &to)?;
        Ok(self.rel(&to))
    }

    /// Move to the system Trash (macOS) or the library's hidden `.trash` folder.
    pub fn delete(&self, path: &str) -> Result<()> {
        if path.is_empty() {
            return Err(Error::msg("The library root cannot be deleted."));
        }
        let from = self.abs(path)?;
        let name = from.file_name().ok_or_else(|| Error::msg("Invalid path"))?.to_string_lossy().to_string();
        let trash = if cfg!(target_os = "macos") {
            crate::sessions::home_dir().map(|h| h.join(".Trash")).filter(|t| t.is_dir()).unwrap_or_else(|| self.root.join(".trash"))
        } else {
            self.root.join(".trash")
        };
        fs::create_dir_all(&trash)?;
        let mut to = trash.join(&name);
        let mut i = 2;
        while to.exists() {
            to = trash.join(format!("{name} {i}"));
            i += 1;
        }
        fs::rename(&from, &to).or_else(|_| {
            // Different volume: copy then remove.
            if from.is_dir() {
                copy_dir(&from, &to)?;
                fs::remove_dir_all(&from)
            } else {
                fs::copy(&from, &to)?;
                fs::remove_file(&from)
            }
        })?;
        Ok(())
    }

    pub fn read_note(&self, path: &str) -> Result<Note> {
        let p = self.abs(path)?;
        let content = fs::read_to_string(&p)?;
        let name = p.file_stem().unwrap_or_default().to_string_lossy().to_string();
        Ok(Note { title: front_matter_field(&content, "title").unwrap_or_else(|| name.clone()), path: path.to_string(), name, content })
    }

    pub fn write_note(&self, path: &str, content: &str) -> Result<()> {
        let p = self.abs(path)?;
        if p.extension().and_then(|x| x.to_str()) != Some("md") {
            return Err(Error::msg("Only .md notes can be written."));
        }
        fs::write(p, content)?;
        Ok(())
    }

    /// Rename a note (its title and file name) and update every link pointing at it.
    pub fn rename_note(&self, path: &str, new_title: &str) -> Result<String> {
        let from = self.abs(path)?;
        let old_stem = from.file_stem().unwrap_or_default().to_string_lossy().to_string();
        let mut taken = self.stems();
        taken.remove(&old_stem.to_lowercase());
        let new_stem = self.unique_stem(&safe_name(new_title), &mut taken);
        let to = from.with_file_name(format!("{new_stem}.md"));
        let content = fs::read_to_string(&from)?;
        let content = set_front_matter_title(&content, new_title.trim());
        fs::write(&from, content)?;
        if to != from {
            fs::rename(&from, &to)?;
            for p in self.all_notes() {
                if let Ok(c) = fs::read_to_string(&p) {
                    let updated = rename_links(&c, &old_stem, &new_stem);
                    if updated != c {
                        fs::write(&p, updated)?;
                    }
                }
            }
        }
        Ok(self.rel(&to))
    }

    /// File turns into `folder` as notes. With `link_together`, notes from the same
    /// session link to each other.
    pub fn file_turns(&self, folder: &str, items: &[TurnToFile], include_steps: bool, link_together: bool) -> Result<Vec<String>> {
        let dir = self.abs(folder)?;
        fs::create_dir_all(&dir)?;
        let mut taken = self.stems();
        let created = now_local_iso();
        let mut written: Vec<(String, String, PathBuf)> = Vec::new(); // (session, stem, path)
        for it in items {
            let title = title_from_prompt(&it.turn.prompt);
            let stem = self.unique_stem(&safe_name(&title), &mut taken);
            let path = dir.join(format!("{stem}.md"));
            fs::write(&path, render_turn(it, &title, include_steps, &created))?;
            written.push((it.session_id.clone(), stem, path));
        }
        if link_together {
            for (session, stem, path) in &written {
                let others: Vec<String> = written.iter().filter(|(s, n, _)| s == session && n != stem).map(|(_, n, _)| n.clone()).collect();
                if !others.is_empty() {
                    let c = fs::read_to_string(path)?;
                    fs::write(path, add_related(&c, &others))?;
                }
            }
        }
        Ok(written.iter().map(|(_, _, p)| self.rel(p)).collect())
    }

    /// Link every note in `paths` to every other one (in their `## Related` sections).
    pub fn link_notes(&self, paths: &[String]) -> Result<usize> {
        if paths.len() < 2 {
            return Err(Error::msg("Select at least two notes to link."));
        }
        let abs: Vec<PathBuf> = paths.iter().map(|p| self.abs(p)).collect::<Result<_>>()?;
        let stems: Vec<String> = abs.iter().map(|p| p.file_stem().unwrap_or_default().to_string_lossy().to_string()).collect();
        let mut changed = 0;
        for (i, p) in abs.iter().enumerate() {
            let others: Vec<String> = stems.iter().enumerate().filter(|(j, _)| *j != i).map(|(_, s)| s.clone()).collect();
            let c = fs::read_to_string(p)?;
            let n = add_related(&c, &others);
            if n != c {
                fs::write(p, n)?;
                changed += 1;
            }
        }
        Ok(changed)
    }

    /// Write (or refresh) an index note for a folder linking to all its notes and subfolder indexes.
    pub fn make_index(&self, folder: &str) -> Result<String> {
        let dir = self.abs(folder)?;
        // Subfolders get their own index notes so the links below resolve.
        for sub in self.node(&dir).folders {
            self.make_index(&sub.path)?;
        }
        let node = self.node(&dir);
        let folder_name = if folder.is_empty() { "Library".to_string() } else { node.name.clone() };
        let index_stem = format!("Index – {}", safe_name(&folder_name));
        let mut s = format!("---\ntitle: {}\ntags: [claude-code, index]\n---\n\n# {folder_name}\n\n", yaml_str(&index_stem));
        let mut notes: Vec<&NoteInfo> = node.notes.iter().filter(|n| !n.name.starts_with("Index – ")).collect();
        notes.sort_by(|a, b| a.created.cmp(&b.created).then(a.name.cmp(&b.name)));
        if !node.folders.is_empty() {
            s.push_str("## Folders\n\n");
            for f in &node.folders {
                s.push_str(&format!("- [[Index – {}|{}]] ({} notes)\n", safe_name(&f.name), f.name, f.total));
            }
            s.push('\n');
        }
        s.push_str("## Notes\n\n");
        for n in &notes {
            if n.title != n.name {
                s.push_str(&format!("- [[{}|{}]]\n", n.name, n.title.replace(['[', ']', '|'], " ")));
            } else {
                s.push_str(&format!("- [[{}]]\n", n.name));
            }
        }
        if notes.is_empty() {
            s.push_str("_No notes yet._\n");
        }
        let path = dir.join(format!("{index_stem}.md"));
        fs::write(&path, s)?;
        Ok(self.rel(&path))
    }

    /// Find the note a `[[name]]` link points to.
    pub fn resolve_link(&self, name: &str) -> Option<String> {
        let target = name.split(['|', '#']).next().unwrap_or(name).trim().to_lowercase();
        let target = target.rsplit('/').next().unwrap_or(&target).trim_end_matches(".md").to_string();
        self.all_notes()
            .into_iter()
            .find(|p| p.file_stem().map(|s| s.to_string_lossy().to_lowercase() == target).unwrap_or(false))
            .map(|p| self.rel(&p))
    }

    /// Notes whose title, name or text contains every word of `query`.
    pub fn search(&self, query: &str) -> Vec<NoteInfo> {
        let words: Vec<String> = query.split_whitespace().map(|w| w.to_lowercase()).collect();
        if words.is_empty() {
            return vec![];
        }
        let mut out: Vec<NoteInfo> = self
            .all_notes()
            .into_iter()
            .filter(|p| {
                let hay = fs::read_to_string(p).unwrap_or_default().to_lowercase() + &p.to_string_lossy().to_lowercase();
                words.iter().all(|w| hay.contains(w))
            })
            .map(|p| self.note_info(&p))
            .collect();
        out.sort_by(|a, b| b.created.cmp(&a.created));
        out.truncate(200);
        out
    }

    /// Notes that link to `path` (backlinks).
    pub fn backlinks(&self, path: &str) -> Result<Vec<NoteInfo>> {
        let p = self.abs(path)?;
        let stem = p.file_stem().unwrap_or_default().to_string_lossy().to_string();
        let needles = [format!("[[{stem}]]"), format!("[[{stem}|"), format!("[[{stem}#")];
        Ok(self
            .all_notes()
            .into_iter()
            .filter(|q| q != &p)
            .filter(|q| fs::read_to_string(q).map(|c| needles.iter().any(|n| c.contains(n.as_str()))).unwrap_or(false))
            .map(|q| self.note_info(&q))
            .collect())
    }
}

fn read_head(p: &Path, n: usize) -> String {
    use std::io::Read;
    let mut buf = vec![0u8; n];
    let len = fs::File::open(p).and_then(|mut f| f.read(&mut buf)).unwrap_or(0);
    buf.truncate(len);
    String::from_utf8_lossy(&buf).into_owned()
}

pub fn copy_dir(from: &Path, to: &Path) -> std::io::Result<()> {
    fs::create_dir_all(to)?;
    for e in fs::read_dir(from)?.flatten() {
        let p = e.path();
        let t = to.join(e.file_name());
        if p.is_dir() {
            copy_dir(&p, &t)?;
        } else {
            fs::copy(&p, &t)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn turn(prompt: &str, output: &str) -> TurnToFile {
        TurnToFile {
            session_id: "s1".into(),
            session_title: "Demo".into(),
            project: "/work".into(),
            turn: Turn {
                id: "u1".into(),
                index: 0,
                prompt: prompt.into(),
                output: output.into(),
                steps: vec![crate::sessions::Step { tool: "Bash".into(), summary: "ls".into() }],
                timestamp: "2026-01-01T00:00:00Z".into(),
                model: "claude-opus".into(),
            },
        }
    }

    #[test]
    fn names_and_titles() {
        assert_eq!(safe_name("What is a: [link]? / test"), "What is a link test");
        assert_eq!(safe_name("..."), "Untitled");
        assert_eq!(title_from_prompt("\n\n  Fix the login bug please\nmore"), "Fix the login bug please");
    }

    #[test]
    fn related_sections() {
        let c = "# Note\n\nbody\n";
        let a = add_related(c, &["A".into(), "B".into()]);
        assert_eq!(a, "# Note\n\nbody\n\n## Related\n\n- [[A]]\n- [[B]]\n");
        assert_eq!(add_related(&a, &["B".into()]), a);
        let b = add_related(&format!("{a}\n## Steps\n\n- x\n"), &["C".into()]);
        assert!(b.contains("- [[B]]\n- [[C]]\n\n## Steps"), "{b}");
        assert_eq!(related_links(&b), vec!["A", "B", "C"]);
        assert_eq!(rename_links("see [[A]] and [[A|alias]] and [[AB]]", "A", "Z"), "see [[Z]] and [[Z|alias]] and [[AB]]");
    }

    #[test]
    fn filing_linking_renaming() {
        let dir = tempfile::tempdir().unwrap();
        let lib = Library::new(dir.path().to_path_buf()).unwrap();
        let f = lib.create_folder("", "Research").unwrap();
        assert_eq!(f, "Research");
        let paths = lib.file_turns(&f, &[turn("Summarize the paper", "It says X."), turn("Summarize the paper", "Again.")], true, true).unwrap();
        assert_eq!(paths, vec!["Research/Summarize the paper.md", "Research/Summarize the paper 2.md"]);
        let n = lib.read_note(&paths[0]).unwrap();
        assert_eq!(n.title, "Summarize the paper");
        assert!(n.content.contains("> [!question] Prompt\n> Summarize the paper\n"));
        assert!(n.content.contains("- **Bash** — `ls`"));
        assert!(n.content.contains("- [[Summarize the paper 2]]"));

        let new = lib.rename_note(&paths[1], "Second summary").unwrap();
        assert_eq!(new, "Research/Second summary.md");
        assert!(lib.read_note(&paths[0]).unwrap().content.contains("- [[Second summary]]"));
        assert_eq!(lib.read_note(&new).unwrap().title, "Second summary");
        assert_eq!(lib.backlinks(&new).unwrap().len(), 1);
        assert_eq!(lib.resolve_link("second summary|x").as_deref(), Some("Research/Second summary.md"));

        let idx = lib.make_index("Research").unwrap();
        let c = lib.read_note(&idx).unwrap().content;
        assert!(c.contains("- [[Summarize the paper]]") && c.contains("- [[Second summary]]"), "{c}");
        lib.create_folder("Research", "Sub").unwrap();
        let c = lib.read_note(&lib.make_index("Research").unwrap()).unwrap().content;
        assert!(c.contains("[[Index – Sub|Sub]]"));
        assert!(lib.resolve_link("Index – Sub").is_some());

        let sub = lib.create_folder("Research", "Old").unwrap();
        let moved = lib.move_item(&new, &sub).unwrap();
        assert_eq!(moved, "Research/Old/Second summary.md");
        assert!(lib.move_item("Research", "Research/Old").is_err());
        let renamed = lib.rename_folder("Research", "Papers").unwrap();
        assert_eq!(renamed, "Papers");
        assert_eq!(lib.tree().total, 4); // 2 notes + 2 index notes
        assert_eq!(lib.search("again").len(), 1);
        assert!(lib.abs("../etc").is_err());
    }

    #[test]
    fn dates() {
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        assert_eq!(civil_from_days(20_000), (2024, 10, 4));
    }
}
