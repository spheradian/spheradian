#!/usr/bin/env python3
"""Builds a standalone, zero-CORS browser HTML viewer for Spheradian design plans.

Zero external runtime build dependencies beyond Python 3's ``markdown`` package.
All Markdown, tables, task lists, callouts, and cross-references are pre-rendered
into static HTML so the output works cleanly over ``file://`` as well as HTTPS.
When opened online, Mermaid v11 diagrams and KaTeX equations enhance progressively;
when offline, clean pre-formatted code/math remains readable with zero errors.
"""

from __future__ import annotations

import argparse
import html
import json
import os
import posixpath
import re
import sys
from pathlib import Path
from typing import NamedTuple

import markdown

REPO_BLOB_BASE = "https://github.com/spheradian/spheradian/blob/main/"


class DocEntry(NamedTuple):
    doc_id: str
    short_code: str
    title: str
    group: str
    rel_source: str
    headings: list[tuple[str, str, int]]
    rendered_html: str
    plain_text: str


def slugify(text: str) -> str:
    clean = re.sub(r"<[^>]+>", "", text)
    clean = html.unescape(clean).strip().lower()
    clean = re.sub(r"[^a-z0-9]+", "-", clean).strip("-")
    return clean or "section"


def extract_title(md_text: str, fallback: str) -> str:
    for line in md_text.splitlines():
        if line.startswith("# "):
            return line[2:].strip()
    return fallback


def doc_id_for_design_file(filename: str) -> str:
    stem = Path(filename).stem
    return f"doc-{stem}"


def preprocess_markdown(md_text: str) -> tuple[str, dict[str, str], dict[str, str]]:
    """Extract Mermaid fenced blocks and display/inline math before Markdown parsing."""
    mermaid_map: dict[str, str] = {}
    math_map: dict[str, str] = {}

    # Extract ```mermaid blocks first so underscores or angle brackets are untouched.
    m_idx = 0

    def repl_mermaid(match: re.Match[str]) -> str:
        nonlocal m_idx
        token = f"SPHERADIANMERMAIDPLACEHOLDER{m_idx}END"
        m_idx += 1
        mermaid_map[token] = match.group(1).strip("\n")
        return f"\n\n{token}\n\n"

    text = re.sub(r"```mermaid\s*\n(.*?)```", repl_mermaid, md_text, flags=re.DOTALL)

    # Protect fenced code blocks from math extraction.
    code_map: dict[str, str] = {}
    c_idx = 0

    def repl_code(match: re.Match[str]) -> str:
        nonlocal c_idx
        token = f"SPHERADIANCODEPLACEHOLDER{c_idx}END"
        c_idx += 1
        code_map[token] = match.group(0)
        return token

    text = re.sub(r"```.*?```", repl_code, text, flags=re.DOTALL)

    # Protect inline backtick spans from math extraction.
    inline_code_map: dict[str, str] = {}
    ic_idx = 0

    def repl_inline_code(match: re.Match[str]) -> str:
        nonlocal ic_idx
        token = f"SPHERADIANICODEPLACEHOLDER{ic_idx}END"
        ic_idx += 1
        inline_code_map[token] = match.group(0)
        return token

    text = re.sub(r"`[^`\n]+`", repl_inline_code, text)

    # Extract $$...$$ display math and $...$ inline math so Markdown doesn't italicize `_`.
    x_idx = 0

    def repl_display_math(match: re.Match[str]) -> str:
        nonlocal x_idx
        token = f"SPHERADIANMATHPLACEHOLDER{x_idx}END"
        x_idx += 1
        math_map[token] = match.group(0)
        return token

    text = re.sub(r"\$\$(.*?)\$\$", repl_display_math, text, flags=re.DOTALL)

    def repl_inline_math(match: re.Match[str]) -> str:
        nonlocal x_idx
        body = match.group(1)
        if not body.strip() or "SPHERADIAN" in body:
            return match.group(0)
        token = f"SPHERADIANMATHPLACEHOLDER{x_idx}END"
        x_idx += 1
        math_map[token] = match.group(0)
        return token

    text = re.sub(r"(?<!\\)\$(?!\s)([^\n$]+?)(?<!\s)(?<!\\)\$", repl_inline_math, text)

    for token, raw in inline_code_map.items():
        text = text.replace(token, raw)
    for token, raw in code_map.items():
        text = text.replace(token, raw)

    return text, mermaid_map, math_map


def rewrite_links(
    rendered: str,
    rel_source: str,
    known_design_docs: dict[str, str],
) -> str:
    source_dir = posixpath.dirname(rel_source)

    def repl_href(match: re.Match[str]) -> str:
        href = match.group(1)
        if href.startswith(("http://", "https://", "#", "mailto:")):
            extra = ' target="_blank" rel="noopener noreferrer"' if href.startswith(("http://", "https://")) else ""
            return f'href="{href}"{extra}'

        path_part, _, frag = href.partition("#")
        if not path_part:
            return f'href="#{frag}"'

        resolved = posixpath.normpath(posixpath.join(source_dir, path_part))
        if resolved in known_design_docs:
            target_id = known_design_docs[resolved]
            return f'href="#{target_id}" data-doc-link="{target_id}"'

        # Outside docs/design or current-state: point cleanly to upstream GitHub blob/tree.
        repo_url = REPO_BLOB_BASE + resolved.lstrip("./")
        if frag:
            repo_url += f"#{frag}"
        return f'href="{html.escape(repo_url, quote=True)}" target="_blank" rel="noopener noreferrer"'

    return re.sub(r'href="([^"]+)"', repl_href, rendered)


