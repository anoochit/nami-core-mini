# Chapter 15a: Artifact Management — Context-Lean Deliverables with `adk-artifact`

The bigger a task gets, the more a sub-agent wants to say about it.

A `reviewer` asked to audit an entire codebase will, if left unconstrained, return three
thousand words of annotated diff into the conversation. That is not a summary for the user —
it is an injection attack on the context window. By turn twenty, early instructions are
diluted, compaction fires early, and the coordinator is drowning in specialist prose instead
of getting answers.

The artifact system is the fix: **write the report through `adk-artifact`, return only the artifact reference**.

---

## 1. The Three-Layer Output Model

Nami separates outputs by permanence and type:

| Location | Type | Permanence | Purpose |
|----------|------|-----------|---------|
| Conversation reply | Plain text, brief | Ephemeral (session) | Coordinator-facing summary |
| Artifact store (`storage.artifacts_dir`) | Structured text, reports, binary media | Versioned deliverables | Specialist deliverables backed by `FileArtifactService` |
| `wiki/` | Markdown, curated | Durable (git-tracked) | Long-term knowledge base |

The root agent never sees the full research dump or 20-page audit. It sees one paragraph and
an artifact name. That name is the key into the versioned store.

---

## 2. How `FileArtifactService` Stores Output

Artifacts do not sit as loose files in the workspace. They are managed through `adk-artifact`'s
`FileArtifactService`, stored in the directory designated by `storage.artifacts_dir` (default: `artifacts`):

```text
artifacts/
└── <app_name>/
    └── <user_id>/
        ├── <session_id>/
        │   ├── research_gemini_limits.md/
        │   │   └── v1.json
        │   ├── review_server_rs.md/
        │   │   ├── v1.json
        │   │   └── v2.json
        │   └── run-a3f19c2d-video-1.mp4/
        │       └── v1.json
        └── user/
            ├── grill_rate_limiting.md/
            │   └── v1.json
            └── plan_rate_limiting.md/
                └── v1.json
```

Each version is an immutable, atomic JSON record containing the artifact's `Part` (text or
blob). The service guarantees:

1. **Crash-Safe Atomic Writes:** Data is written to a temporary file, flushed with `sync_all`,
   and linked into place. A crash mid-turn leaves existing versions uncorrupted.
2. **Immutable Versioning:** Every update to an artifact name creates a new sequential version
   (`v1.json`, `v2.json`, ...). You never accidentally overwrite history.
3. **Session vs. User Scopes:**
   - Normal sub-agent deliverables (like research notes or media outputs) are session-scoped:
     they live under `<session_id>/` and are isolated to the conversation.
   - Cross-session deliverables start with `user:` (e.g., `user:grill_<slug>.md` from `/grill`
     and `user:plan_<slug>.md` from `/plan`). They live under `user/` and remain visible even
     after `/new`.
4. **Agent Tools (`save_artifact` & `load_artifacts`):** The `save_artifact` tool allows any agent
   with `"artifacts"` (and root) to store full reports into `adk-artifact`. The `load_artifacts` tool
   (`LoadArtifactsTool`) allows agents to inject stored artifact content back into prompt turns without raw filesystem access.
5. **Auto-Spillover Protection:** Built-in tools like `execute_command` and `web_fetch` automatically
   offload large payloads (> 4KB for shell outputs, > 8KB for fetched pages) directly into the artifact store
   (`cmd_output_<timestamp>.log`, `web_fetch_<timestamp>.txt`), shielding the model context window from blowout.

---

## 3. The `/artifact` Command (`src/artifact.rs`)

The REPL provides the `/artifact` command family to inspect and manage artifacts directly:

```rust
// src/artifact.rs
pub enum ArtifactCommand {
    Help,
    List,
    View { name: String, version: Option<i64> },
    Versions { name: String },
    Clean { name: String },
    Promote { src: String, target: PathBuf },
    Export { src: String, target: Option<PathBuf>, version: Option<i64> },
}
```

Six subcommands cover the complete lifecycle:

| Subcommand | Aliases | Effect |
|------------|---------|--------|
| `/artifact list` | `/artifact ls` | List all artifacts visible in the current session (including `user:`-scoped ones) |
| `/artifact view <name> [version]` | `cat`, `show`, `read` | Display artifact text (latest by default, or pinned to version $N$) |
| `/artifact versions <name>` | — | List all stored versions and timestamps for an artifact |
| `/artifact export <name> [target] [v]` | `dump`, `save` | Export binary or text artifact to a standalone disk file |
| `/artifact clean <name>` | `clear` | Delete every version of an artifact from the store |
| `/artifact promote <name> <wiki_target>` | — | Elevate an artifact into `wiki/` as durable Markdown knowledge |

