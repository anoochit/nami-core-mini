# Explanation: Context Compaction

A conversation that runs for hours accumulates events faster than any context window tolerates.
Nami compacts history by *summarising on a turn interval*, not by token budget — a constraint of the
server-mode configuration surface, and a deliberate simplification.

---

## Configuration

```json
"compaction": {
  "enabled": true,
  "compaction_interval": 4,
  "overlap_size": 2,
  "context_window": 1048576
}
```

| Key | Default | Role |
| --- | ------- | ---- |
| `enabled` | `true` | `false` → no compaction config is attached at all |
| `compaction_interval` | `4` | Completed invocations between compaction passes |
| `overlap_size` | `0` (`2` in the stock file) | Events carried into the new window for continuity |
| `context_window` | `1048576` | Documentation reference only — **never passed to the runner** |

## Where it is wired

Compaction is attached in `server::build_server_config()` — `ServerConfig::with_compaction(...)` —
so it applies to the request path used by `/api/run*`, and therefore to `nami chat` and `nami ask`,
which run that server in-process. At boot:

```text
INFO Enabled Context Compaction (post-run, every 4 turns)
```

The separate `Runner` built for the surface engine, background runs, and cron does **not** receive
this configuration.

## When it fires

The trigger lives in the runner, **after all events of an invocation have been processed**:

```text
invocation_count (user-authored, non-steering events)
    └─ every compaction_interval-th invocation → compact
```

With the stock interval of 4, compaction runs after the 4th, 8th, 12th, … completed turn. It never
interrupts a streaming response.

## What "compaction" means here

1. **Window selection** — all events except the last `overlap_size` user messages.
   `overlap_size: 0` compacts everything up to the cut.
2. **Balanced cut** — the boundary is adjusted so a function response never separates from its
   function call, and held tool calls stay visible for approval.
3. **Summarisation** — `NamiEventsSummarizer` builds a prompt:

   ```text
   Summarise the following conversation history into a concise summary that preserves key facts,
   decisions, and context. Be brief but complete.

   [user]: ...
   [model]: ...
   ```

   and streams it through the same model (and temperature) as the root agent.
4. **Replacement** — the result is emitted as an event with `author = "system"` and
   `actions.compaction.compacted_content` prefixed `[Context Summary]`, recording the start and end
   timestamps of what was replaced.

## Design notes

**Why intervals, not tokens.** Token-budget compaction ("compact at 70% of context") requires
constructing the `Runner` directly; the server-mode builder in the pinned ADK version exposes only
interval configuration. The module records this constraint rather than hiding it.

**A second, invisible compaction.** The runner also performs intra-run history compaction before
each model call, on by default at 80% of the context window. The interval compaction described here
is the *visible*, cross-turn layer; the two compose.

**Why a summariser model call is affordable.** One summarisation per `compaction_interval` turns is
far cheaper than the growing prompt it replaces — with the stock interval, the conversation cost
stays roughly linear instead of quadratic.

**What is lost.** Verbatim earlier turns are gone after compaction; only the summary and the
overlap survive. Raise `overlap_size` when recent tool output must remain exact (for example during
long `/goal` runs); raise `compaction_interval` when the summariser's compression is too lossy for
your workload.

## Tuning guide

| Symptom | Adjustment |
| ------- | ---------- |
| Summary loses decisions you still need | Raise `overlap_size` (more carried context) or lower `compaction_interval` (compact sooner, smaller windows) |
| Summariser calls dominate token spend | Raise `compaction_interval` |
| Context pressure between compactions | Lower `compaction_interval`; check that the model's `context_window` assumption in config matches reality |
| Compaction never happens | Confirm `compaction.enabled` is `true` and that turns run through `/api/run*` |

## Related reading

- [configuration.md](../reference/configuration.md#compaction) — the schema and defaults.
- [architecture.md](architecture.md) — the request flow this sits in.
- `book/14_context_compaction.md` — the long-form chapter.
