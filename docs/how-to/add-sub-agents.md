# How-to: Add a Specialist Sub-Agent

Sub-agents are entries in the `agents` array of `nami.json`. Adding one requires no code changes.

## 1. Choose a name and description

The `name` is the delegation target the model passes to `transfer_to_agent`, and it must be unique.
The `description` is what the root agent sees when deciding whether to delegate — make it a precise
capability statement, because that text is the routing signal.

## 2. Add the entry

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

## 3. Pick the toolsets

Available values (lowercase): `search`, `web_fetch`, `devtools`, `filesystem`, `datetime`, `weather`,
`wiki`, `artifacts`, `media`. Full mapping in
[tools.md](../reference/tools.md).

Guidance:

- Give a specialist the **narrowest** set that lets it finish its job — delegation is also a
  security boundary.
- `"media"` switches the agent to parallel tool execution and raises its tool timeout to
  `media.timeout_secs + 60`; it silently yields no tools while `media.enabled` is `false` (a startup
  warning names the agent).
- `"artifacts"` adds `load_artifacts`, which a reviewer or tester usually needs to read what a
  previous specialist wrote.

## 4. Design the instruction

Three habits make sub-agents reliable:

1. **State the tool policy.** `Use search_wiki first for project-specific questions` or
   `Use the workspace tools to read, write, and edit files`.
2. **Cap the context cost.** Tell heavy workers to write long output to an artifact and return a
   summary — the artifact-first pattern described in
   [agents-and-delegation.md](../explanation/agents-and-delegation.md).
3. **Restate the output policy.** The stock instructions all end with
   `Respond strictly in plain text without any markdown text formatting in your replies.`

## 5. Restart and verify

```bash
cargo run -- chat
```

```text
> Hand this code review over to the sql_expert specialist
```

The root's delegation guidance is regenerated at boot, so `/session` plus a direct
`transfer to sql_expert` prompt is enough to confirm registration. To park the agent again, set
`"disabled": true` and restart.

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
