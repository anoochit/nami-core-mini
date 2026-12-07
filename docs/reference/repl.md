# Reference: REPL Commands

The interactive REPL (`nami chat`) reads one line per message and dispatches it before anything
reaches the model. There is no other prompt syntax: no file references, no mentions, no shell
escape — the trimmed line is sent verbatim unless it matches a command.

```text
  Nami - (nami)
  Type a message to chat. Type 'exit' to quit or '/help' for options.

>
```

---

## Built-in commands

Dispatch order is fixed: empty line → exit → `/new` → `/session` → `/stats` → `/help` → `/grill` →
`/plan` → `/goal` → `/swarm` → `/artifact` → `/agent` → `/skills` → custom shortcuts → unknown-command check → prompt.

| Command | Arguments | Effect |
| ------- | --------- | ------ |
| `exit`, `quit`, `/exit`, `/quit` | none | Prints `Goodbye.` and shuts the background server down. |
| `/new` | none | Creates a fresh session, resets `/stats` counters and any active `/grill` interview. Prints `Switched to new session: <id>`. |
| `/session` | none | Prints `URL`, `App Name`, `Session ID`, `Provider`, `Model`. |
| `/stats` | none | Session token totals: `turns`, `prompt`, `output`, `thinking`, `total` (thousands-separated). |
| `/help` | none | Lists built-ins, then every custom shortcut from `nami.json`. |
| `/skills` | ignored | Lists skills auto-loaded from `.skills/` (and `.claude/skills/`), one per line: name, description (70 chars), tags. |
| `/grill` | see below | Architectural requirements interview. |
| `/plan` | see below | Implementation plan generator. |
| `/goal` | see below | Autonomous Ralph Wiggum loop (with optional `--skill` automated synthesis). |
| `/swarm` | see below | Autonomous peer-to-peer multi-agent pipeline with review feedback loops. |
| `/agent` | see below | Dynamic specialist agent management (list, add, reload). |
| `/artifact` | see below | Artifact list/view/versions/promote/clean. |

Any other input starting with `/` is rejected with
`Unknown command: <input>. Type '/help' for available commands.` and never reaches the model.

> **Note:** `/new`, `/session`, `/stats`, and `/help` match exactly. `/session foo` therefore falls
> through to the model as an ordinary prompt.

## Ctrl-C

Ctrl-C cancels the current turn only — the stream future is dropped and the REPL prints
`⏹️  Turn cancelled (Ctrl-C). Returning to chat.` The session stays alive.

---

## `/grill` — requirements interview

```text
/grill "<topic>" [--out <name>]   Start an interview (default artifact: user:grill_<topic>.md)
/grill done [--out <name>]        Compile the collected decisions into the artifact
/grill status                     Show the active interview state
/grill reset                      Discard the active interview
/grill --help                     Command help
```

The interview state persists across turns and is cleared by `/new`.

## `/plan` — implementation plan

```text
/plan "<task>" [--out <name>]     Create a plan (default artifact: user:plan_<topic>.md)
/plan --help                      Command help
```

## `/goal` — autonomous loop

```text
/goal "<text>" [--until "<cmd|criteria>"] [--max-iters N] [--promise TAG] [--skill NAME]
```

| Option | Default | Meaning |
| ------ | ------- | ------- |
| `--until "<cmd>"` | — | Exit-0 shell command that signals completion, e.g. `cargo test`. |
| `--until "<criteria>"` | — | Natural-language acceptance criteria, e.g. `has 5 lines`. |
| `--max-iters <N>` | `10` | Maximum loop iterations. |
| `--promise <TAG>` | `DONE` | Completion tag — the loop ends when the model emits `<promise>DONE</promise>`. |
| `--skill <name>` | — | On successful completion, automatically synthesizes procedural lessons into `.skills/<name>/SKILL.md` for immediate `adk-skill` reuse. |

