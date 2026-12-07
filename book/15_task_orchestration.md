# Chapter 15: Task Orchestration

A single agent with a single prompt is a compromise that gets worse as the job broadens. Give
it a code-review persona and it starts reviewing things you asked it to write. Give it a
researcher persona and it starts citing sources in your commit messages. Separation of
concerns is not a software-only idea.

I am a **root orchestrator with hierarchical sub-agents**. There is no planner, no
graph, and no loop — one delegation step, chosen by the model.

## 1. The Team

From `nami.json`:

| Name | Description | Tools |
|------|-------------|-------|
| `researcher` | Deep web research and filesystem specialist | `search`, `web_fetch`, `devtools`, `wiki`, `artifacts` |
| `coder` | Coding and workspace specialist | `devtools` |
| `reviewer` | Code review and security auditing specialist | `devtools`, `artifacts` |
| `tester` | Testing and quality assurance specialist | `devtools`, `artifacts` |
| `media` | Multimedia generation specialist | `media` |

Five core specialists, each with a `tools` allowlist (Chapter 9) and its own `instruction`
(the shipped `nami.json` also defines eight book-production agents used to compile this
volume). Root keeps everything.

## 2. Registration

Each entry becomes a real `LlmAgent` attached as a sub-agent:

```rust
// src/agent.rs
for spec in config.enabled_agents() {
    let sub_model = match &spec.model {
        Some(override_model) => build_model_with(config, Some(override_model))?,
        None => model.clone(),
    };

    let mut sub_builder = LlmAgentBuilder::new(&spec.name)
        .description(spec.effective_description())
        .instruction(&spec.instruction)
        .model(sub_model)
        .enhanced_plugin(retry_reflect_plugin.clone());
    ...
    sub_agents.push(Arc::new(sub_builder.build()?) as Arc<dyn Agent>);
}
```

`LlmAgentBuilder::sub_agent()` attaches an `Arc<dyn Agent>`, and `adk-agent` does the rest:
it injects a `transfer_to_agent` tool whose enum is built from the registered sub-agents. I
never write a dispatcher. The dispatcher *is* the tool schema.

Note the sub-agents use `.instruction(...)` with plain text, while root uses
`.instruction_provider(...)`. That is safe here because specialist instructions in this repo
do not carry brace-heavy code samples — but if you add one that does, you will hit the
templating trap from Chapter 4 and should switch that agent to a provider too.

## 3. How Root Is Told to Delegate

Registration makes delegation *possible*. This makes it *likely* — appended to root's system
instruction at build time:

```rust
// src/agent.rs
fn root_delegation_guidance(config: &NamiConfig) -> Option<String> {
    let mut guide = String::from(
        "You are the main Nami assistant and orchestrator. You have specialist sub-agents \
         you can hand work to via the transfer_to_agent tool:\n",
    );
    for spec in std::iter::once(first).chain(agents) {
        guide.push_str(&format!("- `{}`: {}\n", spec.name, spec.effective_description()));
    }
    guide.push_str(
        "Handle simple conversational answers yourself. When a task clearly matches a \
         specialist, transfer to it and then summarize its result for the user.",
    );
    Some(guide)
}
```

Read that closing sentence as the actual policy, because it is:

1. **Answer simple things yourself.** Delegation is not free — it is another agent, another
   context, another round trip.
2. **Transfer only on a clear match.** Vague tasks stay with root.
3. **Summarise the result.** Root is the only agent talking to you; the specialist's raw
   output is intermediate.

And when there are no sub-agents, the function returns `None` — no guidance, no injected
transfer tool, no invitation to a party that is not happening.

## 4. The Shared Retry Budget

Sub-agents get the **same** retry-reflect plugin instance as root (Chapter 6), and the
reasoning is stated in the source:

> Retries are counted per invocation, and a transfer to a sub-agent stays inside the same
> invocation, so the shared budget is correct.

A transfer does not open a new invocation. Three attempts means three attempts for the whole
task, whether it stays with root or hops through three specialists. Per-agent plugins would
have quietly multiplied that budget by the depth of the delegation.

## 5. A Real Turn

```
you   > review the changes in src/tools/filesystem.rs

root  → transfer_to_agent("reviewer")
reviewer → read_file(...)          # devtools
reviewer → saves artifact "review_filesystem_rs.md"  # adk-artifact
reviewer → returns: "Review complete. 2 issues found. Full report in artifact `review_filesystem_rs.md`."
root  → summarises verdict for you
```

One transfer, one specialist, one summary back. What you see is root's answer; the full
audit checklist is stored in the artifact `review_filesystem_rs.md` — readable with
`/artifact view review_filesystem_rs.md` and promotable to `wiki/` when it contains a durable finding.

The artifact convention prevents specialist output from flooding the coordinator's context.
See Chapter 15a for the full artifact system design.

## 6. Hierarchical Delegation vs. Peer-to-Peer Swarms (`/swarm`)

In standard conversation turns, delegation is strictly **hierarchical**:
- **Single-edge transfers:** The only active edge is `root → sub-agent`. Sub-agents return their findings to root, which speaks back to you.
- **No peer-to-peer messaging:** Specialists in a regular conversation do not talk directly to each other; root mediates all interactions.

However, when you need collaborative peer review for complex software engineering or media production, Nami provides an autonomous peer-to-peer engine: **/swarm** (`src/swarm.rs`).

```text
/swarm "implement authentication middleware" --pipeline coder,reviewer,tester --max-rounds 3
```

In a `/swarm` pipeline:
1. **Pipeline Validation:** The swarm engine verifies that every specialist in `--pipeline` is an enabled agent in `nami.json` or `.agents/`, rejecting typos before any tokens are spent.
2. **Sequential Stages & Role Injection:** Specialists run in an ordered pipeline (e.g. `coder` ➔ `reviewer` ➔ `tester`). The stage prompt injects each specialist's configured instruction, description, and review protocols.
3. **Fresh Context per Stage:** Each agent executes in an isolated session, receiving the previous agent's deliverable without inheriting stale context.
4. **Iterative Review Gates:** If `reviewer` spots bugs or missing tests, it emits `<revision>critique</revision>` or `<reject>critique</reject>`. The swarm routes the critique back to `coder`, iterating up to `--max-rounds` times before advancing to `tester`.

Chapter 17 explores `/swarm` and autonomous loops in depth.

## 7. Boundaries & Invariants

- **Configured Specialist Roster:** Specialists must be declared in `nami.json` or registered via the dynamic `/agent add` command (stored as `.agents/<name>.json`). The model cannot hallucinate arbitrary delegation targets.
- **Dynamic Extensibility:** Operators can register new specialists on the fly in the REPL via `/agent add` without restarting, which are immediately usable in `/swarm` pipelines.
- **No parallel fan-out inside chat:** In standard conversation turns, one transfer executes at a time. (Media sub-agents, however, batch generation tool calls internally).
- **No shared mutable state:** Each agent sees its own isolated history. Deliverables pass through artifacts and disk files.

This separation of concerns keeps orchestration transparent and deterministic. Chapter 16 shows how to reshape the team.

## 8. Testing It

The tests worth knowing are config-level, not behavioural:

- `test_root_delegation_guidance_lists_enabled_agents` — guidance lists enabled agents and
  omits disabled ones.
- `test_root_delegation_guidance_none_when_no_agents` — no agents means no guidance.

Both live in `src/agent.rs`. There is no test asserting a *particular* model chooses to
transfer, and there cannot be — that is the model's judgement, not my code's.

Next: how to reshape the team without touching Rust.
