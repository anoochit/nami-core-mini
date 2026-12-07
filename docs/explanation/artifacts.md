# Explanation: Artifacts

Nami stores output in three layers with different lifetimes. Artifacts are the middle layer:
**versioned, structured, conversation-cheap, disk-backed.**

---

## Why a separate layer

| Problem | Artifact answer |
| ------- | --------------- |
| A 20-page review would consume the context window | The specialist returns a verdict plus a path; the report lives in the store |
| Generated media bytes must never enter the prompt | Tools return `{artifact, version, mime_type, bytes}` metadata only |
| Regenerating output must not destroy the previous one | Every save creates a new immutable version file |
| A crash mid-write could corrupt a deliverable | Temp-file write → `sync_all` → atomic hard-link publish |

The same principle governs the wiki: **bytes and full text live on disk; the conversation carries
references.**

## The service

`create_file_artifact_service(&storage.artifacts_dir)` wraps ADK's `FileArtifactService`. The base
directory is created and canonicalized at construction; if initialization fails, `main.rs` logs a
warning and continues with `artifacts: None` — every artifact surface then reports
`Artifact store is not configured`.

One `Arc<dyn ArtifactService>` instance is shared by:

- the REPL helpers in `src/artifact.rs` (`save_text`, `load_text`, `list_names`, `list_versions`,
  `delete_artifact`, `promote_artifact`, `export_artifact`),
- the server (`ServerConfig::with_artifact_service`),
- the runner (`Runner::builder().artifact_service(...)`), which is how `load_artifacts` and the media
  tools reach it through `ToolContext::artifacts()`.

## On-disk layout

```text
artifacts/
└── nami/                          # app_name
    └── user/                      # user_id
        ├── <session_id>/          # session-scoped artifacts
        │   └── research_rate_limiting.md/
        │       ├── v1.json
        │       └── v2.json
        └── user/                  # user:-prefixed artifacts (shared across sessions)
            └── plan_add_rate_limiting.md/
                └── v1.json
```

| Aspect | Behaviour |
| ------ | --------- |
| Version files | `v{n}.json`, each containing the serialized `Part` (text or inline data) |
| Version numbering | First save → 1; later saves → `latest + 1`; an explicit pin fails with `version_exists` if taken |
| Name encoding | `%`-escaping of forbidden characters (`<>:"|?*`, control chars, the second `_` of `__`) so distinct names never share a directory |
| Atomicity | `.save-<pid>-<nanos>-<counter>.tmp` → `sync_all` → `fs::hard_link` (create-if-absent); fallback to exclusive create where hard links are unavailable |
| Contention | Concurrent saves retry up to 1024 times, then fail `artifact.save_contended` |
| Path safety | Empty names, `/`, `\`, `.`, `..`, and any `..` substring are rejected; the final path is re-canonicalized and must stay inside the base directory (`artifact.path_escapes`) |

## Scope

`ArtifactScope { app_name, user_id, session_id }` is derived from the connected client:

| Name | Stored under | Visible |
| ---- | ------------ | ------- |
| `report.md` | `.../<session_id>/report.md` | Current session; `/new` moves to a new scope |
| `user:report.md` | `.../user/report.md` | All sessions, for this user |

`/grill` and `/plan` default to `user:` names so their output survives session switches — the REPL
clears grill state on `/new`, but the artifact itself remains listable.

## Write and export paths

| Action | Mechanism |
| ------ | --------- |
| `/grill`, `/plan` | `save_text()` — `Part::text_part`, version auto-assigned |
| Media tools | `ToolContext::artifacts()` with explicit `run-<id>-*` names (plus auto-export to `./media/` when enabled) |
| Sub-agents / Root | `save_artifact` tool (`name`, `content`) directly saves text/markdown deliverables to `adk-artifact` |
| Tools (`execute_command`, `web_fetch`, `google_search`) | Optional explicit `save_as_artifact`, plus auto-spillover when output exceeds thresholds (4KB for commands, 8KB for web fetch) |
| `/artifact export` | `export_artifact()` — dumps artifact binary or text directly to disk (defaulting to `./media/<name>`) |
| `/artifact promote` | `promote_artifact()` — elevates the latest version into `wiki/` for next-startup indexing |

Promotion (`/artifact promote`) elevates an artifact into durable institutional memory under `wiki/`.
Export (`/artifact export`) dumps raw files (.mp4, .png, .mp3, .md) to the filesystem for immediate viewing or distribution.

## REST surface

The same service backs two read endpoints:

```text
GET /api/sessions/{app}/{user}/{session}/artifacts
GET /api/sessions/{app}/{user}/{session}/artifacts/{artifact_name}
```

There are no HTTP write endpoints — writes go through the runner (tools) or the REPL.

## Lifecycle summary

```text
sub-agent / media tool / save_artifact / tool auto-spillover / /grill / /plan
        │ save (v{n})
        ▼
  artifact store  ◄── load_artifacts / /artifact view / REST GET
        │
        ├─► /artifact export <name> [dst] ──► standalone file on disk (./media/)
        │
        └─► /artifact promote <name> <wiki> ──► wiki/ (indexed next boot)
                                                  │
                                                  ▼
                                            SQLite index ──► search_wiki
```

Transient by default: `artifacts/` is git-ignored, `clean` removes every version of a name, and the
directory is yours to prune. Promotion is the deliberate act that graduates a finding into durable
knowledge.

## Related reading

- [use-artifacts.md](../how-to/use-artifacts.md) — the operational workflow.
- [memory-and-knowledge.md](memory-and-knowledge.md) — the durable layer artifacts feed.
- [media-pipeline.md](media-pipeline.md) — media outputs as artifacts.
