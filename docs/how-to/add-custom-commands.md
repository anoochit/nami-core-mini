# How-to: Add a Custom Command

Declare a `/your-command` shortcut in `nami.json` that expands into a model prompt.

## 1. Open `nami.json`

Find the `commands` object:

```json
"commands": {
  "review": "Inspect the workspace files, run code quality checks, and review for bugs.",
  "wiki": "Search and retrieve relevant information from the wiki/ directory to answer the query: {args}"
}
```

## 2. Write the template

Each key becomes a command: `review` → `/review`.

**With arguments.** Put `{args}` where the typed text should land. Every occurrence is replaced:

```json
"fix": "Diagnose and fix the following bug, failing test, or compiler error: {args}"
```

```text
/fix the test_output_formatting failure in cli.rs
```

**Without arguments.** The typed text is appended as context on a separate paragraph:

```json
"check": "Run cargo check, cargo clippy, and cargo test across the workspace and report any errors."
```

```text
/check please focus on src/tools first
→ "Run cargo check, ...\n\nContext: please focus on src/tools first"
```

Sent verbatim when no text follows the command.

## 3. Restart the REPL

Configuration is read once at boot. Exit `nami chat` and start it again; `/help` now lists the new
shortcut under `Custom Shortcuts (nami.json)`.

## 4. Verify

```text
> /fix introduce a typo and see what happens
```

The REPL echoes the expansion before the prompt is sent:

```text
⚡ Shortcut /fix -> Diagnose and fix the following bug, failing test, or compiler err…
```

## Rules and gotchas

| Rule | Detail |
| ---- | ------ |
| Built-ins win | A shortcut named `new`, `help`, `stats`, `grill`, … is unreachable — those names are reserved. |
| Input must start with `/` | `/fix anything` triggers the shortcut; `fix anything` is an ordinary prompt. |
| Unknown `/...` is rejected | A slash command with no builtin and no shortcut is answered with `Unknown command:` and never reaches the model. |
| One line only | The REPL reads a single line per message; a shortcut receives one line of arguments. |
| Skills still apply | The expanded prompt goes through the normal path, so the skill matcher and tools run afterwards. |

## Ideas

| Shortcut | Template |
| -------- | -------- |
| `/post` | `Create an engaging social network post adapted for LinkedIn, X, or Facebook based on: {args}` |
| `/sh` | `Execute the following shell command directly in the workspace using devtools tools and display the verbatim stdout/stderr output: {args}` |
| `/explain` | `Explain the architecture, design, and implementation details of the specified module or feature: {args}` |

## Related reading

- [repl.md](../reference/repl.md#custom-shortcuts) — exact expansion semantics.
- [configuration.md](../reference/configuration.md#commands) — the `commands` key.
