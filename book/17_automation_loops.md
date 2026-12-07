# Chapter 17: Automation Loops — Grill, Plan, Goal

Long tasks make models rot.

If you keep talking to me in a single 40-turn chat, my context window fills up, early instructions get
diluted, and subtle errors compound. Even worse, complex conversational chains with tool calls can cause
provider API errors when turn sequences fall out of strict user-model alternation.

The fix is not a bigger context window. The fix is a loop with fresh context and disk-backed memory.

In `nami chat`, this is implemented as a three-stage engineering pipeline:

1. `/grill`: Inquire, challenge assumptions, and resolve trade-offs (`src/grill.rs`).
2. `/plan`: Inspect the codebase and decompose the task into atomic steps (`src/plan.rs`).
3. `/goal`: Run an autonomous execution loop with external verification backpressure (`src/goal.rs`).

```
┌───────────────────────────────┐
│ /grill "<fuzzy idea>"         │ ──▶ Interrogates decisions ──▶ Saves user:grill_<topic>.md
└───────────────────────────────┘
                │
                ▼
┌───────────────────────────────┐
│ /plan "<task or spec>"        │ ──▶ Explores codebase & breaks steps ──▶ Saves user:plan_<topic>.md
└───────────────────────────────┘
                │
                ▼
┌───────────────────────────────┐
│ /goal "<step>" --until <check>│ ──▶ Ralph Wiggum fresh-context loop ──▶ Verified done!
└───────────────────────────────┘
                │
                ▼
┌───────────────────────────────┐
│ /artifact promote <name> <tgt>│ ──▶ Elevate findings to durable wiki/ knowledge
└───────────────────────────────┘
```

---

## 1. `/grill`: The Architectural Inquisitor

The most expensive defect in software engineering is building the wrong thing brilliantly.

When given a high-level task like `"add user caching"`, the standard agent mistake is to guess the
storage layer, guess the invalidation strategy, and write 500 lines of code you never wanted.

`/grill` (`src/grill.rs`) flips the dynamic: I interview you before anyone writes code.

```rust
// src/grill.rs
pub fn build_grill_start_prompt(topic: &str) -> String {
    format!(
        r#"# Grilling Interview: {topic}

You are an expert Principal Software Architect conducting an intensive "Grilling Interview"...
## Rules of Engagement:
1. Inspect Codebase First: Use tools (`list_dir`, `read_file`, `search`) to inspect existing
   models and conventions. If a question can be answered from code, do NOT ask the user.
2. One Critical Decision at a Time: Focus on the most load-bearing decision first.
3. Always Recommend: Provide a concrete recommendation based on current codebase architecture.
4. Structured Format:
   ### Decision 1: [Topic/Branch]
   - Context: Why this decision is load-bearing.
   - Recommendation: [Your recommended choice with rationale].
   - Options: (a), (b), (c)
"#
    )
}
```

Two rules make `/grill` reliable:

1. **Codebase first:** I read `Cargo.toml` and existing modules before speaking. If `src/memory.rs`
   already uses SQLite, I don't ask you what database we use; I recommend using the existing SQLite
   database.
2. **Every question carries a recommendation:** You don't have to write an essay. You can simply
   type `"a"` or `"agree with recommended"`.

When the interview converges, typing `/grill done` triggers `build_grill_summary_prompt` and saves
a structured **`user:grill_<slug>.md`** artifact in the versioned artifact store, recording all agreed
technical locks, scope boundaries, and non-goals. Because it uses the `user:` scope, it remains
available across subsequent `/new` sessions.

---

## 2. `/plan`: The Implementation Planner

Once requirements are sharp, `/plan "<task>"` (`src/plan.rs`) steps in as a Senior Software Architect.

```rust
// src/plan.rs
pub fn build_plan_prompt(task: &str, grill_context: Option<&str>) -> String {
    // Incorporates user:grill_<slug>.md artifact if present in store
    // Instructs the model to inspect existing source files
    // Decomposes into atomic checklist steps
}
```

Instead of immediately generating code, `/plan`:

1. Checks for an existing `user:grill_<slug>.md` artifact and incorporates your agreed constraints.
2. Uses `read_file` and `list_files` to map existing architecture.
3. Decomposes the work into atomic, testable phases.
4. Formats each step with an explicit `/goal` command:

   ```markdown
   - [ ] **Step 1: In-Memory Cache Store**
     - Details: Implement thread-safe LRU cache in `src/cache.rs`.
     - Files: `src/cache.rs`, `src/lib.rs`
     - Command: `/goal "implement lru cache in src/cache.rs" --until "cargo test cache"`
   ```

5. Automatically saves the output to a **`user:plan_<slug>.md`** artifact (or custom `--out <name>`).

---

## 3. `/goal`: The Ralph Wiggum Autonomous Loop

The core execution engine lives in `src/goal.rs`. It implements the **Ralph Wiggum technique**
pioneered by Geoffrey Huntley:

