<!-- SPDX-License-Identifier: GPL-3.0-or-later -->
<script lang="ts">
  import { open as openDialog } from "@tauri-apps/plugin-dialog";
  import Icon from "./Icon.svelte";
  import { app, type Theme } from "../lib/state.svelte";
  import { api, errorText } from "../lib/api";
  import type { ClaudeStatus, McpTool, Settings } from "../lib/types";

  let { onClose }: { onClose: () => void } = $props();

  let s = $state<Settings>(structuredClone($state.snapshot(app.settings!)) as Settings);
  let status = $state<ClaudeStatus | null>(null);
  let testMsg = $state<{ ok: boolean; text: string } | null>(null);
  let testing = $state(false);
  let tools = $state<McpTool[]>([]);

  const themes: { id: Theme; label: string }[] = [
    { id: "system", label: "Match system" },
    { id: "light", label: "Lagoon light" },
    { id: "dark", label: "Lagoon dark" },
    { id: "tokyo-night", label: "Tokyo Night" },
    { id: "slate", label: "Slate" },
    { id: "muted-gray", label: "Muted gray" },
  ];

  $effect(() => {
    api.claudeStatus().then((r) => (status = r)).catch(() => {});
  });

  async function pick(field: "libraryRoot" | "defaultCwd" | "vault") {
    const p = await openDialog({ directory: true });
    if (typeof p !== "string") return;
    if (field === "vault") s.obsidian.vaultPath = p;
    else s[field] = p;
  }

  function libraryInVault() {
    if (!s.obsidian.vaultPath) return;
    const sep = s.obsidian.vaultPath.includes("\\") ? "\\" : "/";
    s.libraryRoot = s.obsidian.vaultPath.replace(/[\\/]$/, "") + sep + (s.obsidian.subfolder.trim() || "Claude");
  }

  async function test() {
    testing = true;
    testMsg = null;
    try {
      testMsg = { ok: true, text: await api.obsidianTest(s) };
      if (s.obsidian.method === "mcp") tools = await api.mcpListTools(s);
    } catch (e) {
      testMsg = { ok: false, text: errorText(e) };
    } finally {
      testing = false;
    }
  }

  async function save() {
    await app.run(() => app.saveSettings($state.snapshot(s) as Settings), "Settings saved");
    status = await api.claudeStatus().catch(() => null);
    onClose();
  }

  function saveUi() {
    app.applyTheme();
    app.saveUi();
  }

  const inVault = $derived(!!s.obsidian.vaultPath && s.libraryRoot.startsWith(s.obsidian.vaultPath));
</script>

<svelte:window onkeydown={(e) => e.key === "Escape" && onClose()} />

