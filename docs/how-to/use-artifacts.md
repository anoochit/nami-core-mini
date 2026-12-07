# How-to: Use Artifacts

Artifacts are versioned deliverables stored through ADK's `FileArtifactService` — sub-agent reports,
grilling specifications, implementation plans, and every generated media asset. Metadata travels
through the conversation; bytes stay in the store.

## Where they live

```json
"storage": { "artifacts_dir": "artifacts" }
```

On disk:

```text
artifacts/<app_name>/<user_id>/<session_id>/<encoded-name>/v1.json
artifacts/<app_name>/<user_id>/user/<encoded-name>/v1.json      ← user:-prefixed names
```

Each version is one JSON file containing the artifact's `Part`. Writes are atomic (temp file → hard
link), so a crash mid-save leaves earlier versions intact.

## Session scope vs user scope

| Name shape | Scope | Lifetime |
| ---------- | ----- | -------- |
| `research_rate_limiting.md` | Current session | Cleared from listings when you run `/new` |
| `user:plan_add_rate_limiting.md` | Shared user scope | Visible across sessions |

`/grill` and `/plan` default to `user:`-prefixed names precisely so their output survives `/new`.

## Inspecting artifacts in the REPL

```text
/artifact list                        # names in the current scope (alias: ls)
/artifact view <name> [version]       # preview content (aliases: cat, show, read)
/artifact versions <name>             # every stored version, ascending
/artifact export <name> [dst] [v]     # dump artifact to standalone file (aliases: dump, save)
/artifact clean <name>                # delete every version (alias: clear)
/artifact promote <name> <wiki_dst>   # copy the latest version into wiki/
```

`view` prints between `--- Artifact: <name> (v<n>) ---` and `--- End of Artifact ---`. Unknown
subcommands answer with `Unknown artifact subcommand '<x>'. Type '/artifact --help' ...`.

If the store failed to initialize at boot, every subcommand answers
`Artifact store is not configured — cannot run '/artifact'.`

## Reading artifacts from the model

The `load_artifacts` tool (always on the root agent; opt-in for sub-agents via `"artifacts"`):

| Parameter | Type | Required |
| --------- | ---- | -------- |
| `artifact_names` | string array | yes |

Returns text as `{"type": "text", "text"}` and binary as
`{"type": "inline_data", "mime_type", "data_base64", "size_bytes"}`; unknown names return
`{"error": "Artifact not found"}` per entry.

```text
> Load user:plan_add_rate_limiting.md and summarize step 3
```

## Reading artifacts over HTTP

```bash
# List
curl "http://127.0.0.1:8080/api/sessions/nami/user/<session_id>/artifacts"

# Fetch one
curl "http://127.0.0.1:8080/api/sessions/nami/user/<session_id>/artifacts/<artifact_name>"
```

## Writing artifacts from a specialist

The stock sub-agent instructions encode the pattern:

```text
researcher → save_artifact("research_<topic>.md")   returns summary + path
reviewer   → save_artifact("review_<target>.md")    returns verdict + path
tester     → save_artifact("test_<target>.md")      returns status + path
media      → run-<id>-<kind>-<n>.<ext>              returns names + metadata
```

A specialist writes with `save_artifact` (attached to any agent with `"artifacts"` in its tool list)
when storing structured deliverables, or with `write_file` when the target is a workspace file.
The grilling and planning commands save directly via `save_text()` from `src/artifact.rs`.

Additionally, built-in tools (`execute_command`, `web_fetch`, `google_search`) accept an optional
`save_as_artifact` parameter, and automatically spill over large outputs (commands > 4KB, fetch > 8KB)
directly to artifacts to keep the LLM context window lean.

## Exporting artifacts to standalone files

To export any artifact (such as a rendered video, image, audio track, or markdown report) to a standard file on disk:

```text
# Export to default media/ directory:
/artifact export run-3f2a9c11-assembled-1.mp4

# Export to a custom destination:
/artifact export run-3f2a9c11-assembled-1.mp4 ./output/final_cut.mp4

# Export an earlier version:
/artifact export research_notes.md ./notes_v1.md 1
```

If the target path is omitted, the file is saved to `./media/<name>` (automatically created).

## Promote to the wiki

Promotion moves durable findings into the knowledge base, where they are indexed on the next boot:

```text
/artifact promote user:grill_add_rate_limiting.md wiki/rust-basics/rate_limiting.md
```

The copy is written directly (not atomic, not workspace-guarded) — it is an operator action typed at
the REPL. Restart Nami to make it searchable.

## Versioning behaviour

- First save → `v1.json`; each subsequent save → `latest + 1`.
- An explicit version pin fails with `version_exists` if that number is taken.
- Concurrent saves retry up to 1024 times before failing with `artifact.save_contended`.
- `clean` deletes the whole version directory — there is no per-version delete.

## Related reading

- [artifacts.md](../explanation/artifacts.md) — why the design is layered this way.
- [generate-media.md](generate-media.md) — media outputs as artifacts.
- [http-api.md](../reference/http-api.md) — the artifact endpoints.
