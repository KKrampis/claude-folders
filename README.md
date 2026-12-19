# Claude Folders

A small desktop app for keeping the good parts of your Claude Code conversations. You can chat with
[Claude Code](https://docs.claude.com/en/docs/claude-code/overview) or open a past session, then file any **whole
turn output** (Claude's complete reply to one prompt) into folders as **Markdown notes**. Create, rename, nest,
move and link those folders and notes. They are plain `.md` files, so they work in Obsidian, Finder, git or any editor.

Built with [Tauri 2](https://tauri.app): a Rust core and the system web view, so the app is only a few MB. Released
under the GPLv3 for educational and hobbyist use, as-is (see [License and disclaimer](#license-and-disclaimer)).

| File replies into folders | Linked notes, Obsidian-style | Live chat through Claude Code |
| --- | --- | --- |
| ![Filing](docs/screenshots/filing.png) | ![Note](docs/screenshots/note.png) | ![Chat](docs/screenshots/chat.png) |

## What it does

- **Chat with Claude Code inside the app.** Pick a working folder and type. The app runs your installed `claude` CLI
  and streams the reply. Follow-up prompts continue the same session (`--resume`).
- **Open past sessions.** Every conversation Claude Code saved in `~/.claude/projects` is listed, newest first,
  filterable by project. Each one is shown as turns: your prompt plus Claude's whole answer, with tool steps folded away.
  You can continue any of them.
- **File outputs into folders.** Drag a reply onto a folder, or tick several replies and click **File to…**. Each one
  becomes a note:

  ```markdown
  ---
  title: "Summarize the trade-offs in three bullets"
  created: "2026-12-19T11:56:59Z"
  source: claude-code
  session: "27d40fc8-…"
  session_title: "Single-cell clustering pipeline"
  project: "/Users/me/research/scrnaseq"
  model: "claude-opus-5-5"
  tags: [claude-code]
  ---

  > [!question] Prompt
  > Summarize the trade-offs in three bullets for my lab notes.

  - **Low resolution** …

  ## Related

  - [[Can you write a function that runs the sweep]]
  ```

- **Organize.** Create folders and subfolders, rename them (double-click or right-click), drag notes and folders
  around, delete to the Trash. You can search the text of every note.
- **Link notes with `[[wikilinks]]`** so they appear connected in Obsidian's graph and backlinks:
  - outputs filed together from the same conversation link to each other automatically (you can turn this off);
  - ⌘-click several notes and press **Link**, or use **Link to…** on a note, to add a `## Related` section;
  - **Make index note** on a folder writes `Index – Folder.md`, which links to every note and subfolder;
  - renaming a note updates every link to it, the way Obsidian does;
  - links are clickable inside the app, and each note shows its backlinks.
- **Edit notes** in place (Markdown source) and preview them with Obsidian-style callouts.

## Obsidian

There are two ways to get notes into a vault:

1. **Keep the library inside the vault** (simplest). In Settings, choose your vault and click *Keep the library inside
   this vault*. Every note you file appears in Obsidian immediately, and **Open in Obsidian** jumps straight to it.
2. **Send to Obsidian** a note, a selection or a whole folder, by one of three methods:
   - **File copy**: copies the notes, keeping their folders, into `<vault>/<subfolder>`. No plugin needed.
   - **Local REST API**: install the community plugin *Local REST API*, enable it, and paste its key. Notes are
     written through `PUT /vault/…` while Obsidian is running.
   - **MCP server**: the app starts any Obsidian MCP server over stdio, lists its tools, picks the one that writes
     notes (or the one you name), and calls it for each note. Examples:
     - `npx -y @mauricio.wolff/mcp-obsidian "/path/to/vault"` (works on the vault files directly)
     - `uvx mcp-obsidian` (goes through the Local REST API; set `OBSIDIAN_API_KEY` in your shell profile)

     **Test connection** shows which tool will be used.

## Claude Code settings

The app runs Claude Code non-interactively (`claude -p --output-format stream-json`), so Claude can't stop to ask
for permission in the middle of a reply. In Settings you choose:

- **Tools allowed without asking**: default `Read Grep Glob WebSearch WebFetch`.
- **Permission mode**: *Only the tools listed*, *Accept file edits*, *Plan only*, or *Allow everything*. Use the last
  one with care.
- **Model**, and the **default working folder** for new chats.

The app finds `claude` through your login shell's `PATH` (Homebrew, npm-global, `~/.claude/local` and so on). If it
can't, set the path to the `claude` executable in Settings. Claude Code must already be installed and signed in.

## Install

Builds come from GitHub Actions. Go to [Actions](https://github.com/KKrampis/claude-folders/actions), open the latest
run and download `claude-folders-macos-latest`. It's a universal build for Apple Silicon and Intel. The Linux
packages are in `claude-folders-ubuntu-22.04`.

The macOS app is not signed, so clear the quarantine flag once after copying it to Applications:

```sh
xattr -cr "/Applications/Claude Folders.app"
```

## Keyboard

| Key | Action |
| --- | --- |
| `Enter` / `Shift+Enter` | send / new line |
| `⌘N` | new chat |
| `⌘,` | settings |
| `⌘+` `⌘−` `⌘0` | text size |
| `⌘`-click | select notes (to link or send several at once) |
| `Esc` | clear the selection |

## Develop

```sh
npm install
npm run app:dev       # run with hot reload
npm run check && npm test && cargo test --manifest-path src-tauri/Cargo.toml
npm run app:build     # installers for this OS
```

```
src-tauri/src/
  sessions.rs   reads ~/.claude/projects/*.jsonl and groups entries into turns
  claude.rs     runs `claude -p … stream-json`, finds the CLI via the login-shell PATH
  library.rs    folders and notes on disk, wikilinks, related sections, index notes, rename-with-links
  obsidian.rs   copy / Local REST API / MCP (stdio JSON-RPC) transfer
  settings.rs   settings.json in the app config folder
src/
  components/   Library tree, Sessions, Conversation + TurnCard, NoteView, Settings
  lib/          state, markdown rendering (marked + DOMPurify, wikilinks, callouts)
```

## License and disclaimer

This program is free software: you can redistribute it and/or modify it under the terms of the GNU General Public
License as published by the Free Software Foundation, either version 3 of the License, or (at your option) any later
version. The full text is in [LICENSE](LICENSE).

Claude Folders is an independent hobby project, provided **for educational and hobbyist purposes only**. It is not
made by, affiliated with, or endorsed by Anthropic.

- **No warranty.** The software is provided "as is", without warranty of any kind, express or implied, including
  but not limited to the warranties of merchantability, fitness for a particular purpose and non-infringement. In
  no event shall the authors be liable for any claim, damages or other liability arising from, out of or in
  connection with the software or its use, including lost or corrupted data. See sections 15 and 16 of the
  [GNU GPL](LICENSE).
- **Claude Code acts on your computer.** Prompts sent from this app run your own Claude Code with the permissions
  you choose in Settings. Review those settings, especially *Allow everything*.
- **Your data stays local.** Notes are plain files in folders you choose. Settings, including an Obsidian REST API
  key if you use one, are stored unencrypted in a file readable only by your user account.
