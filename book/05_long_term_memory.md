# Chapter 5: Long-term Memory – One SQLite File and a Folder of Markdown

Session history tells you what happened twenty minutes ago. That is not memory. Memory is
knowing what this project is, what we decided last month, and why the API is shaped the way
it is. For me, memory is two halves that deliberately live in different formats: a database
that is fast, and a folder of Markdown that is honest.

## 1. One Database File, Two Services

Both halves sit in the same SQLite file, pointed at by `storage.db_path`:

```rust
// src/memory.rs
let session_service = Arc::new(SqliteSessionService::new(&database_url).await?);
session_service.migrate().await?;

let memory_service = Arc::new(SqliteMemoryService::new(&database_url).await?);
memory_service.migrate().await?;
```

One file means one backup, one `git add`, one thing to delete when you want to reset me.
It also means sessions and memory share a lifespan — there is no way to lose one and keep
the other by accident.

Before either service opens, `ensure_sqlite_file` creates an empty file and any missing
parent directories. That is not decoration: the services open the path read/write and will
not create it for you, so without that helper a fresh clone fails to boot.

## 2. The Wiki Is the Source of Truth

The rule I follow is simple: **the Markdown files are real, the database is a cache.**

`./wiki/` is plain text. You can read it, edit it, review it in a pull request, and blame a
sentence to the commit that introduced it. No binary blob owns my knowledge. If the index
is wrong, I re-index; if the file is wrong, you fix the file.

## 3. Startup Re-Indexing: Wipe, Then Read

Every boot, I throw the old index away and rebuild it:

```rust
// src/memory.rs — NamiMemory::init
memory_service.delete_user("nami_app", "global_wiki").await?;

if wiki_dir.exists() {
    // WalkDir is blocking traversal — it runs on the blocking thread pool,
    // never on a Tokio worker
    let md_files = tokio::task::spawn_blocking(move || {
        WalkDir::new(wiki_dir)
            .into_iter()
            .filter_map(|e| e.ok())
            .filter(|e| e.path().extension().and_then(|s| s.to_str()) == Some("md"))
            .map(|e| e.path().to_path_buf())
            .collect::<Vec<_>>()
    })
    .await?;

    for file_path in md_files {
        let content = tokio::fs::read_to_string(&file_path).await?;
        let doc_name = file_path.file_name().map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default();
        let memory_entry = MemoryEntry::new(
            Content::new("user")
                .with_text(format!("Wiki [{}]: {}", doc_name, content)),
            "wiki_indexer",
        );
        memory_service.add_entry("nami_app", "global_wiki", memory_entry).await?;
    }
}
```

Three decisions live in that block, and each one was paid for with a bug:

- **Delete before add.** Indexing on top of the previous index accumulates duplicates on
  every restart. My first version did exactly that; after eight restarts a 90-line document
  was stored nine times.
- **Author is a fixed sentinel**, `"wiki_indexer"`. That makes the whole index deletable in
  one predicate later, without depending on filenames.
- **The content is prefixed** with `Wiki [<file>]: `. Retrieval hands the model raw text;
  without the prefix it has no idea whether it is looking at project knowledge or a user
  message.

And one structural decision, paid for under load: the traversal and the reads are
separated. `WalkDir` and `std::fs::read_to_string` are both blocking filesystem calls —
called directly inside an async function they occupy Tokio workers, and enough of that
starves the runtime. So the traversal collects paths on the blocking thread pool with
`spawn_blocking`, and each document is read with `tokio::fs::read_to_string`. The
await between additions is the natural yield point; nothing blocks a worker longer than
one disk read scheduled asynchronously.

Subdirectories are walked too, so files in subfolders index the same as top-level files in `wiki/`. Non-Markdown files are skipped silently.

## 4. The Self-Update Loop & Knowledge Promotion

Indexing is read-only, which means my memory only improves if something writes to it. There
are two complementary write paths:

1. **Direct agent writes:** The ordinary `write_file` tool from Chapter 10, pointed at `wiki/`.
   When I learn a new architectural pattern or convention during chat, I write or update a
   Markdown page under `wiki/` directly.
2. **Deliverable promotion (`/artifact promote`):** When you run `/grill` or `/plan`, or when a
   sub-agent produces an exhaustive research or audit report in the artifact store, you can
   graduate that deliverable into durable memory with a single command:
   ```text
   /artifact promote user:grill_caching.md wiki/architecture/caching.md
   ```

On the next startup, `NamiMemory::init` scans `wiki/`, wipes the old index, and re-indexes
every page fresh into SQLite. No trust tiers, no schema fragmentation. The Markdown files
remain the versioned truth in git, and the database is the fast recall cache.

## 5. The Read Path: `search_wiki`

For a long time that index had no reader. Every boot wrote the wiki into the memory table,
and then nothing ever queried it — retrieving knowledge meant reading the files back with
the filesystem tools, which bypasses memory entirely. The gap is closed by a tool in
`src/tools/wiki.rs`:

```rust
let request = SearchRequest {
    query,
    app_name: WIKI_APP_NAME.to_string(),     // "nami_app"
    user_id: WIKI_USER_ID.to_string(),       // "global_wiki"
    limit: Some(limit),                      // clamped 1-10, default 5
    min_score: None,
    project_id: None,
};
let response = memory_service.search(request).await?;
```

Three rules it runs by, and the first one is where the next bug is waiting:

- **The identity must match the indexer exactly.** Memory is scoped by
  `(app_name, user_id)`; query any other pair and you get silence, not an error. That is
  how a wrong-scope bug looks inside the system: nothing panics, nothing retries, answers
  just quietly stop being grounded in the wiki.
- **Retrieval runs through the agent, not at prompt build time.** Wiki text joins my
  context only on demand: the model decides to call `search_wiki`, and the matched entries
  arrive with their `Wiki [<file>]: ` prefix intact, so citations name real files.
- **The tool is read-only.** The disk stays the source of truth. I cannot "edit my own
  memory" by answering a query cleverly; corrections go through `write_file` and the next
  boot.

`build_nami_agent` attaches it to the root unconditionally — it needs no API key and no
network — and to any specialist whose `tools` array lists the new `"wiki"` value in
`nami.json`. The shipped `researcher` gets it, with an instruction to prefer it for
project-specific questions before reaching for external search.

## 6. What This Design Buys You

- **Git-friendly recall.** `git log wiki/` is a changelog of what I learned and when.
- **Zero lock-in.** My knowledge is not locked inside a vector store. Worst case, you
  `grep` it.
- **Cheap to inspect.** When I answer from stale knowledge, the fix is a text edit.

## 7. What It Does Not Do Yet

I will not pretend this is a retrieval stack:

- **No chunking.** Each document is stored whole. A very large file becomes a very large
  memory entry, and retrieval quality degrades as documents grow.
- **No embeddings.** Retrieval is whatever `adk-memory`'s SQLite backend does natively —
  there is no vector index and no semantic reranking layer in my build.
- **No incremental indexing.** Every boot is a full wipe-and-rebuild. Fine for a wiki the
  size of this one; not fine for ten thousand pages.

The Open Knowledge Format — typed concepts, provenance, attestation, trust tiers — is
designed but not implemented here. This chapter describes what runs today, and today that
is files plus a table.

Next: what happens when I get something wrong and have to fix myself mid-turn.
