# Explanation: Memory and Knowledge

Nami separates two kinds of persistence: **conversation state** (what happened in this session) and
**knowledge** (what is true about the project). Both live in one SQLite file; only the second one
lives in Markdown first.

---

## One database, two services

`NamiMemory::init(&storage.db_path, &storage.wiki_dir)` opens both services against the same
`sqlite:<db_path>` URL:

| Service | Crate | Tables | Holds |
| ------- | ----- | ------ | ----- |
| `SqliteSessionService` | `adk-session` | `sessions`, `events` | Conversation history, streamed events, session metadata |
| `SqliteMemoryService` | `adk-memory` | `memory_entries`, `memory_entries_fts` (FTS5) + sync triggers | Long-term recall entries |

Each service runs its own migration registry (`_adk_session_migrations`, `_adk_memory_migrations`)
at startup. Because the session service opens the file read/write without creating it, `init`
pre-creates a zero-byte file when absent — SQLite treats that as a valid empty database.

Sessions are therefore durable across restarts: `/new` switches sessions, it does not delete them.

## The wiki indexer

The knowledge pipeline is deliberately blunt:

```text
boot → delete scope (nami_app, global_wiki) → walk wiki/**/*.md → index each file → ready
```

1. **Wipe.** `delete_user("nami_app", "global_wiki")` clears every previously indexed entry. This
   is what prevents duplicate accumulation across restarts — and it means the index can never drift
   from disk by *omission*: a deleted file disappears from the index on the next boot.
2. **Walk.** `WalkDir` over `wiki_dir`, filtered to `.md` files at any depth, executed on the Tokio
   blocking pool (`spawn_blocking`) so a large tree cannot stall the async runtime. Unreadable
   directory entries are skipped.
3. **Read and store.** Each file is read with `tokio::fs` and stored as one entry:
   `Wiki [<file_name>]: <content>`, author `wiki_indexer`, in the `nami_app / global_wiki` scope.
4. **Log.** `INFO Indexing Local Wiki Document: <name>` per file.

### Consequences worth knowing

| Behaviour | Why |
| --------- | --- |
| New pages are searchable only after restart | Indexing is boot-only; incremental sync was traded for correctness |
| Entry titles use the **file name only** | `rust-basics/ownership.md` and `stories/ownership.md` both title as `ownership.md` — keep names unique across categories |
| `index.md` files are indexed like any other page | They are ordinary Markdown; the "maintain the index" discipline comes from the system instruction, not the code |
| The index is rebuilt even when nothing changed | Delete-and-rebuild is simpler and safer than diffing |

## Recall: `search_wiki`

The tool queries the exact identity the indexer wrote to — `app_name = "nami_app"`,
`user_id = "global_wiki"` — which is why an identity mismatch would silently return zero results.

```text
query (required), limit (default 5, clamp 1..=10)
   → SearchRequest { app_name, user_id, limit }
   → FTS5 search over memory_entries
   → { "results": [{ "text", "author" }], "count" }
```

It is registered read-only on the root agent (it costs no API key) and on any sub-agent whose
`tools` include `"wiki"`. Its description instructs the model to prefer it over web search for
project-specific questions — the "knowledge first" rule written into `system_instruction`.

## How knowledge gets in

| Path | Mechanism |
| ---- | --------- |
| Agent writes a page | The system instruction obliges Nami to persist durable knowledge as Markdown under `wiki/`, with index maintenance |
| Operator writes a file | Drop a `.md` file anywhere under `wiki/`, restart |
| Artifact promotion | `/artifact promote <name> wiki/<path>` copies an artifact's latest version into the tree, restart |

There is no write-through path: nothing indexes a page at the moment it is created. That is the
central trade of this design — **the Markdown tree is the source of truth, SQLite is a build
artifact of it**.

## Session state vs knowledge

| | Sessions | Wiki |
| - | -------- | ---- |
| Storage | `sessions`/`events` tables | Markdown files → `memory_entries` |
| Written | Live, every turn | At boot (index) and on disk (content) |
| Read | Replay, compaction, `/stats` | `search_wiki` |
| Cleared | Never automatically (`/new` only switches) | Rebuilt from scratch each boot |
| Survives restart | Yes | Yes (files) / rebuilt (index) |

## Related reading

- [grow-the-wiki.md](../how-to/grow-the-wiki.md) — the operational workflow.
- [tools.md](../reference/tools.md#knowledge-tools) — `search_wiki` and `load_artifacts`.
- [context-compaction.md](context-compaction.md) — how session history stays affordable.
