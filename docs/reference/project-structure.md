# Reference: Project Structure

```text
nami-core-mini/
├── Cargo.toml                # Package `nami` v0.3.0, edition 2024; path deps into adk-rust/
├── Cargo.lock
├── nami.json                 # Runtime configuration (identity, agents, tools, MCP, CLI toggles)
├── .env / .env.example       # Credentials and deployment env vars (only the template is tracked)
├── .gitignore                # Ignores adk-rust/, target/, nami.db*, /media/, /artifacts/, /generated/
├── AGENTS.md                 # Contributor and agent development guide
├── README.md                 # Project overview
├── .github/workflows/
│   └── release.yml           # Multi-arch release builds on v* tags
├── .skills/                  # Auto-injected AgentSkills (SKILL.md + assets)
│   ├── code-reviewer/
│   ├── multimodal-pipeline/
│   ├── research-specialist/
│   ├── wiki-curator/
│   ├── book-mockup-generator/
│   ├── book-promo-image-post/
│   ├── facebook-post-image/
│   └── search-blog-post/
├── .agents/                  # Dynamic specialist agent configurations (<name>.json)
├── wiki/                     # Durable Markdown knowledge base, indexed into SQLite on boot
│   ├── index.md              # Category registry
│   └── rust-basics/  stories/
├── book/                     # 20-chapter conceptual guide + architecture documentation
├── artifacts/                # Transient deliverables (git-ignored): grill/plan/review/test reports
├── media/                    # Generated binary assets and auto-exported media (git-ignored): images, audio, video
├── generated/                # Additional generated output (git-ignored)
├── nami.db                   # SQLite sessions + memory index (git-ignored)
├── adk-rust/                 # Vendored ADK-Rust workspace (git-ignored) — path dependencies
└── src/                      # 17 modules across 32 .rs files
```

---

## Source modules

| Module | Files | Responsibility |
| ------ | ----- | ------------ |
| `main.rs` | 1 | Entrypoint, CLI argument parsing (`chat` / `serve` / `ask`), boot order, help/version. |
| `agent.rs` | 1 | Builds the root agent and the sub-agent roster, attaches plugins, skills, MCP toolsets, compaction, and the artifact tool. |
| `config.rs` | 1 | `NamiConfig` schema, serde defaults and aliases, validation, `mcpServers` stdio/remote split, sub-agent provider overrides. |
| `server.rs` | 1 | Axum app assembly (`ServerBuilder`), background runs, cron scheduler, Web UI routes, `NamiServer` lifecycle with health polling and graceful shutdown. |
| `api_client.rs` | 1 | SSE-speaking HTTP client used by `chat` and `ask`. |
| `cli.rs` | 1 | Interactive REPL: prompt parsing, custom shortcuts, stream rendering, built-in slash commands. |
| `memory.rs` | 1 | `NamiMemory`: SQLite session/memory services plus the async `wiki/` Markdown indexer. |
| `workspace.rs` | 1 | `WorkspaceGuard`: canonical path confinement, read-only enforcement, traversal defence. |
| `compaction.rs` | 1 | Maps `compaction` config onto the ADK `EventsCompactionConfig`. |
| `mcp.rs` | 1 | `McpServerManager` for stdio subprocesses and direct streamable-HTTP MCP connections. |
| `artifact.rs` | 1 | `FileArtifactService` creation and `/artifact` commands (list, view, versions, export, promote, clean). |
| `grill.rs` | 1 | `/grill` requirements interview → artifact `user:grill_<slug>.md`. |
| `plan.rs` | 1 | `/plan` task decomposition → artifact `user:plan_<slug>.md`. |
| `goal.rs` | 1 | `/goal` autonomous development loop with shell/evaluator check, with optional `--skill` automated synthesis. |
| `skill_synthesis.rs` | 1 | Automated skill synthesis into `.skills/<name>/SKILL.md` with YAML frontmatter. |
| `swarm.rs` | 1 | `/swarm` autonomous peer-to-peer multi-agent pipeline orchestrator with review feedback iteration gates. |
| `tools/` | 9 | Built-in toolsets: `filesystem` (with auto-spillover), `search` (`google_search`), `fetch` (`web_fetch` with auto-spillover), `wiki` (`search_wiki`), `weather`, `datetime`, `media`, `artifact` (`save_artifact`), plus `mod.rs` registration. |
| `media/` | 7 | Multimodal pipeline: `image`, `tts`, `music`, `video`, `assemble` (ffmpeg with `loop_video`), `manifest`, `mod`. |

## Conventions

| Rule | Detail |
| ---- | ------ |
| Output | `println!`/`eprintln!` exist only in `src/cli.rs` and `src/main.rs`; every other module logs through `tracing`. |
| Errors | `anyhow::Result<T>` with actionable `.context(...)` strings; no crate-local error enums. |
| Comments | Thai comments record architectural invariants and SDK constraints; English carries logs, user-facing errors, and wire strings. |
| Tests | Colocated `#[cfg(test)]` modules — there is no `tests/` directory. 179 test functions (174 passed, 5 ignored) across 27 files. |
| Safety | Zero `unsafe` blocks; `cargo clippy` must pass with zero warnings. |

## Related documentation

- [architecture.md](../explanation/architecture.md) — how the modules cooperate at runtime.
- [use-cases/README.md](../use-cases/README.md) — practical real-world workflows and scenarios.
- [tools.md](tools.md) — the toolsets the model can call.
- `book/index.md` — the long-form conceptual guide (20 chapters).
- `AGENTS.md` — contributor workflow and quality gates.
