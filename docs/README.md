# Nami Mini Documentation

These documents are organised with the [Diátaxis framework](https://diataxis.fr/): four modes of
documentation that answer four different questions. Pick the section that matches what you are
trying to do right now.

| If you want to… | Read | Section |
| --------------- | ---- | ------- |
| Learn Nami by doing, step by step | [Getting started](tutorials/getting-started.md) | **Tutorials** |
| Accomplish one specific task | [How-to guides](#how-to-guides) | **How-to** |
| Look up a fact: a flag, a key, an endpoint | [Reference](#reference) | **Reference** |
| Understand why the system is built this way | [Explanation](#explanation) | **Explanation** |
| Explore real-world workflows & applications | [Use cases](use-cases/README.md) | **Use cases** |

---

## Use cases

Real-world applications and multi-step workflows.

- [Use cases overview](use-cases/README.md) — index of architectural scenarios, selection decision tree, and quick reference.
- [Autonomous software engineering](use-cases/autonomous-software-engineering.md) — TDD loops (`/goal`), peer review swarms (`/swarm`), and automated skill synthesis.
- [Multimodal content production](use-cases/multimodal-content-production.md) — parallel image, narration, music, and video generation with FFmpeg assembly.
- [Institutional knowledge curation](use-cases/institutional-knowledge-curation.md) — SQLite Markdown wiki, ADR interviews (`/grill`), and procedural skill capture.
- [Deep technical research](use-cases/deep-research-and-artifacts.md) — multi-source web and codebase investigation with artifact-first context isolation.
- [Collaborative book publishing](use-cases/multi-agent-publishing.md) — 8-specialist manuscript authoring pipeline, runnable code verification, Pandoc, and QA.
- [Background automation & MCP](use-cases/background-automation-and-mcp.md) — headless Axum daemon, scheduled cron jobs, and Model Context Protocol integrations.

---

## Tutorials

Lesson-oriented, start to finish, with no assumed knowledge.

- [Getting started](tutorials/getting-started.md) — clone, configure, ask a question, open the
  REPL, serve the Web UI.

## How-to guides

Task-oriented recipes. Each one solves a single problem.

- [Add a custom command](how-to/add-custom-commands.md) — declare `/your-command` in `nami.json`.
- [Add a specialist sub-agent](how-to/add-sub-agents.md) — extend the agent roster statically in `nami.json` or dynamically via `/agent add`.
- [Connect an MCP server](how-to/connect-mcp-servers.md) — stdio subprocess or remote streamable
  HTTP.
- [Generate media](how-to/generate-media.md) — images, narration, music, video, and assembly.
- [Grow the wiki knowledge base](how-to/grow-the-wiki.md) — write, index, and recall Markdown
  knowledge.
- [Secure the workspace](how-to/secure-the-workspace.md) — `allowed_paths`, `read_only`, and what
  the guard actually blocks.
- [Use artifacts](how-to/use-artifacts.md) — list, view, promote, and clean sub-agent deliverables.
- [Run Nami as a service](how-to/run-as-a-service.md) — `serve`, ports, attaching clients,
  background runs and cron.
- [Run swarm pipelines & synthesize skills](how-to/run-swarm-pipelines.md) — multi-agent peer review
  pipelines (`/swarm`) and automated skill generation (`/goal --skill`).
- [Troubleshoot](how-to/troubleshoot.md) — the failures you are most likely to hit, and their fixes.

## Reference

Fact sheets. Nothing here teaches; it only states what exists.

- [CLI](reference/cli.md) — commands, options, exit codes, environment variables.
- [REPL commands](reference/repl.md) — every slash command and stream toggle.
- [Configuration](reference/configuration.md) — every `nami.json` key, type, and default.
- [HTTP API](reference/http-api.md) — endpoints exposed by `nami serve`.
- [Tools](reference/tools.md) — the toolsets the model can call, with parameters.
- [Project structure](reference/project-structure.md) — repository layout and module map.

## Explanation

Background and reasoning. Read when you need to know *why*, not *how*.

- [Architecture](explanation/architecture.md) — boot sequence and runtime topology.
- [Agents and delegation](explanation/agents-and-delegation.md) — root agent, specialists,
  `transfer_to_agent`, and artifact-first delegation.
- [Memory and knowledge](explanation/memory-and-knowledge.md) — SQLite sessions and the wiki index.
- [Context compaction](explanation/context-compaction.md) — how long conversations stay affordable.
- [Artifacts](explanation/artifacts.md) — the layered output storage strategy.
- [Security model](explanation/security-model.md) — `WorkspaceGuard`, read-only mode, and the
  trust boundary.
- [Media pipeline](explanation/media-pipeline.md) — parallel generation, manifests, ffmpeg
  assembly.

---

## Other documentation in this repository

| Location | Content |
| -------- | ------- |
| `README.md` | Project overview, feature summary, quick start. |
| `AGENTS.md` | Contributor and agent workflow: quality gates, coding conventions, module map. |
| `book/` | 20-chapter conceptual guide — the long-form narrative of how Nami works. |
| `wiki/` | The project's own knowledge base, indexed into SQLite at startup and searchable by the model through `search_wiki`. |
| `.skills/` | AgentSkills injected into every session (code review, media pipeline, research, wiki curation). |

## Conventions used in these documents

- Commands are shown for the repository root; `cargo run -- <args>` works without a prior install,
  `nami <args>` after `cargo install --path .` or when running a release binary.
- Configuration snippets are JSON fragments of `nami.json` unless stated otherwise.
- Paths such as `src/agent.rs` refer to real files — every claim here can be checked in the source.
