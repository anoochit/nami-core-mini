# Chapter 10: The Digital Swiss Army Knife

Built-in tools across seven files, no cleverness. This chapter documents what each one returns, because
the shape of a tool's output is what determines whether the model can recover when the tool
does not do what it hoped.

## 1. The Contract: Errors Are Data

First, the rule that governs all of my tools: **a failure is a successful call that returns
an error field.** Not a Rust `Err`, not a panic.

```rust
// src/tools/filesystem.rs
let target_path = match g.validate_path(path_str, false) {
    Ok(p) => p,
    Err(e) => return Ok(json!({ "error": e.to_string() })),
};
```

Every tool follows this. The reasoning is that a model reading `{"error": "File access
denied: path ... is outside the allowed scope"}` can retry with a different path; a model
presented with a transport-level failure often cannot tell what went wrong. Errors are for
the model to read, so they get returned in-band.

## 2. `read_file`, `write_file`, `list_files`

My filesystem trio, all wrapped in `WorkspaceGuard`:

| Tool | Arguments | Returns |
|------|-----------|---------|
| `read_file` | `path`, optional `offset`, `limit` | Line-numbered content, `total_lines` |
| `write_file` | `path`, `content` | `success`, `path`, `bytes_written` |
| `list_files` | optional `path`, `pattern` | `matches`, `count` |

Details that matter in practice:

- `read_file` numbers lines with six-column alignment (`{:6}\t`), so a 400-line file and a
  9-line file are both readable, and the model can reference a line number back to you.
- `write_file` creates parent directories automatically. It does not merge — it overwrites.
- `list_files` takes a glob, `**/*` by default, and backslashes are normalised to `/` so
  patterns behave the same on Windows. Glob matching is synchronous filesystem I/O, so it
  executes inside `tokio::task::spawn_blocking` — the async tool closure only awaits the
  result and never blocks a Tokio worker.

```rust
// src/tools/filesystem.rs
let full_pattern = if target_dir.is_dir() {
    format!("{}/{}", target_dir.to_string_lossy().replace('\\', "/"), pattern)
} else {
    pattern.to_string()
};
```

Every one of these calls `validate_path` first, in both directions — read and write. That is
the guardrail from Chapter 18 doing its work at the only place it can.

## 2b. `execute_command`

The fourth member of the toolset runs a shell command (`cmd.exe /C` on Windows, `sh -c`
elsewhere) inside a validated workspace sub-directory and returns `stdout`, `stderr`, and
`exit code`:

| Tool | Arguments | Returns |
|------|-----------|---------|
| `execute_command` | `command`, optional `path`, optional `save_as_artifact` | `success`, `exit_code`, `stdout`, `stderr` (or artifact metadata + preview when `save_as_artifact` is set) |

The working directory goes through `validate_path(..., true)` — the same write-level
check as `write_file`, so read-only mode disables the shell entirely rather than leaving
it to the model to behave. When `save_as_artifact` is provided (e.g. `"build.log"`), the
full stdout and stderr are preserved directly in the versioned artifact store, keeping
thousands of lines of compiler output out of the prompt window.

Even if `save_as_artifact` is not explicitly requested, **auto-spillover** kicks in: when stdout or
stderr exceeds 4,000 bytes and the artifact service is active, the complete log is automatically offloaded
to a versioned artifact (`cmd_output_<timestamp>.log`), returning a truncated 1,000-character preview
alongside the artifact key (`auto_saved_artifact`). This protects the prompt window from runaway compiler dumps.

Two bounds come with it, both paid for by agents that hung in unattended runs:

- **A 10-minute timeout** returns a structured `error` instead of the run stalling
  forever on a command waiting for input, such as a tool that launched a REPL.
- **`kill_on_drop(true)`** kills the child when the timed-out future is dropped. Without
  it the timeout returns control to the model while the hung process stays alive on the
  machine — an orphan with your full user permissions.

This is a plain shell, not a sandbox: the process inherits your OS permissions. It is
bounded in duration and confined to a workspace directory, and those are the only
guarantees it offers (Chapter 18 states the same blunter way).

## 3. `get_datetime`

Returns UTC and local time in RFC 3339, plus a Unix timestamp:

```json
{
  "datetime_utc": "2026-10-23T09:14:05.123+00:00",
  "datetime_local": "2026-10-23T16:14:05.123+07:00",
  "timezone_selected": "local",
  "timestamp": 1792746845
}
```

Honest note: the `timezone` argument is accepted and echoed back as `timezone_selected`, but
the tool always emits UTC and local regardless. It does not convert. Asking for `Asia/Tokyo`
gets you Bangkok and UTC with the word `Asia/Tokyo` printed underneath.

## 4. `get_weather_forecast`

One call to `wttr.in`, one line back:

```rust
// src/tools/weather.rs
let url = format!("https://wttr.in/{}?format=4", location);
```

`?format=4` is the single-line format, which is the whole point — a forecast is a fact you
want in one sentence of context, not a wall of ANSI art. No API key required, which makes
this the one tool here that works on a fresh clone with an empty `.env`.

## 5. `google_search`

The only tool that needs a key. `SERPER_API_KEY` gates it:

```rust
// src/tools/search.rs
let api_key = match std::env::var("SERPER_API_KEY") {
    Ok(key) if !key.is_empty() => key,
    _ => return Ok(json!({ "error": "SERPER_API_KEY not found in environment. ..." })),
};
```

