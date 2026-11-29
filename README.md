# Nami Mini

[![Release](https://github.com/anoochit/nami-core-mini/actions/workflows/release.yml/badge.svg)](https://github.com/anoochit/nami-core-mini/actions/workflows/release.yml)
[![Version](https://img.shields.io/badge/version-0.1.1-blue)](https://github.com/anoochit/nami-core-mini/releases)
[![Rust](https://img.shields.io/badge/rust-1.95%2B%20Edition%202024-orange?logo=rust)](https://www.rust-lang.org)
[![ADK Rust](https://img.shields.io/badge/built%20on-adk--rust%203.0.0-green)](https://github.com/zavora-ai/adk-rust)

Nami Mini is an advanced AI assistant and autonomous agent framework built in Rust, powered by the **Agent Development Kit (`adk-rust`)** and Google's Gemini models. It combines a robust single-binary architecture with hierarchical multi-agent delegation, Model Context Protocol (MCP) support, SQLite-backed persistent memory and sessions, context compaction, workspace security sandboxing, and multimodal media generation (image, text-to-speech, background music, and video synthesis).

---

## Key Features

1. **Modular Agent Architecture (`src/agent.rs`, `src/config.rs`)**
   - Hierarchical multi-agent setup: A primary root agent (`nami-mini`) with specialized sub-agents (`researcher`, `coder`, `reviewer`, `tester`, `media`).
   - Automatic skill injection (`adk-skill`) and tool delegation via `transfer_to_agent`.
   - Retry & Reflection plugin (`adk-retry-reflect`) allowing agents to self-correct upon tool execution failures.
   - **Artifact-First Deliverables:** Heavy specialist sub-agents (`researcher`, `reviewer`, `tester`) write structured Markdown reports to `artifacts/` and return only concise plain-text summaries back to the coordinator, preventing context window bloat.

2. **Rich Tooling & Ecosystem Integration (`src/tools/`)**
   - **Devtools & Filesystem:** Sandboxed file reading/writing, directory traversal, and command execution governed by `WorkspaceGuard`. All allowed roots are resolved to absolute canonical paths at startup (missing directories are created automatically), ensuring reliable scope enforcement. Shell commands run strictly inside validated workspace roots and are protected with a 10-minute timeout that kills orphaned processes automatically.
   - **Web Search & Data:** Google search integration (`google_search`), Web HTML plain-text extractor (`web_fetch`), date/time utilities, and weather forecasting.
   - **Local Knowledge Retrieval:** `search_wiki` queries the `wiki/` Markdown knowledge base indexed into SQLite long-term memory — no API key and no network required.
   - **Model Context Protocol (MCP):** Full support for both Stdio subprocess servers and remote streamable HTTP MCP endpoints (`src/mcp.rs`).

3. **Persistent Memory & Background Server (`src/memory.rs`, `src/server.rs`)**
   - SQLite-backed state storage (`adk-session`, `adk-memory`) for multi-turn conversations and long-term agent recall.
   - Long-term memory is driven by `wiki/`: Markdown documents are re-indexed at every startup and recalled at runtime through the `search_wiki` tool. Indexing runs fully async (blocking filesystem traversal and reads are offloaded to the Tokio blocking pool) to keep the runtime responsive under heavy load.
   - High-performance HTTP server (`serve`) built with Axum (`src/server.rs`) exposing SSE streams, Web UI (`/ui/`), durable background runs (`/api/runs`), and scheduled cron jobs (`/api/cron`).
   - CLI modes (`chat`, `ask`) supporting configurable output visibility (`show_tool_call`, `show_tool_result`, `show_thinking`) and clean answer-only ask responses.

4. **Advanced Context Compaction (`src/compaction.rs`)**
   - Post-run conversation history compaction to maintain efficient context windows over long interaction sessions.

5. **Artifact Management with `adk-artifact` (`src/artifact.rs`)**
   - Structured output storage backed by Google ADK's `adk-artifact` engine (`FileArtifactService`): supports versioned, crash-safe artifact persistence across agent turns.
   - **REST & Runner Integration:** Exposed over `/api/sessions/{app_name}/{user_id}/{session_id}/artifacts` and injected into the execution runner for tools via `ToolContext::artifacts()`.
   - **Load Artifacts Tool:** Built-in `load_artifacts` tool available for coordinator and sub-agents to recall saved artifacts into working context.
   - **`/artifact` REPL command** provides interactive listing, preview, cleanup, and wiki promotion of generated artifacts.
   - Promotion pipeline: artifacts can be elevated into the durable `wiki/` knowledge base via `/artifact promote`, making findings searchable on the next startup.
   - `artifacts/` is git-ignored by default and complementary to but separate from the `media/` binary asset pipeline.

6. **Multimodal Media Pipeline (`src/media/`, `src/tools/media.rs`)**
   - Generates rich multimedia content from stories or topics using specialized Gemini models:
     - **Images** (`generate_image`)
     - **Voiceover Audio / TTS** (`generate_tts`)
     - **Background Music** (`generate_music` via Lyria)
     - **Video Clips** (`generate_video` via Gemini Interactions API)
     - **Audio/Video Assembly** (`assemble_audio_video`)

---

## Project Structure

```text
├── Cargo.toml                # Rust dependencies and workspace configuration
├── nami.json                 # Agent configuration, sub-agents, tools, MCP servers, and CLI toggles
├── .skills/                  # Automatic skill definitions (code-reviewer, multimodal-pipeline)
├── src/
│   ├── main.rs               # CLI entrypoint and subcommand dispatcher
│   ├── agent.rs              # Agent builder, model setup, and plugin configuration
│   ├── api_client.rs         # SSE-speaking HTTP client for CLI surfaces
│   ├── cli.rs                # Interactive REPL, prompt parsing, stream rendering, and REPL commands (/skills, /stats)
│   ├── config.rs             # Configuration structs and validation logic
│   ├── server.rs             # Axum HTTP server, static UI routes, background runs, and cron jobs
│   ├── memory.rs             # SQLite memory adapter and wiki Markdown knowledge indexer
│   ├── workspace.rs          # Security guard for file operations and sandboxing
│   ├── compaction.rs         # Context window compaction logic
│   ├── mcp.rs                # Stdio subprocess and remote HTTP MCP server managers
│   ├── grill.rs              # Interactive /grill REPL command for idea refining
│   ├── plan.rs               # Interactive /plan REPL command for task decomposition
│   ├── goal.rs               # Interactive /goal REPL command for autonomous loops
│   ├── artifact.rs           # Artifact management: list, view, promote, clean sub-agent outputs
│   ├── media/                # Multimedia generation, assembly, and manifests
│   └── tools/                # Built-in toolsets (filesystem, search, fetch, weather, datetime, wiki)
├── artifacts/                # Transient sub-agent deliverables (git-ignored): research reports, audit checklists, test matrices
├── media/                    # Generated binary media assets (git-ignored): images, audio, video, manifests
├── book/                     # Comprehensive conceptual guide & architecture chapters
└── wiki/                     # Durable Markdown knowledge base indexed into SQLite long-term memory
```

---

## Getting Started

### Prerequisites

- **Rust 2024 edition** (nightly/stable toolchain matching Cargo.toml)
- **Google Gemini API Key** (configured in `.env` or environment variables)

### Configuration

Edit `nami.json` to configure model names, system instructions, enabled tools, MCP servers, CLI display toggles (`show_tool_call`, `show_tool_result`, `show_thinking`), and media generation options.

### Running Nami Mini

- **Start interactive chat:**

  ```bash
  cargo run -- chat
  ```

- **Ask a single question:**

  ```bash
  cargo run -- ask "Explain how Nami Mini works"
  ```

- **Start the HTTP server:**

  ```bash
  cargo run -- serve --port 8080
  ```

### In-Chat Commands (REPL)

Interactive sessions in `nami chat` support built-in slash commands:

| Command | Effect |
| --------- | -------- |
| `/new` | Start a new conversation session (resets `/stats` counters) |
| `/session` | Show current server URL, app name, and session ID |
| `/stats` | Show token usage for the current session (prompt, output, thinking, total) |
| `/skills` | List auto-loaded skills (the same skill index the agents load from `.skills/`) |
| `/help` | List all commands, including custom shortcuts |
| `/grill` | Interview to clarify requirements and write `artifacts/grill_<topic>.md` |
| `/plan` | Generate a structured implementation plan (`artifacts/plan_<topic>.md`) |
| `/goal` | Run autonomous Ralph Wiggum development loop |
| `/artifact` | Manage sub-agent artifacts (list, view, promote to wiki, clean) |
| `exit` / `quit` | Leave the REPL |

Custom prompt shortcuts (e.g. `/review`, `/summarize`, `/wiki`) are declared in `nami.json` under `"commands"`, with optional `{args}` substitution, and expand into model prompts before the skill matcher and tools run.

---

## Artifact System

Nami uses a layered output storage strategy backed by `adk-artifact` to keep the conversation context lean and deliverables organized:

| Directory | Type | Lifecycle | Managed By |
| ----------- | ------ | ----------- | ------------ |
| `artifacts/` | Textual/Markdown & versioned deliverables (`grill_*.md`, `plan_*.md`, sub-agent reports) | Transient, git-ignored | `adk-artifact`, `/grill`, `/plan`, `/artifact` |
| `media/` | Binary assets (PNG, MP3, MP4) | Transient, git-ignored | `media` sub-agent |
| `wiki/` | Durable knowledge base | Persistent, versioned | `search_wiki` / wiki tools |

**Native ADK & REST Capabilities:**

- **Crash-Safe Versioning:** Artifacts written through `FileArtifactService` create immutable version files (`v1.json`, `v2.json`, ...) with atomic link swaps.
- **REST Endpoints:** Query session artifacts via `GET /api/sessions/{app}/{user}/{session}/artifacts` or retrieve content with `GET /api/sessions/{app}/{user}/{session}/artifacts/{name}`.
- **Agent Tool (`load_artifacts`):** Agents can load stored artifacts programmatically during reasoning turns.

**`/artifact` subcommands:**

```bash
/artifact list [dir]               # List artifacts (default: artifacts/)
/artifact view <path>              # Preview artifact file contents (auto-unpacks adk-artifact json)
/artifact promote <src> <wiki_dst> # Copy artifact into wiki/ knowledge base
/artifact clean [dir]              # Remove all artifact files in directory
```

**Sub-agent artifact convention:** `researcher` writes to `artifacts/research_<topic>.md`, `reviewer` to `artifacts/review_<target>.md`, and `tester` to `artifacts/test_<target>.md`. Each returns only a concise plain-text summary and the file path to the coordinator.
