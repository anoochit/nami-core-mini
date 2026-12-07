# Use Case: Autonomous Software Engineering & TDD

Software engineering requires more than generating code; it requires understanding requirements, formulating a testable plan, making minimal and targeted diffs, auditing security and style invariants, and verifying results against a test suite.

Nami Mini provides a complete, developer-in-the-loop autonomous workflow combining:
1. **Requirements interview (`/grill`)**
2. **Implementation planning (`/plan`)**
3. **Autonomous Ralph Wiggum loops (`/goal`)** with deterministic test execution
4. **Automated skill synthesis (`--skill`)** to capture lessons learned
5. **Multi-agent peer review pipelines (`/swarm`)**

---

## Scenario: Fixing a Concurrency Bug in a SQLite Service

Imagine an async Rust service where concurrent writers hit `database is locked` errors during high throughput. You want Nami to diagnose the issue, write a test reproducing it, implement a pooled retry strategy, pass all unit tests, and save the solution pattern as a reusable skill.

---

## Step 1: Clarify Requirements with `/grill`

Before jumping into code edits, use `/grill` to probe architectural constraints, trade-offs, and edge cases.

In `nami chat`:

```text
> /grill "resolve SQLite concurrency and database is locked errors"
```

Nami will interview you with targeted questions:
- What SQLite journal mode is currently in use (DELETE, TRUNCATE, WAL)?
- Is connection pooling configured via `r2d2` or `sqlx`?
- What is the acceptable busy timeout before failing requests?
- Should writes be serialized through a single writer channel or handled via retry loops with exponential backoff?

Respond directly in the chat. Once satisfied with the scope, compile the collected decisions:

```text
> /grill done
```

Nami writes the compiled requirements document directly to the artifact storage as `user:grill_sqlite_concurrency.md`.

---

## Step 2: Generate an Actionable Plan with `/plan`

Transform the interview findings into a task decomposition plan:

```text
> /plan "implement SQLite WAL mode and busy timeout retry loop in src/memory.rs"
```

Nami generates a structured execution plan stored in `user:plan_sqlite_wal_mode.md`, detailing:
- Prerequisites and affected files.
- Step-by-step diff strategy.
- Unit and integration tests to verify concurrency under load.
- Rollback criteria if tests fail.

---

## Step 3: Run the Autonomous TDD Loop with `/goal`

Now instruct Nami to autonomously implement the solution and run the test suite until it passes.

```text
> /goal "enable WAL mode, set busy_timeout=5000ms, and add concurrent write tests in src/memory.rs" --until "cargo test memory" --max-iters 6 --skill fix-sqlite-locking
```

### What Happens Behind the Scenes:
1. **Iteration 1**: Nami inspects `src/memory.rs`, locates connection setup, and adds `PRAGMA journal_mode = WAL;` and `PRAGMA busy_timeout = 5000;`.
2. **Deterministic Check**: Nami executes `cargo test memory` in a subprocess.
3. **Failure Analysis**: If a test fails (e.g. a syntax error or a broken assertion), the shell exit code is non-zero. The verbatim `stderr` is fed back into the next turn.
4. **Iteration 2**: Nami reads the compiler error, corrects the parameter type or async lock guard, and runs `cargo test memory` again.
5. **Exit Condition**: `cargo test memory` returns exit code `0`. The loop terminates immediately.
6. **Skill Synthesis**: Because `--skill fix-sqlite-locking` was specified, Nami analyzes the successful edits and creates `.skills/fix-sqlite-locking/SKILL.md` containing procedural knowledge for future sessions.

---

## Step 4: Audit Changes with a Multi-Agent Swarm (`/swarm`)

For critical changes, run a peer-reviewed pipeline where independent agents audit the deliverable:

```text
> /swarm "review src/memory.rs diff for connection leaks, unwrap() calls, and clippy warnings" --pipeline coder,reviewer,tester --max-rounds 3
```

### Pipeline Flow:
```text
  ┌──────────────┐       deliverable        ┌────────────────┐
  │    coder     │ ───────────────────────► │    reviewer    │
  └──────────────┘                          └────────────────┘
         ▲                                           │
         │          <revision>...</revision>         │
         └───────────────────────────────────────────┤
                                                     │ <approved>
                                                     ▼
                                            ┌────────────────┐
                                            │     tester     │
                                            └────────────────┘
                                                     │ cargo test
                                                     ▼
                                                  Success
```

1. **`coder`**: Prepares the change set and explains the concurrency guarantees.
2. **`reviewer`**: Audits the code against safety rules (e.g., zero `unsafe`, proper `Result<T>` handling, no naked `unwrap()`).
   - If flaws are found, the reviewer emits `<revision>Found unchecked lock acquisition in acquire_connection</revision>`.
   - The swarm automatically loops back to `coder` to fix the issue.
   - When clean, the reviewer emits `<approved>`.
3. **`tester`**: Runs `cargo clippy` and `cargo test` across the entire workspace to ensure zero regressions.

---

## Useful Custom Shortcuts

Nami provides pre-configured REPL shortcuts in `nami.json`:

```text
> /check                  # Runs cargo check, clippy, and test across the workspace
> /review                 # Inspects modified files for bugs and security vulnerabilities
> /fix <error message>    # Focuses directly on diagnosing a compiler or test failure
> /refactor <module>      # Proposes idiomatic Rust improvements
```

---

## Key Best Practices

- **Always use deterministic `--until` checks**: Use commands with exact exit codes (e.g. `--until "cargo test <name>"` or `--until "cargo clippy -- -D warnings"`). Avoid vague natural language criteria when an automated test exists.
- **Set realistic `--max-iters`**: 5 to 8 iterations is typically optimal. If an agent cannot solve a bug in 8 iterations, reconsider the scope or provide clearer instructions.
- **Inspect synthesized skills**: Review generated files in `.skills/<name>/SKILL.md`. These files are automatically indexed on subsequent boots and injected into relevant turns.
