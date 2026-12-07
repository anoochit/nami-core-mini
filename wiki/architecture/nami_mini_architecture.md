# Nami Mini Architecture & Implementation Details

Nami Mini is designed around a single-binary ethos built on top of Google's Agent Development Kit (`adk-rust`) and Axum. It runs as one process with one SQLite database (`nami.db`) and exposes one HTTP port.

## Architecture Overview

```mermaid
graph TD
    subgraph Boot ["1. Boot & Initialization (src/main.rs)"]
        ENV[".env / dotenvy"] --> MAIN["main process"]
        CFG["nami.json"] --> MAIN
        MAIN --> WG["WorkspaceGuard\n(Sandboxing)"]
        MAIN --> MEM["NamiMemory\n(nami.db / Wiki Index)"]
        MAIN --> ART["FileArtifactService\n(artifacts/)"]
    end

    subgraph Core ["2. Agent Delegation Core (src/agent.rs)"]
        MAIN --> ROOT["Root Agent: nami"]
        ROOT --> RR["Retry & Reflect Plugin"]
        ROOT --> SKILLS[".skills/ Context Auto-Injection"]
        
        ROOT -- "transfer_to_agent" --> SPECS
        ROOT -- "transfer_to_agent" --> BOOK

        subgraph SPECS ["Core Specialists"]
            RESEARCHER["researcher"]
            CODER["coder"]
            REVIEWER["reviewer"]
            TESTER["tester"]
            MEDIA["media"]
        end

        subgraph BOOK ["Book Production Roles"]
            PO["project_overview"]
            CW["content_writer"]
            EP["editor_proofreader"]
            RA["research_assistant"]
            CEG["code_example_generator"]
            DI["diagram_illustration"]
            PF["publishing_formatting"]
            QA["quality_assurance"]
        end
    end

    subgraph Pipeline ["3. Execution & Tooling Pipeline"]
        ROOT --> COMP["History Compaction\n(src/compaction.rs)"]
        ROOT --> TOOLS["Tooling & Integrations"]
        
        TOOLS --> FS["Sandboxed File & Shell\n(read_file, write_file, bash)"]
        TOOLS --> WEB["Web Tools\n(google_search, web_fetch)"]
        TOOLS --> WIKI["Knowledge Base\n(search_wiki)"]
        TOOLS --> MCP["MCP Integrations\n(src/mcp.rs)"]
        TOOLS --> MM["Multimodal Pipeline\n(src/media/)"]
    end

    FS --> WG
    WIKI --> MEM
    MM --> ART
```

## Key System Architecture

### 1. Boot Sequence (`src/main.rs`)
- Loads environment variables via `dotenvy`.
- Initializes `tracing_subscriber` logging based on `RUST_LOG`.
- Parses CLI arguments (`chat`, `serve`, `ask`, `help`, `version`).
- Loads and validates configuration from `nami.json` (`src/config.rs`).
- Instantiates `WorkspaceGuard` (`src/workspace.rs`) for path sandboxing.
- Initializes `NamiMemory` (`src/memory.rs`), performing a wipe-and-reindex of `wiki/**/*.md` into SQLite.
- Initializes `FileArtifactService` (`src/artifact.rs`) for versioned artifact management in `artifacts/`.
- Builds the root agent and sub-agents (`src/agent.rs`), attaching tools, skills, retry-reflect plugins, and MCP connections.
- Dispatches execution to HTTP server (`serve`), interactive REPL (`chat`), or single query execution (`ask`).

### 2. Hierarchical Agent Delegation (`src/agent.rs`, `src/config.rs`)
- Root agent `nami` delegates tasks to 13 sub-agents via `transfer_to_agent`.
- Core specialists include `researcher`, `coder`, `reviewer`, `tester`, and `media`.
- Book production roles include `project_overview`, `content_writer`, `editor_proofreader`, `research_assistant`, `code_example_generator`, `diagram_illustration`, `publishing_formatting`, and `quality_assurance`.
- Each sub-agent can have per-agent model overrides, tool allowlists, and specific instructions.
- Retry & reflection plugin (`adk-retry-reflect`) handles transient tool or model errors (up to 3 retries with exponential backoff).
- Context skills auto-injected from `.skills/`.

### 3. Rich Tooling & Sandboxing (`src/tools/`, `src/workspace.rs`)
- Sandboxed file and shell operations (`read_file`, `glob`, `grep`, `write_file`, `edit_file`, `apply_patch`, `bash`, `execute_command`) strictly confined by `WorkspaceGuard`.
- External web tools (`google_search`, `web_fetch`).
- Knowledge base integration (`search_wiki`).
- MCP integrations (`src/mcp.rs`) supporting stdio subprocess servers and streamable-HTTP endpoints.

### 4. History Compaction (`src/compaction.rs`)
- Compacts long conversation history every N turns (default 4 invocations).
- Summarizes historical turns into a `[Context Summary]` system message while retaining configured context overlap.

### 5. Multimodal Pipeline (`src/media/`, `src/tools/media.rs`)
- Support for image generation, TTS, music generation, video rendering, and audio/video assembly.
- Writes generated output files directly to `artifacts/` or `media/` and records run metadata manifests.

### 6. Automation Loops & Swarm Pipelines (`src/swarm.rs`, `src/goal.rs`, `src/plan.rs`, `src/grill.rs`)
- `/grill`: Interactive requirements inquisitor compiling architectural specifications into `user:grill_<topic>.md`.
- `/plan`: Codebase-grounded decomposition into checklist steps saved to `user:plan_<topic>.md`.
- `/goal`: Autonomous Ralph Wiggum fresh-context loops with deterministic shell or natural-language evaluator checks, featuring automated skill synthesis via `--skill <name>`.
- `/swarm`: Peer-to-peer multi-agent pipelines (e.g. `coder` ➔ `reviewer` ➔ `tester`) with strict pipeline validation and review feedback iteration gates (`<revision>` / `<reject>` / `<approved>`).

### 7. Dynamic Specialist Agents (`src/cli.rs`, `src/config.rs`)
- Runtime agent creation in REPL via `/agent add`, hot-reloading from `.agents/` via `/agent reload`, and inspection via `/agent list`.
- Dynamic agents are stored in `.agents/<name>.json`, auto-loaded on boot, and immediately available for `/swarm` pipelines.
