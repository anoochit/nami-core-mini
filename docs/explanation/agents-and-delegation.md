# Explanation: Agents and Delegation

Nami runs one root agent and a configurable roster of specialists. Delegation is explicit: the root
decides, `transfer_to_agent` executes, and the specialist returns a summary — not its full working
output.

---

## The root agent

Built by `build_nami_agent()` in `src/agent.rs`:

| Property | Source |
| -------- | ------ |
| Name | `name` in `nami.json` (stock: `nami`) |
| Description | Hard-coded `Nami Assistant` |
| Model | `provider` + `model` from `nami.json`, overridable per sub-agent |
| Instruction | `system_instruction` **plus** generated delegation guidance |
| Temperature | `temperature` when set — except on models where it is ignored |

### Provider resolution

`provider` is lowercased and matched:

| Value | Client | Environment variable |
| ----- | ------ | -------------------- |
| `google` (default branch) | `GeminiModel` | `GOOGLE_API_KEY` |
| `openai` | `OpenAIClient` | `OPENAI_API_KEY` |
| `anthropic` | `AnthropicClient` | `ANTHROPIC_API_KEY` |
| `ollama` | `OllamaModel` | none |
| `openrouter` | `OpenRouterClient` | `OPENROUTER_API_KEY` |

A missing or placeholder key is warned about at boot rather than at first request.

### Delegation guidance

When at least one enabled sub-agent exists, the instruction gets a generated suffix:

```text
You are the main Nami assistant and orchestrator. You have specialist sub-agents you can hand
work to via the transfer_to_agent tool:
- `researcher`: Deep web research and filesystem specialist
- `coder`: Coding and workspace specialist
...
Handle simple conversational answers yourself. When a task clearly matches a specialist,
transfer to it and then summarize its result for the user.
```

The guidance is what keeps Nami from delegating greetings: the root is told to answer simple turns
itself and reserve transfers for tasks that match a specialist's description.

### Why an instruction *provider*

The instruction is supplied through `.instruction_provider(...)`, a closure over the read-only
context, instead of `.instruction(...)`. Raw instruction text is interpolated for state variables;
skill bodies contain literal brace sequences such as `POST /runs/{id}/wake`, which would raise
`State variable 'id' not found`. The provider bypasses interpolation while still returning the same
text.

### Temperature quirks

`effective_temperature()` returns `None` (provider default) when `temperature` is absent, and
suppresses temperature for `gemini-3.6-flash` and `gemini-3.7-flash` — models whose API rejects an
explicit value — printing `temperature is ignored for <model>` at boot. The configured value itself
must be in `0.0..=2.0`, enforced once at startup by `NamiConfig::validate()`.

## Specialist sub-agents

Each entry under `agents` in `nami.json` becomes an `LlmAgent`:

```json
{
  "name": "researcher",
  "description": "Deep web research and filesystem specialist",
  "instruction": "You are a research specialist. ...",
  "tools": ["search", "web_fetch", "devtools", "wiki"],
  "model": "gemini-3.5-flash",
  "disabled": false
}
```

| Aspect | Behaviour |
| ------ | --------- |
| Registration | `config.enabled_agents()` skips `disabled: true` entries; the entry stays in the file for later re-enable. |
| Toolset | Exactly the `tools` allowlist — a sub-agent never inherits the root's tools implicitly. |
| Model | `model` overrides the root model; otherwise it inherits. |
| Skills | Every sub-agent runs `with_auto_skills()` — the same `.skills/` index as the root. |
| Retry | Every sub-agent shares the retry-and-reflect plugin instance (3 retries, 100 ms → 10 s). |
| Sandbox | A fresh `WorkspaceGuard` from the same `allowed_paths`/`read_only` config is cloned into each tool closure. |
| Media agents | `"media"` in `tools` additionally switches the agent to parallel tool execution and raises the tool timeout to `media.timeout_secs + 60`. |

`transfer_to_agent` is not configured anywhere: ADK injects it automatically once at least one
sub-agent is attached, with the sub-agent names as the enum and their descriptions as the help text.

## Artifact-first delegation

The roster's heaviest workers follow a deliberate pattern, encoded in their instructions:

| Sub-agent | Writes | Returns to the root |
| --------- | ------ | ------------------- |
| `researcher` | `artifacts/research_<topic>.md` | Concise plain-text summary + path |
| `reviewer` | `artifacts/review_<target>.md` | Pass/fail verdict, key findings, path |
| `tester` | `artifacts/test_<target>.md` | Pass/fail status + path |
| `media` | Artifacts in the store (`run-<id>-*`) | Artifact names + metadata only |

