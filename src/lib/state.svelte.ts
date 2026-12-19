// SPDX-License-Identifier: GPL-3.0-or-later

import { listen } from "@tauri-apps/api/event";
import { api, errorText } from "./api";
import type { FolderNode, Session, SessionInfo, Settings, Step, Turn, TurnToFile } from "./types";

export type View =
  | { kind: "welcome" }
  | { kind: "session"; id: string }
  | { kind: "new"; cwd: string }
  | { kind: "note"; path: string };

export interface LiveTurn {
  runId: string;
  prompt: string;
  /** Text of finished assistant messages in this turn. */
  done: string[];
  /** Text streaming in for the current message. */
  partial: string;
  steps: Step[];
  sessionId: string | null;
  cwd: string;
  error: string | null;
}

export interface Toast {
  id: number;
  text: string;
  kind: "info" | "error";
}

export type Theme = "system" | "light" | "dark" | "tokyo-night" | "slate" | "muted-gray";

interface UiPrefs {
  theme: Theme;
  textScale: number;
  expanded: string[];
}

function loadUi(): UiPrefs {
  try {
    return { theme: "system", textScale: 1, expanded: [], ...JSON.parse(localStorage.getItem("claude-folders:ui") ?? "{}") };
  } catch {
    return { theme: "system", textScale: 1, expanded: [] };
  }
}

function uuid(): string {
  return crypto.randomUUID?.() ?? `${Date.now()}-${Math.random().toString(16).slice(2)}`;
}

class AppState {
  settings = $state<Settings | null>(null);
  ui = $state<UiPrefs>(loadUi());
  tree = $state<FolderNode | null>(null);
  sessions = $state<SessionInfo[]>([]);
  sessionsLoading = $state(false);

  view = $state<View>({ kind: "welcome" });
  session = $state<Session | null>(null);
  sessionError = $state<string | null>(null);
  live = $state<LiveTurn | null>(null);

  selectedTurns = $state<Set<string>>(new Set());
  selectedNotes = $state<Set<string>>(new Set());
  /** Bumped when notes change on disk so open views reload. */
  noteVersion = $state(0);
  /** Folder that new filings go to by default. */
  lastFolder = $state<string>("");

  toasts = $state<Toast[]>([]);
  #toastId = 0;