> *"Ralph is a bash loop: `while :; do cat PROMPT.md | agent; done`"*

### The Fresh-Context Principle

Standard agent workflows keep appending turns to a single session. After 10 turns, the context is
stale and token-heavy.

In my Ralph loop, **every single iteration creates a brand new session**:

```rust
// src/goal.rs
for iteration in 1..=spec.max_iterations {
    // 1. Always create a brand new session for each iteration to guarantee fresh context!
    client.new_session().await?;

    // 2. Build prompt with fresh context and failure feedback from previous iteration
    let prompt = build_ralph_prompt(
        &spec,
        iteration,
        spec.max_iterations,
        previous_feedback.as_deref(),
    );

    // 3. Stream agent execution
    let response = client.run_stream(&prompt).await?;
    let (stats, answer) = crate::cli::render_stream_response(response, true).await;
    ...
}
```

Because every iteration calls `client.new_session().await`, the context window is completely clean.
This guarantees:

- **Zero context degradation:** The model starts with 100% attention capacity on every iteration.
- **Zero turn-order bugs:** Prevents provider-level errors (such as Gemini's `400: Requests ending with a model turn are not supported`) because every loop begins with a clean user prompt.
- **State lives on disk:** My memory is not the chat history; it is the filesystem, git status, and test output.

---

## 4. Dual-Verification Backpressure

An autonomous loop without backpressure is a hallucination machine. I cannot simply ask myself if I am
done; I need objective verification.

`src/goal.rs` provides two verification paths:

```rust
// src/goal.rs
pub enum UntilMode {
    /// Deterministic shell command: exit code 0 means success.
    Command(String),
    /// Natural language acceptance criteria or expected result text.
    NaturalLanguage(String),
    /// No --until specified; relies on agent completion promise `<promise>DONE</promise>`.
    None,
}
```

### Path A: Deterministic Shell Verification

When you provide `--until "cargo test auth"` or `--until "npm test"`:

- The runner executes the command in an OS subprocess (`cmd.exe /C` on Windows, `sh -c` on Unix) with a timeout (`run_command_check`).
- If the exit code is `0`, the goal succeeds immediately.
- If non-zero, the failure tail (stdout/stderr) is captured and injected into the prompt of iteration $i+1$ as targeted feedback.

### Path B: Natural Language Acceptance Criteria

If you don't know the exact shell command and write:

```text
/goal "update README.md" --until "contains installation instructions and license"
```

The loop runs an **independent Evaluator turn** (`build_evaluator_prompt`):

1. A fresh session is spawned with an auditor persona.
2. The auditor inspects workspace files with filesystem tools.
3. It responds strictly with `<verified>YES</verified>` or `<verified>NO</verified>` plus a bulleted list of missing items.
4. If `<verified>NO</verified>`, the missing items are fed directly into the next iteration for correction.

---

## 5. Automated Skill Synthesis (`--skill <name>`)

Solving a hard engineering problem is good; remembering how you solved it so you never have to solve it from scratch again is better.

When you append `--skill <name>` to `/goal` (`src/skill_synthesis.rs`):

```text
/goal "fix lifetime errors in async SSE stream iterator" --until "cargo test sse" --skill fix-sse-lifetimes
```

When the verification check succeeds with exit code 0:
1. **Trace Analysis:** Nami compiles the execution log: the initial error, the files touched (`edit_file`, `write_file`), the tools called, and the final verification output.
2. **Skill Structuring:** A dedicated synthesis prompt (`src/skill_synthesis.rs`) formats the lesson into a canonical `SKILL.md` with structured YAML frontmatter:
   ```markdown
   ---
   name: fix-sse-lifetimes
   description: Procedure for resolving lifetime and pin projection errors in async SSE stream iterators.
   tags: [rust, async, sse, lifetimes]
   ---

   # Fix SSE Lifetimes

   ## Overview
   Resolves compiler lifetime constraints when yielding items from pinned async iterators.

   ## Workflow Checklist
   1. Pin the underlying stream using `tokio_util::sync::CancellationToken` or `pin!`.
   2. Ensure the returned future has a `'static` bound if spawned in Tokio tasks.
   3. Verify with `cargo test <module>`.
   ```
3. **Automatic Ingestion:** The file is saved directly to `.skills/fix-sse-lifetimes/SKILL.md`.
4. **Immediate Reuse:** On future turns (and after subsequent boots), Nami's skill loader automatically matches user queries against the tags and description, auto-injecting the checklist whenever related tasks arise.

---

## 6. Autonomous Multi-Agent Swarms (`/swarm`)

While `/goal` drives a single agent against a deterministic test check, complex engineering tasks often require **collaborative peer review** — separating the role of writer, reviewer, and tester.

The `/swarm` engine (`src/swarm.rs`) implements sequential multi-agent pipelines with review iteration gates:

```text
/swarm "implement rate-limiting middleware in src/server.rs" --pipeline coder,reviewer,tester --max-rounds 3
```

```text
 ┌────────────────┐         deliverable          ┌────────────────┐
 │     coder      │ ───────────────────────────► │    reviewer    │
 └────────────────┘                              └────────────────┘
        ▲                                                │
        │           <revision>feedback</revision>        │
        └────────────────────────────────────────────────┤
                                                         │ <approved>
                                                         ▼
                                                ┌────────────────┐
                                                │     tester     │
                                                └────────────────┘
                                                         │
                                                         ▼
                                                  Verified Pass!
```

### Key Architectural Invariants of `/swarm`:
1. **Roster Flexibility & Validation:** The pipeline can specify any enabled sub-agent configured in `nami.json` or created dynamically via `/agent add`:
   - Code engineering: `--pipeline coder,reviewer,tester`
   - Security auditing: `--pipeline coder,security_auditor,tester`
   - Research synthesis: `--pipeline researcher,reviewer`
   - Multimodal creation: `--pipeline researcher,media`
   Before any prompt is sent, `validate_swarm_spec()` verifies that every specialist in the pipeline is registered and enabled, preventing runtime failures mid-pipeline.
2. **Specialist Instruction Injection:** `build_swarm_stage_prompt()` looks up each agent in config and injects its precise system instruction and capability description into the turn context, alongside reviewer protocols (`<revision>` / `<reject>` / `<approved>`).
3. **Review Feedback Gates:**
   - If the reviewer finds flaws, it emits `<revision>specific issues</revision>` or `<reject>critical defects</reject>`.
   - The engine automatically routes the critique back to the starting producer (e.g. `coder`) in a clean turn.
   - The cycle continues until the reviewer emits `<approved>` or `--max-rounds` is reached.
4. **Context Isolation:** Each stage runs in an isolated session, receiving only the upstream deliverable and critique. This preserves 100% of the attention window for the active role.

---

## 7. Ctrl-C Safety

Long-running autonomous loops must be cancelable at any moment.

Both `run_ralph_loop`, `run_swarm`, and `run_plan` wrap execution in `tokio::select!`:

```rust
// src/goal.rs
tokio::select! {
    res = run_ralph_loop_inner(client, spec) => res,
    _ = tokio::signal::ctrl_c() => {
        println!("\n\n[ralph] Interrupted (Ctrl-C). Stopping loop. Workspace changes preserved.\n");
        let _ = client.new_session().await;
        Ok(())
    }
}
```

Pressing `Ctrl-C` halts execution instantly, preserves all modified files in your workspace, and
restores a fresh session so you return cleanly to the `>` prompt in chat.

---

## 8. Real Turn in Chat

```text
> /grill "add api rate limiting"
  [grill] Inspecting workspace...
  Decision 1: Storage for rate limiter keys (Recommended: in-memory TokenBucket)
  > a
  [grill] All decisions resolved.
> /grill done
  📄 [grill] Decisions saved to artifact: user:grill_add_api_rate_limiting.md

> /plan "implement rate limiting based on user:grill_add_api_rate_limiting.md"
  [plan] Generating Implementation Plan...
  📄 [plan] Implementation plan saved to artifact: user:plan_implement_rate_limiting_based_on_user_grill_add_api_rate_limiting_md.md

> /goal "implement rate limit middleware in src/server.rs" --until "cargo test rate_limit"
  [ralph] Iteration 1/10 (Fresh Context)
  thinking: Adding rate limiter tests inside src/server.rs #[cfg(test)] module...
  tool: edit_file: src/server.rs
  [check 1/10] cargo test rate_limit -> exit 101 (failed)

  [ralph] Iteration 2/10 (Fresh Context with failure feedback)
  thinking: Fixing token replenishment timing...
  tool: edit_file: src/server.rs
  [check 2/10] cargo test rate_limit -> exit 0 (passed!)
  🎉 [ralph] Goal completed successfully in 2 iteration(s)!
```

Separation of concerns across the automation loop makes autonomous engineering predictable:

- `/grill` ensures we build the right thing.
- `/plan` ensures we build it in the right order.
- `/goal` ensures we don't stop until it actually works (and captures procedural lessons via `--skill`).
- `/swarm` ensures peer specialists audit and test changes through review feedback gates before delivery.
- `/artifact promote` ensures what we learned is remembered permanently in `wiki/`.

---

## 9. Serve Mode Background Runs & Cron Scheduling

Beyond interactive REPL loops, running me in `serve` mode supports asynchronous task execution and recurring schedules powered by `adk-server`'s background feature:

- **Durable Background Runs (`/api/runs`):** Requests submitted to `/api/runs` execute asynchronously in background tasks managed by `BackgroundState` and `Runner`. Clients can inspect task status or stream results without keeping a long-lived synchronous connection open.
- **Cron Job Scheduler (`/api/cron`):** `CronState` and `start_cron_scheduler` enable periodic agent turns scheduled via standard cron expressions mounted under `/api/cron`.

This provides me with production-grade task orchestration and automated recurring execution directly inside the single Axum process.