def postprocess_html(
    rendered: str,
    doc_id: str,
    rel_source: str,
    mermaid_map: dict[str, str],
    math_map: dict[str, str],
    known_design_docs: dict[str, str],
) -> tuple[str, list[tuple[str, str, int]]]:
    """Restore Mermaid/math blocks, normalize callouts/checkboxes/tables, collect headings."""
    for token, raw_mermaid in mermaid_map.items():
        escaped = html.escape(raw_mermaid, quote=False)
        attr_escaped = html.escape(raw_mermaid, quote=True)
        block = (
            '<div class="mermaid-wrap">'
            f'<pre class="mermaid" data-mermaid="{attr_escaped}">{escaped}</pre>'
            "</div>"
        )
        rendered = rendered.replace(f"<p>{token}</p>", block).replace(token, block)

    for token, raw_math in math_map.items():
        rendered = rendered.replace(token, html.escape(raw_math, quote=False))

    # GitHub-style alert blockquotes -> styled <aside> callouts.
    def repl_callout(match: re.Match[str]) -> str:
        kind = match.group(1).upper()
        body = match.group(2).strip()
        return (
            f'<aside class="callout callout-{kind.lower()}" role="note">'
            f'<div class="callout-label">{kind}</div>{body}</aside>'
        )

    rendered = re.sub(
        r"<blockquote>\s*<p>\[!(NOTE|TIP|IMPORTANT|WARNING|CAUTION)\]\s*(.*?)</p>\s*(.*?)</blockquote>",
        lambda m: (
            f'<aside class="callout callout-{m.group(1).lower()}" role="note">'
            f'<div class="callout-label">{m.group(1).upper()}</div>'
            f"<p>{m.group(2)}</p>{m.group(3)}</aside>"
        ),
        rendered,
        flags=re.DOTALL,
    )

    # Task list checkboxes.
    rendered = rendered.replace(
        "<li>[x] ",
        '<li class="task-item done"><span class="chk" aria-hidden="true">&#x2713;</span> ',
    )
    rendered = rendered.replace(
        "<li>[ ] ",
        '<li class="task-item todo"><span class="chk" aria-hidden="true">&#x25CB;</span> ',
    )

    # Wrap tables in a keyboard-focusable region for accessible sticky-header scrolling.
    rendered = re.sub(
        r"(<table\b.*?</table>)",
        r'<div class="table-wrap" tabindex="0" role="region" aria-label="Data table">\1</div>',
        rendered,
        flags=re.DOTALL,
    )

    # Extract h2/h3 headings and attach stable doc-scoped IDs.
    headings: list[tuple[str, str, int]] = []
    seen_slugs: dict[str, int] = {}

    def repl_heading(match: re.Match[str]) -> str:
        level = int(match.group(1))
        inner = match.group(2)
        base = slugify(inner)
        n = seen_slugs.get(base, 0)
        seen_slugs[base] = n + 1
        suffix = f"-{n}" if n else ""
        hid = f"{doc_id}--{base}{suffix}"
        plain = html.unescape(re.sub(r"<[^>]+>", "", inner)).strip()
        if level in (2, 3):
            headings.append((hid, plain, level))
        return f'<h{level} id="{hid}">{inner}</h{level}>'

    rendered = re.sub(r"<h([1-4])>(.*?)</h\1>", repl_heading, rendered, flags=re.DOTALL)
    rendered = rewrite_links(rendered, rel_source, known_design_docs)
    return rendered, headings


def render_markdown_doc(
    md_path: Path,
    doc_id: str,
    short_code: str,
    group: str,
    rel_source: str,
    known_design_docs: dict[str, str],
) -> DocEntry:
    raw = md_path.read_text(encoding="utf-8")
    title = extract_title(raw, md_path.stem)
    prepped, mermaid_map, math_map = preprocess_markdown(raw)
    html_body = markdown.markdown(
        prepped,
        extensions=["tables", "fenced_code"],
        output_format="html5",
    )
    final_html, headings = postprocess_html(
        html_body,
        doc_id,
        rel_source,
        mermaid_map,
        math_map,
        known_design_docs,
    )
    plain_text = re.sub(r"\s+", " ", html.unescape(re.sub(r"<[^>]+>", " ", final_html))).strip()
    return DocEntry(
        doc_id=doc_id,
        short_code=short_code,
        title=title,
        group=group,
        rel_source=rel_source,
        headings=headings,
        rendered_html=final_html,
        plain_text=plain_text,
    )


