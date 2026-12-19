<!-- SPDX-License-Identifier: GPL-3.0-or-later -->
<script lang="ts">
  import Icon from "./Icon.svelte";
  import { app } from "../lib/state.svelte";
  import { relTime, shortPath } from "../lib/markdown";

  let filter = $state("");
  let project = $state("");

  const projects = $derived([...new Set(app.sessions.map((s) => s.project))].sort());
  const shown = $derived(
    app.sessions.filter((s) => {
      if (project && s.project !== project) return false;
      if (!filter.trim()) return true;
      const q = filter.toLowerCase();
      return s.title.toLowerCase().includes(q) || s.project.toLowerCase().includes(q);
    }),
  );
  const current = $derived(app.view.kind === "session" ? app.view.id : null);
</script>

<section class="sessions">
  <div class="top">
    <button class="btn primary grow" onclick={() => app.newChat()}><Icon name="plus" size={15} /> New chat</button>
    <button class="icon-btn" title="Refresh" onclick={() => app.refreshSessions()}><Icon name="refresh" size={15} /></button>
  </div>
  <div class="filters">
    <input class="input" placeholder="Filter conversations" bind:value={filter} />
    {#if projects.length > 1}
      <select class="select" bind:value={project} title="Project">
        <option value="">All projects</option>
        {#each projects as p (p)}<option value={p}>{shortPath(p)}</option>{/each}
      </select>
    {/if}
  </div>
  <div class="label">Claude Code conversations</div>
  <div class="list">
    {#each shown as s (s.id)}
      <button class="item" class:on={current === s.id} onclick={() => app.openSession(s.id)}>
        <div class="t">{s.title || "(untitled)"}</div>
        <div class="meta">
          <span class="proj" title={s.project}>{shortPath(s.project)}</span>
          <span class="grow"></span>
          <span>{s.turns} {s.turns === 1 ? "turn" : "turns"}</span>
          <span>·</span>
          <span>{relTime(s.updated)}</span>
        </div>
      </button>
    {:else}
      <div class="empty">
        {#if app.sessionsLoading}
          <div class="spinner"></div>
        {:else}
          <p>No Claude Code conversations found in <code>~/.claude/projects</code> yet.</p>
          <p>Start one with <b>New chat</b>.</p>
        {/if}
      </div>
    {/each}
  </div>
</section>

<style>
  .sessions { height: 100%; display: flex; flex-direction: column; border-right: 1px solid var(--border); background: var(--bg); min-width: 0; }
  .top { display: flex; gap: 6px; padding: 12px 10px 8px; }
  .top .btn { justify-content: center; }
  .filters { display: flex; flex-direction: column; gap: 6px; padding: 0 10px 8px; }
  .filters .input, .filters .select { height: 30px; font-size: 12.5px; padding-top: 0; padding-bottom: 0; }
  .label { font-size: 11px; font-weight: 650; text-transform: uppercase; letter-spacing: 0.06em; color: var(--text-3); padding: 6px 14px; border-bottom: 1px solid var(--border); }
  .list { flex: 1; overflow-y: auto; }
  .item { display: block; width: 100%; text-align: left; padding: 9px 14px; border: none; border-bottom: 1px solid var(--border); background: none; position: relative; }
  .item:hover { background: var(--bg-hover); }
  .item.on { background: var(--bg-active); }
  .item.on::before { content: ""; position: absolute; left: 0; top: 0; bottom: 0; width: 3px; background: var(--accent); }
  .t { font-size: calc(13px * var(--text-scale)); font-weight: 550; line-height: 1.35; display: -webkit-box; -webkit-line-clamp: 2; line-clamp: 2; -webkit-box-orient: vertical; overflow: hidden; }
  .meta { display: flex; gap: 5px; margin-top: 3px; font-size: 11.5px; color: var(--text-3); }
  .proj { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; max-width: 55%; }
  .empty { padding: 20px 14px; color: var(--text-3); font-size: 12.5px; display: grid; justify-items: center; text-align: center; }
  .empty code { font-family: var(--font-mono); font-size: 11.5px; }
</style>
