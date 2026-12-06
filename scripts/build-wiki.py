#!/usr/bin/env python3
"""Generates GitHub Wiki pages (docs/wiki/) from Spheradian design and architecture docs."""

from __future__ import annotations

import os
import posixpath
import re
from pathlib import Path

GITHUB_REPO_BLOB = "https://github.com/spheradian/spheradian/blob/main/"
SPHERADIANOS_WIKI = "https://github.com/spheradian/spheradianos/wiki"

SLUGS = {
    "docs/architecture/current-state.md": "Current-State-Audit",
    "docs/design/00-design-charter.md": "00-Design-Charter",
    "docs/design/01-product-blueprint.md": "01-Product-Blueprint",
    "docs/design/02-information-architecture.md": "02-Information-Architecture",
    "docs/design/03-user-flows.md": "03-User-Flows",
    "docs/design/04-interaction-specification.md": "04-Interaction-Specification",
    "docs/design/05-ui-component-library.md": "05-UI-Component-Library",
    "docs/design/06-screen-specifications.md": "06-Screen-Specifications",
    "docs/design/07-spatial-model.md": "07-Spatial-Model",
    "docs/design/08-state-machine.md": "08-State-Machine",
    "docs/design/09-data-and-permissions.md": "09-Data-And-Permissions",
    "docs/design/10-security-architecture.md": "10-Security-Architecture",
    "docs/design/11-accessibility-specification.md": "11-Accessibility-Specification",
    "docs/design/12-performance-budget.md": "12-Performance-Budget",
    "docs/design/13-responsive-and-adaptive-behavior.md": "13-Responsive-And-Adaptive-Behavior",
    "docs/design/14-error-and-recovery-design.md": "14-Error-And-Recovery-Design",
    "docs/design/15-visual-system.md": "15-Visual-System",
    "docs/design/16-prototype-plan.md": "16-Prototype-Plan",
    "docs/design/17-test-plan.md": "17-Test-Plan",
    "docs/design/18-design-decisions.md": "18-Design-Decisions",
    "docs/design/19-implementation-contract.md": "19-Implementation-Contract",
    "docs/design/20-sound-design.md": "20-Sound-Design",
}


def extract_title(md_text: str, fallback: str) -> str:
    for line in md_text.splitlines():
        if line.startswith("# "):
            return line[2:].strip()
    return fallback


def rewrite_md_links(text: str, rel_source: str) -> str:
    source_dir = posixpath.dirname(rel_source)

    def repl(match: re.Match[str]) -> str:
        prefix, label, target = match.group(1), match.group(2), match.group(3)
        if target.startswith(("http://", "https://", "#", "mailto:")):
            return match.group(0)
        path_part, _, frag = target.partition("#")
        if not path_part:
            return match.group(0)
        resolved = posixpath.normpath(posixpath.join(source_dir, path_part))
        if resolved in SLUGS:
            slug = SLUGS[resolved]
            out = f"{slug}#{frag}" if frag else slug
            return f"{prefix}[{label}]({out})"
        url = GITHUB_REPO_BLOB + resolved.lstrip("./")
        if frag:
            url += f"#{frag}"
        return f"{prefix}[{label}]({url})"

    # Skip images (![alt](url)), convert normal links ([label](url)).
    return re.sub(r"(?<!!)(\s*)\[([^\]]+)\]\(([^)]+)\)", repl, text)


