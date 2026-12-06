# Reference: CLI

Nami ships a single binary, `nami`. Every surface — one-shot query, interactive REPL, HTTP server —
is a subcommand of that binary.

```text
nami [COMMAND] [OPTIONS]
```

---

## Commands

| Command | Description |
| ------- | ----------- |
| `chat` | Starts the HTTP server in the background, connects a client, and runs the interactive REPL. This is the default when no subcommand is given. |
| `serve` | Starts the HTTP API and Web UI only; blocks until interrupted. No REPL. |
| `ask "<text>"` | Starts the background server, sends one prompt, prints the streamed answer, and exits. |
| `help` | Prints the usage summary. Alias: `-h`, `--help`. |
| `version` | Prints `nami <version>`, where `<version>` is the `version` field of `nami.json`. Alias: `-V`, `--version`. |

## Options

| Option | Applies to | Description |
| ------ | ---------- | ----------- |
| `--port <n>` / `--port=<n>` | all | Overrides the HTTP listen port. |
| `--url <base>` / `--url=<base>` | `chat`, `ask` | Attaches to an already-running server instead of starting one, e.g. `--url http://127.0.0.1:8080`. |
| `-h`, `--help` | all | Prints usage and exits. |
| `-V`, `--version` | all | Prints the version and exits. |

Options may appear before or after the subcommand. Unknown arguments fail with exit code `1` and an
`Error: ...` message on stderr.

## Port and host resolution

The effective listen address is resolved in this order:

1. `--port` flag
2. `PORT` environment variable
3. `server.port` in `nami.json` (default `8080`)

The host comes only from `server.host` in `nami.json` (default `127.0.0.1`). When `chat` or `ask`
starts its own server, it binds, then polls `GET /api/health` for up to 5 seconds before connecting;
a port clash produces `Port may already be in use. Try passing --port <port> or --url <base_url>.`

## Behavior by command

### `nami ask "text"`

1. Loads `.env` and `nami.json`.
2. Builds the `WorkspaceGuard`, `NamiMemory`, artifact service, agent, and MCP manager.
3. Binds a background server (unless `--url` is given).
4. Sends one run through `POST /api/run_sse` and prints the streamed response with all display
   sections disabled — output is the answer text only.
5. Shuts the server and MCP subprocesses down and exits.

```bash
cargo run -- ask "Explain how Nami Mini works"
nami ask --url http://127.0.0.1:8080 "What changed since yesterday?"
```

### `nami chat`

Same boot sequence as `ask`, but hands the connection to the REPL (`src/cli.rs`) and keeps running
until `exit`/`quit` or EOF. On exit it gracefully shuts down the background server and any stdio MCP
subprocesses.

```bash
cargo run -- chat --port 9000
nami chat --url http://127.0.0.1:8080
```

REPL commands are documented in [repl.md](repl.md).

### `nami serve`

1. Loads configuration and builds the full application (`server::build_app`).
2. Binds `server.host:port` and serves until interrupted.

```bash
cargo run -- serve --port 8080
```

Exposed on the server:

| Surface | Path |
| ------- | ---- |
| Web UI | `/ui/` |
| Health | `/api/health` |
| REST + SSE API | `/api/...` |
| Background runs | `/api/runs` |
| Cron jobs | `/api/cron` |
| API description | `/api/surface/openapi.json` |

See [http-api.md](http-api.md) for the endpoint list.

## Examples

```bash
# Default REPL on the default port
cargo run -- chat

# One-shot question with a custom port
cargo run -- ask --port 9000 "Summarize the wiki"

# Serve only, then attach a REPL from another terminal
cargo run -- serve --port 8080
cargo run -- chat --url http://127.0.0.1:8080
```

## Exit codes

| Code | Meaning |
| ---- | ------- |
| `0` | Success (including `help` and `version`). |
| `1` | Argument parsing failure, missing `nami.json`, or a boot error (bind failure, invalid config). |

## Environment variables

| Variable | Effect |
| -------- | ------ |
| `GOOGLE_API_KEY` | Credential for the default `google` provider. Required for the stock configuration. |
| `SERPER_API_KEY` | Credential for the `google_search` tool. |
| `PORT` | Fallback port when `--port` is absent. |
| `RUST_LOG` | `tracing` filter, e.g. `info`, `debug`. |
| `OPENAI_API_KEY`, `ANTHROPIC_API_KEY`, `OPENROUTER_API_KEY` | Credentials for alternative providers selected by `provider` in `nami.json`. |