CSS_TEMPLATE = r"""
:root {
  color-scheme: light dark;
  --bg: #0B1020;
  --bg-glow: #162447;
  --panel: #141B2D;
  --panel-elevated: #16284C;
  --line: #23304D;
  --text: #E8EDF5;
  --muted: #9AA7BD;
  --accent: #4FD1C5;
  --accent-2: #4C8DFF;
  --amber: #F6C445;
  --red: #FF2938;
  --green: #2EFF85;
  --cyan: #24C7FF;
  --violet: #C252FF;
  --code-bg: #090E1B;
  --sans: "Inter", system-ui, -apple-system, BlinkMacSystemFont, "Segoe UI", sans-serif;
  --mono: "JetBrains Mono", ui-monospace, SFMono-Regular, Menlo, Consolas, monospace;

  &:has(> head > meta[name="color-scheme"][content="dark"]) {
    color-scheme: dark;
  }
  &:has(> head > meta[name="color-scheme"][content="light"]) {
    color-scheme: light;
  }
}
@media (prefers-color-scheme: light) {
  html:not([data-theme="dark"]):not([data-theme="hc"]) {
    --bg: #EDF2F8;
    --bg-glow: #DDE8F6;
    --panel: #FFFFFF;
    --panel-elevated: #E3EEFA;
    --line: #B8C7DC;
    --text: #0B1020;
    --muted: #3B4A62;
    --accent: #0E7C74;
    --accent-2: #1E5FD6;
    --amber: #9C6B00;
    --red: #C61724;
    --green: #0B7A3B;
    --cyan: #0077A3;
    --violet: #7A1FA2;
    --code-bg: #F4F7FB;
  }
}
html[data-theme="light"] {
  color-scheme: light;
  --bg: #EDF2F8;
  --bg-glow: #DDE8F6;
  --panel: #FFFFFF;
  --panel-elevated: #E3EEFA;
  --line: #B8C7DC;
  --text: #0B1020;
  --muted: #3B4A62;
  --accent: #0E7C74;
  --accent-2: #1E5FD6;
  --amber: #9C6B00;
  --red: #C61724;
  --green: #0B7A3B;
  --cyan: #0077A3;
  --violet: #7A1FA2;
  --code-bg: #F4F7FB;
}
html[data-theme="hc"] {
  color-scheme: dark;
  --bg: #000000;
  --bg-glow: #000000;
  --panel: #000000;
  --panel-elevated: #0D1B2A;
  --line: #FFFFFF;
  --text: #FFFFFF;
  --muted: #E8EDF5;
  --accent: #00FFFF;
  --accent-2: #4C8DFF;
  --amber: #FFD700;
  --red: #FF4D58;
  --green: #4DFF9B;
  --cyan: #4DD8FF;
  --violet: #E08BFF;
  --code-bg: #050505;
}
* { box-sizing: border-box; }
html, body { margin: 0; padding: 0; background: var(--bg); color: var(--text); font: 15px/1.62 var(--sans); }
body {
  background: radial-gradient(ellipse 80% 45% at 50% 0%, var(--bg-glow) 0%, var(--bg) 65%) no-repeat, var(--bg);
  min-height: 100vh;
}
:focus-visible { outline: 2px solid var(--accent-2); outline-offset: 2px; }
.skip-link {
  position: absolute; left: -9999px; top: 8px; z-index: 1000;
  background: var(--panel-elevated); color: var(--text); border: 2px solid var(--accent);
  padding: 8px 14px; border-radius: 6px; font: 600 13px var(--mono); text-decoration: none;
}
.skip-link:focus { left: 12px; }

.topbar {
  position: sticky; top: 0; z-index: 50; height: 56px;
  display: flex; align-items: center; gap: 12px; padding: 0 16px;
  background: color-mix(in srgb, var(--panel) 94%, transparent);
  backdrop-filter: blur(8px);
  border-bottom: 1px solid var(--line);
}
.brand-link { display: flex; align-items: center; gap: 10px; color: var(--text); text-decoration: none; font: 600 13px var(--mono); letter-spacing: .12em; white-space: nowrap; }
.brand-link img { width: 28px; height: 28px; display: block; }
.pill-badge {
  font: 600 11px var(--mono); letter-spacing: .06em; padding: 3px 8px; border-radius: 999px;
  border: 1px solid var(--line); color: var(--accent); background: var(--bg); white-space: nowrap;
}
.search-box { position: relative; flex: 1; max-width: 380px; margin-left: auto; }
.search-box input {
  width: 100%; height: 34px; padding: 0 34px 0 12px; border-radius: 8px;
  border: 1px solid var(--line); background: var(--bg); color: var(--text);
  font: 13px var(--mono);
}
.search-box kbd {
  position: absolute; right: 8px; top: 50%; transform: translateY(-50%);
  font: 600 11px var(--mono); color: var(--muted); border: 1px solid var(--line);
  border-radius: 4px; padding: 1px 5px; pointer-events: none;
}
.top-actions { display: flex; align-items: center; gap: 6px; }
.btn-ui {
  height: 34px; padding: 0 10px; border-radius: 8px; cursor: pointer;
  border: 1px solid var(--line); background: var(--bg); color: var(--text);
  font: 500 12px var(--mono); display: inline-flex; align-items: center; gap: 6px; white-space: nowrap;
}
.btn-ui:hover, .btn-ui[aria-pressed="true"] { border-color: var(--accent); background: var(--panel-elevated); }
.menu-btn { display: none; }

.conf-banner {
  background: color-mix(in srgb, var(--red) 14%, var(--panel));
  border-bottom: 1px solid var(--red); color: var(--text);
  padding: 7px 16px; text-align: center; font: 600 12px var(--mono); letter-spacing: .04em;
}

.layout {
  display: grid;
  grid-template-columns: 290px minmax(0, 1fr) 230px;
  max-width: 1580px;
  margin: 0 auto;
  min-height: calc(100vh - 56px);
}
.sidebar {
  border-right: 1px solid var(--line); padding: 14px 10px 28px;
  position: sticky; top: 56px; height: calc(100vh - 56px); overflow-y: auto;
  background: color-mix(in srgb, var(--panel) 55%, transparent);
}
.nav-group { margin: 14px 8px 6px; font: 600 10px var(--mono); letter-spacing: .16em; text-transform: uppercase; color: var(--accent); }
.nav-item {
  width: 100%; text-align: left; display: flex; align-items: baseline; gap: 8px;
  padding: 7px 10px; margin: 2px 0; border-radius: 8px; border: 1px solid transparent;
  background: transparent; color: var(--muted); cursor: pointer; font: 500 13px/1.35 var(--sans);
}
.nav-item:hover { background: color-mix(in srgb, var(--panel-elevated) 55%, transparent); color: var(--text); }
.nav-item[aria-current="page"] {
  background: var(--panel-elevated); border-color: var(--accent); color: var(--text);
}
.nav-code { font: 600 11px var(--mono); color: var(--accent); flex-shrink: 0; }
.nav-title { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.nav-hits { margin-left: auto; font: 600 10px var(--mono); color: var(--amber); }

.main-col { padding: 28px 36px 56px; min-width: 0; }
.doc-panel { display: none; max-width: 960px; margin: 0 auto; }
.doc-panel.is-active { display: block; }
@supports (content-visibility: hidden) {
  .doc-panel { display: block; content-visibility: hidden; }
  .doc-panel.is-active { content-visibility: visible; }
}
body.all-docs-mode .doc-panel { display: block; content-visibility: visible; padding-bottom: 48px; margin-bottom: 48px; border-bottom: 2px dashed var(--line); }
body.all-docs-mode .doc-panel:not(:first-of-type) { content-visibility: auto; contain-intrinsic-size: auto none auto 900px; }
body.all-docs-mode .toc-col, body.all-docs-mode .doc-pager { display: none; }

.doc-header-meta {
  display: flex; flex-wrap: wrap; align-items: center; gap: 8px; margin-bottom: 10px;
  font: 600 11px var(--mono); color: var(--muted);
}
.doc-header-meta a { color: var(--accent); text-decoration: none; }
.doc-header-meta a:hover { text-decoration: underline; }

article h1 { font-size: clamp(24px, 3vw, 32px); line-height: 1.2; margin: 0 0 18px; padding-bottom: 12px; border-bottom: 1px solid var(--line); }
article h2 { font-size: 20px; line-height: 1.3; margin: 34px 0 12px; color: var(--accent); scroll-margin-top: 72px; }
article h3 { font-size: 16px; line-height: 1.35; margin: 22px 0 8px; color: var(--text); scroll-margin-top: 72px; }
article h4 { font-size: 14px; font-family: var(--mono); color: var(--amber); margin: 16px 0 6px; }
article p { margin: 0 0 14px; }
article ul, article ol { margin: 0 0 16px; padding-left: 22px; }
article li { margin: 4px 0; }
article li.task-item { list-style: none; margin-left: -18px; }
.chk { display: inline-flex; align-items: center; justify-content: center; width: 17px; height: 17px; margin-right: 6px; border-radius: 4px; font: 700 11px var(--mono); border: 1px solid var(--line); }
.task-item.done .chk { color: var(--bg); background: var(--green); border-color: var(--green); }
.task-item.todo .chk { color: var(--amber); border-color: var(--amber); }

article a { color: var(--accent); text-underline-offset: 2px; }
article hr { border: 0; border-top: 1px solid var(--line); margin: 28px 0; }
article code {
  font: 13px/1.4 var(--mono); background: var(--code-bg); border: 1px solid var(--line);
  border-radius: 5px; padding: 1px 5px; color: var(--accent);
}
article pre {
  background: var(--code-bg); border: 1px solid var(--line); border-radius: 10px;
  padding: 14px 16px; overflow-x: auto; font: 12.5px/1.55 var(--mono); margin: 0 0 18px; color: var(--text);
}
article pre code { background: transparent; border: 0; padding: 0; color: inherit; }

article blockquote {
  margin: 0 0 16px; padding: 10px 16px; border-left: 3px solid var(--accent-2);
  background: color-mix(in srgb, var(--panel) 80%, transparent); border-radius: 0 8px 8px 0; color: var(--muted);
}
.callout {
  margin: 0 0 18px; padding: 12px 16px; border-radius: 10px; border: 1px solid var(--line);
  border-left: 4px solid var(--accent); background: var(--panel);
}
.callout-important { border-left-color: var(--amber); }
.callout-warning, .callout-caution { border-left-color: var(--red); }
.callout-label { font: 700 11px var(--mono); letter-spacing: .12em; color: var(--amber); margin-bottom: 4px; }

.table-wrap {
  width: 100%; max-inline-size: 100%; max-block-size: min(560px, 78vh); overflow: auto;
  container-type: inline-size; margin: 0 0 18px; border: 1px solid var(--line);
  border-radius: 10px; background: var(--panel);
}
table { width: 100%; border-collapse: separate; border-spacing: 0; font-size: 13.5px; }
thead { position: sticky; inset-block-start: 0; z-index: 1; }
th {
  text-align: left; font: 600 11.5px var(--mono); letter-spacing: .04em; text-transform: uppercase;
  padding: 10px 12px; background: var(--panel-elevated); border-bottom: 1px solid var(--line); color: var(--accent); white-space: nowrap;
}
td { padding: 9px 12px; border-bottom: 1px solid var(--line); vertical-align: top; }
tr:last-child td { border-bottom: 0; }
tbody tr:nth-child(even) { background: color-mix(in srgb, var(--bg) 35%, transparent); }

.mermaid-wrap {
  margin: 0 0 20px; padding: 14px; border: 1px solid var(--line); border-radius: 10px;
  background: var(--panel); overflow-x: auto; text-align: center;
}
.mermaid-wrap pre.mermaid { margin: 0; border: 0; background: transparent; text-align: left; }
.mermaid-wrap svg { max-width: 100%; height: auto; }

.doc-pager {
  display: flex; justify-content: space-between; gap: 12px; margin-top: 40px; padding-top: 20px;
  border-top: 1px solid var(--line); max-width: 960px; margin-left: auto; margin-right: auto;
}
.pager-btn {
  flex: 1; max-width: 48%; padding: 12px 14px; border-radius: 10px; border: 1px solid var(--line);
  background: var(--panel); color: var(--text); text-align: left; cursor: pointer;
}
.pager-btn.next { text-align: right; margin-left: auto; }
.pager-btn:hover { border-color: var(--accent); background: var(--panel-elevated); }
.pager-dir { display: block; font: 600 10px var(--mono); color: var(--accent); text-transform: uppercase; letter-spacing: .1em; }
.pager-title { display: block; font: 600 13px var(--sans); margin-top: 2px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }

.toc-col {
  border-left: 1px solid var(--line); padding: 20px 14px;
  position: sticky; top: 56px; height: calc(100vh - 56px); overflow-y: auto;
}
.toc-heading { font: 600 10px var(--mono); letter-spacing: .15em; text-transform: uppercase; color: var(--muted); margin: 0 0 10px; }
.toc-list { list-style: none; padding: 0; margin: 0; }
.toc-list a {
  display: block; padding: 4px 0; font-size: 12.5px; line-height: 1.35;
  color: var(--muted); text-decoration: none;
}
.toc-list a:hover { color: var(--accent); }
.toc-list li.lvl-3 a { padding-left: 12px; font-size: 12px; }

.domain-chip { display: inline-flex; align-items: center; gap: 5px; font: 600 11px var(--mono); padding: 2px 7px; border-radius: 6px; border: 1px solid var(--line); }

@media (max-width: 1180px) {
  .layout { grid-template-columns: 260px minmax(0, 1fr); }
  .toc-col { display: none; }
}
@media (max-width: 820px) {
  .menu-btn { display: inline-flex; }
  .layout { grid-template-columns: minmax(0, 1fr); }
  .sidebar {
    position: fixed; left: 0; top: 56px; bottom: 0; width: 290px; z-index: 60;
    background: var(--panel); transform: translateX(-105%); transition: transform .18s ease;
    border-right: 1px solid var(--accent);
  }
  .sidebar.open { transform: translateX(0); }
  .main-col { padding: 20px 16px 40px; }
  .search-box { max-width: 210px; }
}
@media (prefers-reduced-motion: reduce) {
  .sidebar { transition: none; }
  * { scroll-behavior: auto !important; }
}
@media print {
  .topbar, .sidebar, .toc-col, .doc-pager { display: none !important; }
  .layout { display: block; }
  .doc-panel { display: block !important; page-break-after: always; }
  body { background: #FFF; color: #000; }
}
"""