The `--until` target mode is automatically detected:
- Explicit prefixes: `cmd:<command>` forces shell command execution; `eval:<criteria>` or `text:<criteria>` forces LLM evaluator inspection.
- Auto-detection: treated as a shell command if it contains operators (`|`, `&&`, `||`, `>`, `<`, `$()`, `` ` ``), path prefixes (`./`, `../`, `/`, drive letters), or starts with known tools (`cargo`, `npm`, `pnpm`, `yarn`, `bun`, `python`, `pytest`, `git`, `test`, `grep`, `cat`, `ls`, etc.); otherwise treated as natural-language criteria.

## `/swarm` — autonomous peer-to-peer swarm pipeline

```text
/swarm "<task>" [--pipeline a,b,c] [--max-rounds N]
/swarm --help
```

| Option | Default | Meaning |
| ------ | ------- | ------- |
| `--pipeline <a,b,...>` | `coder,reviewer,tester` | Ordered sequence of specialist sub-agents to execute in pipeline. |
| `--max-rounds <N>` | `3` | Maximum review and revision feedback loops between reviewer and producer before completion. |

When a reviewer specialist identifies issues, it emits `<revision>feedback</revision>` or `<reject>feedback</reject>`. The swarm automatically cycles back to the start of the pipeline with the peer review feedback injected into the prompt. Once approved (`<approved>`), the pipeline proceeds to subsequent stages (such as `tester`).

Swarm execution validates that all pipeline specialist agents exist and are enabled in `nami.json` or `.agents/`. Furthermore, each stage agent's system instruction, description, and review protocols are dynamically injected into its swarm stage prompt.

## `/agent` — dynamic specialist agent management

```text
/agent list
/agent add <name> "<instruction>" [--description "<desc>"] [--tools a,b,...] [--provider <p>] [--model <m>]
/agent reload
/agent --help
```

| Subcommand | Alias | Meaning |
| ---------- | ----- | ------- |
| `list` | `ls` | Lists all registered specialist sub-agents, their active tools, source definition file (`nami.json` or `.agents/<name>.json`), and enabled/disabled status. |
| `add` | `new`, `create` | Creates a new dynamic specialist agent, registers it in runtime config, and persists it to `.agents/<name>.json`. |
| `reload` | — | Scans `.agents/` and hot-reloads all dynamic specialist JSON files into the active runtime config. |
| `help` | `--help`, `-h` | Prints usage reference for `/agent`. |

### Options for `/agent add`:
- `--description "<desc>"` / `--desc "<desc>"`: Capability statement and human-readable role description. Defaults to `name` if omitted.
- `--tools a,b,c`: Comma-separated list of toolsets to grant (`search`, `web_fetch`, `devtools`, `filesystem`, `datetime`, `weather`, `wiki`, `artifacts`, `media`).
- `--provider <provider>`: Optional provider override (`google`, `openai`, `anthropic`, `ollama`, `openrouter`).
- `--model <model>`: Optional model override ID (e.g. `gemini-3.5-flash`, `qwen2.5:7b`).

Dynamic agents created via `/agent add` are immediately available for use in swarm pipelines (`/swarm --pipeline <name>,...`).

## `/artifact` — deliverable management

```text
/artifact list                      Artifact names in this session (alias: ls)
/artifact view <name> [version]     Preview artifact content (aliases: cat, show, read)
/artifact versions <name>           Stored versions of an artifact
/artifact export <name> [dst] [v]   Export artifact to a standalone file on disk (alias: dump, save)
/artifact promote <name> <wiki_dst> Promote an artifact into the wiki knowledge base
/artifact clean <name>              Remove every version of an artifact (alias: clear)
/artifact --help                    Command help
```

Sub-commands fail with `Artifact store is not configured — cannot run '/artifact'.` when
`storage.artifacts_dir` could not be initialized at boot.

---

## Custom shortcuts

Shortcuts are declared in `nami.json` under `commands` and expanded before the skill matcher runs:

```json
"commands": {
  "review": "Inspect the workspace files, run code quality checks, and review for bugs.",
  "wiki": "Search the wiki for: {args}"
}
```

| Template contains | Input | Prompt sent |
| ----------------- | ----- | ----------- |
| `{args}` | `/wiki ownership` | Template with every `{args}` replaced by `ownership` |
| no `{args}` | `/review please focus on src/` | `Inspect the workspace files...\n\nContext: please focus on src/` |
| no `{args}` | `/review` | Template unchanged |

The expansion is echoed as `⚡ Shortcut /wiki -> <first 80 chars>`. Built-ins win over shortcuts of
the same name.

---

## Stream rendering

Each turn prints section headers only when the section changes:

| Header | Shown when |
| ------ | ---------- |
| `🤔 thinking:` | Thinking deltas arrive and `show_thinking` is on. |
| `🛠️ tool:` | A committed tool call or result arrives and the matching flag is on; live progress lines print as `… <text>`. |
| `💬 answer:` | Text arrives and `show_answer` is on (the header only — answer text always prints). |

Tool lines:

```text
🔧 read_file({"path":"src/main.rs"})
✅ read_file: <result, 160 chars max>
❌ read_file: <error, 200 chars max>
✅ generate_image
  run-3f2a9c11-image-1.png (v1 · 470.9 KB · 4.2s)
```

Tool calls and results from *partial* (streamed, uncommitted) events are never printed.

After the answer, a turn summary line is printed when there is anything to report:

```text
💭 thought 1.8s · tokens 1,240 (prompt 900 · output 160 · thinking 180)
```

`💭 thought` measures thinking time (falling back to time-to-first-output when no thinking
arrived); token figures come from `usage_metadata`, deduplicated per event id.

## Display toggles

| `nami.json` key | Aliases | Gates |
| --------------- | ------- | ----- |
| `cli.show_thinking` | `thinking` | `🤔 thinking` header and text |
| `cli.show_tool_call` | `tool_call`, `tool_calls`, `show_tool_calls` | `🛠️ tool` header, `🔧` call lines, progress lines |
| `cli.show_tool_result` | `tool_result`, `tool_results`, `show_tool_results` | `🛠️ tool` header, `✅`/`❌` lines, progress lines |
| `cli.show_answer` | `answer`, `answer_label`, `show_answer_label` | `💬 answer` header only |

The nested `cli.display` object overrides all four flat keys when present. `nami ask` always runs
with everything disabled.

## Session statistics

`/stats` accumulates only main-loop turns that carried usage metadata — `/grill`, `/plan`, `/goal`,
and `/swarm` render their own streams internally and do not contribute. Counters reset on `/new`.

```text
Session token usage:
  turns     12
  prompt    18,402
  output    3,115
  thinking  4,930
  total     26,447
```
