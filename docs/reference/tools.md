# Reference: Tools

Nami's model can call tools from four layers. This page lists every built-in tool, its parameters,
and its limits. MCP tools are dynamic and covered in
[connect-mcp-servers.md](../how-to/connect-mcp-servers.md).

| Layer | Source | Who receives it |
| ----- | ------ | --------------- |
| Built-in tools | `src/tools/*.rs` | Root agent always; sub-agents per their `tools` allowlist |
| Workspace DevTools | `adk-devtools` (`DevToolset`) | Root agent always; sub-agents with `"devtools"` |
| Media tools | `src/tools/media.rs` | Sub-agents with `"media"` (never the root agent) |
| MCP tools | `mcpServers` in `nami.json` | Root agent (all connected servers) |

Toolsets are selected per sub-agent through the `tools` array in `nami.json`
(`search`, `web_fetch`, `devtools`, `filesystem`, `datetime`, `weather`, `wiki`, `artifacts`,
`media` — see [configuration.md](configuration.md#agents)).

---

## Workspace tools

### DevTools (`devtools` toolset)

Provided by `adk-devtools`, rooted at the first entry of `workspace.allowed_paths`.

| Tool | Purpose | Notes |
| ---- | ------- | ----- |
| `read_file` | Read a file | Sandbox-scoped |
| `glob` | Filename pattern matching | Sandbox-scoped |
| `grep` | Content search | Sandbox-scoped |
| `write_file` | Create or overwrite a file | Absent in read-only mode |
| `edit_file` | Targeted edit | Absent in read-only mode |
| `apply_patch` | Apply a patch | Absent in read-only mode |
| `bash` | Run a shell command | Enabled via `allow_bash(true)`; refused in read-only mode |

### `execute_command` (filesystem toolset)

Execute a terminal command inside the workspace and return stdout, stderr, and the exit code.

| Parameter | Type | Required | Default |
| --------- | ---- | -------- | ------- |
| `command` | string | yes | — |
| `path` | string | no | `.` (working directory, must be inside the sandbox) |
| `save_as_artifact` | string | no | Optional artifact name to save the full stdout/stderr log to (e.g. `build_output.log`) |

Response: `{"success", "exit_code", "stdout", "stderr"}` (or `{"artifact", "version", "bytes", "stdout_preview"}` when `save_as_artifact` is set).
**Auto-Spillover Protection:** If command output exceeds 4,000 bytes and an artifact store is active, Nami automatically offloads the complete output to an artifact (`cmd_output_<timestamp>.log`), truncates the stdout/stderr preview in the response, and returns `auto_saved_artifact` to protect the context window.
Limits: 600-second timeout (the child is killed on expiry); Windows runs `cmd /C`, Unix runs
`sh -c`; the workspace must be writable — read-only mode returns
`File editing is disabled because the workspace is in Read-Only mode`.

### `read_file` / `write_file` / `list_files` (filesystem toolset)

| Tool | Parameters | Notes |
| ---- | ---------- | ----- |
| `read_file` | `path` (required), `offset` (1-based, default `1`), `limit` (max lines) | Returns line-numbered content: `{"path", "content", "total_lines"}` |
| `write_file` | `path` (required), `content` (required) | Creates parent directories; `{"success", "path", "bytes_written"}` |
| `list_files` | `path` (default `.`), `pattern` (default `**/*`) | Glob executed off the async runtime; `{"matches", "count"}` |

> **Note:** A sub-agent holding both `devtools` and `filesystem` receives `list_files` and
> `execute_command` only — `read_file`/`write_file` are dropped to avoid duplicate tool names.

## Web tools

### `google_search` (`search`)

Search Google through the Serper.dev API.

| Parameter | Type | Required | Default |
| --------- | ---- | -------- | ------- |
| `query` | string | yes | — |
| `num` | integer | no | `5` (clamped to `1..=10`) |
| `save_as_artifact` | string | no | Optional artifact name to save the complete search results payload to (e.g. `search_topic.json`) |

Requires `SERPER_API_KEY`. Returns a deliberately trimmed payload: `query`, `answer_box`,
`knowledge_graph`, `organic`. When `save_as_artifact` is specified, the full search payload is saved to the versioned artifact store.

### `web_fetch` (`web_fetch`)

Fetch a page over HTTP(S) and convert HTML to plain text.

| Parameter | Type | Required | Default |
| --------- | ---- | -------- | ------- |
| `url` | string | yes | — |
| `max_length` | integer | no | `10000` (clamped to `100..=50000`) |
| `raw_html` | boolean | no | `false` |
| `save_as_artifact` | string | no | Optional artifact name to save the full web page content to (e.g. `article.md`) |

Only `http://` and `https://` are accepted. Scripts and styles are stripped, block tags become line
breaks, and long bodies end with `...[Truncated]`. When `save_as_artifact` is set, the full extracted
content is written to the versioned artifact store and metadata plus a preview are returned.
**Auto-Spillover Protection:** When `save_as_artifact` is not explicitly set but fetched content exceeds 8,000 bytes, Nami automatically saves the complete page to `web_fetch_<timestamp>.txt`, truncates the return preview, and includes `auto_saved_artifact`. 15-second HTTP timeout.

## Knowledge & artifact tools

### `search_wiki` (`wiki`)

Search the local wiki knowledge base — Markdown documents indexed from `wiki/` into SQLite at
startup. Registered read-only; the tool description instructs the model to prefer it over web search
for project-specific questions.

| Parameter | Type | Required | Default |
| --------- | ---- | -------- | ------- |
| `query` | string | yes | — |
| `limit` | integer | no | `5` (clamped to `1..=10`) |

Response: `{"results": [{"text", "author"}], "count"}`. New wiki pages become searchable only after
the next startup — see [grow-the-wiki.md](../how-to/grow-the-wiki.md).

### `save_artifact` (`artifacts`, and always on the root agent)

Save a text or Markdown deliverable as a versioned artifact in the artifact store (`adk-artifact`).

| Parameter | Type | Required | Notes |
| --------- | ---- | -------- | ----- |
| `name` | string | yes | Artifact name (e.g. `research_topic.md`, `review_server.md`, `user:plan.md`) |
| `content` | string | yes | Full text/Markdown content |

Response: `{"success": true, "artifact": "<name>", "version": <version>, "bytes": <len>, "note": "..."}`.

### `load_artifacts` (`artifacts`, and always on the root agent)

Load stored artifacts by name into working context.

| Parameter | Type | Required |
| --------- | ---- | -------- |
| `artifact_names` | string array | yes |

Text artifacts come back as `{"type": "text", "text"}`; binary artifacts as
`{"type": "inline_data", "mime_type", "data_base64", "size_bytes"}`. Unknown names return
`{"error": "Artifact not found"}` per entry.

## Utility tools

| Tool | Parameters | Response |
| ---- | ---------- | -------- |
| `get_datetime` | `timezone` (optional, default `local`) | `{"datetime_utc", "datetime_local", "timezone_selected", "timestamp"}` — never fails |
| `get_weather_forecast` | `location` (required) | `{"location", "report", "source": "wttr.in"}` — public wttr.in service, no API key |

## Orchestration tools

| Tool | Availability | Purpose |
| ---- | ------------ | ------- |
| `transfer_to_agent` | Root agent, when at least one sub-agent is enabled | Delegates a turn to a specialist by name; attached automatically by `LlmAgentBuilder::sub_agent()` |
| Skills injection | Root and every sub-agent (`with_auto_skills`) | The best-matching skill from `.skills/` is injected into the user turn |

## Media tools

Available only to sub-agents that list `"media"` **and** only when `media.enabled` is `true`:

| Tool | Key parameters |
| ---- | -------------- |
| `generate_image` | `prompt`, `aspect_ratio`, `style_preset` |
| `generate_tts` | `text`, `voice_id`, `emotion`, `output_format` (`wav`/`mp3`) |
| `generate_music` | `prompt`, `style` |
| `generate_video` | `prompt`, `duration_seconds` (4/6/8), `aspect_ratio` (`16:9`/`9:16`), `reference_image` |
| `assemble_audio_video` | `video`, `audio`, `music`, `music_volume`, `keep_video_audio`, `loop_video` |

Full parameter tables live in [generate-media.md](../how-to/generate-media.md); design rationale in
[media-pipeline.md](../explanation/media-pipeline.md).

## Cross-cutting behaviour

| Behaviour | Detail |
| --------- | ------ |
| Error shape | Validation and safety failures return `Ok({"error": "..."})` so the model reads the message and can correct itself. |
| Retry | Every tool call runs under the retry-and-reflect plugin: up to 3 retries with exponential backoff (100 ms → 10 s). |
| Timeouts | Default tool timeout 300 s; `execute_command` 600 s; media sub-agents `media.timeout_secs + 60` (660 s by default). |
| Concurrency | All five media tools are concurrency-safe; sub-agents with `media` use `ToolExecutionStrategy::Parallel`. |
| Sandbox | Every path-taking tool passes through `WorkspaceGuard::validate_path` — see [security-model.md](../explanation/security-model.md). |
| MCP name clashes | A tool name exposed by two MCP servers is prefixed `{server_id}__{tool_name}`; over-long names are skipped with a warning. |
