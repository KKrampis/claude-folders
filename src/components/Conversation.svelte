<!-- SPDX-License-Identifier: GPL-3.0-or-later -->
<script lang="ts">
  import { open as openDialog } from "@tauri-apps/plugin-dialog";
  import Icon from "./Icon.svelte";
  import TurnCard from "./TurnCard.svelte";
  import FilePicker from "./FilePicker.svelte";
  import { app } from "../lib/state.svelte";
  import { shortPath } from "../lib/markdown";

  let draft = $state("");
  let scroller: HTMLDivElement | undefined = $state();
  let picking = $state(false);
  let newCwd = $state("");

  const s = $derived(app.session);
  const isNew = $derived(app.view.kind === "new");
  const cwd = $derived(isNew ? newCwd : (s?.cwd ?? ""));
  const live = $derived(app.live);
  const turns = $derived(s?.turns ?? []);
  const allSelected = $derived(turns.length > 0 && app.selectedTurns.size === turns.length);

  $effect(() => {
    if (app.view.kind === "new") newCwd = app.view.cwd;
  });

  // Follow the conversation to the bottom when it changes.
  $effect(() => {
    void turns.length;
    void (live && app.liveText(live).length);
    requestAnimationFrame(() => scroller && (scroller.scrollTop = scroller.scrollHeight));
  });

  async function chooseCwd() {
    const p = await openDialog({ directory: true, title: "Folder Claude Code works in", defaultPath: newCwd || undefined });
    if (typeof p === "string") newCwd = p;
  }

  async function send() {
    const text = draft.trim();
    if (!text || app.running || !cwd) return;
    draft = "";
    await app.send(text, cwd);
  }

  function onKey(e: KeyboardEvent) {
    if (e.key === "Enter" && !e.shiftKey && !e.isComposing) {
      e.preventDefault();
      void send();
    }
  }

  function selectAll() {
    app.selectedTurns = allSelected ? new Set() : new Set(turns.map((t) => t.id));
  }
</script>

