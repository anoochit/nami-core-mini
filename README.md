# Nami Mini

[![Release](https://github.com/anoochit/nami-core-mini/actions/workflows/release.yml/badge.svg)](https://github.com/anoochit/nami-core-mini/actions/workflows/release.yml)
[![Version](https://img.shields.io/badge/version-0.3.0-blue)](https://github.com/anoochit/nami-core-mini/releases)
[![Rust](https://img.shields.io/badge/rust-1.95%2B%20Edition%202024-orange?logo=rust)](https://www.rust-lang.org)
[![ADK Rust](https://img.shields.io/badge/built%20on-adk--rust%202.3.0-green)](https://github.com/zavora-ai/adk-rust)

Nami Mini is an AI assistant and autonomous agent framework built in Rust on Google's **Agent
Development Kit (`adk-rust`)** and **Axum**. One binary, one SQLite database, one HTTP port — with
hierarchical multi-agent delegation, MCP support, persistent memory, context compaction, workspace
sandboxing, and a multimodal media pipeline.

---

## Documentation

Documentation is organised with the [Diátaxis framework](https://diataxis.fr/) under [`docs/`](docs/README.md):

| Section | Start here |
| ------- | ---------- |
| **Tutorial** | [Getting started](docs/tutorials/getting-started.md) |
| **How-to** | [Add a sub-agent](docs/how-to/add-sub-agents.md) · [Connect MCP](docs/how-to/connect-mcp-servers.md) · [Generate media](docs/how-to/generate-media.md) · [all guides](docs/README.md#how-to-guides) |
| **Use cases** | [Real-world workflows](docs/use-cases/README.md) · [Autonomous engineering](docs/use-cases/autonomous-software-engineering.md) · [Media](docs/use-cases/multimodal-content-production.md) |
| **Reference** | [CLI](docs/reference/cli.md) · [Configuration](docs/reference/configuration.md) · [HTTP API](docs/reference/http-api.md) · [Tools](docs/reference/tools.md) |
| **Explanation** | [Architecture](docs/explanation/architecture.md) · [Agents & delegation](docs/explanation/agents-and-delegation.md) · [Security model](docs/explanation/security-model.md) |

Long-form material lives in [`book/`](book/index.md) (20 conceptual chapters), and the project's own
knowledge base lives in [`wiki/`](wiki/index.md) — indexed into SQLite at startup and searchable by
the model through `search_wiki`.

---

## Key Features

1. **Hierarchical multi-agent architecture & swarms (`src/agent.rs`, `src/config.rs`, `src/swarm.rs`)**
   - A root agent (`nami`) with **13 sub-agents declared in `nami.json`** — five core specialists
     (`researcher`, `coder`, `reviewer`, `tester`, `media`) plus an eight-role book-production team —
     all reached through `transfer_to_agent`, with generated delegation guidance appended to the root
     instruction.
   - **Heterogeneous provider routing:** per-sub-agent `provider` and `model` overrides (e.g. running
     local fast models via `ollama` alongside Gemini cloud reasoning), tool allowlists, and a `disabled` switch.
   - **Autonomous peer-to-peer swarms (`/swarm`):** pipeline orchestration (e.g. `coder` ➔ `reviewer` ➔ `tester`)
     with review iteration gates (`<revision>` / `<reject>` handling up to `--max-rounds`), strict pipeline validation, and specialist system instruction injection.
   - **Dynamic specialist agents (`/agent`):** create and register specialist agents on the fly in the REPL (`/agent add`), saved to `.agents/<name>.json`, hot-reloaded (`/agent reload`), and immediately available in `/swarm` pipelines.
   - **Retry & reflection plugin** (`adk-retry-reflect`): 3 retries per invocation with exponential
     backoff (100 ms → 10 s), shared across delegation boundaries.
   - **Artifact-first deliverables:** heavy specialists write structured Markdown reports into the
     artifact store and return only a concise plain-text summary plus the artifact path, keeping the
     context window lean.
   - **Automatic skill injection & synthesis (`src/skill_synthesis.rs`):** automatic skill loading from `.skills/`
     (bundled with 8 specialist skills including `code-reviewer`, `multimodal-pipeline`, `search-blog-post`, and `wiki-curator`)
     plus automated skill synthesis from successful `/goal` runs (`--skill <name>`).

2. **Rich tooling (`src/tools/`)**
   - **Workspace DevTools:** sandboxed `read_file`, `glob`, `grep`, `write_file`, `edit_file`,
     `apply_patch`, and `bash`, plus `execute_command` — all governed by `WorkspaceGuard`, rooted at
     canonicalized `allowed_paths`, with a 600-second command timeout and kill-on-drop.
   - **Web & Search:** `google_search` (Serper) and `web_fetch` (HTML → plain text, 15 s timeout, bounded
     output) — both supporting optional `save_as_artifact` to store raw payloads.
   - **Context Window Protection & Auto-Spillover:** Command execution and web fetching automatically
     spill over large payloads (exceeding 4,000 bytes for `execute_command` and 15,000 bytes for `web_fetch`)
     directly into versioned artifacts to preserve model context.
   - **Artifact Tools:** dedicated `save_artifact` and `load_artifacts` tools for context-lean deliverable workflows.
   - **Local knowledge:** `search_wiki` queries the `wiki/` Markdown knowledge base indexed into
     SQLite — no API key, no network.
   - **Utilities:** `get_datetime`, `get_weather_forecast`.
   - **MCP:** stdio subprocess servers and remote streamable-HTTP endpoints (`src/mcp.rs`), with
     auto-restart supervision and `{server_id}__{tool}` name collision handling.

3. **Persistent memory and a background server (`src/memory.rs`, `src/server.rs`)**
   - SQLite-backed sessions and long-term memory (`adk-session`, `adk-memory`) in a single
     `nami.db`.
   - The `wiki/` tree is wiped-and-reindexed at every boot (async: blocking traversal offloaded to
     the Tokio blocking pool), then recalled at runtime through `search_wiki`.
   - Axum HTTP server (`serve`) with SSE streaming, Web UI at `/ui/`, durable background runs
     (`/api/runs`), cron scheduling (`/api/cron`), and a machine-readable
     `/api/surface/openapi.json`.
   - CLI modes `chat` and `ask` with configurable stream visibility
     (`show_thinking`, `show_tool_call`, `show_tool_result`, `show_answer`) and native model reasoning/thinking configuration (Gemini and Anthropic).

4. **Context compaction (`src/compaction.rs`)**
   - Post-run, interval-based history summarisation (default: every 4 invocations, with configurable
     overlap) so long conversations stay affordable; a `[Context Summary]` system event replaces the
     compacted window.

5. **Versioned artifact management (`src/artifact.rs`)**
   - `FileArtifactService` (`adk-artifact`): immutable `v1.json`, `v2.json`, … version files,
     atomic hard-link publishes, crash-safe saves.
   - REST access at `/api/sessions/{app}/{user}/{session}/artifacts`, agent access through
     `load_artifacts`, and interactive management through `/artifact`.
   - Promotion pipeline: `/artifact promote` graduates a deliverable into `wiki/`, where it is
     indexed on the next startup.

6. **Multimodal media pipeline (`src/media/`, `src/tools/media.rs`)**
   - Five tools — `generate_image`, `generate_tts`, `generate_music`, `generate_video`,
     `assemble_audio_video` — writing outputs straight to the artifact store and returning metadata
     only (never base64), each call annotated with a `run-<id>-manifest.json`.
   - Parallel tool execution for media sub-agents, a raised 660 s tool timeout for video renders,
     ffmpeg-backed assembly with video-as-master-clock semantics and optional video looping (`loop_video: true`), and opt-in gating via
     `media.enabled`.

---

## Project Structure

```text
├── Cargo.toml                # Package `nami`, edition 2024; path dependencies into adk-rust/
├── nami.json                 # Identity, sub-agents, toolsets, MCP servers, CLI toggles
├── .env.example              # GOOGLE_API_KEY, SERPER_API_KEY, PORT, RUST_LOG, ...
├── AGENTS.md                 # Contributor workflow, quality gates, coding conventions
├── .github/workflows/        # Multi-arch release builds (Linux, macOS, Windows) on v* tags
├── .skills/                  # Auto-injected skills (code-reviewer, multimodal-pipeline, ...)
├── .agents/                  # Dynamic specialist agents saved via /agent add (<name>.json)
├── wiki/                     # Durable Markdown knowledge base indexed into SQLite on boot
├── book/                     # 20-chapter conceptual guide and architecture documentation
├── docs/                     # Diátaxis documentation (tutorials, how-to, use cases, reference, explanation)
├── artifacts/                # Transient deliverables (git-ignored)
├── media/                    # Generated binary assets (git-ignored)
├── adk-rust/                 # Vendored ADK-Rust workspace (git-ignored path dependencies)
└── src/                      # 17 modules across 32 .rs files
    ├── main.rs               # Entrypoint and CLI subcommand dispatcher
    ├── agent.rs              # Root + sub-agent construction, plugins, MCP wiring
    ├── config.rs             # nami.json schema, defaults, aliases, validation
    ├── server.rs             # Axum app, background runs, cron, server lifecycle
    ├── api_client.rs         # SSE-speaking HTTP client for chat/ask
    ├── cli.rs                # REPL, prompt parsing, stream rendering, slash commands
    ├── memory.rs             # SQLite services and the wiki Markdown indexer
    ├── workspace.rs          # WorkspaceGuard path confinement
    ├── compaction.rs         # Interval-based history compaction config
    ├── mcp.rs                # stdio and remote MCP managers
    ├── artifact.rs           # FileArtifactService helpers for /artifact
    ├── grill.rs / plan.rs / goal.rs   # /grill, /plan, /goal workflows
    ├── skill_synthesis.rs    # Automated skill synthesis into .skills/<name>/SKILL.md
    ├── swarm.rs              # Multi-agent peer-to-peer swarm pipeline orchestrator
    ├── tools/                # filesystem, search, fetch, wiki, weather, datetime, media, artifact
    └── media/                # image, tts, music, video, assemble, manifest
```

---

## Getting Started

### Prerequisites

- **Rust 1.95+** (edition 2024)
- **Google Gemini API key** (default `google` provider)
- **FFmpeg on `PATH`** — only for media assembly and MP3 conversion

Optional: a [Serper.dev](https://serper.dev) key for `google_search`, and `npx` for the example
stdio MCP server.

### Build and configure

```bash
git clone https://github.com/anoochit/nami-core-mini.git
cd nami-core-mini
cargo build

cp .env.example .env        # then set GOOGLE_API_KEY
```

Edit `nami.json` for model names, system instructions, sub-agents, toolsets, MCP servers, CLI
display toggles, workspace paths, and media options — see the
[configuration reference](docs/reference/configuration.md).

### Run

```bash
cargo run -- chat                        # interactive REPL (default command)
cargo run -- ask "Explain how Nami works" # one question, streamed answer, exit
cargo run -- serve --port 8080           # HTTP API + Web UI on http://127.0.0.1:8080/ui/
```

Clients can attach to a running server instead of starting one:

```bash
cargo run -- chat --url http://127.0.0.1:8080
```

### REPL commands

| Command | Effect |
| ------- | ------ |
| `/new` | Start a fresh session (resets `/stats` and any `/grill` interview) |
| `/session` | Show server URL, app name, session ID, provider, model |
| `/stats` | Session token usage: turns, prompt, output, thinking, total |
| `/skills` | List skills auto-loaded from `.skills/` |
| `/grill` | Interview to clarify requirements → artifact `user:grill_<topic>.md` |
| `/plan` | Structured implementation plan → artifact `user:plan_<topic>.md` |
| `/goal` | Autonomous loop verified by shell command/evaluator (`--skill` auto-synthesizes skills) |
| `/swarm` | Autonomous multi-agent pipeline (`--pipeline a,b,c`) with peer review iteration gates |
| `/agent` | Dynamic specialist management: `list` (`ls`) · `add <name> "<instruction>"` · `reload` |
| `/artifact` | `list` (`ls`) · `view <name> [version]` (`cat`, `show`, `read`) · `versions <name>` · `export <name> [dst] [v]` (`dump`, `save`) · `promote <src> <wiki_dst>` · `clean <name>` (`clear`) |
| `/help` | All commands, including custom shortcuts |
| `exit` / `quit` | Leave the REPL (shuts the background server down) |

Custom shortcuts (e.g. `/review`, `/summarize`, `/wiki`, `/check`, `/explain`, `/fix`, `/refactor`, `/doc`, `/media`, `/sh`, `/post`, `/social`) are declared in `nami.json` under `commands`,
with optional `{args}` substitution or context appending. Ctrl-C cancels the current turn without
leaving the REPL. Full details: [REPL reference](docs/reference/repl.md).

---

## Artifact System

Nami stores output in three layers:

| Directory | Type | Lifecycle | Managed by |
| --------- | ---- | --------- | ---------- |
| `artifacts/` | Versioned deliverables — reports, plans, grilling specs, media outputs | Transient, git-ignored | `adk-artifact`, `/grill`, `/plan`, `/artifact`, media tools |
| `media/` | Auto-exported media assets (`.mp4`, `.png`, `.mp3`, `.wav`) and transient scratch dirs (`.scratch/<run_id>`) | Finished files persist for playback; scratch dirs removed after each run | Media pipeline (`auto_export`), `/artifact export` |
| `wiki/` | Durable Markdown knowledge base | Persistent, versioned in git | Agent writes, `/artifact promote`, `search_wiki` |

- **Crash-safe versioning:** every save writes `v{n}.json` through a temp file and an atomic link
  swap; concurrent saves retry up to 1024 times.
- **Session vs user scope:** `report.md` belongs to the current session; `user:report.md` survives
  `/new`.
- **Sub-agent convention:** `researcher` → `save_artifact("research_<topic>.md")`,
  `reviewer` → `save_artifact("review_<target>.md")`, `tester` → `save_artifact("test_<target>.md")`; media tools
  → `run-<id>-<kind>-<n>.<ext>`.
- **Export & promotion:** `/artifact export` dumps deliverables directly to standalone disk files (defaulting to `./media/`); `/artifact promote` elevates artifacts into `wiki/` as durable knowledge.

See [how-to: use artifacts](docs/how-to/use-artifacts.md) and
[explanation: artifacts](docs/explanation/artifacts.md).

---

## Quality Gates

```bash
cargo check      # fast compile check
cargo clippy     # must pass with zero warnings
cargo test       # 179 colocated tests (174 passed, 5 ignored) across the crate
```

Conventions: zero `unsafe`, `println!` only in `cli.rs`/`main.rs`, `tracing` everywhere else,
`anyhow` errors with actionable context, and colocated `#[cfg(test)]` modules. See
[`AGENTS.md`](AGENTS.md) for the full contributor guide.

## Releases

Tagging `v*` triggers [release.yml](.github/workflows/release.yml), which builds
`x86_64`/`aarch64` Linux, `x86_64` Windows, and `x86_64`/`aarch64` macOS archives bundling the
binary with `nami.json`, `.env.example`, `.skills/`, and `wiki/`.