The root then reads a report back with `load_artifacts` only when it needs the detail. The effect is
that a multi-page review costs the conversation one paragraph, and the full text remains available
on demand. This is the same principle the media pipeline follows: metadata in context, bytes in the
store.

## The stock roster

`nami.json` ships two groups:

- **Core specialists** — `researcher`, `coder`, `reviewer`, `tester`, `media`. General-purpose
  delegation targets for development work.
- **Book-production team** — `project_overview`, `content_writer`, `editor_proofreader`,
  `research_assistant`, `code_example_generator`, `diagram_illustration`, `publishing_formatting`,
  `quality_assurance`. A domain roster for producing the `book/` content; several entries carry no
  tools (`project_overview`) or narrow ones (`diagram_illustration`: `devtools`, `media`).

Nothing distinguishes the two groups structurally — any entry is a delegate, and adding a third
group is just more JSON (see [add-sub-agents.md](../how-to/add-sub-agents.md)).

## Failure handling around delegation

- **Retry & reflect** — a failing tool call is reflected on and retried up to three times with
  exponential backoff before the error surfaces. The budget is per invocation, so a transfer does not
  reset it.
- **Tool errors are data** — validation failures come back as `{"error": "..."}` results, so a
  specialist can correct its own arguments without a human in the loop.
- **Media timeouts** — a specialist holding media tools gets `media.timeout_secs + 60` so a
  multi-minute video render is not killed by the 300-second default tool timeout.

## Heterogeneous model routing

Sub-agents are not restricted to the root model or root provider. In `nami.json`, any specialist can specify its own `provider` and `model`:

```json
{
  "name": "summarizer",
  "instruction": "Summarize diffs and text quickly.",
  "provider": "ollama",
  "model": "qwen2.5:7b"
}
```

This unlocks heterogeneous architectures:
- High-frequency, low-latency utility tasks (formatting, quick summarization) can run locally on lightweight Ollama models without external API cost or latency.
- Deep architectural planning, code review, and multimodal asset generation remain routed to high-capability Gemini or Claude models.
- If a local provider (e.g. Ollama daemon) is offline when Nami starts, Nami logs a warning and gracefully falls back to the root model.

## Dynamic specialist agents (`/agent` and `.agents/`)

While `nami.json` establishes the base roster of specialists, operational needs often require spinning up task-specific agents on the fly without restarting the server or altering source control.

Nami supports dynamic agent creation through the REPL:
- `/agent add <name> "<instruction>" [--description "<desc>"] [--tools a,b,...] [--provider <p>] [--model <m>]` writes a clean, pretty-printed JSON file to `.agents/<name>.json` and inserts the agent directly into the running `NamiConfig`.
- When Nami boots, `NamiConfig::load_from_file()` automatically scans `.agents/` and loads all dynamic agents alongside `nami.json`.
- Dynamic agents can be inspected with `/agent list` and hot-reloaded with `/agent reload`.
- Dynamic agents participate as full peers in `/swarm` pipelines.

## Autonomous multi-agent swarms (`/swarm`)

While `transfer_to_agent` handles hierarchical root-to-specialist delegation, complex software engineering tasks benefit from peer-to-peer collaboration where specialists review each other's work before presenting results to the human orchestrator.

The `/swarm` engine (`src/swarm.rs`) orchestrates sequential and iterative specialist pipelines:
- **Pipeline stages:** e.g. `coder` ➔ `reviewer` ➔ `tester` (or any custom sequence of static or dynamic specialists).
- **Roster validation:** validates that every specialist in the pipeline exists and is enabled in config before execution begins.
- **Role & discipline injection:** each stage prompt weaves the specialist's assigned system instruction and description from config, ensuring consistent role alignment.
- **Fresh context per stage:** each specialist runs in a clean session to prevent context rot.
- **Review iteration gates:** when `reviewer` finds defects or risks, it outputs `<revision>comments</revision>` or `<reject>comments</reject>`. The swarm routes the critique back to `coder` up to `--max-rounds` times before advancing.
- **Final test verification:** once approved with `<approved>`, the deliverable advances to subsequent stages (such as `tester`) for test execution.

## Related reading

- [add-sub-agents.md](../how-to/add-sub-agents.md)
- [configuration.md](../reference/configuration.md#agents)
- [tools.md](../reference/tools.md)
- [artifacts.md](artifacts.md)
