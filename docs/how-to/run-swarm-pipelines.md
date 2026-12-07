# How-to: Run Autonomous Swarm Pipelines & Synthesize Skills

Nami provides multi-agent peer-to-peer pipelines via `/swarm` and automated procedural skill synthesis via `/goal --skill`. This guide explains how to orchestrate multi-agent collaboration and capture institutional memory automatically.

---

## 1. Running a Multi-Agent Swarm Pipeline

While `transfer_to_agent` handles hierarchical root-to-specialist delegation, `/swarm` runs specialists in a collaborative peer review pipeline where one agent's deliverable is audited and tested by peers before presenting results.

### Basic command

In the `nami chat` REPL:

```text
/swarm "implement JWT token validation middleware in src/auth.rs"
```

By default, this runs the `coder` ➔ `reviewer` ➔ `tester` pipeline:
1. **`coder`**: Implements the changes in the workspace files using devtools.
2. **`reviewer`**: Audits the diff, security invariants, error handling, and coding standards.
3. **`tester`**: Runs `cargo test` and executes test suites to verify functionality.

### Customizing the pipeline

You can specify any sequence of specialist agents configured in `nami.json` or created dynamically via `/agent add`:

```text
/swarm "research Rust SQLite vector search extensions" --pipeline researcher,reviewer
/swarm "create marketing launch video and voiceover" --pipeline researcher,media
/swarm "refactor memory service" --pipeline coder,reviewer,tester --max-rounds 4
/swarm "audit API endpoints" --pipeline coder,security_auditor,tester
```

| Flag | Default | Description |
| ---- | ------- | ----------- |
| `--pipeline <a,b,c>` | `coder,reviewer,tester` | Comma-separated list of specialist sub-agents. |
| `--max-rounds <N>` | `3` | Maximum review and revision cycles between reviewer and producer. |

### Pipeline Validation & Role Prompting

Before execution starts:
- **Validation:** Nami verifies that every agent name listed in `--pipeline` exists and is enabled in `nami.json` or `.agents/`. If an unknown or disabled specialist is specified, the swarm halts immediately with an actionable error listing available agents.
- **Instruction Injection:** In each pipeline stage, the agent's exact system instruction, description, and peer review protocols are synthesized into the turn prompt, grounding the specialist in its assigned discipline.

### How peer review gates work

When a reviewer specialist inspects the deliverable:
- **Approval (`<approved>`):** The reviewer verifies the changes and emits `<approved>`. The swarm immediately advances to the next stage (e.g. `tester`).
- **Revision Request (`<revision>comments</revision>` or `<reject>comments</reject>`):** The reviewer identifies flaws or omissions. The swarm automatically loops back to the start of the pipeline (e.g. `coder`) with the critique injected into the prompt. The producer fixes the issues, and the reviewer re-evaluates.

---

## 2. Automated Skill Synthesis (`/goal --skill`)

When solving complex engineering tasks using the Ralph Wiggum autonomous loop (`/goal`), you can instruct Nami to synthesize procedural lessons into a reusable `SKILL.md` file.

### Running `/goal` with skill synthesis

```text
/goal "fix lifetime error in query stream iterator" --until "cargo test stream" --skill fix-stream-lifetimes
```

When the verification check exits with code 0:
1. Nami analyzes the solution steps, workspace changes, and test checks.
2. Nami formats the workflow into a structured `SKILL.md` containing YAML frontmatter:
   ```markdown
   ---
   name: fix-stream-lifetimes
   description: Procedure for resolving lifetime errors in async streaming iterators.
   tags: [rust, lifetimes, streams]
   ---

   # Fix Stream Lifetimes
   ...
   ```
3. The skill is written directly to `.skills/fix-stream-lifetimes/SKILL.md`.
4. The next time a similar query or task is encountered, `adk-skill` automatically matches the skill and injects it into prompt context.

### Viewing loaded skills

To verify that synthesized skills are registered:

```text
/skills
```

Output lists all skills found in `.skills/`, including newly synthesized skills.
