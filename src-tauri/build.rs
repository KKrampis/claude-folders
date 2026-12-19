// SPDX-License-Identifier: GPL-3.0-or-later

fn main() {
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(tauri_build::AppManifest::new().commands(&[
        "get_settings",
        "save_settings",
        "claude_status",
        "list_sessions",
        "load_session",
        "start_run",
        "cancel_run",
        "library_tree",
        "create_folder",
        "rename_folder",
        "move_item",
        "delete_item",
        "read_note",
        "write_note",
        "rename_note",
        "file_turns",
        "link_notes",
        "make_index",
        "resolve_link",
        "search_notes",
        "backlinks",
        "reveal_item",
        "open_in_obsidian",
        "open_url",
        "obsidian_send",
        "obsidian_test",
        "mcp_list_tools",
    ])))
    .expect("failed to run tauri-build");
}