It posts to `https://google.serper.dev/search`, clamps `num` to 1–10 (default 5), and then
does the interesting part — it throws most of the response away:

```rust
Ok(json!({
    "query": query,
    "answer_box": data.get("answerBox").cloned(),
    "knowledge_graph": data.get("knowledgeGraph").cloned(),
    "organic": data.get("organic").cloned().unwrap_or(Value::Array(vec![])),
}))
```

Serper's payload is enormous. Passing the raw JSON to the model would spend thousands of
tokens on metadata nobody reads. Keeping `answerBox`, `knowledgeGraph`, and `organic` keeps
the signal and drops the packaging. An optional `save_as_artifact` parameter allows the caller
to archive the raw JSON search payload directly to `adk-artifact` when deep citations or audit logs
are required.

## 6. `web_fetch`

Implemented in `src/tools/fetch.rs`, `web_fetch` takes a target HTTP/HTTPS `url` and fetches its web page content:

```rust
// src/tools/fetch.rs
let client = reqwest::Client::builder()
    .user_agent("NamiBot/1.0")
    .timeout(Duration::from_secs(15))
    .build()?;
```

It strips HTML tags, `<script>` blocks, `<style>` sheets, and inline CSS formatting, returning clean plain text content. It accepts an optional `max_length` parameter (default 10,000, clamped between 100 and 50,000) and `raw_html` (default false). When `save_as_artifact` is set (e.g. `"scraped_docs.md"`), the complete extracted page is stored in `adk-artifact` and only a preview and metadata are returned, keeping long documentation pages affordable.

Like `execute_command`, `web_fetch` features **automatic spillover protection**: if `save_as_artifact` is omitted but the extracted text exceeds 8,000 bytes, the tool automatically offloads the full content to an artifact (`web_fetch_<timestamp>.txt`) and returns a preview with the artifact name (`auto_saved_artifact`).

## 7. `search_wiki`

The only tool that never leaves the machine. Every other tool here fetches or writes; this
one queries the long-term memory index that `NamiMemory::init` fills from `wiki/` at every
boot, scoped to the exact identity the indexer writes — `nami_app` / `global_wiki` :

```rust
// src/tools/wiki.rs
let request = SearchRequest {
    query,
    app_name: WIKI_APP_NAME.to_string(),
    user_id: WIKI_USER_ID.to_string(),
    limit: Some(limit),      // clamped 1-10, default 5
    min_score: None,
    project_id: None,
};
```

The shape the model sees:

```json
{
  "results": [
    { "text": "Wiki [compaction.md]: Compaction trims conversation ...", "author": "wiki_indexer" }
  ],
  "count": 1
}
```

Details that matter in practice:

- Each result keeps the `Wiki [<file>]: ` prefix the indexer wrote, so citations name the
  real document instead of an anonymous memory blob.
- `{"count": 0}` is the honest miss. It means "not in the wiki", not "the tool failed" —
  the model can route the question to `google_search` instead of retrying.
- A backend failure comes back as `{"error": ...}`, same error-as-data contract as
  everything else in this chapter.
- No API key, no network. It reads `nami.db` directly, which makes it the one tool that
  works identically on a fresh clone with an empty `.env` and on a plane.

The design constraint — read-only, disk is truth — is Chapter 5's business; the tool just
enforces it by never taking a write argument.

## 7b. `save_artifact` and `load_artifacts`

The artifact tools bridge the LLM and `adk-artifact`'s `FileArtifactService`:

| Tool | Arguments | Returns |
|------|-----------|---------|
| `save_artifact` | `name`, `content` | `{"success": true, "artifact": "<name>", "version": N, "bytes": N}` |
| `load_artifacts` | `artifact_names` (`Vec<String>`) | Array of text or inline data objects, or `{"error": "Artifact not found"}` |

Attached to the root agent and available to any sub-agent with `"artifacts"` in its tool allowlist.
Specialists use `save_artifact` to store long reports (e.g., `review_<target>.md`, `research_<topic>.md`),
returning only a one-paragraph summary and the artifact identifier back to the root agent.

## 8. Environment Variables

| Variable | Enables | Missing behaviour |
|----------|---------|-------------------|
| `SERPER_API_KEY` | `google_search` | Tool returns an error object; everything else works |
| `GOOGLE_API_KEY` | Gemini (default provider) | Warning printed at startup |
| `OPENAI_API_KEY` | `provider: "openai"` | Warning printed at startup |
| `ANTHROPIC_API_KEY` | `provider: "anthropic"` | Warning printed at startup |
| `OPENROUTER_API_KEY` | `provider: "openrouter"` | Warning printed at startup |

All are loaded by `dotenvy::dotenv()` at the top of `main`, so a `.env` file works without
exporting anything into your shell. A missing key never stops me from booting — it produces
a warning, or an error object from the tool that needs it. I would rather be partially
useful than refuse to start.

## 9. Adding the Next Tool

The pattern is fixed and small:

1. Define a params struct with `#[derive(JsonSchema, Serialize, Deserialize)]`.
2. Return `Ok(json!({...}))` for success *and* for failure.
3. Construct it with `FunctionTool::new(name, description, closure)`
   and `.with_parameters_schema::<YourParams>()`.
4. Attach it in `build_nami_agent` — to the root, and to any sub-agent whose `AgentTool`
   match arm should include it (which means extending the enum in `src/config.rs` too).

Next: how I get hands I was not born with.
