<!-- SPDX-License-Identifier: GPL-3.0-or-later -->
<script lang="ts">
  import Icon from "./Icon.svelte";
  import { app } from "../lib/state.svelte";
  import { api, errorText } from "../lib/api";
  import { renderMarkdown, splitFrontMatter } from "../lib/markdown";
  import { deleteItem, sendToObsidian } from "../lib/actions";
  import type { Note, NoteInfo } from "../lib/types";

  let { path }: { path: string } = $props();

  let note = $state<Note | null>(null);
  let error = $state<string | null>(null);
  let editing = $state(false);
  let draft = $state("");
  let dirty = $derived(editing && note !== null && draft !== note.content);
  let backlinks = $state<NoteInfo[]>([]);
  let titleEdit = $state(false);
  let titleDraft = $state("");
  let linking = $state(false);
  let linkQuery = $state("");
  let linkResults = $state<NoteInfo[]>([]);

  const parts = $derived(note ? splitFrontMatter(note.content) : { fields: [], body: "" });
  const html = $derived(renderMarkdown(parts.body));
  const shownFields = $derived(parts.fields.filter(([k]) => !["title"].includes(k)));
  const folder = $derived(path.includes("/") ? path.slice(0, path.lastIndexOf("/")) : "");

  async function load() {
    error = null;
    try {
      note = await api.readNote(path);
      backlinks = await api.backlinks(path);
      if (!editing) draft = note.content;
    } catch (e) {
      error = errorText(e);
      note = null;
    }
  }

  $effect(() => {
    void path;
    void app.noteVersion;
    editing = false;
    linking = false;
    void load();
  });

  async function save() {
    if (!note) return;
    await app.run(() => api.writeNote(path, draft), "Saved");
    editing = false;
    await load();
  }

  async function rename() {
    titleEdit = false;
    const t = titleDraft.trim();
    if (!note || !t || t === note.title) return;
    const np = await app.run(() => api.renameNote(path, t));
    if (np) {
      app.noteVersion++;
      await app.refreshTree();
      app.view = { kind: "note", path: np };
    }
  }

  async function onBodyClick(e: MouseEvent) {
    const a = (e.target as HTMLElement).closest("a");
    if (!a) return;
    e.preventDefault();
    const wl = a.getAttribute("data-wikilink");
    if (wl) {
      const target = await app.run(() => api.resolveLink(wl));
      if (target) void app.openNote(target);
      else app.toast(`No note named “${wl}” in the library`, "error");
      return;
    }
    const href = a.getAttribute("href") ?? "";
    if (/^https?:/i.test(href)) void app.run(() => api.openUrl(href));
  }

  let timer: ReturnType<typeof setTimeout> | undefined;
  function searchLinks() {
    clearTimeout(timer);
    timer = setTimeout(async () => {
      linkResults = linkQuery.trim() ? ((await app.run(() => api.searchNotes(linkQuery))) ?? []).filter((n) => n.path !== path).slice(0, 12) : [];
    }, 150);
  }

  async function linkTo(other: NoteInfo) {
    linking = false;
    linkQuery = "";
    linkResults = [];
    const n = await app.run(() => api.linkNotes([path, other.path]));
    if (n !== undefined) {
      app.toast(`Linked with “${other.title}”`);
      app.noteVersion++;
    }
  }

  function focus(el: HTMLInputElement | HTMLTextAreaElement) {
    el.focus();
  }

  function fieldValue(k: string, v: string) {
    if (k === "created" || k === "turn_time") {
      const d = new Date(v);
      return isNaN(d.getTime()) ? v : d.toLocaleString();
    }
    return v;
  }
</script>

