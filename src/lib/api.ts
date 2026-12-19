// SPDX-License-Identifier: GPL-3.0-or-later

import { invoke } from "@tauri-apps/api/core";
import type { ClaudeStatus, FolderNode, McpTool, Note, NoteInfo, Session, SessionInfo, Settings, TurnToFile } from "./types";

export const api = {
  getSettings: () => invoke<Settings>("get_settings"),
  saveSettings: (settings: Settings) => invoke<Settings>("save_settings", { settings }),
  claudeStatus: () => invoke<ClaudeStatus>("claude_status"),

  listSessions: (limit = 300) => invoke<SessionInfo[]>("list_sessions", { limit }),
  loadSession: (id: string) => invoke<Session>("load_session", { id }),
  startRun: (runId: string, prompt: string, cwd: string, resume: string | null) => invoke<void>("start_run", { runId, prompt, cwd, resume }),
  cancelRun: (runId: string) => invoke<void>("cancel_run", { runId }),

  tree: () => invoke<FolderNode>("library_tree"),
  createFolder: (parent: string, name: string) => invoke<string>("create_folder", { parent, name }),
  renameFolder: (path: string, name: string) => invoke<string>("rename_folder", { path, name }),
  moveItem: (path: string, dest: string) => invoke<string>("move_item", { path, dest }),
  deleteItem: (path: string) => invoke<void>("delete_item", { path }),
  readNote: (path: string) => invoke<Note>("read_note", { path }),
  writeNote: (path: string, content: string) => invoke<void>("write_note", { path, content }),
  renameNote: (path: string, title: string) => invoke<string>("rename_note", { path, title }),
  fileTurns: (folder: string, items: TurnToFile[], link?: boolean) => invoke<string[]>("file_turns", { folder, items, link }),
  linkNotes: (paths: string[]) => invoke<number>("link_notes", { paths }),
  makeIndex: (folder: string) => invoke<string>("make_index", { folder }),
  resolveLink: (name: string) => invoke<string | null>("resolve_link", { name }),
  searchNotes: (query: string) => invoke<NoteInfo[]>("search_notes", { query }),
  backlinks: (path: string) => invoke<NoteInfo[]>("backlinks", { path }),
  reveal: (path: string) => invoke<void>("reveal_item", { path }),
  openInObsidian: (path: string) => invoke<void>("open_in_obsidian", { path }),
  openUrl: (url: string) => invoke<void>("open_url", { url }),

  obsidianSend: (paths: string[]) => invoke<number>("obsidian_send", { paths }),
  obsidianTest: (settings: Settings) => invoke<string>("obsidian_test", { settings }),
  mcpListTools: (settings: Settings) => invoke<McpTool[]>("mcp_list_tools", { settings }),
};

export function errorText(e: unknown): string {
  if (typeof e === "string") return e;
  if (e instanceof Error) return e.message;
  return String(e);
}
