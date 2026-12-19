// SPDX-License-Identifier: GPL-3.0-or-later
// @vitest-environment jsdom
import { describe, expect, it } from "vitest";
import { renderMarkdown, splitFrontMatter, wikilinksToHtml, relTime } from "./markdown";

describe("markdown", () => {
  it("parses front matter", () => {
    const { fields, body } = splitFrontMatter('---\ntitle: "A: b"\ntags: [x]\n---\n\nHello');
    expect(fields).toEqual([["title", "A: b"], ["tags", "[x]"]]);
    expect(body.trim()).toBe("Hello");
    expect(splitFrontMatter("no fm").body).toBe("no fm");
  });

  it("turns wikilinks into app links, but not inside code", () => {
    expect(wikilinksToHtml("see [[Note A|the note]] and `[[raw]]`")).toBe(
      'see <a href="#" class="wikilink" data-wikilink="Note A">the note</a> and `[[raw]]`',
    );
    expect(wikilinksToHtml("[[B#Heading]]")).toContain('data-wikilink="B">B<');
  });

  it("renders callouts and sanitizes", () => {
    const html = renderMarkdown("> [!question] Prompt\n> Why?\n\n<script>alert(1)</script>\n\n**ok** [[X]]");
    expect(html).toContain('class="callout callout-question"');
    expect(html).toContain('<span class="callout-title">Prompt</span>');
    expect(html).not.toContain("<script");
    expect(html).toContain("<strong>ok</strong>");
    expect(html).toContain('data-wikilink="X"');
  });

  it("formats relative times", () => {
    const now = 1_000_000_000_000;
    expect(relTime(now / 1000 - 30, now)).toBe("just now");
    expect(relTime(now / 1000 - 600, now)).toBe("10 min ago");
  });
});
