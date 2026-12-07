# Tutorial: Getting Started with Nami Mini

This tutorial takes you from a fresh clone to a working conversation with Nami Mini, then to a
running HTTP server with the Web UI. It assumes no prior knowledge of the codebase.

**Time:** about 20 minutes (the first build compiles the vendored `adk-rust` workspace and is the
slow step).

---

## What you will build

- A local Nami installation that answers a single question from the terminal.
- An interactive REPL session with slash commands.
- An HTTP server exposing the Web UI on `http://127.0.0.1:8080/ui/`.

---

## 1. Prerequisites

| Requirement | Why |
| ----------- | --- |
| Rust 1.95+ (edition 2024) | The crate is built on edition 2024. |
| A Google Gemini API key | Nami's default provider is `google` (`nami.json` → `"provider": "google"`). |
| FFmpeg on `PATH` | Only required later for `assemble_audio_video` in the media pipeline. |

Optional, for full tool coverage:

| Requirement | Why |
| ----------- | --- |
| A [Serper.dev](https://serper.dev) API key | Enables the `google_search` tool. Without it, web search returns an error and Nami falls back to `web_fetch` and the local wiki. |
| Node.js (`npx`) | Only if you keep the example stdio MCP server in `nami.json`. |

## 2. Clone and build

```bash
git clone https://github.com/anoochit/nami-core-mini.git
cd nami-core-mini
cargo build
```

The first build is long: `Cargo.toml` points at the vendored `adk-rust/` crates by path. Subsequent
builds are incremental.

## 3. Configure your API key

Copy the environment template and fill in your key:

```bash
cp .env.example .env
```

```dotenv
# .env
GOOGLE_API_KEY=your_gemini_api_key_here
RUST_LOG='info'
PORT=8080
```

Nami loads `.env` at startup through `dotenvy`. Never commit `.env` — it is git-ignored.

## 4. Look at the configuration

All runtime identity and capabilities live in `nami.json` at the project root. The defaults in this
repository already give you:

- A root agent named `nami` with a plain-text response policy.
- 13 enabled specialists (five core specialists `researcher`, `coder`, `reviewer`, `tester`,
  `media`, plus the eight-role book-production team) reachable through `transfer_to_agent`.
- A workspace sandbox rooted at `./` and `../shared_docs`.
- The local wiki knowledge base indexed from `wiki/` into `nami.db`.

You do not need to edit it for this tutorial. The full key-by-key reference is
[configuration.md](../reference/configuration.md).

## 5. Ask one question

```bash
cargo run -- ask "What is in the wiki knowledge base?"
```

`ask` starts a background server, sends one prompt, prints the streamed answer, and exits. Tool
sections are hidden in this mode so the output is the answer alone.

## 6. Start the interactive REPL

```bash
cargo run -- chat
```

`chat` is the default command, so `cargo run --` alone does the same thing. Inside the REPL:

```text
> Summarize what this project does
```

Try the built-in commands:

| Command | What it does |
| ------- | ------------ |
| `/help` | Lists every command, including your custom shortcuts. |
| `/session` | Shows the server URL, app name, and session ID. |
| `/new` | Starts a fresh conversation. |
| `/stats` | Shows token usage for the current session. |
| `/skills` | Lists the skills auto-loaded from `.skills/`. |
| `/grill` | Requirements interview compiled into a `user:grill_<topic>.md` artifact. |
| `/plan` | Task decomposition compiled into a `user:plan_<topic>.md` artifact. |
| `/goal` | Autonomous execution loop with external verification (optional `--skill` synthesis). |
| `/swarm` | Autonomous multi-agent pipeline with peer review feedback iteration gates. |
| `/agent` | Dynamic specialist agent management (`list`, `add`, `reload`). |
| `/artifact` | List, view, export, or promote versioned deliverables. |
| `exit` | Leaves the REPL and shuts the background server down. |

The REPL streams `🤔 thinking`, `🛠️ tool`, and `💬 answer` sections as they arrive. Visibility is
controlled by the `cli` block in `nami.json` (`show_thinking`, `show_tool_call`, `show_tool_result`,
`show_answer`).

## 7. Run the HTTP server

In a second terminal:

```bash
cargo run -- serve --port 8080
```

Then open:

- `http://127.0.0.1:8080/ui/` — the Web UI.
- `http://127.0.0.1:8080/api/health` — health check.
- `http://127.0.0.1:8080/api/surface/openapi.json` — machine-readable API description.

`chat` and `ask` can attach to this server instead of starting their own:

```bash
cargo run -- chat --url http://127.0.0.1:8080
```

## 8. Make one thing your own

Edit `nami.json` and add a shortcut under `commands`:

```json
"commands": {
  "review": "Inspect the workspace files, run code quality checks, and review for bugs or potential vulnerabilities.",
  "hello": "Greet the user in one short sentence: {args}"
}
```

Restart `chat` and run `/hello world`. The `{args}` placeholder is replaced with everything after the
command name; commands without `{args}` are sent as-is.

---

## What you have learned

- How Nami boots: `.env` → `nami.json` → `WorkspaceGuard` → `NamiMemory` → agent → server.
- The three CLI surfaces: `ask` (one shot), `chat` (REPL), `serve` (HTTP only).
- Where configuration lives and how to extend it.

## Where to go next

- [Add a custom command](../how-to/add-custom-commands.md)
- [Add a specialist sub-agent](../how-to/add-sub-agents.md)
- [Connect an MCP server](../how-to/connect-mcp-servers.md)
- [CLI reference](../reference/cli.md)