  async init() {
    this.applyTheme();
    this.settings = await api.getSettings();
    await Promise.all([this.refreshTree(), this.refreshSessions()]);
    await listen<{ runId: string; event: Record<string, unknown> }>("claude-event", (e) => this.#onEvent(e.payload.runId, e.payload.event));
    await listen<{ runId: string; code: number | null; stderr: string }>("claude-done", (e) => void this.#onDone(e.payload));
  }

  toast(text: string, kind: Toast["kind"] = "info") {
    const id = ++this.#toastId;
    this.toasts.push({ id, text, kind });
    setTimeout(() => (this.toasts = this.toasts.filter((t) => t.id !== id)), kind === "error" ? 7000 : 3000);
  }

  saveUi() {
    try {
      localStorage.setItem("claude-folders:ui", JSON.stringify(this.ui));
    } catch {
      /* ignore */
    }
  }

  applyTheme() {
    const root = document.documentElement;
    if (this.ui.theme === "system") root.removeAttribute("data-theme");
    else root.setAttribute("data-theme", this.ui.theme);
    root.style.setProperty("--text-scale", String(this.ui.textScale));
  }

  async saveSettings(s: Settings) {
    this.settings = await api.saveSettings(s);
    await this.refreshTree();
  }

  // ------------------------------------------------------------ library

  async refreshTree() {
    try {
      this.tree = await api.tree();
    } catch (e) {
      this.toast(errorText(e), "error");
    }
  }

  isExpanded(path: string) {
    return this.ui.expanded.includes(path);
  }

  toggleFolder(path: string, open?: boolean) {
    const has = this.ui.expanded.includes(path);
    const want = open ?? !has;
    if (want && !has) this.ui.expanded.push(path);
    if (!want && has) this.ui.expanded = this.ui.expanded.filter((p) => p !== path);
    this.saveUi();
  }

  /** Expand a folder and all its parents. */
  revealFolder(path: string) {
    const parts = path.split("/").filter(Boolean);
    for (let i = 1; i <= parts.length; i++) this.toggleFolder(parts.slice(0, i).join("/"), true);
  }

  /** All folder paths, flattened, for pickers. */
  get folders(): { path: string; name: string; depth: number }[] {
    const out: { path: string; name: string; depth: number }[] = [];
    const walk = (n: FolderNode, depth: number) => {
      for (const f of n.folders) {
        out.push({ path: f.path, name: f.name, depth });
        walk(f, depth + 1);
      }
    };
    if (this.tree) walk(this.tree, 0);
    return out;
  }

  async run<T>(f: () => Promise<T>, ok?: string): Promise<T | undefined> {
    try {
      const r = await f();
      if (ok) this.toast(ok);
      return r;
    } catch (e) {
      this.toast(errorText(e), "error");
      return undefined;
    }
  }

  async newFolder(parent: string, name = "New folder"): Promise<string | undefined> {
    const p = await this.run(() => api.createFolder(parent, name));
    if (p !== undefined) {
      if (parent) this.toggleFolder(parent, true);
      await this.refreshTree();
    }
    return p;
  }

  /** File turns (by id, from the open session) into a folder. */
  async fileTurns(folder: string, ids: string[]) {
    const s = this.session;
    if (!s || ids.length === 0) return;
    const items: TurnToFile[] = s.turns
      .filter((t) => ids.includes(t.id))
      .map((turn) => ({ sessionId: s.id, sessionTitle: s.title, project: s.project, turn }));
    const paths = await this.run(() => api.fileTurns(folder, items));
    if (!paths) return;
    this.lastFolder = folder;
    this.revealFolder(folder);
    this.selectedTurns = new Set();
    await this.refreshTree();
    this.noteVersion++;
    const where = folder ? folder.split("/").pop() : "the library";
    this.toast(`Filed ${paths.length} ${paths.length === 1 ? "note" : "notes"} in ${where}`);
  }

  async openNote(path: string) {
    this.view = { kind: "note", path };
  }

  // ----------------------------------------------------------- sessions

  async refreshSessions() {
    this.sessionsLoading = true;
    try {
      this.sessions = await api.listSessions();
    } catch (e) {
      this.toast(errorText(e), "error");
    } finally {
      this.sessionsLoading = false;
    }
  }

  async openSession(id: string) {
    this.view = { kind: "session", id };
    this.selectedTurns = new Set();
    this.sessionError = null;
    if (this.session?.id !== id) this.session = null;
    try {
      const s = await api.loadSession(id);
      if (this.view.kind === "session" && this.view.id === id) this.session = s;
    } catch (e) {
      this.sessionError = errorText(e);
    }
  }

  newChat(cwd?: string) {
    this.session = null;
    this.selectedTurns = new Set();
    this.view = { kind: "new", cwd: cwd || this.settings?.defaultCwd || "" };
  }

  get running(): boolean {
    return this.live !== null && this.live.error === null;
  }

  async send(prompt: string, cwd: string) {
    if (this.live && !this.live.error) return;
    const resume = this.view.kind === "session" ? this.view.id : null;
    const runId = uuid();
    this.live = { runId, prompt, done: [], partial: "", steps: [], sessionId: resume, cwd, error: null };
    try {
      await api.startRun(runId, prompt, cwd, resume);
    } catch (e) {
      if (this.live?.runId === runId) this.live.error = errorText(e);
    }
  }

  async stop() {
    if (this.live) await api.cancelRun(this.live.runId).catch(() => {});
  }

  dismissLive() {
    this.live = null;
  }

  #onEvent(runId: string, ev: Record<string, unknown>) {
    const live = this.live;
    if (!live || live.runId !== runId) return;
    const type = ev.type as string;
    if (typeof ev.session_id === "string" && !live.sessionId) live.sessionId = ev.session_id;
    if (type === "system" && ev.subtype === "init" && typeof ev.session_id === "string") {
      live.sessionId = ev.session_id;
    } else if (type === "stream_event") {
      const e = ev.event as { type?: string; delta?: { type?: string; text?: string } };
      if (e?.type === "message_start") live.partial = "";
      if (e?.type === "content_block_delta" && e.delta?.type === "text_delta") live.partial += e.delta.text ?? "";
    } else if (type === "assistant") {
      const msg = ev.message as { content?: { type: string; text?: string; name?: string; input?: Record<string, unknown> }[] };
      for (const b of msg?.content ?? []) {
        if (b.type === "text" && b.text?.trim()) live.done.push(b.text.trim());
        if (b.type === "tool_use") live.steps.push({ tool: b.name ?? "tool", summary: stepSummary(b.input ?? {}) });
      }
      live.partial = "";
    } else if (type === "result" && ev.is_error) {
      const r = typeof ev.result === "string" ? ev.result : "Claude Code reported an error.";
      live.error = r;
    }
  }

  async #onDone(p: { runId: string; code: number | null; stderr: string }) {
    const live = this.live;
    if (!live || live.runId !== p.runId) return;
    if (live.error) return; // keep the error visible
    if (p.code !== 0 && live.done.length === 0 && !live.partial) {
      live.error = p.stderr.trim() || (p.code === null ? "Stopped." : `Claude Code exited with code ${p.code}.`);
      return;
    }
    const id = live.sessionId;
    if (!id) {
      live.error = "No session id was reported by Claude Code.";
      return;
    }
    // The CLI writes the transcript as it goes; reload it as the source of truth.
    for (let attempt = 0; attempt < 6; attempt++) {
      try {
        const s = await api.loadSession(id);
        if (s.turns.some((t) => t.prompt.trim() === live.prompt.trim())) {
          this.session = s;
          this.view = { kind: "session", id };
          this.live = null;
          void this.refreshSessions();
          return;
        }
      } catch {
        /* not written yet */
      }
      await new Promise((r) => setTimeout(r, 300));
    }
    // Fall back to what we streamed.
    this.live = null;
    await this.openSession(id);
    void this.refreshSessions();
  }

  liveText(l: LiveTurn): string {
    return [...l.done, l.partial].filter((s) => s.trim()).join("\n\n");
  }
}

function stepSummary(input: Record<string, unknown>): string {
  for (const k of ["command", "file_path", "path", "pattern", "url", "query", "description", "prompt"]) {
    const v = input[k];
    if (typeof v === "string") return v.length > 140 ? v.slice(0, 140) + "…" : v;
  }
  const s = JSON.stringify(input);
  return s.length > 100 ? s.slice(0, 100) + "…" : s;
}

export type { Turn };
export const app = new AppState();
