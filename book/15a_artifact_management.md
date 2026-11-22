# Chapter 15a: Artifact Management — Context-Lean Deliverables with `adk-artifact`

The bigger a task gets, the more a sub-agent wants to say about it.

A `reviewer` asked to audit an entire codebase will, if left unconstrained, return three
thousand words of annotated diff into the conversation. That is not a summary for the user —
it is an injection attack on the context window. By turn twenty, early instructions are
diluted, compaction fires early, and the coordinator is drowning in specialist prose instead
of getting answers.

The artifact system is the fix: **write the report to disk via `adk-artifact`, return only the path**.

---

## 1. The Three-Layer Output Model

Nami separates outputs by permanence and type:

| Location | Type | Permanence | Purpose |
|----------|------|-----------|---------|
| Conversation reply | Plain text, brief | Ephemeral (session) | Coordinator-facing summary |
| `artifacts/` | Markdown, structured text & versioned artifacts | Transient (git-ignored) | Full specialist deliverables backed by `FileArtifactService` |
| `wiki/` | Markdown, curated | Durable (versioned) | Long-term knowledge base |

The root agent never sees the full research dump. It sees one paragraph and a path.
That path is the artifact.

---

## 2. The Artifact Directory & `adk-artifact` Storage

By convention, all sub-agent deliverables land in `artifacts/` at the workspace root:

```text
artifacts/
├── grill_rate_limiting.md           ← /grill specification
├── plan_rate_limiting.md            ← /plan implementation tasks
├── research_gemini_rate_limits.md   ← researcher output
├── review_server_rs.md              ← reviewer audit
├── test_cache_module.md             ← tester run log
├── diagram_auth_flow.mmd            ← diagram_illustration output
└── nami/user/sess-1/notes/v1.json   ← FileArtifactService versioned store
```

`artifacts/` is git-ignored — it is a scratchpad, not a record. When a finding is
worth keeping permanently, it is promoted to `wiki/` (see Section 4).

Behind the scenes, Nami integrates `adk-artifact`'s `FileArtifactService`. It provides:
1. **Crash-Safe Atomic Writes:** Writes to temporary files and links atomically.
2. **Immutable Versioning:** Each update receives an incremental version number (`v1`, `v2`, ...).
3. **HTTP Server Integration:** Axum exposes `/api/sessions/{app}/{user}/{session}/artifacts` automatically.
4. **Agent Retrieval:** The `load_artifacts` tool enables agents to inject stored artifact content back into prompt turns without raw file I/O.

The naming convention is enforced only by agent instruction, not by code:

- `researcher` → `artifacts/research_<topic>.md`
- `reviewer` → `artifacts/review_<target>.md`
- `tester` → `artifacts/test_<target>.md`

Consistent naming makes `/artifact list` readable at a glance.

---

## 3. The `/artifact` Command (`src/artifact.rs`)

```rust
// src/artifact.rs
pub enum ArtifactCommand {
    Help,
    List { dir: PathBuf },
    View { path: PathBuf },
    Clean { dir: PathBuf },
    Promote { src: PathBuf, target: PathBuf },
}
```

Four subcommands, each with a single responsibility:

| Subcommand | Effect |
|-----------|--------|
| `/artifact list [dir]` | Recursively list all files in `artifacts/` with byte sizes |
| `/artifact view <path>` | Print the full content of an artifact to the terminal |
| `/artifact clean [dir]` | Remove all files in the artifact directory |
| `/artifact promote <src> <wiki_dst>` | Copy an artifact into `wiki/` as durable knowledge |

The implementation is pure filesystem I/O — no network, no agent turns, no token cost:

```rust
// src/artifact.rs
pub fn list_artifacts(dir: &Path) -> anyhow::Result<Vec<(PathBuf, u64)>> {
    // Recursively list all files in artifacts/ with byte sizes
    let mut stack = vec![dir.to_path_buf()];
    while let Some(current_dir) = stack.pop() {
        for entry in fs::read_dir(&current_dir)? {
            let entry = entry?;
            let path = entry.path();
            if path.is_dir() { stack.push(path); }
            else if path.is_file() {
                entries.push((path, entry.metadata()?.len()));
            }
        }
    }
    ...
}
```

