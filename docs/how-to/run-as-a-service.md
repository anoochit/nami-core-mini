# How-to: Run Nami as a Service

`nami serve` exposes the HTTP API, Web UI, background runs, and cron scheduler — and nothing else.
Clients attach to it with `--url`.

## Start the server

```bash
cargo run -- serve --port 8080
```

```text
🚀 Starting Nami Axum HTTP server on http://127.0.0.1:8080
✅ Nami API & Web UI ready at http://127.0.0.1:8080/ui/
🔄 Durable background runs (/api/runs) & Cron (/api/cron) enabled
```

Address resolution: `--port` → `PORT` env → `server.port` in `nami.json` (default `8080`); the host
comes from `server.host` (default `127.0.0.1`).

Health check:

```bash
curl http://127.0.0.1:8080/api/health
```

## Attach clients

In another terminal:

```bash
cargo run -- chat --url http://127.0.0.1:8080
cargo run -- ask --url http://127.0.0.1:8080 "What is in the wiki?"
```

The client trims the trailing slash, verifies `GET /api/health`, and creates a session — no
credentials are sent; identity comes from `cli.user_id` in `nami.json`.

## What is exposed

| Surface | Path |
| ------- | ---- |
| Web UI | `/ui/` (root `/` redirects there) |
| Health / version | `/api/health`, `/api/version` |
| Sessions, runs, artifacts | `/api/sessions/...`, `/api/run`, `/api/run_sse` |
| Background runs | `/api/runs` |
| Cron jobs | `/api/cron` |
| Surface API + OpenAPI | `/api/surface/...`, `/api/surface/openapi.json` |
| Shutdown | `POST /api/shutdown` |

Full endpoint list in [http-api.md](../reference/http-api.md).

## Background runs

Durable runs survive the request that started them. Submit work and poll:

```bash
# Submit — target is the registered agent name ("nami"), input is the prompt
curl -X POST http://127.0.0.1:8080/api/runs \
  -H 'Content-Type: application/json' \
  -d '{"target":"nami","input":"Draft the weekly summary","userId":"user"}'

# Inspect
curl http://127.0.0.1:8080/api/runs
curl http://127.0.0.1:8080/api/runs/<run_id>

# Cancel
curl -X DELETE http://127.0.0.1:8080/api/runs/<run_id>

# Nudge a parked run
curl -X POST http://127.0.0.1:8080/api/runs/<run_id>/wake
```

`SubmitRunRequest` (camelCase) also accepts `workflowId` (alias of `target`), `maxRetries`,
`sessionId`, `idempotencyKey`, `concurrencyKey`, and `onConflict`.

## Cron jobs

```bash
# Schedule — name doubles as the job id; workflowId is the agent each firing runs
curl -X POST http://127.0.0.1:8080/api/cron \
  -H 'Content-Type: application/json' \
  -d '{"name":"wiki-stale-check","workflowId":"nami","cronExpression":"0 9 * * *","timezone":"UTC"}'

curl http://127.0.0.1:8080/api/cron

# Read, pause/resume, delete, run-now
curl http://127.0.0.1:8080/api/cron/<job_id>
curl -X PATCH http://127.0.0.1:8080/api/cron/<job_id> \
  -H 'Content-Type: application/json' -d '{"status":"paused"}'
curl -X DELETE http://127.0.0.1:8080/api/cron/<job_id>
curl -X POST http://127.0.0.1:8080/api/cron/<job_id>/run
```

Required create fields: `name`, `workflowId` (alias `target`), `cronExpression` (5–7 fields).
Optional: `timezone` (default `UTC`), `input`, `concurrencyPolicy` (default `skip`),
`missedFirePolicy` (default `skip`). `PATCH` takes only `{"status": "active" | "paused"}`.

The scheduler starts with the server (`start_cron_scheduler`) and shares the background-run registry,
so a freeze cancels scheduled runs too.

## Shutting down

- Graceful: `POST /api/shutdown` (enabled by `enable_shutdown_endpoint()`).
- `serve` also tears down MCP stdio subprocesses on exit.

## Hardening checklist

The server binds to `127.0.0.1` by default and carries **no authentication** — every request is
answered as `cli.user_id` with `operator`/`admin` scopes. Before exposing it:

- [ ] Keep `server.host` on loopback unless a reverse proxy with auth sits in front.
- [ ] Review `workspace.allowed_paths` and consider `read_only: true`.
- [ ] Set `RUST_LOG=info` (or `warn`) so logs stay useful without leaking prompts at `debug`.
- [ ] Remember `/api/shutdown` is reachable by anyone who can reach the port.
- [ ] `media.enabled` and MCP servers widen what a request can trigger.

## Systemd sketch (Linux)

```ini
[Unit]
Description=Nami Mini
After=network.target

[Service]
WorkingDirectory=/opt/nami
ExecStart=/opt/nami/nami serve --port 8080
Restart=on-failure
EnvironmentFile=/opt/nami/.env
Environment=RUST_LOG=info

[Install]
WantedBy=multi-user.target
```

## Related reading

- [http-api.md](../reference/http-api.md) — endpoint reference.
- [repl.md](../reference/repl.md) — the interactive surface.
- [cli.md](../reference/cli.md) — command and port resolution.
- [security-model.md](../explanation/security-model.md) — the trust boundary.
