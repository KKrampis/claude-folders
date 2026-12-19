// SPDX-License-Identifier: GPL-3.0-or-later

//! Claude Folders: chat with Claude Code, import past sessions, and file whole turn
//! outputs as linked Markdown notes in folders (Obsidian-friendly).

mod claude;
mod error;
mod library;
mod obsidian;
mod sessions;
mod settings;

use std::path::PathBuf;
use std::sync::Mutex;

use tauri::{AppHandle, Manager, State};
use tauri_plugin_opener::OpenerExt;

use error::{Error, Result};
use library::{FolderNode, Library, Note, NoteInfo, TurnToFile};
use settings::Settings;

struct AppState {
    settings: Mutex<Settings>,
    settings_path: PathBuf,
    runs: claude::Runs,
}

impl AppState {
    fn settings(&self) -> Settings {
        self.settings.lock().unwrap().clone()
    }
    fn library(&self) -> Result<Library> {
        let root = self.settings.lock().unwrap().library_root.clone();
        if root.trim().is_empty() {
            return Err(Error::msg("Choose a library folder in Settings."));
        }
        Library::new(PathBuf::from(root))
    }
}

async fn blocking<T: Send + 'static>(f: impl FnOnce() -> Result<T> + Send + 'static) -> Result<T> {
    tauri::async_runtime::spawn_blocking(f).await.map_err(|e| Error::msg(e.to_string()))?
}

// ------------------------------------------------------------ settings

#[tauri::command]
fn get_settings(state: State<AppState>) -> Settings {
    state.settings()
}

#[tauri::command]
fn save_settings(state: State<AppState>, settings: Settings) -> Result<Settings> {
    if !settings.library_root.trim().is_empty() {
        std::fs::create_dir_all(settings.library_root.trim())?;
    }
    settings::save(&state.settings_path, &settings)?;
    *state.settings.lock().unwrap() = settings.clone();
    Ok(settings)
}

#[tauri::command]
async fn claude_status(state: State<'_, AppState>) -> Result<claude::ClaudeStatus> {
    let custom = state.settings().claude_path;
    blocking(move || Ok(claude::status(&custom))).await
}

// ------------------------------------------------------------ sessions

#[tauri::command]
async fn list_sessions(limit: Option<usize>) -> Result<Vec<sessions::SessionInfo>> {
    blocking(move || sessions::list_sessions(limit.unwrap_or(300))).await
}

#[tauri::command]
async fn load_session(id: String) -> Result<sessions::Session> {
    blocking(move || sessions::load_session(&id)).await
}

#[tauri::command]
fn start_run(app: AppHandle, state: State<AppState>, run_id: String, prompt: String, cwd: String, resume: Option<String>) -> Result<()> {
    let s = state.settings();
    state.runs.start(app, run_id, prompt, cwd, resume, &s)
}

#[tauri::command]
fn cancel_run(state: State<AppState>, run_id: String) {
    state.runs.cancel(&run_id);
}

// ------------------------------------------------------------- library

#[tauri::command]
fn library_tree(state: State<AppState>) -> Result<FolderNode> {
    Ok(state.library()?.tree())
}

#[tauri::command]
fn create_folder(state: State<AppState>, parent: String, name: String) -> Result<String> {
    state.library()?.create_folder(&parent, &name)
}

#[tauri::command]
fn rename_folder(state: State<AppState>, path: String, name: String) -> Result<String> {
    state.library()?.rename_folder(&path, &name)
}

#[tauri::command]
fn move_item(state: State<AppState>, path: String, dest: String) -> Result<String> {
    state.library()?.move_item(&path, &dest)
}

#[tauri::command]
fn delete_item(state: State<AppState>, path: String) -> Result<()> {
    state.library()?.delete(&path)
}

#[tauri::command]
fn read_note(state: State<AppState>, path: String) -> Result<Note> {
    state.library()?.read_note(&path)
}

#[tauri::command]
fn write_note(state: State<AppState>, path: String, content: String) -> Result<()> {
    state.library()?.write_note(&path, &content)
}

#[tauri::command]
fn rename_note(state: State<AppState>, path: String, title: String) -> Result<String> {
    state.library()?.rename_note(&path, &title)
}

#[tauri::command]
fn file_turns(state: State<AppState>, folder: String, items: Vec<TurnToFile>, link: Option<bool>) -> Result<Vec<String>> {
    let s = state.settings();
    state.library()?.file_turns(&folder, &items, s.include_steps, link.unwrap_or(s.link_filed))
}

#[tauri::command]
fn link_notes(state: State<AppState>, paths: Vec<String>) -> Result<usize> {
    state.library()?.link_notes(&paths)
}

#[tauri::command]
fn make_index(state: State<AppState>, folder: String) -> Result<String> {
    state.library()?.make_index(&folder)
}

#[tauri::command]
fn resolve_link(state: State<AppState>, name: String) -> Result<Option<String>> {
    Ok(state.library()?.resolve_link(&name))
}

