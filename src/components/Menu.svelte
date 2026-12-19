<!-- SPDX-License-Identifier: GPL-3.0-or-later -->
<script lang="ts">
  import Icon from "./Icon.svelte";
  import { menu } from "../lib/menu.svelte";

  let el: HTMLDivElement | undefined = $state();
  let pos = $state({ x: 0, y: 0 });

  $effect(() => {
    const m = menu.open;
    if (!m || !el) return;
    const w = el.offsetWidth;
    const h = el.offsetHeight;
    pos = { x: Math.min(m.x, window.innerWidth - w - 8), y: m.y + h > window.innerHeight - 8 ? Math.max(8, m.y - h) : m.y };
  });
</script>

<svelte:window onkeydown={(e) => e.key === "Escape" && menu.close()} onblur={() => menu.close()} />

{#if menu.open}
  <!-- svelte-ignore a11y_click_events_have_key_events -->
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div class="catcher" onclick={() => menu.close()} oncontextmenu={(e) => { e.preventDefault(); menu.close(); }}></div>
  <div class="menu" bind:this={el} style:left="{pos.x}px" style:top="{pos.y}px" role="menu">
    {#each menu.open.items as it, i (i)}
      {#if it === "sep"}
        <div class="sep"></div>
      {:else}
        <button class="mi" class:danger={it.danger} disabled={it.disabled} role="menuitem" onclick={() => { menu.close(); it.action(); }}>
          {#if it.icon}<Icon name={it.icon as any} size={14} />{:else}<span class="pad"></span>{/if}
          {it.label}
        </button>
      {/if}
    {/each}
  </div>
{/if}

<style>
  .catcher { position: fixed; inset: 0; z-index: 90; }
  .menu {
    position: fixed; z-index: 91; min-width: 200px; padding: 5px;
    background: var(--bg-elev); border: 1px solid var(--border); border-radius: var(--radius); box-shadow: var(--shadow-lg);
  }
  .mi { display: flex; align-items: center; gap: 9px; width: 100%; padding: 6px 10px; border: none; background: none; border-radius: var(--radius-sm); font-size: 13px; text-align: left; color: var(--text); }
  .mi:hover:not(:disabled) { background: var(--bg-hover); }
  .mi:disabled { opacity: 0.45; }
  .mi.danger { color: var(--danger); }
  .pad { width: 14px; }
  .sep { height: 1px; background: var(--border); margin: 4px 6px; }
</style>
