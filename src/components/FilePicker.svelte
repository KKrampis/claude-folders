<!-- SPDX-License-Identifier: GPL-3.0-or-later -->
<script lang="ts">
  import Icon from "./Icon.svelte";
  import { app } from "../lib/state.svelte";

  let { onPick, onClose, up = false }: { onPick: (folder: string) => void; onClose: () => void; up?: boolean } = $props();

  let filter = $state("");
  let newName = $state("");
  let creating = $state(false);

  const folders = $derived(app.folders.filter((f) => !filter || f.path.toLowerCase().includes(filter.toLowerCase())));

  async function create() {
    const name = newName.trim();
    if (!name) return;
    const p = await app.newFolder("", name);
    if (p !== undefined) onPick(p);
  }

  function focus(el: HTMLInputElement) {
    el.focus();
  }
</script>

<svelte:window onkeydown={(e) => e.key === "Escape" && onClose()} />

<!-- svelte-ignore a11y_click_events_have_key_events -->
<!-- svelte-ignore a11y_no_static_element_interactions -->
<div class="catcher" onclick={onClose}></div>
<div class="picker" class:up role="dialog" aria-label="Choose a folder">
  <div class="head">File to folder</div>
  {#if app.folders.length > 6}
    <input class="input" placeholder="Find folder" bind:value={filter} use:focus />
  {/if}
  <div class="list">
    {#if app.lastFolder && app.folders.some((f) => f.path === app.lastFolder) && !filter}
      <button class="f recent" onclick={() => onPick(app.lastFolder)}>
        <Icon name="folder" size={14} /><span class="n">{app.lastFolder}</span><span class="tag">last used</span>
      </button>
    {/if}
    {#each folders as f (f.path)}
      <button class="f" style:padding-left="{10 + f.depth * 14}px" onclick={() => onPick(f.path)}>
        <Icon name="folder" size={14} /><span class="n">{filter ? f.path : f.name}</span>
      </button>
    {/each}
    {#if app.folders.length === 0}
      <p class="none">No folders yet — create one below.</p>
    {/if}
  </div>
  {#if creating}
    <div class="new">
      <input class="input" placeholder="Folder name" bind:value={newName} use:focus onkeydown={(e) => e.key === "Enter" && create()} />
      <button class="btn sm primary" onclick={create} disabled={!newName.trim()}>Create &amp; file</button>
    </div>
  {:else}
    <button class="f add" onclick={() => (creating = true)}><Icon name="plus" size={14} /><span class="n">New folder…</span></button>
  {/if}
</div>

<style>
  .catcher { position: fixed; inset: 0; z-index: 40; }
  .picker {
    position: absolute; right: 0; top: calc(100% + 6px); z-index: 41; width: 300px;
    background: var(--bg-elev); border: 1px solid var(--border); border-radius: var(--radius); box-shadow: var(--shadow-lg);
    padding: 8px; display: flex; flex-direction: column; gap: 6px;
  }
  .picker.up { top: auto; bottom: calc(100% + 6px); }
  .head { font-size: 11px; font-weight: 650; text-transform: uppercase; letter-spacing: 0.06em; color: var(--text-3); padding: 2px 4px; }
  .input { height: 30px; font-size: 12.5px; }
  .list { max-height: 300px; overflow-y: auto; display: flex; flex-direction: column; }
  .f { display: flex; align-items: center; gap: 8px; height: 30px; padding: 0 10px; border: none; background: none; border-radius: var(--radius-sm); text-align: left; font-size: 13px; color: var(--text); }
  .f:hover { background: var(--bg-hover); }
  .f :global(.icon) { color: var(--accent); flex: none; }
  .n { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; flex: 1; }
  .tag { font-size: 10.5px; color: var(--text-3); }
  .recent { border-bottom: 1px solid var(--border); border-radius: var(--radius-sm) var(--radius-sm) 0 0; margin-bottom: 2px; }
  .add { color: var(--text-2); border-top: 1px solid var(--border); border-radius: 0 0 var(--radius-sm) var(--radius-sm); }
  .new { display: flex; gap: 6px; }
  .none { font-size: 12px; color: var(--text-3); margin: 6px 4px; }
</style>
