// SPDX-License-Identifier: GPL-3.0-or-later

import { ask } from "@tauri-apps/plugin-dialog";
import { api } from "./api";
import { app } from "./state.svelte";
import type { MenuItem } from "./menu.svelte";

const plural = (n: number, w: string) => `${n} ${w}${n === 1 ? "" : "s"}`;

export async function sendToObsidian(paths: string[]) {
  const n = await app.run(() => api.obsidianSend(paths));
  if (n !== undefined) app.toast(`Sent ${plural(n, "note")} to Obsidian`);
}

export async function deleteItem(path: string, isFolder: boolean, label: string) {
  const ok = await ask(`Move ${isFolder ? "the folder" : "the note"} “${label}” to the Trash?${isFolder ? " Everything inside it goes too." : ""}`, {
    title: "Delete",
    kind: "warning",
    okLabel: "Move to Trash",
  });
  if (!ok) return;
  await app.run(() => api.deleteItem(path));
  if (app.view.kind === "note" && (app.view.path === path || app.view.path.startsWith(path + "/"))) app.view = { kind: "welcome" };
  app.selectedNotes.delete(path);
  await app.refreshTree();
}

export async function linkSelected() {
  const paths = [...app.selectedNotes];
  const n = await app.run(() => api.linkNotes(paths));
  if (n !== undefined) {
    app.toast(`Linked ${plural(paths.length, "note")}`);
    app.selectedNotes = new Set();
    app.noteVersion++;
  }
}

export async function makeIndex(folder: string) {
  const p = await app.run(() => api.makeIndex(folder));
  if (p) {
    await app.refreshTree();
    app.noteVersion++;
    void app.openNote(p);
  }
}

export function obsidianItems(paths: string[], openPath?: string): MenuItem[] {
  const s = app.settings?.obsidian;
  const items: MenuItem[] = [{ label: "Send to Obsidian", icon: "external", action: () => void sendToObsidian(paths) }];
  if (openPath !== undefined && s?.vaultPath) items.push({ label: "Open in Obsidian", icon: "eye", action: () => void app.run(() => api.openInObsidian(openPath)) });
  return items;
}