<section class="note-view">
  <header>
    <button class="icon-btn" title="Back" onclick={() => (app.session ? (app.view = { kind: "session", id: app.session.id }) : (app.view = { kind: "welcome" }))}>
      <Icon name="chevron-right" size={16} class="flip" />
    </button>
    <div class="crumbs" title={path}>
      <Icon name="folder" size={13} /> {folder || "Library"}
    </div>
    <span class="grow"></span>
    {#if editing}
      <button class="btn sm" onclick={() => { editing = false; draft = note?.content ?? ""; }}>Cancel</button>
      <button class="btn sm primary" onclick={save} disabled={!dirty}>Save</button>
    {:else}
      <div class="anchor">
        <button class="btn sm" onclick={() => (linking = !linking)} title="Add a [[link]] to another note"><Icon name="link" size={13} /> Link to…</button>
        {#if linking}
          <!-- svelte-ignore a11y_click_events_have_key_events -->
          <!-- svelte-ignore a11y_no_static_element_interactions -->
          <div class="catcher" onclick={() => (linking = false)}></div>
          <div class="pop">
            <input class="input" placeholder="Find a note to link" bind:value={linkQuery} oninput={searchLinks} use:focus onkeydown={(e) => e.key === "Escape" && (linking = false)} />
            {#each linkResults as r (r.path)}
              <button class="res" onclick={() => linkTo(r)}><Icon name="file" size={13} /><span>{r.title}</span></button>
            {/each}
            {#if linkQuery && linkResults.length === 0}<p class="muted small">No matches</p>{/if}
          </div>
        {/if}
      </div>
      <button class="btn sm" onclick={() => { draft = note?.content ?? ""; editing = true; }}><Icon name="edit" size={13} /> Edit</button>
      {#if app.settings?.obsidian.vaultPath}
        <button class="icon-btn" title="Open in Obsidian" onclick={() => app.run(() => api.openInObsidian(path))}><Icon name="eye" size={15} /></button>
      {/if}
      <button class="icon-btn" title="Send to Obsidian" onclick={() => sendToObsidian([path])}><Icon name="external" size={15} /></button>
      <button class="icon-btn" title="Show in Finder" onclick={() => app.run(() => api.reveal(path))}><Icon name="folder-open" size={15} /></button>
      <button class="icon-btn" title="Delete" onclick={() => note && deleteItem(path, false, note.title)}><Icon name="trash" size={15} /></button>
    {/if}
  </header>

  <div class="scroll">
    <div class="inner">
      {#if error}
        <div class="notice error"><Icon name="alert" size={15} /> {error}</div>
      {:else if note}
        {#if titleEdit}
          <input class="title-input" bind:value={titleDraft} use:focus onblur={rename} onkeydown={(e) => { if (e.key === "Enter") rename(); if (e.key === "Escape") titleEdit = false; }} />
        {:else}
          <!-- svelte-ignore a11y_click_events_have_key_events -->
          <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
          <h1 title="Click to rename" onclick={() => { titleDraft = note!.title; titleEdit = true; }}>{note.title}</h1>
        {/if}

        {#if editing}
          <textarea class="editor" bind:value={draft} use:focus spellcheck="false"></textarea>
        {:else}
          {#if shownFields.length}
            <dl class="props">
              {#each shownFields as [k, v] (k)}
                <dt>{k}</dt><dd>{fieldValue(k, v)}</dd>
              {/each}
            </dl>
          {/if}
          <!-- svelte-ignore a11y_click_events_have_key_events -->
          <!-- svelte-ignore a11y_no_static_element_interactions -->
          <div class="prose body" onclick={onBodyClick}>{@html html}</div>

          <div class="backlinks">
            <div class="bl-head"><Icon name="link" size={13} /> Linked from {backlinks.length} {backlinks.length === 1 ? "note" : "notes"}</div>
            {#each backlinks as b (b.path)}
              <button class="res" onclick={() => app.openNote(b.path)}><Icon name="file" size={13} /><span>{b.title}</span></button>
            {/each}
          </div>
        {/if}
      {:else}
        <div class="spinner"></div>
      {/if}
    </div>
  </div>
</section>

<style>
  .note-view { height: 100%; display: flex; flex-direction: column; min-width: 0; background: var(--bg); }
  header { display: flex; align-items: center; gap: 6px; padding: 10px 16px; border-bottom: 1px solid var(--border); min-height: 52px; box-sizing: border-box; }
  header :global(.flip) { transform: rotate(180deg); }
  .crumbs { display: inline-flex; align-items: center; gap: 5px; font-size: 12.5px; color: var(--text-3); overflow: hidden; white-space: nowrap; text-overflow: ellipsis; }
  .anchor { position: relative; }
  .catcher { position: fixed; inset: 0; z-index: 40; }
  .pop { position: absolute; right: 0; top: calc(100% + 6px); z-index: 41; width: 320px; padding: 8px; background: var(--bg-elev); border: 1px solid var(--border); border-radius: var(--radius); box-shadow: var(--shadow-lg); display: flex; flex-direction: column; gap: 2px; }
  .pop .input { height: 30px; font-size: 12.5px; margin-bottom: 4px; }
  .res { display: flex; align-items: center; gap: 7px; width: 100%; padding: 6px 8px; border: none; background: none; border-radius: var(--radius-sm); text-align: left; font-size: 13px; color: var(--text); }
  .res:hover { background: var(--bg-hover); }
  .res span { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .small { font-size: 12px; margin: 4px; }
  .scroll { flex: 1; overflow-y: auto; }
  .inner { max-width: 820px; margin: 0 auto; padding: 24px 28px 48px; }
  h1 { font-family: var(--font-display); font-size: calc(24px * var(--text-scale)); letter-spacing: -0.02em; margin: 0 0 14px; cursor: text; }
  h1:hover { text-decoration: underline dotted var(--text-3); }
  .title-input { width: 100%; font-family: var(--font-display); font-size: 22px; font-weight: 700; padding: 4px 8px; margin-bottom: 12px; border: 1px solid var(--accent); border-radius: var(--radius-sm); background: var(--bg-input); color: var(--text); outline: none; box-sizing: border-box; }
  .props { display: grid; grid-template-columns: max-content 1fr; gap: 3px 14px; margin: 0 0 18px; padding: 10px 14px; font-size: 12px; background: var(--bg-elev); border: 1px solid var(--border); border-radius: var(--radius-sm); }
  .props dt { color: var(--text-3); }
  .props dd { margin: 0; overflow-wrap: anywhere; color: var(--text-2); }
  .body { font-size: calc(14.5px * var(--text-scale)); }
  .editor { width: 100%; min-height: 60vh; box-sizing: border-box; padding: 14px; font-family: var(--font-mono); font-size: 13px; line-height: 1.55; border: 1px solid var(--border); border-radius: var(--radius-sm); background: var(--bg-input); color: var(--text); resize: vertical; outline: none; }
  .editor:focus { border-color: var(--accent); }
  .backlinks { margin-top: 32px; padding-top: 12px; border-top: 1px solid var(--border); }
  .bl-head { display: flex; align-items: center; gap: 6px; font-size: 12px; color: var(--text-3); font-weight: 600; margin-bottom: 4px; }
  .notice.error { display: flex; gap: 8px; padding: 9px 12px; border-radius: var(--radius-sm); background: color-mix(in srgb, var(--danger) 12%, transparent); color: var(--danger); }
</style>