JS_TEMPLATE = r"""
(() => {
  const root = document.documentElement;
  const searchInput = document.getElementById("plan-search");
  const navButtons = Array.from(document.querySelectorAll(".nav-item"));
  const panels = Array.from(document.querySelectorAll(".doc-panel"));
  const tocList = document.getElementById("toc-list");
  const pagerPrev = document.getElementById("pager-prev");
  const pagerNext = document.getElementById("pager-next");
  const themeBtn = document.getElementById("theme-cycle");
  const allDocsBtn = document.getElementById("toggle-all-docs");
  const printBtn = document.getElementById("print-plan");
  const sidebar = document.getElementById("plan-sidebar");
  const menuBtn = document.getElementById("menu-toggle");

  const THEMES = ["system", "dark", "light", "hc"];
  const THEME_LABELS = { system: "Theme: System", dark: "Theme: Dark", light: "Theme: Light", hc: "Theme: High Contrast" };
  const colorMeta = document.querySelector('meta[name="color-scheme"]');
  const sysLightQuery = window.matchMedia ? window.matchMedia("(prefers-color-scheme: light)") : null;

  function readStoredTheme() {
    try {
      const saved = localStorage.getItem("spheradian-plan-theme");
      return THEMES.includes(saved) && saved !== "system" ? saved : "system";
    } catch (_) {
      return "system";
    }
  }

  let activeTheme = readStoredTheme();

  function resolvedScheme(t) {
    if (t === "light") return "light";
    if (t === "dark" || t === "hc") return "dark";
    return sysLightQuery && sysLightQuery.matches ? "light" : "dark";
  }

  function applyTheme(t, persist = true) {
    activeTheme = THEMES.includes(t) ? t : "system";
    if (activeTheme === "system") {
      root.removeAttribute("data-theme");
      if (colorMeta) colorMeta.content = "light dark";
      if (persist) { try { localStorage.removeItem("spheradian-plan-theme"); } catch (_) {} }
    } else {
      root.setAttribute("data-theme", activeTheme);
      if (colorMeta) colorMeta.content = activeTheme === "light" ? "light" : "dark";
      if (persist) { try { localStorage.setItem("spheradian-plan-theme", activeTheme); } catch (_) {} }
    }
    if (themeBtn) themeBtn.textContent = THEME_LABELS[activeTheme];
    renderVisibleMermaid(true);
  }

  window.addEventListener("storage", (ev) => {
    if (ev.key === "spheradian-plan-theme") applyTheme(readStoredTheme(), false);
  });
  if (sysLightQuery && sysLightQuery.addEventListener) {
    sysLightQuery.addEventListener("change", () => {
      if (activeTheme === "system") renderVisibleMermaid(true);
    });
  }

  let mermaidApi = null;
  async function loadMermaid() {
    if (mermaidApi) return mermaidApi;
    try {
      const mod = await import("https://cdn.jsdelivr.net/npm/mermaid@11/dist/mermaid.esm.min.mjs");
      mermaidApi = mod.default;
      return mermaidApi;
    } catch (_) {
      return null;
    }
  }

  async function renderVisibleMermaid(forceRerender = false) {
    const api = await loadMermaid();
    if (!api) return;
    const isAll = document.body.classList.contains("all-docs-mode");
    const targets = panels
      .filter(p => isAll || p.classList.contains("is-active"))
      .flatMap(p => Array.from(p.querySelectorAll("pre.mermaid")));
    if (!targets.length) return;

    const mTheme = resolvedScheme(activeTheme) === "light" ? "default" : "dark";
    api.initialize({
      startOnLoad: false,
      theme: mTheme,
      securityLevel: "strict",
      themeVariables: activeTheme === "hc" ? {
        primaryColor: "#0D1B2A", primaryTextColor: "#FFFFFF",
        primaryBorderColor: "#00FFFF", lineColor: "#00FFFF", background: "#000000"
      } : {}
    });

    for (const el of targets) {
      if (!forceRerender && el.getAttribute("data-processed") === "true") continue;
      const src = el.getAttribute("data-mermaid");
      if (!src) continue;
      el.removeAttribute("data-processed");
      el.textContent = src;
      try {
        await api.run({ nodes: [el] });
      } catch (_) {
        el.textContent = src;
      }
    }
  }

  function renderMath() {
    if (typeof window.renderMathInElement !== "function") return;
    const main = document.getElementById("main-content");
    if (!main) return;
    window.renderMathInElement(main, {
      delimiters: [
        { left: "$$", right: "$$", display: true },
        { left: "$", right: "$", display: false }
      ],
      throwOnError: false
    });
  }

  const docOrder = panels.map(p => p.id);

  function selectDoc(docId, scrollAnchor = null, pushHash = true) {
    if (!docOrder.includes(docId)) docId = docOrder[0];
    panels.forEach(p => p.classList.toggle("is-active", p.id === docId));
    navButtons.forEach(b => {
      const match = b.getAttribute("data-target") === docId;
      b.setAttribute("aria-current", match ? "page" : "false");
    });

    // Rebuild right-hand TOC safely via DOM APIs.
    tocList.textContent = "";
    const activePanel = document.getElementById(docId);
    const headingsJson = activePanel ? activePanel.getAttribute("data-headings") : "[]";
    let heads = [];
    try { heads = JSON.parse(headingsJson || "[]"); } catch (_) {}
    for (const [hid, title, lvl] of heads) {
      const li = document.createElement("li");
      li.className = "lvl-" + lvl;
      const a = document.createElement("a");
      a.href = "#" + hid;
      a.textContent = title;
      li.appendChild(a);
      tocList.appendChild(li);
    }

    // Update bottom pager buttons.
    const idx = docOrder.indexOf(docId);
    if (pagerPrev) {
      if (idx > 0) {
        const prevBtn = navButtons.find(b => b.getAttribute("data-target") === docOrder[idx - 1]);
        pagerPrev.hidden = false;
        pagerPrev.setAttribute("data-target", docOrder[idx - 1]);
        pagerPrev.querySelector(".pager-title").textContent = prevBtn ? prevBtn.textContent.trim() : docOrder[idx - 1];
      } else {
        pagerPrev.hidden = true;
      }
    }
    if (pagerNext) {
      if (idx >= 0 && idx < docOrder.length - 1) {
        const nextBtn = navButtons.find(b => b.getAttribute("data-target") === docOrder[idx + 1]);
        pagerNext.hidden = false;
        pagerNext.setAttribute("data-target", docOrder[idx + 1]);
        pagerNext.querySelector(".pager-title").textContent = nextBtn ? nextBtn.textContent.trim() : docOrder[idx + 1];
      } else {
        pagerNext.hidden = true;
      }
    }

    if (pushHash) {
      const targetHash = "#" + (scrollAnchor || docId);
      if (window.location.hash !== targetHash) history.replaceState(null, "", targetHash);
    }

    if (scrollAnchor) {
      const anchorEl = document.getElementById(scrollAnchor);
      if (anchorEl) anchorEl.scrollIntoView();
    } else {
      window.scrollTo(0, 0);
    }

    sidebar.classList.remove("open");
    renderVisibleMermaid(false);
  }

  navButtons.forEach(btn => {
    btn.addEventListener("click", () => selectDoc(btn.getAttribute("data-target")));
  });

  if (pagerPrev) pagerPrev.addEventListener("click", () => selectDoc(pagerPrev.getAttribute("data-target")));
  if (pagerNext) pagerNext.addEventListener("click", () => selectDoc(pagerNext.getAttribute("data-target")));

  document.addEventListener("click", (ev) => {
    const a = ev.target.closest("a[data-doc-link]");
    if (!a) return;
    ev.preventDefault();
    selectDoc(a.getAttribute("data-doc-link"));
  });

  if (themeBtn) {
    themeBtn.addEventListener("click", () => {
      const next = THEMES[(THEMES.indexOf(activeTheme) + 1) % THEMES.length];
      applyTheme(next);
    });
  }

  if (allDocsBtn) {
    allDocsBtn.addEventListener("click", () => {
      const nextState = !document.body.classList.toggle("all-docs-mode");
      allDocsBtn.setAttribute("aria-pressed", String(!nextState));
      renderVisibleMermaid(false);
    });
  }

  if (printBtn) printBtn.addEventListener("click", () => window.print());
  if (menuBtn) menuBtn.addEventListener("click", () => sidebar.classList.toggle("open"));

  if (searchInput) {
    searchInput.addEventListener("input", () => {
      const q = searchInput.value.trim().toLowerCase();
      navButtons.forEach(btn => {
        const target = btn.getAttribute("data-target");
        const panel = document.getElementById(target);
        const badge = btn.querySelector(".nav-hits");
        if (!q) {
          btn.hidden = false;
          if (badge) badge.textContent = "";
          return;
        }
        const hay = (btn.textContent + " " + (panel ? panel.getAttribute("data-search") || "" : "")).toLowerCase();
        const count = hay.split(q).length - 1;
        btn.hidden = count === 0;
        if (badge) badge.textContent = count > 0 ? String(count) : "";
      });
    });
  }

  document.addEventListener("keydown", (ev) => {
    if (ev.key === "/" && document.activeElement !== searchInput && !ev.ctrlKey && !ev.metaKey) {
      ev.preventDefault();
      searchInput.focus();
      searchInput.select();
    } else if (ev.altKey && ev.key === "ArrowLeft" && pagerPrev && !pagerPrev.hidden) {
      ev.preventDefault();
      selectDoc(pagerPrev.getAttribute("data-target"));
    } else if (ev.altKey && ev.key === "ArrowRight" && pagerNext && !pagerNext.hidden) {
      ev.preventDefault();
      selectDoc(pagerNext.getAttribute("data-target"));
    } else if (ev.key === "Escape" && sidebar.classList.contains("open")) {
      sidebar.classList.remove("open");
    }
  });

  function routeFromHash() {
    const h = window.location.hash.replace(/^#/, "");
    if (!h) {
      selectDoc(docOrder[0], null, false);
      return;
    }
    if (h.includes("--")) {
      const [docPart] = h.split("--");
      selectDoc(docPart, h, false);
    } else if (docOrder.includes(h)) {
      selectDoc(h, null, false);
    } else {
      selectDoc(docOrder[0], null, false);
    }
  }

  window.addEventListener("hashchange", routeFromHash);
  applyTheme(activeTheme, false);
  routeFromHash();
  window.addEventListener("load", renderMath);
})();
"""


