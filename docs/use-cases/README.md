# Nami Mini Use Cases

This guide demonstrates practical, real-world scenarios where Nami Mini delivers autonomous AI agency, multi-agent orchestration, and developer productivity.

Each use case provides an architectural walkthrough, step-by-step commands, configuration snippets, and best practices.

---

## Use Cases at a Glance

| Use Case | Core Capabilities | Primary Commands & Agents |
| -------- | ----------------- | ------------------------- |
| [**1. Autonomous Software Engineering & TDD**](autonomous-software-engineering.md) | Self-directed bug fixing, Ralph Wiggum loops, multi-agent peer review pipelines, deterministic verification. | `/goal`, `/swarm`, `/grill`, `/plan`, `coder`, `reviewer`, `tester` |
| [**2. Multimodal Content Production**](multimodal-content-production.md) | Parallel image, narration audio, background music, and video generation assembled into finished MP4s. | `/media`, `/post`, `media` specialist, `assemble_audio_video` |
| [**3. Institutional Knowledge Curation & Skill Synthesis**](institutional-knowledge-curation.md) | Self-growing SQLite Markdown wiki, automated ADR compilation, procedural skill generation. | `search_wiki`, `/goal --skill`, `/grill`, `/artifact promote` |
| [**4. Deep Technical Research & Artifact Isolation**](deep-research-and-artifacts.md) | Multi-source web and codebase research, saving detailed reports as versioned artifacts to prevent context bloat. | `researcher`, `save_artifact`, `/artifact`, `google_search` |
| [**5. Collaborative Book & Documentation Publishing**](multi-agent-publishing.md) | Multi-specialist authoring pipeline: outlining, drafting, runnable code testing, diagrams, Pandoc publishing, QA. | `/swarm`, `project_overview`, `content_writer`, `editor_proofreader` |
| [**6. Background Automation, Daemons & MCP Integration**](background-automation-and-mcp.md) | Headless Axum server, scheduled cron triggers, persistent SQLite state, external tool integration via MCP. | `nami serve`, `/api/runs`, `/api/cron`, `mcpServers`, `WorkspaceGuard` |

---

## How to Choose the Right Workflow

```text
                                 What is your goal?
                                         │
     ┌───────────────────┬───────────────┴───────────────┬───────────────────┐
     ▼                   ▼                               ▼                   ▼
Write/Fix Code    Produce Media                 Research & Learn       Automate Systems
     │                   │                               │                   │
  Is it a             Do you need                     Is it a             Do you need
 single test?        full video?                    quick fact?          a background
  ┌──┴──┐              ┌──┴──┐                        ┌──┴──┐               daemon?
  │     │              │     │                        │     │               ┌──┴──┐
 Yes    No            Yes    No                      Yes    No             Yes    No
  │     │              │     │                        │     │               │     │
/goal /swarm        /media  /media                  search  Deep           Serve  CLI
loop  pipeline      pipeline single asset           wiki    research      HTTP/   single
                            (images/audio)                  + artifact     Cron   task
```

### 1. Interactive Exploration vs. Autonomous Execution

- **Interactive REPL (`nami chat`)**: Best when exploring requirements with `/grill`, sketching an architecture with `/plan`, or querying the codebase.
- **Autonomous Loops (`/goal`)**: Best when there is a deterministic pass/fail check (such as `cargo test`, `npm test`, or `pytest`). Nami iterates on code until the check passes.
- **Collaborative Pipelines (`/swarm`)**: Best for features requiring separation of concerns: one agent writes code, an independent reviewer audits the diff, and a tester validates the build.

### 2. Context Window Health via Artifacts

Nami enforces a strict **Plain Text Response Policy** during conversation turns. Long markdown reports, logs, and generated scripts are saved using `save_artifact` rather than streamed directly into the session history. This keeps token usage minimal and prevents context degradation over long development sessions.

### 3. Safety and Confinement

All filesystem and shell operations are restricted by `WorkspaceGuard`. Before running autonomous workflows or connecting external MCP servers, ensure `nami.json` defines your `allowed_paths` and whether `read_only` mode should be active.

---

## Detailed Guides

Explore the individual guides for complete configurations, prompt examples, and verification steps:

1. [Autonomous Software Engineering & TDD](autonomous-software-engineering.md)
2. [Multimodal Content Production](multimodal-content-production.md)
3. [Institutional Knowledge Curation & Skill Synthesis](institutional-knowledge-curation.md)
4. [Deep Technical Research & Artifact Isolation](deep-research-and-artifacts.md)
5. [Collaborative Book & Documentation Publishing](multi-agent-publishing.md)
6. [Background Automation, Daemons & MCP Integration](background-automation-and-mcp.md)