<section class="conv">
  <header>
    {#if isNew}
      <div class="title">New chat</div>
      <button class="cwd" onclick={chooseCwd} title="Choose the folder Claude Code works in">
        <Icon name="folder-open" size={13} /> {newCwd ? shortPath(newCwd) : "Choose folder…"}
      </button>
    {:else if s}
      <div class="title" title={s.title}>{s.title || "Conversation"}</div>
      <span class="cwd static" title={s.cwd}><Icon name="folder" size={13} /> {shortPath(s.cwd || s.project)}</span>
      {#if turns.length}
        <button class="btn ghost sm" onclick={selectAll}>{allSelected ? "Select none" : "Select all"}</button>
      {/if}
    {:else if app.sessionError}
      <div class="title">Conversation</div>
    {:else}
      <div class="spinner"></div>
    {/if}
  </header>

  <div class="scroll" bind:this={scroller}>
    <div class="inner">
      {#if app.sessionError && !isNew}
        <div class="notice error"><Icon name="alert" size={15} /> {app.sessionError}</div>
      {/if}
      {#if isNew && !live}
        <div class="intro">
          <div class="big brand-tile"><Icon name="sparkle" size={28} /></div>
          <h2>Chat with Claude Code</h2>
          <p class="muted">Claude works in <b>{newCwd ? shortPath(newCwd) : "the folder you choose"}</b>. Each reply can be filed into a folder as a Markdown note.</p>
        </div>
      {/if}
      {#each turns as t (t.id)}
        <TurnCard id={t.id} prompt={t.prompt} output={t.output} steps={t.steps} timestamp={t.timestamp} />
      {/each}
      {#if live}
        <TurnCard prompt={live.prompt} output={app.liveText(live)} steps={live.steps} live={!live.error} />
        {#if live.error}
          <div class="notice error">
            <Icon name="alert" size={15} />
            <span class="grow">{live.error}</span>
            <button class="btn sm" onclick={() => { draft = live!.prompt; app.dismissLive(); }}>Edit &amp; retry</button>
          </div>
        {/if}
      {/if}
    </div>
  </div>

  {#if app.selectedTurns.size > 0}
    <div class="selbar">
      <span><b>{app.selectedTurns.size}</b> {app.selectedTurns.size === 1 ? "output" : "outputs"} selected</span>
      <span class="muted small">— drag onto a folder, or</span>
      <span class="grow"></span>
      <div class="anchor">
        <button class="btn sm primary" onclick={() => (picking = !picking)}><Icon name="folder" size={13} /> File to…</button>
        {#if picking}
          <FilePicker up onClose={() => (picking = false)} onPick={(f) => { picking = false; void app.fileTurns(f, [...app.selectedTurns]); }} />
        {/if}
      </div>
      <button class="icon-btn" title="Clear selection" onclick={() => (app.selectedTurns = new Set())}><Icon name="x" size={14} /></button>
    </div>
  {/if}

  <div class="composer">
    <div class="box">
      <textarea
        bind:value={draft}
        onkeydown={onKey}
        rows="1"
        placeholder={cwd ? (isNew ? "Ask Claude Code…" : "Continue this conversation…") : "Choose a folder first"}
        disabled={!cwd}
      ></textarea>
      {#if app.running}
        <button class="send stop" title="Stop" onclick={() => app.stop()}><Icon name="stop" size={14} /></button>
      {:else}
        <button class="send" title="Send (Enter)" disabled={!draft.trim() || !cwd} onclick={send}><Icon name="arrow-up" size={16} stroke={2.4} /></button>
      {/if}
    </div>
    <div class="hint">Enter to send · Shift+Enter for a new line · runs <code>claude</code> in {cwd ? shortPath(cwd) : "…"}</div>
  </div>
</section>

<style>
  .conv { height: 100%; display: flex; flex-direction: column; min-width: 0; background: var(--bg); }
  header { display: flex; align-items: center; gap: 10px; padding: 10px 20px; border-bottom: 1px solid var(--border); min-height: 52px; box-sizing: border-box; }
  .title { font-family: var(--font-display); font-weight: 700; font-size: 15px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; flex: 1; min-width: 0; }
  .cwd { display: inline-flex; align-items: center; gap: 5px; font-size: 12px; color: var(--text-2); border: 1px solid var(--border); background: var(--bg-elev); border-radius: 12px; padding: 3px 10px; max-width: 40%; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  button.cwd:hover { border-color: var(--accent); }
  .cwd.static { background: none; }
  .scroll { flex: 1; overflow-y: auto; position: relative; }
  .inner { max-width: 880px; margin: 0 auto; padding: 20px 24px 12px; }
  .intro { text-align: center; padding: 60px 20px 30px; }
  .big { width: 60px; height: 60px; margin: 0 auto; border-radius: 18px; box-shadow: 0 8px 30px var(--accent-glow); }
  .intro h2 { font-family: var(--font-display); margin: 16px 0 6px; }
  .notice { display: flex; align-items: center; gap: 8px; padding: 9px 12px; border-radius: var(--radius-sm); font-size: 13px; margin-bottom: 16px; }
  .notice.error { background: color-mix(in srgb, var(--danger) 12%, transparent); color: var(--danger); white-space: pre-wrap; }
  .selbar { display: flex; align-items: center; gap: 8px; margin: 0 auto; width: min(880px, 100%); box-sizing: border-box; padding: 8px 24px; font-size: 13px; border-top: 1px solid var(--border); }
  .small { font-size: 12px; }
  .anchor { position: relative; }
  .composer { padding: 8px 24px 14px; max-width: 880px; width: 100%; margin: 0 auto; box-sizing: border-box; }
  .box { display: flex; align-items: flex-end; gap: 8px; padding: 8px 8px 8px 14px; background: var(--bg-elev); border: 1px solid var(--border); border-radius: 14px; box-shadow: var(--shadow); }
  .box:focus-within { border-color: var(--accent); box-shadow: 0 0 0 3px var(--accent-soft); }
  textarea { flex: 1; resize: none; border: none; outline: none; background: none; font: inherit; font-size: calc(14px * var(--text-scale)); line-height: 1.5; max-height: 220px; field-sizing: content; min-height: 24px; color: var(--text); }
  .send { flex: none; width: 34px; height: 34px; border-radius: 10px; border: none; background: var(--gradient); color: #fff; display: grid; place-items: center; }
  .send:disabled { opacity: 0.4; }
  .send.stop { background: var(--text); color: var(--bg); }
  .hint { font-size: 11px; color: var(--text-3); margin: 6px 4px 0; }
  .hint code { font-family: var(--font-mono); }
</style>