def build_html_bundle(
    docs: list[DocEntry],
    page_title: str,
    brand_title: str,
    logo_rel_path: str | None,
    confidential_banner: str | None = None,
) -> str:
    sidebar_html_parts: list[str] = []
    current_group: str | None = None
    for d in docs:
        if d.group != current_group:
            current_group = d.group
            sidebar_html_parts.append(f'<div class="nav-group">{html.escape(d.group)}</div>')
        short_label = html.escape(d.title.split("—", 1)[-1].strip() if "—" in d.title else d.title)
        sidebar_html_parts.append(
            f'<button type="button" class="nav-item" data-target="{d.doc_id}" aria-current="false">'
            f'<span class="nav-code">{html.escape(d.short_code)}</span>'
            f'<span class="nav-title">{short_label}</span>'
            '<span class="nav-hits" aria-label="Search matches"></span>'
            "</button>"
        )

    panels_html_parts: list[str] = []
    for d in docs:
        headings_attr = html.escape(json.dumps(d.headings), quote=True)
        search_attr = html.escape(d.plain_text, quote=True)
        source_url = html.escape(REPO_BLOB_BASE + d.rel_source, quote=True)
        source_link = (
            f'<a href="{source_url}" target="_blank" rel="noopener noreferrer">{html.escape(d.rel_source)}</a>'
            if not confidential_banner
            else f'<span>{html.escape(d.rel_source)}</span>'
        )
        panels_html_parts.append(
            f'<section class="doc-panel" id="{d.doc_id}" data-headings="{headings_attr}" data-search="{search_attr}">'
            f'<div class="doc-header-meta">'
            f'<span class="domain-chip">{html.escape(d.short_code)}</span>'
            f'<span>Source: {source_link}</span>'
            "</div>"
            f"<article>{d.rendered_html}</article>"
            "</section>"
        )

    brand_img = (
        f'<img src="{html.escape(logo_rel_path, quote=True)}" alt="" width="28" height="28">'
        if logo_rel_path
        else ""
    )
    banner_html = (
        f'<div class="conf-banner" role="alert">{html.escape(confidential_banner)}</div>'
        if confidential_banner
        else ""
    )
    home_href = "../index.html" if not confidential_banner else "#"
    social_meta = (
        ""
        if confidential_banner
        else """
<meta name="description" content="Complete 20-document Visual & Architectural Plan for Spheradian across UI, spatial math, state machines, trust domains, accessibility, performance budgets, and tasks.">
<meta name="theme-color" content="#0B1020">
<link rel="canonical" href="https://spheradian.github.io/spheradian/design/">
<meta property="og:type" content="website">
<meta property="og:site_name" content="Spheradian">
<meta property="og:url" content="https://spheradian.github.io/spheradian/design/">
<meta property="og:title" content="Spheradian — Visual & Architectural Plan (00-19)">
<meta property="og:description" content="Complete 20-document Visual & Architectural Plan for Spheradian across UI, spatial math, state machines, trust domains, accessibility, performance budgets, and tasks.">
<meta property="og:image" content="https://spheradian.github.io/spheradian/brand/spheradian-social-card.png">
<meta property="og:image:type" content="image/png">
<meta property="og:image:width" content="1200">
<meta property="og:image:height" content="630">
<meta name="twitter:card" content="summary_large_image">
<meta name="twitter:title" content="Spheradian — Visual & Architectural Plan (00-19)">
<meta name="twitter:description" content="Complete 20-document Visual & Architectural Plan for Spheradian across UI, spatial math, state machines, trust domains, accessibility, performance budgets, and tasks.">
<meta name="twitter:image" content="https://spheradian.github.io/spheradian/brand/spheradian-social-card.png">"""
    )

    return f"""<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<meta name="color-scheme" content="light dark">
<script>
try{{var t=localStorage.getItem("spheradian-plan-theme");if(t==="dark"||t==="light"||t==="hc"){{document.documentElement.setAttribute("data-theme",t);document.querySelector('meta[name="color-scheme"]').content=t==="light"?"light":"dark";}}}}catch(_){{}}
</script>
<title>{html.escape(page_title)}</title>{social_meta}
<link rel="preconnect" href="https://fonts.googleapis.com">
<link href="https://fonts.googleapis.com/css2?family=Inter:wght@400;500;600;700&family=JetBrains+Mono:wght@400;500;600;700&display=swap" rel="stylesheet">
<link rel="stylesheet" href="https://cdn.jsdelivr.net/npm/katex@0.16.11/dist/katex.min.css" crossorigin="anonymous">
<script defer src="https://cdn.jsdelivr.net/npm/katex@0.16.11/dist/katex.min.js" crossorigin="anonymous"></script>
<script defer src="https://cdn.jsdelivr.net/npm/katex@0.16.11/dist/contrib/auto-render.min.js" crossorigin="anonymous"></script>
<style>{CSS_TEMPLATE}</style>
</head>
<body>
<a class="skip-link" href="#main-content">Skip to document</a>
{banner_html}
<header class="topbar">
  <button type="button" id="menu-toggle" class="btn-ui menu-btn" aria-label="Toggle navigation drawer">Menu</button>
  <a class="brand-link" href="{home_href}">{brand_img}<span>{html.escape(brand_title)}</span></a>
  <span class="pill-badge">{len(docs)} docs</span>
  <div class="search-box">
    <input id="plan-search" type="search" placeholder="Filter plan documents..." aria-label="Filter plan documents">
    <kbd>/</kbd>
  </div>
  <div class="top-actions">
    <button type="button" id="toggle-all-docs" class="btn-ui" aria-pressed="false">All Docs</button>
    <button type="button" id="theme-cycle" class="btn-ui">Theme: System</button>
    <button type="button" id="print-plan" class="btn-ui">Print</button>
  </div>
</header>

<div class="layout">
  <nav id="plan-sidebar" class="sidebar" aria-label="Design Plan Documents">
    {"".join(sidebar_html_parts)}
  </nav>
  <main id="main-content" class="main-col" tabindex="-1">
    {"".join(panels_html_parts)}
    <div class="doc-pager" aria-label="Document sequence navigation">
      <button type="button" id="pager-prev" class="pager-btn prev" hidden>
        <span class="pager-dir">&larr; Previous</span>
        <span class="pager-title"></span>
      </button>
      <button type="button" id="pager-next" class="pager-btn next" hidden>
        <span class="pager-dir">Next &rarr;</span>
        <span class="pager-title"></span>
      </button>
    </div>
  </main>
  <aside class="toc-col" aria-label="On This Page">
    <h2 class="toc-heading">On This Page</h2>
    <ul id="toc-list" class="toc-list"></ul>
  </aside>
</div>

<script>{JS_TEMPLATE}</script>
</body>
</html>
"""


