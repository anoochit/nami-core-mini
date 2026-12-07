# How-to: Add a Specialist Sub-Agent

Sub-agents can be added in two ways:
1. **Statically in `nami.json`** — permanent team roster declared in configuration.
2. **Dynamically via `/agent add`** — created on the fly in the interactive REPL, persisted to `.agents/<name>.json`, and available immediately without restarting.

---

## Method 1: Declare in `nami.json`

### 1. Choose a name and description

The `name` is the delegation target the model passes to `transfer_to_agent`, and it must be unique.
The `description` is what the root agent sees when deciding whether to delegate — make it a precise
capability statement, because that text is the routing signal.

### 2. Add the entry

```json
{
  "name": "sql_expert",
  "description": "Writes and reviews SQL migrations, schemas, and query plans",
  "instruction": "You are a database specialist. Inspect the schema and existing migrations first, then produce minimal, reversible SQL changes. For long migration sets, save the full script to artifacts/migration_<topic>.md and return only a summary and the artifact path. Respond strictly in plain text without any markdown text formatting.",
  "tools": ["devtools", "wiki"],
  "provider": "google",
  "model": "gemini-3.5-flash",
  "disabled": false
}
```

| Key | Required | Notes |
| --- | -------- | ----- |
| `name` | yes | Unique delegation target. |
| `instruction` | yes | The sub-agent's system instruction — its whole persona. |
| `description` | no | Defaults to `name`; shown in the transfer enum and the root's delegation guidance. |
| `tools` | no | Allowlist of built-in toolsets; empty means no tools. |
| `provider` | no | Inherits the root provider when omitted; supports `google`, `openai`, `anthropic`, `ollama`, `openrouter`. |
| `model` | no | Inherits the root model when omitted. |
| `disabled` | no | Set `true` to park an agent without deleting it. |

### 3. Pick the toolsets

Available values (lowercase): `search`, `web_fetch`, `devtools`, `filesystem`, `datetime`, `weather`,
`wiki`, `artifacts`, `media`. Full mapping in
[tools.md](../reference/tools.md).

Guidance:

- Give a specialist the **narrowest** set that lets it finish its job — delegation is also a
  security boundary.
- `"media"` switches the agent to parallel tool execution and raises its tool timeout to
  `media.timeout_secs + 60`; it silently yields no tools while `media.enabled` is `false` (a startup
  warning names the agent).
- `"artifacts"` adds `load_artifacts` and `save_artifact`, allowing sub-agents to read previous deliverables and save structured reports without polluting the conversation context.

### 4. Design the instruction

Three habits make sub-agents reliable:

1. **State the tool policy.** `Use search_wiki first for project-specific questions` or
   `Use the workspace tools to read, write, and edit files`.
2. **Cap the context cost.** Tell heavy workers to write long output to an artifact and return a
   summary — the artifact-first pattern described in
   [agents-and-delegation.md](../explanation/agents-and-delegation.md).
3. **Restate the output policy.** The stock instructions all end with
   `Respond strictly in plain text without any markdown text formatting in your replies.`

### 5. Restart and verify

```bash
cargo run -- chat
```

```text
> Hand this code review over to the sql_expert specialist
```

The root's delegation guidance is regenerated at boot, so `/session` plus a direct
`transfer to sql_expert` prompt is enough to confirm registration. To park the agent again, set
`"disabled": true` and restart.

---

## Method 2: Create Dynamically via `/agent add` (No Restart)

During interactive development in `nami chat`, you can register new specialist agents instantly without editing files or restarting:

```text
> /agent add security_auditor "Audit codebase for OWASP Top 10 vulnerabilities and leaked secrets" --description "Security and vulnerability auditor" --tools devtools,wiki
```

Response:
```text
✅ Dynamic specialist agent 'security_auditor' created and registered!
   File:        .agents/security_auditor.json
   Description: Security and vulnerability auditor
   Tools:       devtools, wiki
   Available immediately in /swarm --pipeline security_auditor,...
```

### Inspecting registered agents

Run `/agent list` (or `/agent ls`):

```text
> /agent list
Registered Specialist Agents (14 total):
  • researcher       - Deep web research and filesystem specialist [tools: search, web_fetch, devtools, wiki, artifacts] (nami.json)
  • coder            - Coding and workspace specialist [tools: devtools] (nami.json)
  • reviewer         - Code review and security auditing specialist [tools: devtools, artifacts] (nami.json)
  • tester           - Testing and quality assurance specialist [tools: devtools, artifacts] (nami.json)
  • security_auditor - Security and vulnerability auditor [tools: devtools, wiki] (.agents/security_auditor.json)
  ...
```

### Hot-reloading dynamic agents

If you edit `.agents/*.json` manually in another terminal or text editor, reload them live in chat:

```text
> /agent reload
🔄 Reloaded 1 dynamic agent(s) from .agents/ (14 enabled total).
```

### Chaining dynamic agents into swarms

Dynamically registered agents can immediately be placed into swarm pipelines:

```text
/swarm "audit authentication handlers in src/server.rs" --pipeline coder,security_auditor,tester
```

## Example: a domain roster

The stock `nami.json` carries a book-production team that demonstrates roster design — narrow roles,
narrow tools:

| Agent | Tools | Role |
| ----- | ----- | ---- |
| `project_overview` | none | Coordinator; talks, does not touch |
| `content_writer` | `search`, `devtools` | Writes chapter files |
| `editor_proofreader` | `devtools` | Edits markdown in place |
| `diagram_illustration` | `devtools`, `media` | Generates diagrams and images |
| `quality_assurance` | `devtools` | Validates links and assets |

## Related reading

- [agents-and-delegation.md](../explanation/agents-and-delegation.md) — how delegation works.
- [configuration.md](../reference/configuration.md#agents) — the schema.
- [tools.md](../reference/tools.md) — what each toolset contains.
