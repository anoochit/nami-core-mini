# Reference: Configuration (`nami.json`)

Nami reads a single JSON configuration file named `nami.json` from the working directory. There is
no other configuration source: if `./nami.json` is missing, startup fails with
`Config file nami.json not found`.

Loading path: `NamiConfig::load_default()` → `load_from_file()` → `validate()`
(`src/config.rs`). Deserialization is strict about required keys and lenient about optional ones —
omitted optional keys fall back to the defaults listed below.

---

## Minimal configuration

Every required key in one file. This is the smallest `nami.json` that starts:

```json
{
  "name": "nami",
  "version": "0.3.0",
  "provider": "google",
  "model": "gemini-3.5-flash",
  "system_instruction": "You are Nami, a helpful assistant.",
  "workspace": {
    "allowed_paths": ["./"],
    "read_only": false
  },
  "storage": {
    "db_path": "./nami.db",
    "wiki_dir": "./wiki"
  }
}
```

## Top-level keys

| Key | Required | Type | Default | Purpose |
| --- | -------- | ---- | ------- | ------- |
| `name` | yes | string | — | Application name; also the app name used for sessions and the background-run registry. |
| `version` | yes | string | — | Reported by `nami --version`. |
| `provider` | yes | string | — | Model provider for the root agent (stock value: `google`). |
| `model` | yes | string | — | Model ID for the root agent. |
| `system_instruction` | yes | string | — | Root agent persona and output policy. |
| `temperature` | no | number | provider default | Sampling temperature; validated to `0.0`–`2.0` at startup. |
| `workspace` | yes | object | — | File-access sandbox. See [Workspace](#workspace). |
| `storage` | yes | object | — | Database, wiki, and artifact paths. See [Storage](#storage). |
| `server` | no | object | `127.0.0.1:8080` | HTTP listen address. |
| `cli` | no | object | all displays on, `user_id: "user"` | REPL identity and stream visibility. |
| `commands` | no | object | `{}` | Custom slash-command prompt shortcuts. |
| `mcpServers` | no | object | `{}` | Stdio and remote MCP servers. |
| `compaction` | no | object | enabled, interval `4` | Post-run history compaction. |
| `agents` | no | array | `[]` | Specialist sub-agents. |
| `media` | no | object | **disabled** | Multimodal generation models and limits. |

### Validation

`validate()` checks:
1. `temperature`: outside `0.0`–`2.0` aborts startup with:
   ```text
   temperature <value> in nami.json is out of range; use a value from 0.0 to 2.0
   ```
2. `provider` in `agents`: any sub-agent specifying a `provider` override must use a supported backend (`google`, `openai`, `anthropic`, `ollama`, `openrouter`), otherwise startup aborts with:
   ```text
   unsupported provider '<val>' for agent '<name>'; supported: google, openai, anthropic, ollama, openrouter
   ```

---

## Identity and model

```json
{
  "provider": "google",
  "model": "gemini-3.5-flash",
  "temperature": 0.2,
  "system_instruction": "You are Nami, a helpful assistant. ..."
}
```

`system_instruction` carries the whole persona contract: skill-first behaviour, wiki-first
knowledge lookup, the duty to persist durable knowledge into `wiki/`, and the plain-text response
policy (no markdown in conversation replies — the restriction applies to what Nami says, not to the
files it writes).

## Workspace

```json
"workspace": {
  "allowed_paths": ["./", "../shared_docs"],
  "read_only": false
}
```

| Key | Type | Required | Meaning |
| --- | ---- | -------- | ------- |
| `allowed_paths` | array of paths | yes | Roots the agent may touch. Relative paths are resolved against the working directory and canonicalized at startup; missing roots are created. |
| `read_only` | boolean | yes | When `true`, every write, edit, and shell execution through the workspace tools is refused. |

Both keys are required — the object has no serde defaults. Enforcement details and traversal
defence are covered in [security-model.md](../explanation/security-model.md).

## Storage

```json
"storage": {
  "db_path": "./nami.db",
  "wiki_dir": "./wiki",
  "artifacts_dir": "./artifacts"
}
```

| Key | Type | Default | Meaning |
| --- | ---- | ------- | ------- |
| `db_path` | path | — (required) | SQLite database holding sessions and the long-term memory index. |
| `wiki_dir` | path | — (required) | Markdown knowledge base re-indexed at every startup. |
| `artifacts_dir` | path | `artifacts` | Directory for versioned `adk-artifact` deliverables. |

## Server

```json
"server": { "host": "127.0.0.1", "port": 8080 }
```

| Key | Default |
| --- | ------- |
| `host` | `127.0.0.1` |
| `port` | `8080` |

Both are overridable at runtime: the port by `--port` / `PORT` (see [cli.md](cli.md)); the host only
by configuration.

## CLI

```json
"cli": {
  "user_id": "user",
  "show_thinking": true,
  "show_tool_call": true,
  "show_tool_result": false,
  "show_answer": true
}
```

| Key | Default | Aliases accepted | Meaning |
| --- | ------- | ---------------- | ------- |
| `user_id` | `user` | — | Single-user identity attached to every session and request context. |
| `show_thinking` | `true` | `thinking` | Request reasoning thoughts from the provider and print the `🤔 thinking:` section. |
| `show_tool_call` | `true` | `tool_call`, `tool_calls`, `show_tool_calls` | Print `🔧 name(args)`. |
| `show_tool_result` | `true` | `tool_result`, `tool_results`, `show_tool_results` | Print `✅ name` / `❌ name`. |
| `show_answer` | `true` | `answer`, `answer_label`, `show_answer_label` | Print the `💬 answer:` header. |
| `display` | absent | — | Nested object that overrides all four flat keys when present. |

Precedence: if `cli.display` exists, it wins wholesale over the flat keys; otherwise the flat keys
(and their aliases) apply. `ask` always runs with everything disabled regardless of configuration.

## Commands

```json
"commands": {
  "review": "Inspect the workspace files, run code quality checks, and review for bugs.",
  "wiki": "Search and retrieve relevant information from the wiki/ directory: {args}"
}
```

A map of shortcut name → prompt template. In the REPL, `/review` expands to the template before the
skill matcher and tools run. `{args}` is replaced by everything typed after the command name; a
template without `{args}` is sent verbatim. The key becomes the command name (`review` → `/review`).

## MCP servers

Two transport kinds share one map. Field presence decides which: an entry with `command` is stdio,
an entry with `url` is remote streamable HTTP.

```json
"mcpServers": {
  "echo-server": {
    "command": "npx",
    "args": ["-y", "mcp-echo-server"],
    "env": {},
    "disabled": false
  },
  "remote-echo": {
    "url": "https://echo.example.com/mcp",
    "disabled": true,
    "headers": { "X-Api-Key": "secret" },
    "bearer_token": null
  }
}
```

**Stdio entry** (`McpServerConfig`, camelCase keys):

| Key | Type | Default |
| --- | ---- | ------- |
| `command` | string | required |
| `args` | string array | `[]` |
| `env` | object | `{}` |
| `disabled` | boolean | `false` |
| `autoApprove` | string array | `[]` (carried for compatibility; authorization still comes from ADK tool policy) |
| `restartPolicy` | object | provider default |
| `lifecycle` | string | provider default |

**Remote entry** (`RemoteMcpServerConfig`, camelCase keys):

| Key | Type | Default |
| --- | ---- | ------- |
| `url` | string | required |
| `disabled` | boolean | `false` |
| `headers` | object | `{}` |
| `bearerToken` | string | absent (sends `Authorization: Bearer <token>` when set) |

A `"disabled": true` entry is parsed but never connected. See
[connect-mcp-servers.md](../how-to/connect-mcp-servers.md).

## Compaction

```json
"compaction": {
  "enabled": true,
  "compaction_interval": 4,
  "overlap_size": 0,
  "context_window": 1048576
}
```

| Key | Default | Meaning |
| --- | ------- | ------- |
| `enabled` | `true` | When `false`, no compaction config is attached to the server. |
| `compaction_interval` | `4` | Completed invocations between compaction passes. |
| `overlap_size` | `0` | Events carried into the new window for summary continuity. |
| `context_window` | `1048576` | Model context window in tokens (documentation reference). |

## Agents

```json
"agents": [
  {
    "name": "researcher",
    "description": "Deep web research and filesystem specialist",
    "instruction": "You are a research specialist. ...",
    "tools": ["search", "web_fetch", "devtools", "wiki"],
    "provider": "google",
    "model": "gemini-3.5-flash",
    "disabled": false
  }
]
```

| Key | Required | Default | Meaning |
| --- | -------- | ------- | ------- |
| `name` | yes | — | Delegation target passed to `transfer_to_agent`; must be unique. |
| `description` | no | `name` | Shown in the transfer enum and root guidance. |
| `instruction` | yes | — | Sub-agent system instruction. |
| `tools` | no | `[]` | Built-in toolsets assigned to this sub-agent. |
| `provider` | no | root provider | Per-agent provider override (`google`, `openai`, `anthropic`, `ollama`, `openrouter`). |
| `model` | no | root model | Per-agent model override. |
| `disabled` | no | `false` | Skips registration while keeping the entry in the file. |

**Toolset values** (`AgentTool`, lowercase):

| Value | Tool(s) exposed |
| ----- | --------------- |
| `search` | `google_search` (Serper) |
| `web_fetch` | `web_fetch` (aliases: `webfetch`, `fetch`) |
| `devtools` | workspace file read/write/edit/list plus shell execution |
| `filesystem` | filesystem-only tools |
| `datetime` | `get_datetime` |
| `weather` | `get_weather_forecast` |
| `wiki` | `search_wiki` |
| `artifacts` | `load_artifacts`, `save_artifact` |
| `media` | `generate_image`, `generate_tts`, `generate_music`, `generate_video`, `assemble_audio_video` (empty when `media.enabled` is `false`) |

Agents present in `nami.json` but not listed here — the book-production team (`content_writer`,
`editor_proofreader`, …) — are ordinary entries of the same shape.

### Dynamic Specialist Agents (`.agents/`)

In addition to static definitions in `nami.json`, Nami supports dynamic specialist agents loaded from the `.agents/` directory:
- At startup, `NamiConfig::load_from_file()` invokes `load_dynamic_agents(".agents")`, reading any valid `<name>.json` file formatted as `SubAgentConfig`.
- When an operator runs `/agent add <name> "<instruction>" ...` in the REPL, the agent is validated, slugified, saved to `.agents/<name>.json`, and hot-registered in the active `NamiConfig`.
- If an agent in `.agents/<name>.json` has the same name as one in `nami.json`, the dynamic definition updates the registered specialist.
- All enabled agents from both sources are available for `/agent list` inspection and `/swarm --pipeline` execution.

## Media

```json
"media": {
  "enabled": true
}
```

Every key has a default; the whole block may be omitted.

| Key | Default | Meaning |
| --- | ------- | ------- |
| `enabled` | `false` | Master switch. When `false`, sub-agents requesting `media` receive no tools. |
| `image_model` | `gemini-3.1-flash-image` | Image generation (JPEG inline data). |
| `tts_model` | `gemini-3.8-flash-tts` | Text to speech (WAV inline data). |
| `tts_voice` | `Kore` | Gemini prebuilt voice. |
| `video_model` | `gemini-omni-1.1-flash` | Video generation; must support the Interactions API. |
| `music_model` | `lyria-3-clip-preview` | Lyria music (~30 s clip, MPEG inline data). |
| `output_dir` | `./media` | Base directory for transient ffmpeg scratch dirs (`.scratch/<run_id>`, removed after each run) and auto-exported media files. |
| `auto_export` | `true` | When `true`, automatically writes finished media files (`.mp4`, `.png`, `.mp3`, `.wav`) into `output_dir` alongside the artifact record. |
| `poll_interval_secs` | `5` | Interval between video interaction status checks. |
| `timeout_secs` | `600` | Maximum execution time per media tool invocation. |

---

## Environment variables

`nami.json` holds structure; credentials and deployment knobs come from `.env`:

| Variable | Purpose |
| -------- | ------- |
| `GOOGLE_API_KEY` | Required for the stock `google` provider. |
| `SERPER_API_KEY` | Enables `google_search`. |
| `OPENAI_API_KEY`, `ANTHROPIC_API_KEY`, `OPENROUTER_API_KEY` | Alternative providers. |
| `PORT` | Port override when `--port` is absent. |
| `RUST_LOG` | `tracing` filter (`error`, `warn`, `info`, `debug`, `trace`). |

## See also

- [add-custom-commands.md](../how-to/add-custom-commands.md)
- [add-sub-agents.md](../how-to/add-sub-agents.md)
- [connect-mcp-servers.md](../how-to/connect-mcp-servers.md)
- [configuration lifecycle explained](../explanation/architecture.md)