def build_public_design_viewer(repo_root: Path) -> Path:
    design_dir = repo_root / "docs" / "design"
    audit_file = repo_root / "docs" / "architecture" / "current-state.md"
    design_files = sorted(design_dir.glob("[0-9][0-9]-*.md"))

    known_docs: dict[str, str] = {"docs/architecture/current-state.md": "doc-current-state"}
    for path in design_files:
        known_docs[f"docs/design/{path.name}"] = doc_id_for_design_file(path.name)

    entries: list[DocEntry] = [
        render_markdown_doc(
            audit_file,
            doc_id="doc-current-state",
            short_code="AUDIT",
            group="Phase 0 Baseline",
            rel_source="docs/architecture/current-state.md",
            known_design_docs=known_docs,
        )
    ]

    groups = {
        "00": "Foundation & Strategy",
        "01": "Foundation & Strategy",
        "02": "Foundation & Strategy",
        "03": "UX, UI & Spatial Model",
        "04": "UX, UI & Spatial Model",
        "05": "UX, UI & Spatial Model",
        "06": "UX, UI & Spatial Model",
        "07": "UX, UI & Spatial Model",
        "08": "Behavior, Security & Quality",
        "09": "Behavior, Security & Quality",
        "10": "Behavior, Security & Quality",
        "11": "Behavior, Security & Quality",
        "12": "Behavior, Security & Quality",
        "13": "Behavior, Security & Quality",
        "14": "Behavior, Security & Quality",
        "15": "Behavior, Security & Quality",
        "20": "Behavior, Security & Quality",
        "16": "Validation, Decisions & Delivery",
        "17": "Validation, Decisions & Delivery",
        "18": "Validation, Decisions & Delivery",
        "19": "Validation, Decisions & Delivery",
    }

    for path in design_files:
        code = path.name[:2]
        entries.append(
            render_markdown_doc(
                path,
                doc_id=doc_id_for_design_file(path.name),
                short_code=code,
                group=groups.get(code, "Design Plan"),
                rel_source=f"docs/design/{path.name}",
                known_design_docs=known_docs,
            )
        )

    out_path = design_dir / "index.html"
    out_path.write_text(
        build_html_bundle(
            entries,
            page_title="Spheradian — Visual & Architectural Plan (00-20)",
            brand_title="SPHERADIAN PLAN",
            logo_rel_path="../brand/spheradian-logo-transparent.svg",
            confidential_banner=None,
        ),
        encoding="utf-8",
    )
    return out_path


