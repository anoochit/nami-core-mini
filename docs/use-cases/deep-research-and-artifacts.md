# Use Case: Deep Technical Research & Artifact Isolation

When researching complex technical topics, competitive landscapes, or unfamiliar libraries, standard AI chat interfaces tend to dump pages of search summaries, code snippets, and citations directly into the conversation.

This causes **context window pollution**:
- Conversation token usage skyrockets.
- Latency increases on every subsequent turn.
- The model loses focus on the original task.
- Important research findings get buried or lost when context compaction triggers.

Nami Mini solves this with **Artifact-First Research Delegation**: the `researcher` specialist gathers sources, analyzes findings, and writes the complete structured report to **Artifact Storage** via `save_artifact`, returning only a concise plain text executive summary and the artifact identifier.

---

## Scenario: Investigating Async Runtime Options for Embedded Linux

You need to evaluate whether to use `tokio`, `smol`, or `embassy` for an async Rust service targeting memory-constrained IoT devices (64 MB RAM).

You need:
1. Memory footprint benchmarks and binary size comparisons.
2. Ecosystem maturity and driver support for serial/SPI.
3. A formal evaluation matrix with citations.
4. A clean conversational context so you can immediately proceed with coding without thousands of tokens of research text bloating your session.

---

## Step 1: Prompt the Research Specialist

In `nami chat`:

```text
> Please research lightweight async Rust runtimes (tokio vs smol vs embassy) for 64MB embedded Linux systems. Evaluate binary overhead, memory usage, and driver maturity. Save the full report as an artifact.
```

The root agent inspects the request and transfers execution to the `researcher` specialist.

### What the `researcher` Agent Does:
1. **Local Knowledge Check**: First calls `search_wiki` to see if your team has already documented embedded runtime standards.
2. **Deep Web Research**: Calls `google_search` (via Serper.dev) and `web_fetch` to retrieve:
   - Recent benchmarks and crates.io download numbers.
   - Embedded Linux discussion threads and GitHub repositories.
3. **Structured Report Compilation**:
   Synthesizes the findings into a comprehensive Markdown document with tables, benchmark graphs, and citations.
4. **Artifact Storage**:
   Invokes `save_artifact` with the document content, saving it under `user:research_embedded_async_runtimes.md`.
5. **Plain Text Summary**:
   Returns a concise 3-paragraph plain text summary to the REPL:
   ```text
   Research completed. For 64 MB embedded Linux environments:
   - Smol offers the best balance: minimal binary footprint (~300 KB stripped) with full standard library async compatibility.
   - Tokio provides the broadest ecosystem support, but introduces higher baseline memory consumption and binary overhead.
   - Embassy is unmatched for bare-metal no_std microcontrollers, but lacks POSIX file and networking bindings required for full Linux user space.

   Full comparative matrix, memory profiles, and citations saved to artifact:
   user:research_embedded_async_runtimes.md
   ```

---

## Step 2: Inspecting and Managing the Deliverable (`/artifact`)

Use the `/artifact` command suite to manage the research report:

### List available artifacts:
```text
> /artifact list
```

```text
Available artifacts:
- user:research_embedded_async_runtimes.md (v1, 14.2 KB)
- user:grill_sqlite_concurrency.md (v2, 6.1 KB)
- session:test_results.log (v1, 3.4 KB)
```

### View the full research report:
```text
> /artifact view user:research_embedded_async_runtimes.md
```

Nami prints the verbatim Markdown document in your terminal pager, including all comparison tables, benchmark links, and citations.

### Versioning and updates:
If you ask the agent to add more details (e.g., "Add power consumption benchmarks for ARM Cortex-A7"), the `researcher` agent updates the document using `save_artifact`.

Check previous revisions:
```text
> /artifact versions user:research_embedded_async_runtimes.md
```

You can view any previous version with:
```text
> /artifact view user:research_embedded_async_runtimes.md --version 1
```

---

## Step 3: Promoting Findings to Permanent Knowledge

Once the team agrees on the evaluation, promote the artifact directly into the project's permanent knowledge base:

```text
> /artifact promote user:research_embedded_async_runtimes.md wiki/architecture/async_runtime_evaluation.md
```

The artifact is now part of the version-controlled `wiki/` directory, indexed into SQLite, and accessible to any agent in the future via `search_wiki`.

---

## Running Research from the CLI (`nami ask`)

For one-off research tasks where you don't need an interactive REPL, use `nami ask`:

```bash
cargo run -- ask "Research modern alternatives to OpenTelemetry collector in Rust and save as an artifact"
```

Nami executes the query, saves the deliverable to the SQLite database `nami.db`, and exits cleanly with code 0.

---

## Key Best Practices

- **Artifacts keep sessions fast**: By storing large deliverables in SQLite instead of chat history, you can conduct 50+ research turns without hitting context compaction or model rate limits.
- **Promote what matters**: Temporary test logs and exploratory research can stay in artifact storage; promote core decisions and technical standards to `wiki/`.
- **Clean up when done**: Free up storage periodically with `/artifact clean` to prune stale session-scoped artifacts.
