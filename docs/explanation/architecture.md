# Explanation: Architecture

Nami Mini is one process, one database, one port. Everything else — the agent roster, the toolsets,
the MCP servers, the media pipeline — is configuration read from `nami.json` at boot.

---

## The single-binary ethos

| Principle | Consequence |
| --------- | ----------- |
| One compiled process | No background microservices, no Redis queues, no dynamic plugin libraries. |
| One SQLite database | `nami.db` holds sessions and the long-term memory index; WAL files sit beside it. |
| One HTTP port | The Axum server serves the REST/SSE API, the Web UI, background runs, and cron. |
| Zero `unsafe` | The whole of `src/` contains no `unsafe` blocks. |
| Configuration as code identity | `nami.json` declares persona, sub-agents, toolsets, MCP servers, and display policy. |

## Boot sequence

`src/main.rs` performs a fixed start-up order. Failures anywhere abort before the port is bound.

```text
1. dotenvy::dotenv()            .env → process environment
2. tracing_subscriber::init()   RUST_LOG → log filtering
3. parse_cli_args()             chat | serve | ask | help | version
4. NamiConfig::load_default()   ./nami.json → validated NamiConfig
5. WorkspaceGuard::new()        allowed_paths created, canonicalized, read_only recorded
6. NamiMemory::init()           SQLite services + wipe-and-reindex of wiki/**/*.md
7. FileArtifactService          artifacts/ directory (failure downgrades to "no artifacts")
8. build_nami_agent()           model, root agent, sub-agents, skills, plugins, MCP servers
9. bind + health poll           (chat/ask only) GET /api/health within 5 s
10. dispatch                    serve → block; chat → REPL; ask → one shot
```

Steps 6 and 7 are why new wiki pages and artifacts behave differently: wiki knowledge is indexed
**once per boot**, while artifacts are read and written live through the artifact service.

## Runtime topology

```text
                 ┌──────────────────────────────────────────────┐
                 │                  nami process                 │
  nami chat ───► │  NamiApiClient ──► Axum (adk-server)          │
  nami ask  ───► │        │              │                       │
  browser    ───► │        │       /ui/  │ /api/run_sse           │
                 │        │              ▼                       │
                 │        └────────►  Runner  ◄── background runs│
                 │                     │            + cron       │
                 │                     ▼                         │
                 │            root agent ("nami")                │
                 │      skills · retry-reflect · delegation      │
                 │                     │ transfer_to_agent       │
                 │     ┌───────────────┼───────────────┐         │
                 │     ▼               ▼               ▼         │
                 │ researcher        coder           media …     │
                 │     └─────── tools: workspace / web / wiki ───┤
                 │                     │               media     │
                 │                     ▼                         │
                 │   WorkspaceGuard · Serper · wttr.in · Gemini  │
                 │   MCP stdio subprocesses · MCP HTTP clients   │
                 │                     │                         │
                 │                     ▼                         │
                 │   nami.db (sessions + memory)  artifacts/     │
                 └──────────────────────────────────────────────┘
```

## Request flow: one turn

1. The client sends `POST /api/run_sse` with `newMessage.parts[0].text`.
2. The runner resolves the session in SQLite and starts an invocation.
3. The root agent's instruction provider returns `system_instruction` plus the delegation guidance
   (one line per enabled sub-agent).
4. The skill index from `.skills/` is matched against the user turn; the best match is injected.
5. The model streams a response. Function calls dispatch through the governed tool path; failures
   enter the retry-and-reflect loop (3 retries, 100 ms → 10 s exponential backoff).
6. A call to `transfer_to_agent` moves the invocation to a specialist, which runs with its own
   instruction, model, and toolset — and the same retry budget.
7. Events stream back over SSE as they are produced: partial text, thinking deltas, committed tool
   calls, usage metadata.
8. After every `compaction_interval` completed invocations, the history is compacted: old events are
   summarised (prefixed `[Context Summary]`) with `overlap_size` events carried over.

## Where each concern lives

| Concern | Module |
| ------- | ------ |
| Argument parsing, boot order | `src/main.rs` |
| Agent construction, provider selection, plugin wiring | `src/agent.rs` |
| Configuration schema and defaults | `src/config.rs` |
| HTTP app, background runs, cron, server lifecycle | `src/server.rs` |
| REPL, stream rendering, slash commands | `src/cli.rs` |
| SSE client used by `chat`/`ask` | `src/api_client.rs` |
| Sessions, memory, wiki indexing | `src/memory.rs` |
| Path sandbox | `src/workspace.rs` |
| Compaction config | `src/compaction.rs` |
| MCP stdio/HTTP managers | `src/mcp.rs` |
| Artifact service and `/artifact` helpers | `src/artifact.rs` |
| Interactive workflows (`/grill`, `/plan`, `/goal`) | `src/grill.rs`, `src/plan.rs`, `src/goal.rs` |
| Multi-agent swarm pipelines (`/swarm`) | `src/swarm.rs` |
| Automated skill synthesis (`--skill`) | `src/skill_synthesis.rs` |
| Dynamic specialist agents (`/agent`, `.agents/`) | `src/config.rs`, `src/cli.rs` |
| Built-in tools | `src/tools/` |
| Media generation | `src/media/`, `src/tools/media.rs` |

The full file-by-file map is in [project-structure.md](../reference/project-structure.md).

## Deliberate decisions

**Instruction provider instead of raw instruction.** The root agent's instruction is supplied by a
closure rather than a static string, because static instructions pass through state-variable
interpolation. Skill bodies contain literal brace sequences (for example `POST /runs/{id}/wake`)
that would otherwise be consumed looking up a state key that does not exist.

**Wipe-and-reindex wiki.** The `nami_app/global_wiki` memory scope is deleted and rebuilt from
`wiki/**/*.md` on every boot. The invariant traded away — live wiki edits — buys a guarantee the
index always mirrors the Markdown tree, with no incremental-sync bugs.

**Artifact-first deliverables.** Heavy specialists write structured Markdown into the artifact store
and return only a summary plus the artifact path, so a long research report costs one line of
context instead of tens of thousands of tokens.

**Errors as values for the model.** Tool misuse returns `{"error": "..."}` inside a successful tool
result, letting the model read the problem and retry correctly instead of failing the invocation.

**Failed MCP servers never abort boot.** A stdio server that will not spawn or a remote endpoint
that will not connect is logged and skipped; the agent runs with the remaining toolsets.

## Related reading

- [agents-and-delegation.md](agents-and-delegation.md)
- [memory-and-knowledge.md](memory-and-knowledge.md)
- [security-model.md](security-model.md)
- `book/` — the 20-chapter narrative version of this material.
