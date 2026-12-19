<!-- SPDX-License-Identifier: GPL-3.0-or-later -->
<script lang="ts">
  import Icon from "./Icon.svelte";
  import FolderItem from "./FolderItem.svelte";
  import { app } from "../lib/state.svelte";
  import { api } from "../lib/api";
  import { menu, DRAG_PATH, DRAG_TURNS } from "../lib/menu.svelte";
  import { linkSelected, makeIndex, obsidianItems, sendToObsidian } from "../lib/actions";
  import type { NoteInfo } from "../lib/types";

  let { onSettings }: { onSettings: () => void } = $props();

  let query = $state("");
  let results = $state<NoteInfo[] | null>(null);
  let rootOver = $state(false);
  let timer: ReturnType<typeof setTimeout> | undefined;

  function onSearch() {
    clearTimeout(timer);
    timer = setTimeout(async () => {
      results = query.trim() ? ((await app.run(() => api.searchNotes(query))) ?? []) : null;
    }, 180);
  }

  function rootMenu(e: MouseEvent) {
    menu.show(e, [
      { label: "New folder", icon: "plus", action: () => void app.newFolder("") },
      { label: "Make index note for the library", icon: "link", action: () => void makeIndex("") },
      "sep",
      ...obsidianItems([""]),
      { label: "Show library in Finder", icon: "folder-open", action: () => void app.run(() => api.reveal("")) },
      { label: "Refresh", icon: "refresh", action: () => void app.refreshTree() },
    ]);
  }

  function dragOver(e: DragEvent) {
    const t = e.dataTransfer?.types ?? [];
    if (t.includes(DRAG_TURNS) || t.includes(DRAG_PATH)) {
      e.preventDefault();
      rootOver = true;
    }
  }

  async function drop(e: DragEvent) {
    e.preventDefault();
    rootOver = false;
    const turns = e.dataTransfer?.getData(DRAG_TURNS);
    if (turns) return app.fileTurns("", JSON.parse(turns));
    const path = e.dataTransfer?.getData(DRAG_PATH);
    if (path && path.includes("/")) {
      await app.run(() => api.moveItem(path, ""));
      await app.refreshTree();
    }
  }

  const libName = $derived(app.settings?.libraryRoot.split(/[\\/]/).filter(Boolean).pop() ?? "Library");
</script>

