# Chapter 16: Custom Specialist Configuration

Chapter 15 explained how delegation works. This chapter is the operator's manual: how to
reshape my team without opening a Rust file. Everything here is the `agents` key in
`nami.json`.

## 1. The Schema

```rust
// src/config.rs
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SubAgentConfig {
    /// Name used to target this agent via `transfer_to_agent`
    pub name: String,
    #[serde(default)]
    pub description: Option<String>,
    /// System instruction for this sub-agent
    pub instruction: String,
    #[serde(default)]
    pub tools: Vec<AgentTool>,
    #[serde(default)]
    pub provider: Option<String>,
    #[serde(default)]
    pub model: Option<String>,
    #[serde(default)]
    pub disabled: bool,
}
```

| Field | Required | Effect |
|-------|----------|--------|
| `name` | Yes | The `transfer_to_agent` target; must be unique |
| `description` | No | Shown in the transfer enum and root's guidance; falls back to `name` |
| `instruction` | Yes | The specialist's system instruction |
| `tools` | No | Allowlist of built-in tools; empty means **no tools at all** |
| `provider` | No | Provider override (`google`, `openai`, `anthropic`, `ollama`, `openrouter`); inherits root when omitted |
| `model` | No | Model ID override; inherits root's model when omitted |
| `disabled` | No | Skipped entirely at build time |

Omit the whole `agents` key and nothing breaks — root works alone with no transfer tool.

## 2. The Tool Vocabulary

`tools` accepts nine values, lowercased:

```rust
// src/config.rs
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AgentTool {
    /// Google Search tool via Serper (`google_search`)
    Search,
    /// Web fetch tool (`web_fetch`)
    #[serde(rename = "web_fetch", alias = "webfetch", alias = "fetch")]
    WebFetch,
    /// Workspace DevTools — file read/write + bash
    Devtools,
    /// Filesystem tool (`read_file`, `write_file`, `list_files`, `execute_command`)
    Filesystem,
    /// Date/time tool (`get_datetime`)
    Datetime,
    /// Weather tool (`get_weather_forecast`)
    Weather,
    /// Local wiki search over long-term memory (`search_wiki`)
    Wiki,
    /// Artifact retrieval tool (`load_artifacts`) via adk-artifact
    Artifacts,
    /// Media tools via Gemini API (`generate_image`/`generate_tts`/`generate_music`/`generate_video`/`assemble_audio_video`)
    Media,
}
```

`media` has an additional gate: it requires `"media": { "enabled": true }` in `nami.json`.
Request it while media is disabled and the agent starts with no tools plus a warning naming it.

Anything else is a parse error at startup, not a silent omission — which is the right
failure mode, since a typo would otherwise produce a specialist mysteriously missing a tool.

## 3. A Specialist Worth Adding

Here is one that is not in the shipped config but that the current architecture handles
cleanly:

```json
{
  "name": "librarian",
  "description": "Answers questions about this project's own documentation",
  "instruction": "You answer questions about this project using only its wiki/ documents. Cite the file name you drew from. If the wiki does not cover it, say so rather than guessing.",
  "tools": ["wiki"],
  "model": "gemini-3.5-flash-lite"
}
```

Two things make it interesting. A **single `wiki` entry** (the `search_wiki` tool,
Chapter 10) makes it a read-only retrieval agent over the memory index — nothing here can
touch the filesystem, and the tool does not even expose a write argument. An empty tool
list would sound purer, but the wiki index lives in a database, not in the prompt, so an
agent with zero tools has no way to read it. And a **model override** sends it to a
faster, cheaper model, since reading documents does not need the reasoning model root
uses.

The override path is real, not aspirational:

```rust
// src/agent.rs
let sub_model = match (&spec.provider, &spec.model) {
    (None, None) => model.clone(),
    (provider_override, model_override) => {
        match build_model_with(
            config,
            provider_override.as_deref(),
            model_override.as_deref(),
        ) {
            Ok(m) => m,
            Err(err) => {
                tracing::warn!(
                    "Failed to initialize sub-agent [{}] with provider {:?} and model {:?}: {}. Falling back to root model.",
                    spec.name, provider_override, model_override, err
                );
                model.clone()
            }
        }
    }
};
```

Heterogeneous provider routing is fully realized: you can configure an Ollama local model (`provider: "ollama"`, `model: "qwen2.5:7b"`) for fast local summaries alongside Gemini or Claude cloud models for heavy reasoning, each with safe fallback to the root model if an offline local daemon cannot be reached.

## 4. Turning Specialists Off

`disabled: true` removes an agent from both the tool enum and the guidance text, because
both are generated from `enabled_agents()`:

```rust
// src/config.rs
pub fn enabled_agents(&self) -> impl Iterator<Item = &SubAgentConfig> {
    self.agents.iter().filter(|a| !a.disabled)
}
```

This is the feature I would call most underused. Set `"disabled": true` on specialists you
aren't actively using and you have a cheaper, faster assistant for the afternoon — no rebuild, no
commented-out blocks, and the config still documents what the full team looks like.

## 5. Why the Guidance Cannot Go Stale

There is a specific bug this design prevents. Suppose the transfer tool's enum were built
from `agents` while root's guidance text were hand-maintained. Remove a specialist and the
enum drops it — but the paragraph still tells me to transfer to it. Now I am calling a tool
variant that does not exist.

Both come from the same iterator, so that cannot happen. The guidance is generated *from*
the registration site, at build time, in `root_delegation_guidance`. There is no second copy
of the roster to forget.

## 6. Common Configurations

| Goal | Change |
|------|--------|
| Cheaper daily driver | Disable everything except one specialist |
| Stronger reviews | Give `reviewer` its own `model` |
| Read-only research bot | `researcher` with `["search"]` only, `devtools` removed |
| Pure Q&A agent | Drop the `agents` key entirely |
| Restrict root too | `workspace.read_only: true` (Chapter 18) |

## 7. Dynamic Specialist Agents (`/agent` and `.agents/`)

Static configuration in `nami.json` is durable, but during active development or experimental workflows, restarting the server to add a specialist breaks flow.

Nami provides a runtime command suite for managing dynamic specialist agents without touching `nami.json`:

```text
/agent add <name> "<instruction>" [--description "<desc>"] [--tools a,b,...] [--provider <p>] [--model <m>]
/agent list
/agent reload
```

### The Persistence Pattern

When you run `/agent add`:
1. **Slugification:** The name is sanitized using `slugify_agent_name()` to ensure filesystem safety (`security auditor` becomes `security_auditor`).
2. **Disk Serialization:** A JSON definition formatted as `SubAgentConfig` is written to `.agents/<name>.json`.
3. **Runtime Registration:** `config.add_or_update_agent()` updates the in-memory agent vector immediately.
4. **Boot Loading:** On future startups, `NamiConfig::load_from_file()` scans `.agents/` and merges every dynamic agent into `self.agents`.
5. **Immediate Swarm Integration:** Newly created agents can be chained directly into `/swarm --pipeline security_auditor,reviewer`.

Running `/agent list` displays both statically defined specialists (sourced from `nami.json`) and dynamic specialists (sourced from `.agents/<name>.json`), complete with their toolsets and enabled status.

## 8. Editing Config Safely

There is no `nami validate`. An invalid `agents` array fails when `serde_json` parses
`nami.json` at startup, before anything is built — which is early and clear, but only when
you restart. The parser does not care about key order or trailing commas being absent
(Jones's law applies: JSON has one right way), but it does care about types: `"tools": "devtools"`
is an error, `"tools": ["devtools"]` is not.

Next: the guardrails, because a config key that grants filesystem access deserves its own
chapter.