def main() -> int:
    parser = argparse.ArgumentParser(description="Generate standalone HTML viewer for Spheradian plans.")
    parser.add_argument("--single-md", type=Path, help="Optional standalone Markdown input path.")
    parser.add_argument("--out", type=Path, help="Optional HTML output path when using --single-md.")
    parser.add_argument("--title", default="Spheradian Plan Document", help="Page title for --single-md.")
    parser.add_argument("--brand-title", default="SPHERADIAN DOCS", help="Header brand text for --single-md.")
    parser.add_argument("--banner", default=None, help="Optional top alert banner text.")
    args = parser.parse_args()

    if args.single_md:
        if not args.out:
            sys.stderr.write("--out is required when --single-md is set\n")
            return 2
        doc_id = f"doc-{args.single_md.stem}"
        entry = render_markdown_doc(
            args.single_md,
            doc_id=doc_id,
            short_code="CONF",
            group="Confidential Document",
            rel_source=args.single_md.name,
            known_design_docs={},
        )
        args.out.write_text(
            build_html_bundle(
                [entry],
                page_title=args.title,
                brand_title=args.brand_title,
                logo_rel_path=None,
                confidential_banner=args.banner,
            ),
            encoding="utf-8",
        )
        print(f"Wrote {args.out}")
        return 0

    repo_root = Path(os.path.abspath(Path(__file__).resolve().parent.parent))
    out_path = build_public_design_viewer(repo_root)
    print(f"Wrote {out_path}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