---

## 4. The Promotion Pipeline

An artifact that contains a durable finding — a fixed bug recipe, an architectural
decision, a proven workflow — can be elevated into the `wiki/` knowledge base:

```bash
> /artifact promote artifacts/research_gemini_rate_limits.md wiki/api/rate_limits.md
Successfully promoted artifact `artifacts/research_gemini_rate_limits.md` -> `wiki/api/rate_limits.md`.
```

What happens next:
1. The file is copied to its `wiki/` destination (parent directories are created automatically).
2. On the next Nami startup, the wiki indexer re-indexes the new file into SQLite.
3. All future agents can recall it via `search_wiki` — no prompt engineering required.

This closes the loop between transient task work and durable organizational memory:

```text
sub-agent runs task
       │
       ▼
writes report to artifacts/
       │
       ▼ /artifact promote
       │
       ▼
wiki/  ← indexed on next startup ← recalled by search_wiki
```

---

## 5. What Stays Out of `artifacts/`

**Binary media assets** (PNG, MP3, MP4, `manifest.json`) live in `media/run-<id>/`
because they are binary files that the artifact viewer cannot meaningfully render. The
media pipeline has its own run-directory structure and manifest format (Chapter 11).

In earlier designs, `PLAN.md` and `GRILL.md` lived at the root. In Nami's current architecture,
all architectural interview results (`artifacts/grill_<topic>.md`) and task breakdown plans
(`artifacts/plan_<topic>.md`) are stored directly inside `artifacts/`. They can be reviewed,
viewed with `/artifact view`, and promoted to `wiki/` once completed.

If you want an artifact summary of a media run, promote the manifest:

```bash
/artifact promote media/run-20261122-230501-a1b2c3d4/manifest.json artifacts/media_promo_video.md
```

---

## 6. Testing

Three colocated tests cover the full CRUD and `adk-artifact` integration surface:

```rust
// src/artifact.rs
#[test]
fn test_tokenize_artifact_args() {
    // Tokenize /artifact <subcommand> into ArtifactCommand enum
    // Tests: list, ls, view, cat, clean, clear, promote, --help
    assert_eq!(tokenize_artifact_args("list").unwrap(), ArtifactCommand::List { ... });
    assert_eq!(tokenize_artifact_args("promote src wiki").unwrap(), ArtifactCommand::Promote { ... });
}

#[tokio::test]
async fn test_adk_artifact_service_integration() -> anyhow::Result<()> {
    // Test FileArtifactService: save version 1 & 2 -> list -> load latest / load v1
    let service = create_file_artifact_service(&base_dir)?;
    let v1 = save_artifact_to_service(service.as_ref(), "nami", "user", "s1", "notes.md", "v1").await?;
    let v2 = save_artifact_to_service(service.as_ref(), "nami", "user", "s1", "notes.md", "v2").await?;
    assert_eq!(v1, 1);
    assert_eq!(v2, 2);
    Ok(())
}

#[test]
fn test_artifact_crud_operations() -> anyhow::Result<()> {
    // Create temporary files -> list -> view -> promote -> clean -> verify 0 files left
    ...
    assert_eq!(list.len(), 2);
    assert_eq!(content, "# Test 1\nHello world");
    assert_eq!(fs::read_to_string(&wiki_dest)?, "# Test 1\nHello world");
    assert_eq!(list_artifacts(&art_dir)?.len(), 0);
    Ok(())
}
```

Both use `std::env::temp_dir()` — no external crate dependency, no `tempfile`.

---

## 7. The Design Principle

The artifact system is not a feature. It is a constraint.

It enforces that specialist agents never become conversation agents. A reviewer's job is to
write a thorough report. It is not to narrate that report to the coordinator turn by turn.
The constraint — write to disk, return a path — is what keeps orchestration readable, keeps
context windows clean, and keeps specialist output reusable.

What you read is a summary. What was written is in `artifacts/`.

Next: reshaping the team without touching Rust.