#[tauri::command]
fn search_notes(state: State<AppState>, query: String) -> Result<Vec<NoteInfo>> {
    Ok(state.library()?.search(&query))
}

#[tauri::command]
fn backlinks(state: State<AppState>, path: String) -> Result<Vec<NoteInfo>> {
    state.library()?.backlinks(&path)
}

#[tauri::command]
fn reveal_item(app: AppHandle, state: State<AppState>, path: String) -> Result<()> {
    let p = state.library()?.abs(&path)?;
    app.opener().reveal_item_in_dir(p).map_err(|e| Error::msg(e.to_string()))
}

/// Open a note (or folder) in Obsidian. Works for files inside any vault Obsidian knows.
#[tauri::command]
fn open_in_obsidian(app: AppHandle, state: State<AppState>, path: String) -> Result<()> {
    let s = state.settings();
    let lib = state.library()?;
    let mut abs = lib.abs(&path)?;
    // Not inside the vault? Open the transferred copy instead.
    if !obsidian::library_in_vault(&lib, &s.obsidian.vault_path) && !s.obsidian.vault_path.is_empty() {
        abs = PathBuf::from(&s.obsidian.vault_path).join(s.obsidian.subfolder.trim_matches('/')).join(&path);
    }
    let url = format!("obsidian://open?path={}", urlencoding::encode(&abs.to_string_lossy()));
    app.opener().open_url(url, None::<&str>).map_err(|e| Error::msg(e.to_string()))
}

#[tauri::command]
fn open_url(app: AppHandle, url: String) -> Result<()> {
    let l = url.to_ascii_lowercase();
    if !(l.starts_with("https://") || l.starts_with("http://") || l.starts_with("mailto:")) {
        return Err(Error::msg("Only web links can be opened."));
    }
    app.opener().open_url(url, None::<&str>).map_err(|e| Error::msg(e.to_string()))
}

// ------------------------------------------------------------ obsidian

#[tauri::command]
async fn obsidian_send(state: State<'_, AppState>, paths: Vec<String>) -> Result<usize> {
    let s = state.settings();
    let lib = state.library()?;
    blocking(move || {
        let o = &s.obsidian;
        match o.method.as_str() {
            "rest" => obsidian::rest_push(&lib, &paths, o),
            "mcp" => obsidian::mcp_push(&lib, &paths, o, &claude::login_path()),
            _ => {
                if obsidian::library_in_vault(&lib, &o.vault_path) {
                    return Err(Error::msg("Your library is already inside the vault — Obsidian sees these notes directly."));
                }
                obsidian::copy_to_vault(&lib, &paths, o)
            }
        }
    })
    .await
}

#[tauri::command]
async fn obsidian_test(settings: Settings) -> Result<String> {
    blocking(move || {
        let o = &settings.obsidian;
        match o.method.as_str() {
            "rest" => obsidian::rest_test(o),
            "mcp" => {
                let tools = obsidian::mcp_tools(o, &claude::login_path())?;
                let pick = obsidian::pick_write_tool(&tools, &o.mcp_tool).map(|t| t.name.clone());
                Ok(match pick {
                    Some(t) => format!("Connected — {} tools; notes will be written with `{t}`.", tools.len()),
                    None => format!("Connected — {} tools, but none looks like a note writer. Enter the tool name.", tools.len()),
                })
            }
            _ => {
                let v = PathBuf::from(o.vault_path.trim());
                if v.join(".obsidian").is_dir() {
                    Ok("That folder is an Obsidian vault.".into())
                } else if v.is_dir() {
                    Ok("Folder found (no .obsidian folder inside — is it the vault's top folder?)".into())
                } else {
                    Err(Error::msg("Vault folder not found."))
                }
            }
        }
    })
    .await
}

#[tauri::command]
async fn mcp_list_tools(settings: Settings) -> Result<Vec<obsidian::McpTool>> {
    blocking(move || obsidian::mcp_tools(&settings.obsidian, &claude::login_path())).await
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let dir = app.path().app_config_dir().unwrap_or_else(|_| PathBuf::from("."));
            let settings_path = dir.join("settings.json");
            let s = settings::load(&settings_path);
            let _ = std::fs::create_dir_all(&s.library_root);
            app.manage(AppState { settings: Mutex::new(s), settings_path, runs: claude::Runs::default() });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_settings,
            save_settings,
            claude_status,
            list_sessions,
            load_session,
            start_run,
            cancel_run,
            library_tree,
            create_folder,
            rename_folder,
            move_item,
            delete_item,
            read_note,
            write_note,
            rename_note,
            file_turns,
            link_notes,
            make_index,
            resolve_link,
            search_notes,
            backlinks,
            reveal_item,
            open_in_obsidian,
            open_url,
            obsidian_send,
            obsidian_test,
            mcp_list_tools,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Claude Folders");
}