<!-- svelte-ignore a11y_click_events_have_key_events -->
<!-- svelte-ignore a11y_no_static_element_interactions -->
<div class="backdrop" onclick={onClose}>
  <div class="modal" onclick={(e) => e.stopPropagation()} role="dialog" tabindex="-1" aria-label="Settings">
    <div class="head">
      <b>Settings</b>
      <button class="icon-btn" onclick={onClose}><Icon name="x" size={15} /></button>
    </div>

    <div class="body">
      <h3>Library</h3>
      <label class="field">
        <span>Folder that holds your folders and notes</span>
        <div class="row">
          <input class="input grow" bind:value={s.libraryRoot} />
          <button class="btn" onclick={() => pick("libraryRoot")}>Choose…</button>
        </div>
        {#if inVault}<small class="ok"><Icon name="check" size={12} /> Inside your Obsidian vault — notes appear in Obsidian immediately.</small>{/if}
      </label>
      <label class="check">
        <input type="checkbox" bind:checked={s.linkFiled} />
        <span><b>Link notes filed together</b><small>Outputs from the same conversation filed in one go get [[links]] to each other.</small></span>
      </label>
      <label class="check">
        <input type="checkbox" bind:checked={s.includeSteps} />
        <span><b>Include tool steps</b><small>Add the commands and files Claude used as a “Steps” list in each note.</small></span>
      </label>

      <h3>Claude Code</h3>
      <div class="status" class:bad={status && !status.path}>
        {#if !status}
          Checking…
        {:else if status.path}
          <Icon name="check" size={13} /> {status.version ?? "claude"} · <code>{status.path}</code>
        {:else}
          <Icon name="alert" size={13} /> The <code>claude</code> command was not found. Install Claude Code or enter its path.
        {/if}
      </div>
      <label class="field">
        <span>Path to <code>claude</code> (leave empty to find it automatically)</span>
        <input class="input" bind:value={s.claudePath} placeholder="/opt/homebrew/bin/claude" />
      </label>
      <label class="field">
        <span>Default working folder for new chats</span>
        <div class="row">
          <input class="input grow" bind:value={s.defaultCwd} />
          <button class="btn" onclick={() => pick("defaultCwd")}>Choose…</button>
        </div>
      </label>
      <div class="two">
        <label class="field">
          <span>Permissions</span>
          <select class="select" bind:value={s.permissionMode}>
            <option value="default">Only the tools listed below</option>
            <option value="acceptEdits">Accept file edits</option>
            <option value="plan">Plan only (no changes)</option>
            <option value="bypassPermissions">Allow everything (careful)</option>
          </select>
        </label>
        <label class="field">
          <span>Model (optional)</span>
          <input class="input" bind:value={s.model} placeholder="default" />
        </label>
      </div>
      <label class="field">
        <span>Tools allowed without asking</span>
        <input class="input" bind:value={s.allowedTools} placeholder="Read Grep Glob WebSearch" />
        <small>The app runs Claude Code non-interactively, so it can't stop to ask. Tools listed here are allowed. Others are refused unless you change the permission mode.</small>
      </label>

      <h3>Obsidian</h3>
      <div class="two">
        <label class="field">
          <span>Vault folder</span>
          <div class="row">
            <input class="input grow" bind:value={s.obsidian.vaultPath} placeholder="~/Documents/My Vault" />
            <button class="btn" onclick={() => pick("vault")}>Choose…</button>
          </div>
        </label>
        <label class="field">
          <span>Folder inside the vault</span>
          <input class="input" bind:value={s.obsidian.subfolder} placeholder="Claude" />
        </label>
      </div>
      {#if s.obsidian.vaultPath && !inVault}
        <button class="btn sm" onclick={libraryInVault}><Icon name="folder" size={13} /> Keep the library inside this vault instead</button>
      {/if}

      <div class="field">
        <span>Send to Obsidian using</span>
        <div class="seg">
          {#each [["copy", "File copy"], ["rest", "Local REST API"], ["mcp", "MCP server"]] as [id, label] (id)}
            <button class:on={s.obsidian.method === id} onclick={() => { s.obsidian.method = id as any; testMsg = null; }}>{label}</button>
          {/each}
        </div>
      </div>

      {#if s.obsidian.method === "copy"}
        <small>Copies the notes (keeping their folders) into <b>{s.obsidian.vaultPath || "the vault"}/{s.obsidian.subfolder}</b>. This needs no plugin.</small>
      {:else if s.obsidian.method === "rest"}
        <small>Install the community plugin <b>Local REST API</b> in Obsidian, enable it, and paste its API key. Obsidian must be running.</small>
        <div class="two">
          <label class="field"><span>URL</span><input class="input" bind:value={s.obsidian.restUrl} /></label>
          <label class="field"><span>API key</span><input class="input" type="password" bind:value={s.obsidian.restKey} /></label>
        </div>
      {:else}
        <small>The app starts this MCP server and writes each note with its note-writing tool. Example: <code>npx -y @mauricio.wolff/mcp-obsidian "/path/to/vault"</code>. A server based on the REST plugin also works, e.g. <code>uvx mcp-obsidian</code>.</small>
        <label class="field"><span>Server command</span><input class="input mono" bind:value={s.obsidian.mcpCommand} placeholder="npx -y @mauricio.wolff/mcp-obsidian /Users/me/Vault" /></label>
        <label class="field">
          <span>Tool to call (empty = detect)</span>
          {#if tools.length}
            <select class="select" bind:value={s.obsidian.mcpTool}>
              <option value="">Detect automatically</option>
              {#each tools.filter((t) => t.pathArg && t.contentArg) as t (t.name)}<option value={t.name}>{t.name}</option>{/each}
            </select>
          {:else}
            <input class="input" bind:value={s.obsidian.mcpTool} placeholder="write_note" />
          {/if}
        </label>
      {/if}
      <div class="row">
        <button class="btn sm" onclick={test} disabled={testing}>{#if testing}<div class="spinner"></div>{/if} Test connection</button>
        {#if testMsg}<span class="msg" class:bad={!testMsg.ok}>{testMsg.text}</span>{/if}
      </div>

      <h3>Appearance</h3>
      <div class="two">
        <label class="field">
          <span>Theme</span>
          <select class="select" bind:value={app.ui.theme} onchange={saveUi}>
            {#each themes as t (t.id)}<option value={t.id}>{t.label}</option>{/each}
          </select>
        </label>
        <label class="field">
          <span>Text size · {Math.round(app.ui.textScale * 100)}%</span>
          <input type="range" min="0.8" max="1.5" step="0.05" bind:value={app.ui.textScale} oninput={saveUi} />
        </label>
      </div>
    </div>

    <div class="foot">
      <button class="btn" onclick={onClose}>Cancel</button>
      <button class="btn primary" onclick={save}>Save</button>
    </div>
  </div>
</div>

<style>
  .backdrop { position: fixed; inset: 0; background: rgba(0, 0, 0, 0.35); display: grid; place-items: center; z-index: 60; }
  .modal { width: min(680px, 94vw); max-height: 90vh; display: flex; flex-direction: column; background: var(--bg-elev); border: 1px solid var(--border); border-radius: var(--radius); box-shadow: var(--shadow-lg); }
  .head, .foot { display: flex; align-items: center; justify-content: space-between; padding: 12px 18px; }
  .head { border-bottom: 1px solid var(--border); }
  .foot { border-top: 1px solid var(--border); justify-content: flex-end; gap: 8px; }
  .body { overflow-y: auto; padding: 4px 20px 18px; display: flex; flex-direction: column; gap: 10px; }
  h3 { font-size: 11px; font-weight: 700; text-transform: uppercase; letter-spacing: 0.06em; color: var(--text-3); margin: 16px 0 0; }
  .two { display: grid; grid-template-columns: 1fr 1fr; gap: 10px; }
  .field { margin: 0; }
  small { color: var(--text-3); font-size: 11.5px; line-height: 1.45; }
  small code, .status code { font-family: var(--font-mono); font-size: 11px; }
  .ok { color: var(--success, #16a34a); display: inline-flex; align-items: center; gap: 4px; }
  .status { font-size: 12.5px; padding: 8px 10px; border-radius: var(--radius-sm); background: var(--bg-hover); display: flex; align-items: center; gap: 6px; flex-wrap: wrap; }
  .status.bad { color: var(--danger); }
  .seg { display: inline-flex; border: 1px solid var(--border); border-radius: var(--radius-sm); overflow: hidden; width: fit-content; }
  .seg button { border: none; background: none; padding: 6px 14px; font-size: 12.5px; color: var(--text-2); }
  .seg button + button { border-left: 1px solid var(--border); }
  .seg button.on { background: var(--accent-soft); color: var(--text); font-weight: 600; }
  .mono { font-family: var(--font-mono); font-size: 12px; }
  .msg { font-size: 12.5px; color: var(--success, #16a34a); }
  .msg.bad { color: var(--danger); }
  input[type="range"] { accent-color: var(--accent); }
</style>
