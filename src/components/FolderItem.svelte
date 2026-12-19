<!-- SPDX-License-Identifier: GPL-3.0-or-later -->
<script lang="ts">
  import Icon from "./Icon.svelte";
  import FolderItem from "./FolderItem.svelte";
  import { app } from "../lib/state.svelte";
  import { api } from "../lib/api";
  import { menu, DRAG_PATH, DRAG_TURNS } from "../lib/menu.svelte";
  import { deleteItem, makeIndex, obsidianItems } from "../lib/actions";
  import type { FolderNode, NoteInfo } from "../lib/types";

  let { node, depth = 0 }: { node: FolderNode; depth?: number } = $props();

  let editing = $state(false);
  let draft = $state("");
  let over = $state(false);
  let renamingNote = $state<string | null>(null);
  let noteDraft = $state("");

  const open = $derived(app.isExpanded(node.path));

  function startRename() {
    draft = node.name;
    editing = true;
  }

  async function commitRename() {
    if (!editing) return;
    editing = false;
    const name = draft.trim();
    if (!name || name === node.name) return;
    const np = await app.run(() => api.renameFolder(node.path, name));
    if (np !== undefined) {
      const old = node.path;
      app.ui.expanded = app.ui.expanded.map((e) => (e === old ? np : e.startsWith(old + "/") ? np + e.slice(old.length) : e));
      app.saveUi();
      if (app.lastFolder === node.path) app.lastFolder = np;
      if (app.view.kind === "note" && app.view.path.startsWith(node.path + "/")) app.view = { kind: "note", path: np + app.view.path.slice(node.path.length) };
      await app.refreshTree();
    }
  }

  async function newSub() {
    const p = await app.newFolder(node.path);
    if (p) app.toggleFolder(node.path, true);
  }

  function folderMenu(e: MouseEvent) {
    menu.show(e, [
      { label: "New subfolder", icon: "plus", action: () => void newSub() },
      { label: "Rename", icon: "edit", action: startRename },
      { label: "Make index note", icon: "link", action: () => void makeIndex(node.path) },
      "sep",
      ...obsidianItems([node.path]),
      { label: "Show in Finder", icon: "folder-open", action: () => void app.run(() => api.reveal(node.path)) },
      "sep",
      { label: "Delete…", icon: "trash", danger: true, action: () => void deleteItem(node.path, true, node.name) },
    ]);
  }

  function noteMenu(e: MouseEvent, n: NoteInfo) {
    menu.show(e, [
      { label: "Open", icon: "file", action: () => void app.openNote(n.path) },
      { label: "Rename", icon: "edit", action: () => { renamingNote = n.path; noteDraft = n.title; } },
      ...(app.selectedNotes.size >= 2 ? [{ label: `Link ${app.selectedNotes.size} selected notes`, icon: "link", action: () => import("../lib/actions").then((a) => a.linkSelected()) }] : []),
      "sep",
      ...obsidianItems([n.path], n.path),
      { label: "Show in Finder", icon: "folder-open", action: () => void app.run(() => api.reveal(n.path)) },
      "sep",
      { label: "Delete…", icon: "trash", danger: true, action: () => void deleteItem(n.path, false, n.title) },
    ]);
  }

  async function commitNoteRename(n: NoteInfo) {
    const t = noteDraft.trim();
    renamingNote = null;
    if (!t || t === n.title) return;
    const np = await app.run(() => api.renameNote(n.path, t));
    if (np) {
      if (app.view.kind === "note" && app.view.path === n.path) app.view = { kind: "note", path: np };
      app.noteVersion++;
      await app.refreshTree();
    }
  }

  function clickNote(e: MouseEvent, n: NoteInfo) {
    if (e.metaKey || e.ctrlKey || e.shiftKey) {
      const s = new Set(app.selectedNotes);
      if (s.has(n.path)) s.delete(n.path);
      else s.add(n.path);
      app.selectedNotes = s;
      return;
    }
    app.selectedNotes = new Set();
    void app.openNote(n.path);
  }

  // ---- drag & drop
  function dragStart(e: DragEvent, path: string) {
    e.dataTransfer?.setData(DRAG_PATH, path);
    e.dataTransfer!.effectAllowed = "move";
    e.stopPropagation();
  }

  function dragOver(e: DragEvent) {
    const types = e.dataTransfer?.types ?? [];
    if (types.includes(DRAG_TURNS) || types.includes(DRAG_PATH)) {
      e.preventDefault();
      e.stopPropagation();
      over = true;
    }
  }

  async function drop(e: DragEvent) {
    e.preventDefault();
    e.stopPropagation();
    over = false;
    const turns = e.dataTransfer?.getData(DRAG_TURNS);
    if (turns) {
      await app.fileTurns(node.path, JSON.parse(turns));
      return;
    }
    const path = e.dataTransfer?.getData(DRAG_PATH);
    if (path && path !== node.path) {
      const parent = path.includes("/") ? path.slice(0, path.lastIndexOf("/")) : "";
      if (parent === node.path) return;
      const np = await app.run(() => api.moveItem(path, node.path));
      if (np !== undefined) {
        app.toggleFolder(node.path, true);
        if (app.view.kind === "note" && app.view.path === path) app.view = { kind: "note", path: np };
        await app.refreshTree();
      }
    }
  }

  function focus(el: HTMLInputElement) {
    el.focus();
    el.select();
  }