<aside class="library">
  <div class="top">
    <div class="brand">
      <div class="logo brand-tile"><Icon name="folder" size={15} stroke={2.2} /></div>
      <span>Claude Folders</span>
    </div>
    <button class="icon-btn" title="Settings" onclick={onSettings}><Icon name="settings" size={16} /></button>
  </div>

  <div class="search">
    <Icon name="search" size={14} />
    <input placeholder="Search notes" bind:value={query} oninput={onSearch} onkeydown={(e) => e.key === "Escape" && ((query = ""), (results = null))} />
    {#if query}<button class="icon-btn xs" onclick={() => ((query = ""), (results = null))}><Icon name="x" size={12} /></button>{/if}
  </div>

  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div class="head" class:over={rootOver} ondragover={dragOver} ondragleave={() => (rootOver = false)} ondrop={drop} oncontextmenu={rootMenu}>
    <span class="title" title={app.settings?.libraryRoot}>{libName}</span>
    <span class="grow"></span>
    <button class="icon-btn xs" title="New folder" onclick={() => app.newFolder("")}><Icon name="plus" size={14} /></button>
    <button class="icon-btn xs" title="More" onclick={rootMenu}><Icon name="more" size={16} stroke={3.2} /></button>
  </div>

  <div class="scroll">
    {#if results}
      {#each results as n (n.path)}
        <button class="result" class:active={app.view.kind === "note" && app.view.path === n.path} onclick={() => app.openNote(n.path)}>
          <Icon name="file" size={14} />
          <span class="r-title">{n.title}</span>
          <span class="r-path">{n.path.includes("/") ? n.path.slice(0, n.path.lastIndexOf("/")) : ""}</span>
        </button>
      {:else}
        <p class="hint">No notes match.</p>
      {/each}
    {:else if app.tree}
      {#each app.tree.folders as f (f.path)}
        <FolderItem node={f} />
      {/each}
      {#each app.tree.notes as n (n.path)}
        <button class="result" class:active={app.view.kind === "note" && app.view.path === n.path} onclick={() => app.openNote(n.path)} draggable="true" ondragstart={(e) => e.dataTransfer?.setData(DRAG_PATH, n.path)}>
          <Icon name="file" size={14} /><span class="r-title">{n.title}</span>
        </button>
      {/each}
      {#if app.tree.folders.length === 0 && app.tree.notes.length === 0}
        <div class="hint">
          <p>No folders yet.</p>
          <button class="btn sm" onclick={() => app.newFolder("")}><Icon name="plus" size={13} /> New folder</button>
          <p>Then drag Claude's replies onto a folder, or select them and use <b>File to…</b></p>
        </div>
      {/if}
    {/if}
  </div>

  {#if app.selectedNotes.size > 0}
    <div class="selbar">
      <span class="grow">{app.selectedNotes.size} selected</span>
      <button class="btn sm primary" disabled={app.selectedNotes.size < 2} onclick={linkSelected} title="Add [[links]] between these notes"><Icon name="link" size={13} /> Link</button>
      <button class="btn sm" onclick={() => sendToObsidian([...app.selectedNotes])} title="Send to Obsidian"><Icon name="external" size={13} /></button>
      <button class="icon-btn xs" onclick={() => (app.selectedNotes = new Set())} title="Clear selection"><Icon name="x" size={13} /></button>
    </div>
  {:else}
    <div class="tip">⌘-click notes to select and link them</div>
  {/if}
</aside>

<style>
  .library { height: 100%; display: flex; flex-direction: column; background: var(--bg-sidebar); border-right: 1px solid var(--border); min-width: 0; }
  .top { display: flex; align-items: center; justify-content: space-between; padding: 12px 10px 8px 14px; }
  .brand { display: flex; align-items: center; gap: 9px; font-family: var(--font-display); font-weight: 700; font-size: 15px; }
  .logo { width: 26px; height: 26px; border-radius: 8px; }
  .search { display: flex; align-items: center; gap: 6px; margin: 2px 10px 8px; padding: 0 8px; height: 30px; border-radius: var(--radius-sm); background: var(--bg-input); border: 1px solid var(--border); color: var(--text-3); }
  .search:focus-within { border-color: var(--accent); }
  .search input { flex: 1; min-width: 0; border: none; outline: none; background: none; font-size: 12.5px; color: var(--text); }
  .head { display: flex; align-items: center; gap: 2px; margin: 0 8px; padding: 4px 4px 4px 8px; border-radius: var(--radius-sm); }
  .head.over { background: var(--accent-soft); box-shadow: inset 0 0 0 1.5px var(--accent); }
  .title { font-size: 11px; font-weight: 650; text-transform: uppercase; letter-spacing: 0.06em; color: var(--text-3); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .icon-btn.xs { width: 24px; height: 24px; }
  .scroll { flex: 1; overflow-y: auto; padding: 2px 8px 12px; }
  .result { display: flex; align-items: center; gap: 7px; width: 100%; height: 30px; padding: 0 8px; border: none; background: none; border-radius: var(--radius-sm); text-align: left; font-size: 12.5px; color: var(--text-2); }
  .result:hover { background: var(--bg-hover); }
  .result.active { background: var(--bg-active); color: var(--text); }
  .r-title { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; flex: 1; }
  .r-path { color: var(--text-3); font-size: 11px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; max-width: 40%; }
  .hint { color: var(--text-3); font-size: 12.5px; padding: 8px; }
  .hint p { margin: 6px 0; }
  .selbar { display: flex; align-items: center; gap: 6px; padding: 8px 10px; border-top: 1px solid var(--border); font-size: 12.5px; background: var(--bg-elev); }
  .tip { padding: 8px 14px; font-size: 11px; color: var(--text-3); border-top: 1px solid var(--border); }
</style>
