<!-- SPDX-License-Identifier: GPL-3.0-or-later -->
<script lang="ts">
  import { onMount } from "svelte";
  import Icon from "./components/Icon.svelte";
  import Library from "./components/Library.svelte";
  import Sessions from "./components/Sessions.svelte";
  import Conversation from "./components/Conversation.svelte";
  import NoteView from "./components/NoteView.svelte";
  import Settings from "./components/Settings.svelte";
  import Menu from "./components/Menu.svelte";
  import { app } from "./lib/state.svelte";

  let settingsOpen = $state(false);

  onMount(() => {
    void app.init();
    const onFocus = () => {
      // Pick up notes edited in Obsidian or Finder, and new CLI sessions.
      void app.refreshTree();
      void app.refreshSessions();
    };
    window.addEventListener("focus", onFocus);
    return () => window.removeEventListener("focus", onFocus);
  });

  function onKey(e: KeyboardEvent) {
    const mod = e.metaKey || e.ctrlKey;
    if (mod && e.key.toLowerCase() === "n") {
      e.preventDefault();
      app.newChat();
    } else if (mod && e.key === ",") {
      e.preventDefault();
      settingsOpen = true;
    } else if (mod && (e.key === "=" || e.key === "-" || e.key === "0")) {
      e.preventDefault();
      const v = e.key === "0" ? 1 : app.ui.textScale + (e.key === "-" ? -0.1 : 0.1);
      app.ui.textScale = Math.round(Math.min(1.5, Math.max(0.8, v)) * 100) / 100;
      app.applyTheme();
      app.saveUi();
    } else if (e.key === "Escape" && app.selectedTurns.size) {
      app.selectedTurns = new Set();
    }
  }
</script>

<svelte:window onkeydown={onKey} />

<div class="shell">
  <Library onSettings={() => (settingsOpen = true)} />
  <Sessions />
  <main>
    {#if app.view.kind === "note"}
      <NoteView path={app.view.path} />
    {:else if app.view.kind === "session" || app.view.kind === "new"}
      <Conversation />
    {:else}
      <div class="welcome">
        <div class="big brand-tile"><Icon name="folder" size={32} stroke={1.8} /></div>
        <h1>Claude Folders</h1>
        <p class="muted">Chat with Claude Code, or open a past conversation, and file Claude's replies into folders as Markdown notes.</p>
        <div class="row center">
          <button class="btn primary" onclick={() => app.newChat()}><Icon name="plus" size={15} /> New chat</button>
          <button class="btn" onclick={() => app.newFolder("")}><Icon name="folder" size={15} /> New folder</button>
        </div>
        <ol class="how">
          <li>Pick a conversation on the left (or start a new chat).</li>
          <li>Drag any reply onto a folder, or tick several and click <b>File to…</b></li>
          <li>Rename, nest and reorganize folders; link notes with <b>[[wikilinks]]</b>.</li>
          <li>Keep the library in your Obsidian vault, or send notes there.</li>
        </ol>
      </div>
    {/if}
  </main>
</div>

{#if settingsOpen && app.settings}
  <Settings onClose={() => (settingsOpen = false)} />
{/if}

<Menu />

<div class="toasts">
  {#each app.toasts as t (t.id)}
    <div class="toast" class:error={t.kind === "error"}>{t.text}</div>
  {/each}
</div>

<style>
  .shell { height: 100%; display: grid; grid-template-rows: minmax(0, 1fr); grid-template-columns: 270px 300px minmax(0, 1fr); }
  .shell > :global(*) { min-height: 0; }
  main { min-width: 0; height: 100%; }
  .welcome { height: 100%; display: flex; flex-direction: column; align-items: center; justify-content: center; text-align: center; padding: 32px; }
  .big { width: 68px; height: 68px; border-radius: 20px; box-shadow: 0 10px 34px var(--accent-glow); }
  .welcome h1 { font-family: var(--font-display); font-size: 26px; margin: 18px 0 6px; }
  .welcome p { max-width: 460px; margin: 0 0 20px; }
  .center { justify-content: center; }
  .how { text-align: left; margin: 28px 0 0; padding: 14px 18px 14px 34px; max-width: 460px; background: var(--bg-elev); border: 1px solid var(--border); border-radius: var(--radius); font-size: 13px; color: var(--text-2); line-height: 1.7; }
  .toasts { position: fixed; bottom: 18px; left: 50%; transform: translateX(-50%); display: grid; gap: 8px; z-index: 95; }
  .toast { background: var(--text); color: var(--bg); padding: 8px 14px; border-radius: var(--radius-sm); font-size: 13px; box-shadow: var(--shadow-lg); max-width: 560px; }
  .toast.error { background: var(--danger); color: #fff; }
</style>