</script>

<div class="folder">
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div
    class="row"
    class:over
    class:target={app.lastFolder === node.path}
    style:padding-left="{6 + depth * 14}px"
    draggable={!editing}
    ondragstart={(e) => dragStart(e, node.path)}
    ondragover={dragOver}
    ondragleave={() => (over = false)}
    ondrop={drop}
    oncontextmenu={folderMenu}
  >
    <button class="chev" onclick={() => app.toggleFolder(node.path)} aria-label={open ? "Collapse" : "Expand"}>
      <Icon name={open ? "chevron-down" : "chevron-right"} size={13} />
    </button>
    {#if editing}
      <Icon name="folder-open" size={15} />
      <input class="rename" bind:value={draft} use:focus onblur={commitRename} onkeydown={(e) => { if (e.key === "Enter") commitRename(); if (e.key === "Escape") editing = false; }} />
    {:else}
      <button class="name" onclick={() => app.toggleFolder(node.path)} ondblclick={startRename} title={node.path}>
        <Icon name={open ? "folder-open" : "folder"} size={15} />
        <span class="label">{node.name}</span>
      </button>
      <span class="count">{node.total || ""}</span>
      <button class="hover-btn" title="New subfolder" onclick={newSub}><Icon name="plus" size={13} /></button>
      <button class="hover-btn" title="More" onclick={folderMenu}><Icon name="more" size={16} stroke={3.2} /></button>
    {/if}
  </div>

  {#if open}
    {#each node.folders as f (f.path)}
      <FolderItem node={f} depth={depth + 1} />
    {/each}
    {#each node.notes as n (n.path)}
      <!-- svelte-ignore a11y_no_static_element_interactions -->
      <div
        class="note"
        class:active={app.view.kind === "note" && app.view.path === n.path}
        class:selected={app.selectedNotes.has(n.path)}
        style:padding-left="{26 + (depth + 1) * 14}px"
        draggable={renamingNote !== n.path}
        ondragstart={(e) => dragStart(e, n.path)}
        oncontextmenu={(e) => noteMenu(e, n)}
      >
        {#if renamingNote === n.path}
          <input class="rename" bind:value={noteDraft} use:focus onblur={() => commitNoteRename(n)} onkeydown={(e) => { if (e.key === "Enter") commitNoteRename(n); if (e.key === "Escape") renamingNote = null; }} />
        {:else}
          <button class="name" onclick={(e) => clickNote(e, n)} ondblclick={() => { renamingNote = n.path; noteDraft = n.title; }} title={n.title}>
            <Icon name={n.name.startsWith("Index – ") ? "link" : "file"} size={14} />
            <span class="label">{n.title}</span>
          </button>
          <button class="hover-btn" title="More" onclick={(e) => noteMenu(e, n)}><Icon name="more" size={16} stroke={3.2} /></button>
        {/if}
      </div>
    {/each}
    {#if node.folders.length === 0 && node.notes.length === 0}
      <div class="empty" style:padding-left="{30 + (depth + 1) * 14}px">Empty — drop outputs here</div>
    {/if}
  {/if}
</div>

<style>
  .row, .note { display: flex; align-items: center; gap: 2px; height: 30px; padding-right: 4px; border-radius: var(--radius-sm); position: relative; }
  .row:hover, .note:hover { background: var(--bg-hover); }
  .row.over { background: var(--accent-soft); box-shadow: inset 0 0 0 1.5px var(--accent); }
  .row.target .label { font-weight: 600; }
  .note.active { background: var(--bg-active); }
  .note.active .label { color: var(--text); font-weight: 550; }
  .note.selected { background: var(--accent-soft); box-shadow: inset 2px 0 0 var(--accent); }
  .chev { flex: none; width: 18px; height: 22px; display: grid; place-items: center; border: none; background: none; color: var(--text-3); padding: 0; border-radius: 4px; }
  .name { flex: 1; min-width: 0; display: flex; align-items: center; gap: 7px; height: 100%; border: none; background: none; padding: 0 4px; text-align: left; color: var(--text-2); font-size: 13px; }
  .row .name :global(.icon) { color: var(--accent); }
  .note .name { font-size: 12.5px; }
  .note .name :global(.icon) { color: var(--text-3); flex: none; }
  .label { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .count { font-size: 11px; color: var(--text-3); padding: 0 4px; font-variant-numeric: tabular-nums; }
  .hover-btn { display: none; width: 22px; height: 22px; place-items: center; border: none; background: none; border-radius: 4px; color: var(--text-3); padding: 0; }
  .hover-btn:hover { background: var(--bg-active); color: var(--text); }
  .row:hover .hover-btn, .note:hover .hover-btn { display: grid; }
  .row:hover .count { display: none; }
  .rename { flex: 1; min-width: 0; height: 24px; margin-left: 6px; padding: 0 6px; font-size: 13px; border: 1px solid var(--accent); border-radius: 5px; background: var(--bg-input); outline: none; }
  .empty { font-size: 11.5px; color: var(--text-3); height: 24px; display: flex; align-items: center; font-style: italic; }
</style>
