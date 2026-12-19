// SPDX-License-Identifier: GPL-3.0-or-later

import { marked } from "marked";
import DOMPurify from "dompurify";

marked.setOptions({ gfm: true, breaks: false });

export function escapeHtml(s: string): string {
  return s.replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" })[c]!);
}

/** Split YAML front matter from the body. */
export function splitFrontMatter(md: string): { fields: [string, string][]; body: string } {
  const m = /^---\r?\n([\s\S]*?)\r?\n---\r?\n?/.exec(md);
  if (!m) return { fields: [], body: md };
  const fields: [string, string][] = [];
  for (const line of m[1].split(/\r?\n/)) {
    const i = line.indexOf(":");
    if (i <= 0) continue;
    let v = line.slice(i + 1).trim();
    if (v.startsWith('"')) {
      try {
        v = JSON.parse(v);
      } catch {
        /* keep raw */
      }
    }
    fields.push([line.slice(0, i).trim(), v]);
  }
  return { fields, body: md.slice(m[0].length) };
}

/** `[[target|alias]]` → a link the app resolves (outside code spans/blocks). */
export function wikilinksToHtml(md: string): string {
  const parts = md.split(/(```[\s\S]*?```|`[^`\n]*`)/g);
  return parts
    .map((p, i) =>
      i % 2 === 1
        ? p
        : p.replace(/\[\[([^\]|#\n]+)(#[^\]|\n]*)?(?:\|([^\]\n]+))?\]\]/g, (_m, target: string, _h, alias?: string) => {
            const t = target.trim();
            return `<a href="#" class="wikilink" data-wikilink="${escapeHtml(t)}">${escapeHtml((alias ?? t).trim())}</a>`;
          }),
    )
    .join("");
}

/** Markdown → sanitized HTML, with Obsidian wikilinks and `> [!type] Title` callouts. */
export function renderMarkdown(md: string): string {
  const html = marked.parse(wikilinksToHtml(md), { async: false }) as string;
  const withCallouts = html.replace(
    /<blockquote>\s*<p>\[!(\w+)\]\s*([^\n<]*)(?:\n|<br>)?/g,
    (_m, kind: string, title: string) => `<blockquote class="callout callout-${kind.toLowerCase()}"><p><span class="callout-title">${title || kind}</span><br>`,
  );
  return DOMPurify.sanitize(withCallouts, { ADD_ATTR: ["data-wikilink", "target"] });
}

export function firstLine(s: string, n = 80): string {
  const l = s.split("\n").map((x) => x.trim()).find(Boolean) ?? "";
  return l.length > n ? l.slice(0, n) + "…" : l;
}

export function relTime(secs: number, now = Date.now()): string {
  if (!secs) return "";
  const d = (now / 1000 - secs) / 60;
  if (d < 1) return "just now";
  if (d < 60) return `${Math.round(d)} min ago`;
  if (d < 60 * 24) return `${Math.round(d / 60)} h ago`;
  if (d < 60 * 24 * 7) return `${Math.round(d / 60 / 24)} d ago`;
  return new Date(secs * 1000).toLocaleDateString(undefined, { month: "short", day: "numeric", year: "numeric" });
}

export function shortPath(p: string): string {
  const parts = p.split(/[\\/]/).filter(Boolean);
  return parts.length <= 2 ? p : "…/" + parts.slice(-2).join("/");
}