def build_wiki(repo_root: Path) -> Path:
    wiki_dir = repo_root / "docs" / "wiki"
    wiki_dir.mkdir(parents=True, exist_ok=True)

    titles: dict[str, str] = {}
    for rel_src, slug in SLUGS.items():
        src_path = repo_root / rel_src
        raw = src_path.read_text(encoding="utf-8")
        titles[slug] = extract_title(raw, slug)
        rewritten = rewrite_md_links(raw, rel_src)
        (wiki_dir / f"{slug}.md").write_text(rewritten.rstrip() + "\n", encoding="utf-8")

    home_md = f"""# Spheradian Architecture & Design Wiki

> **Spheradian — where every window has its place in space.**  
> Authoritative Visual, UX, Spatial, Security, Performance, and Implementation Blueprint for **`spheradian/spheradian`**.

- **Cross-Repository Companion Wiki:** [`spheradian/spheradianos` Wiki]({SPHERADIANOS_WIKI}) *(Debian OS base, boot experience, hardware budgets, `brush` shell)*
- **Interactive HTML Viewer:** [`docs/design/index.html`]({GITHUB_REPO_BLOB}docs/design/index.html)
- **Private Security Policy:** See [`SECURITY.md`]({GITHUB_REPO_BLOB}SECURITY.md) — detailed threat models and vulnerability audits are maintained exclusively in the private `spheradian/security` repository.

---

## System Overview

```mermaid
flowchart LR
    OS["SpheradianOS (Debian sid, Boot, Plymouth, session, brush ADR-017)"] -->|"CLI + cmdline + render-state"| COMP["spheradian-compositor (Smithay DRM/KMS + winit + Isolated XWayland R-1)"]
    COMP --> CORE["spheradian-core (Universe, Galaxies, Planisphere 2D, Focus MRU, Search)"]
    COMP --> SEC["spheradian-security (5 TrustDomains, Biba Vault, CapabilityBroker, SHA-256)"]
    CORE --> REND["spheradian-render (Sphere3D wgpu + Planisphere2D Pixman/GLES2)"]
    SEC --> REND
    EXT["Out-of-Process Extensions (R-2 / brush)"] <-->|"spheradian-ipc (SO_PEERCRED)"| SEC
```

---

## Wiki Map

### Phase 0 — Audited Baseline
| Page | Scope |
|---|---|
| [[Current-State-Audit]] | Verified post-P0 baseline (`main` @ `07695db`, `crates/spheradian-core`, `spheradianos` `e15ea9a`), responsibilities, gaps, and `R-1..R-4`. |

### Foundation & Product Strategy
| Page | Scope |
|---|---|
| [[00-Design-Charter]] | 10 quantified engineering principles, SphereXP anti-goals, Plan-Before-Code mandate. |
| [[01-Product-Blueprint]] | 4 user personas, competitive positioning, `spheradian` vs `spheradianos` boundary, `M1..M6` roadmap. |
| [[02-Information-Architecture]] | 8-layer compositor Z-stack (`Z0..Z7`), entity taxonomy, `< 1 s` orientation model. |

### UX, UI & Spatial Model
| Page | Scope |
|---|---|
| [[03-User-Flows]] | 13 end-to-end flows (`FLOW-01..13`), keyboard parity, XWayland (`R-1`), IPC extensions (`R-2`). |
| [[04-Interaction-Specification]] | 32 interaction specs (`INT-001..032`) and focused-client key passthrough matrix. |
| [[05-UI-Component-Library]] | 18 compositor/shell components (`CMP-01..18`) with tokens, states, permissions, and AT-SPI2. |
| [[06-Screen-Specifications]] | 16 full screen wireframes (`SCR-01..16`) across boot, 3D Sphere, 2D Planisphere, overview, lock, and recovery. |
| [[07-Spatial-Model]] | Spherical $(\\theta, \\phi, r)$ math, frontal 12-slot snap grid, code rain shields, and 3D↔2D bijection. |

### Behavior, Security, Accessibility & Quality
| Page | Scope |
|---|---|
| [[08-State-Machine]] | 10 formal `stateDiagram-v2` state machines with recovery edges and guards. |
| [[09-Data-And-Permissions]] | Data flow diagram, Component × Permission matrix, 10 revocable capabilities, Privacy-by-Default. |
| [[10-Security-Architecture]] | Public defensive contract (5 canonical `TrustDomain`s, Biba vault, `R-1`, `R-2`, audit schema). |
| [[11-Accessibility-Specification]] | WCAG AA contrast math, 4-channel non-color domain motifs (`▲ ◆ ● ■ ★`), Reduced Motion, scaling. |
| [[12-Performance-Budget]] | `T0..T2` hardware tiers (`ADR-014`), `L0..L3` render levels (`ADR-009`), DMA-BUF, idle redraw discipline. |
| [[13-Responsive-And-Adaptive-Behavior]] | Viewport breakpoints (`1024x600..4K`), HiDPI fractional scale, multi-monitor satellite 2D, density scaling. |
| [[14-Error-And-Recovery-Design]] | 12 fault modes (`ERR-01..12`), GPU `DeviceLost` preservation, atomic state, `SCR-16` recovery. |
| [[15-Visual-System]] | Authoritative Brand Kit tokens (`#0B1020`, `Inter`, `JetBrains Mono`), Light/HC themes, JSON tokens. |
| [[20-Sound-Design]] | Procedural console-grade UI audio (`SND-001..016`), DSP primitives, spatialization, and `spheradian-audio-synth` IPC. |

### Validation, Decisions & Delivery
| Page | Scope |
|---|---|
| [[16-Prototype-Plan]] | 4-stage validation roadmap and empirical usability protocol (`ADR-016` §5.3). |
| [[17-Test-Plan]] | 7-layer merge-blocking CI and release verification strategy. |
| [[18-Design-Decisions]] | 20 traceable design decisions (`DD-001..020`) linked to `R-1..R-4` and `ADR-001..017`. |
| [[19-Implementation-Contract]] | Target 7-crate workspace DAG, frozen Rust traits, and ordered `TASK-001..024` backlog. |
"""
    (wiki_dir / "Home.md").write_text(home_md, encoding="utf-8")

    sidebar_md = """### Overview
- [Home](Home)
- [Current State Audit](Current-State-Audit)

### Foundation & Strategy
- [00 · Design Charter](00-Design-Charter)
- [01 · Product Blueprint](01-Product-Blueprint)
- [02 · Information Architecture](02-Information-Architecture)

### UX, UI & Spatial Model
- [03 · User Flows](03-User-Flows)
- [04 · Interaction Spec](04-Interaction-Specification)
- [05 · UI Component Library](05-UI-Component-Library)
- [06 · Screen Specs](06-Screen-Specifications)
- [07 · Spatial Model](07-Spatial-Model)

### Behavior, Security & Quality
- [08 · State Machines](08-State-Machine)
- [09 · Data & Permissions](09-Data-And-Permissions)
- [10 · Security Architecture](10-Security-Architecture)
- [11 · Accessibility Spec](11-Accessibility-Specification)
- [12 · Performance Budget](12-Performance-Budget)
- [13 · Responsive & Multi-Monitor](13-Responsive-And-Adaptive-Behavior)
- [14 · Error & Recovery](14-Error-And-Recovery-Design)
- [15 · Visual System](15-Visual-System)
- [20 · Sound Design](20-Sound-Design)

### Validation & Delivery
- [16 · Prototype Plan](16-Prototype-Plan)
- [17 · Test Plan](17-Test-Plan)
- [18 · Design Decisions](18-Design-Decisions)
- [19 · Implementation Contract](19-Implementation-Contract)

### Sister Wikis
- [SpheradianOS Wiki](https://github.com/spheradian/spheradianos/wiki)
"""
    (wiki_dir / "_Sidebar.md").write_text(sidebar_md, encoding="utf-8")

    footer_md = (
        f"Spheradian (`Apache-2.0`) · "
        f"[Source Repository]({GITHUB_REPO_BLOB}README.md) · "
        f"[SpheradianOS Wiki]({SPHERADIANOS_WIKI}) · "
        f"[Security Policy]({GITHUB_REPO_BLOB}SECURITY.md)\n"
    )
    (wiki_dir / "_Footer.md").write_text(footer_md, encoding="utf-8")
    return wiki_dir


def main() -> int:
    repo_root = Path(os.path.abspath(Path(__file__).resolve().parent.parent))
    wiki_dir = build_wiki(repo_root)
    count = len(list(wiki_dir.glob("*.md")))
    print(f"Generated {count} Wiki pages in {wiki_dir}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