Tokenization and argument validation happen client-side before any request is sent:

```rust
// src/artifact.rs
pub fn tokenize_artifact_args(input: &str) -> anyhow::Result<ArtifactCommand> {
    ...
    match parts[0] {
        "list" | "ls" => Ok(ArtifactCommand::List),
        "view" | "cat" | "show" | "read" => Ok(ArtifactCommand::View { ... }),
        "versions" => Ok(ArtifactCommand::Versions { ... }),
        "clean" | "clear" => Ok(ArtifactCommand::Clean { ... }),
        "promote" => Ok(ArtifactCommand::Promote { ... }),
        "export" | "dump" | "save" => Ok(ArtifactCommand::Export { ... }),
        other => anyhow::bail!("Unknown artifact subcommand `{other}`..."),
    }
}
```

---

## 4. The Promotion Pipeline

An artifact that contains a durable finding — a benchmark report, an architectural decision,
a verified bug diagnosis — should not die with the session or sit forgotten in the artifact store.
It can be promoted into the `wiki/` knowledge base:

```text
> /artifact promote user:grill_add_rate_limiting.md wiki/rust-basics/rate_limiting.md
Successfully promoted artifact `user:grill_add_rate_limiting.md` -> `wiki/rust-basics/rate_limiting.md`.
```

What happens next:

1. `promote_artifact` loads the latest version of the artifact from `FileArtifactService`.
2. It creates any missing parent directories and writes the text into the target `wiki/` file.
3. On the next Nami startup, `NamiMemory::init` scans `wiki/` and indexes the new document into
   SQLite long-term memory.
4. From then on, any agent or human can recall it via `search_wiki`.

```text
sub-agent runs task
       │
       ▼
saves artifact to FileArtifactService
       │
       ▼ /artifact promote <name> <wiki_path>
       │
       ▼
wiki/  ← indexed on next startup ← recalled by search_wiki
```

---

## 5. Media Assets in the Artifact Store

Binary assets produced by the media subsystem (Chapter 11) — scene images (`.jpg`), narration
speech (`.wav`/`.mp3`), music clips (`.mp3`), video renders (`.mp4`), and run traces
(`run-<id>-manifest.json`) — are also stored as artifacts through `ToolContext::artifacts()`.

This keeps media generation completely consistent with the text artifact system:

- Bytes are saved as `Part::Blob` or `Part::Text` in the versioned store.
- The model receives only the artifact name and metadata (dimensions, duration, byte count).
- Manifests record the exact prompt, model, parameters, and outputs so individual assets can
  be inspected or selectively regenerated.

---

## 6. Testing

Six colocated tests in `src/artifact.rs` verify parsing, atomic storage, versioning, cross-session
scoping, standalone file export, and wiki promotion:

```rust
// src/artifact.rs
#[test]
fn test_tokenize_artifact_args() {
    // Tests: list, ls, view, cat, versions, clean, clear, promote, export, help
}

#[tokio::test]
async fn test_service_round_trip() -> anyhow::Result<()> {
    // Save v1, v2 -> list -> load latest -> load pinned v1 -> verify versions
}

#[tokio::test]
async fn test_user_scoped_artifact_cross_session() -> anyhow::Result<()> {
    // Verify user: prefix artifacts remain visible across new session IDs
}

#[tokio::test]
async fn test_promote_artifact_to_wiki() -> anyhow::Result<()> {
    // Save artifact -> promote to wiki path -> verify file content on disk
}

#[tokio::test]
async fn test_export_artifact() -> anyhow::Result<()> {
    // Save artifact -> export to disk target -> verify content and size
}

#[test]
fn test_slugify_topic_and_default_names() {
    // Tests slugify_topic(), default_grill_name(), and default_plan_name()
}
```

All test cases use `std::env::temp_dir()` to create isolated sandboxes that clean up cleanly.

---

## 7. The Design Principle

The artifact system is not an optional accessory. It is an architectural boundary.

It ensures that specialist sub-agents remain focused executors rather than chatty conversationalists.
A reviewer's job is to compile a thorough audit; a researcher's job is to extract comprehensive facts.
Writing deliverables to the artifact store and returning concise summaries keeps turn contexts lean,
token bills predictable, and valuable deliverables reproducible.

What you see in chat is the summary. What was created is in the artifact store.

Next: reshaping the team without touching Rust.
