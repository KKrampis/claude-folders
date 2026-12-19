<!-- SPDX-License-Identifier: GPL-3.0-or-later -->
<script lang="ts">
  import Icon from "./Icon.svelte";
  import FilePicker from "./FilePicker.svelte";
  import { app } from "../lib/state.svelte";
  import { renderMarkdown } from "../lib/markdown";
  import { DRAG_TURNS } from "../lib/menu.svelte";
  import type { Step } from "../lib/types";

  let {
    id = null,
    prompt,
    output,
    steps,
    timestamp = "",
    live = false,
  }: { id?: string | null; prompt: string; output: string; steps: Step[]; timestamp?: string; live?: boolean } = $props();

  let picking = $state(false);
  let showSteps = $state(false);
  let copied = $state(false);
  let promptOpen = $state(false);

  const selected = $derived(id !== null && app.selectedTurns.has(id));
  const html = $derived(renderMarkdown(output));
  const longPrompt = $derived(prompt.length > 420 || prompt.split("\n").length > 8);

  function toggle() {
    if (id === null) return;
    const s = new Set(app.selectedTurns);
    if (s.has(id)) s.delete(id);
    else s.add(id);
    app.selectedTurns = s;
  }

  function dragStart(e: DragEvent) {
    if (id === null) return;
    const ids = selected ? [...app.selectedTurns] : [id];
    e.dataTransfer?.setData(DRAG_TURNS, JSON.stringify(ids));
    e.dataTransfer!.effectAllowed = "copy";
  }

  async function copy() {
    await navigator.clipboard.writeText(output);
    copied = true;
    setTimeout(() => (copied = false), 1400);
  }

  function onBodyClick(e: MouseEvent) {
    const a = (e.target as HTMLElement).closest("a");
    if (!a) return;
    e.preventDefault();
    const href = a.getAttribute("href") ?? "";
    if (/^https?:/i.test(href)) void app.run(() => import("../lib/api").then((m) => m.api.openUrl(href)));
  }

  const time = $derived(timestamp ? new Date(timestamp).toLocaleString(undefined, { month: "short", day: "numeric", hour: "2-digit", minute: "2-digit" }) : "");
</script>

<div class="turn" class:selected>
  <div class="prompt-row">
    <div class="prompt" class:clamped={longPrompt && !promptOpen}>{prompt}</div>
    {#if longPrompt}
      <button class="more" onclick={() => (promptOpen = !promptOpen)}>{promptOpen ? "Show less" : "Show all"}</button>
    {/if}
  </div>

  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div class="out" draggable={!live && id !== null} ondragstart={dragStart}>
    <div class="bar">
      {#if !live && id !== null}
        <label class="check" title="Select to file several at once">
          <input type="checkbox" checked={selected} onchange={toggle} />
        </label>
      {/if}
      <span class="who"><Icon name="sparkle" size={13} /> Claude</span>
      {#if time}<span class="time">{time}</span>{/if}
      {#if steps.length}
        <button class="chip" onclick={() => (showSteps = !showSteps)} title="Tool calls in this turn">
          {steps.length} {steps.length === 1 ? "step" : "steps"} <Icon name={showSteps ? "chevron-down" : "chevron-right"} size={11} />
        </button>
      {/if}
      <span class="grow"></span>
      {#if live}
        <span class="running"><div class="spinner"></div> working…</span>
      {:else if id !== null}
        <button class="icon-btn sm" title="Copy" onclick={copy}><Icon name={copied ? "check" : "copy"} size={14} /></button>
        <div class="anchor">
          <button class="btn sm" onclick={() => (picking = !picking)} title="File this output into a folder (or drag it onto a folder)">
            <Icon name="folder" size={13} /> File to…
          </button>
          {#if picking}
            <FilePicker onClose={() => (picking = false)} onPick={(f) => { picking = false; void app.fileTurns(f, selected ? [...app.selectedTurns] : [id!]); }} />
          {/if}
        </div>
      {/if}
    </div>

    {#if showSteps}
      <ul class="steps">
        {#each steps as s, i (i)}
          <li><b>{s.tool}</b> <code>{s.summary}</code></li>
        {/each}
      </ul>
    {/if}

    <!-- svelte-ignore a11y_click_events_have_key_events -->
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div class="prose body" onclick={onBodyClick}>
      {#if output.trim()}
        {@html html}
      {:else if live}
        <p class="muted">Thinking…</p>
      {:else}
        <p class="muted"><i>No text output in this turn.</i></p>
      {/if}
    </div>
  </div>
</div>

<style>
  .turn { margin-bottom: 22px; }
  .prompt-row { display: flex; flex-direction: column; align-items: flex-end; margin-bottom: 8px; }
  .prompt {
    max-width: 82%; padding: 10px 14px; border-radius: 14px 14px 4px 14px;
    background: var(--bg-active); white-space: pre-wrap; overflow-wrap: anywhere;
    font-size: calc(14px * var(--text-scale)); line-height: 1.5;
  }
  .prompt.clamped { max-height: 9.5em; overflow: hidden; -webkit-mask-image: linear-gradient(#000 70%, transparent); mask-image: linear-gradient(#000 70%, transparent); }
  .more { border: none; background: none; color: var(--accent); font-size: 12px; padding: 4px 6px; }
  .out { background: var(--bg-elev); border: 1px solid var(--border); border-radius: var(--radius); box-shadow: var(--shadow); transition: box-shadow 0.12s, border-color 0.12s; }
  .turn.selected .out { border-color: var(--accent); box-shadow: 0 0 0 3px var(--accent-soft); }
  .out[draggable="true"] { cursor: grab; }
  .bar { display: flex; align-items: center; gap: 8px; padding: 8px 10px 6px 12px; border-bottom: 1px solid var(--border); font-size: 12px; color: var(--text-3); }
  .check { display: flex; align-items: center; cursor: pointer; }
  .check input { width: 15px; height: 15px; accent-color: var(--accent); cursor: pointer; }
  .who { display: inline-flex; align-items: center; gap: 5px; font-weight: 650; color: var(--text-2); }
  .who :global(.icon) { color: var(--accent); }
  .chip { display: inline-flex; align-items: center; gap: 3px; border: 1px solid var(--border); background: none; border-radius: 10px; padding: 1px 8px; font-size: 11px; color: var(--text-3); }
  .chip:hover { color: var(--text); }
  .running { display: inline-flex; align-items: center; gap: 6px; }
  .running .spinner { width: 12px; height: 12px; }
  .anchor { position: relative; }
  .icon-btn.sm { width: 28px; height: 28px; }
  .steps { margin: 0; padding: 8px 14px 8px 30px; border-bottom: 1px solid var(--border); font-size: 12px; color: var(--text-2); max-height: 220px; overflow-y: auto; }
  .steps li { margin: 2px 0; overflow-wrap: anywhere; }
  .steps code { font-family: var(--font-mono); font-size: 11.5px; color: var(--text-3); }
  .body { padding: 6px 18px 10px; cursor: auto; font-size: calc(14.5px * var(--text-scale)); }
</style>
