# Reference: HTTP API

`nami serve` exposes an Axum router assembled from `adk-server` (sessions, runtime, artifacts,
debug), the background-run and cron modules, the surface Web API, and the Web UI. Everything except
the UI lives under `/api`.

> **Important:** there is no authentication. `LocalUserExtractor` answers every request with the
> `cli.user_id` from `nami.json` and `operator`/`admin` scopes. Bind to loopback (the default) or
> put an authenticating proxy in front — see [security-model.md](../explanation/security-model.md).

---

## Core

| Method | Path | Purpose |
| ------ | ---- | ------- |
| GET | `/api/health` | Health check; used by `NamiServer::start` readiness polling and by `NamiApiClient::connect` |
| GET | `/api/version` | Server version |
| POST | `/api/shutdown` | Graceful shutdown (enabled by `enable_shutdown_endpoint()`) |

## Sessions

| Method | Path | Purpose |
| ------ | ---- | ------- |
| POST | `/api/sessions` | Create a session — body `{"appName","userId"}` → `{"id": "<session_id>"}` |
| GET | `/api/sessions/{app}/{user}/{session}` | Fetch a session |
| DELETE | `/api/sessions/{app}/{user}/{session}` | Delete a session |
| GET | `/api/apps/{app}/users/{user}/sessions` | List sessions for a user |
| POST | `/api/apps/{app}/users/{user}/sessions` | Create from the path form |
| GET/POST/DELETE | `/api/apps/{app}/users/{user}/sessions/{session}` | Path-form equivalent of the above |

### History

| Method | Path | Purpose |
| ------ | ---- | ------- |
| GET | `/api/apps/{app}/users/{user}/sessions/{session}/history` | Read history |
| POST | `…/history/edit` | Edit an entry |
| POST | `…/fork` | Fork the session |
| POST | `…/rewind` | Rewind to an earlier point |

## Runtime

| Method | Path | Body / notes |
| ------ | ---- | ------------ |
| POST | `/api/run` | Run and collect the full result (non-streaming) |
| POST | `/api/run/{app}/{user}/{session}` | Run for an explicit session, **SSE response** |
| POST | `/api/run_sse` | Compat streaming endpoint — what the CLI uses |

### `POST /api/run_sse` (the CLI's endpoint)

```json
{
  "appName": "nami",
  "userId": "user",
  "sessionId": "<uuid>",
  "newMessage": { "role": "user", "parts": [{ "text": "hello" }] },
  "streaming": true
}
```

Response is `text/event-stream`. Frames are standard SSE; Nami's client reads only `data:` lines
(ignores `event:` and `id:`), joins multi-line payloads with `\n`, and splits frames on a blank line.
Each `data:` payload is a JSON `Event`:

| Field | Use |
| ----- | --- |
| `id` | Deduplication key for usage metadata |
| `llm_response.error_message` | Non-empty aborts the turn |
| `llm_response.usage_metadata` | `prompt_token_count`, `candidates_token_count`, `thinking_token_count`, `total_token_count` |
| `llm_response.partial` | `true` for streamed, uncommitted deltas — tool calls are only rendered when `false` |
| `content.parts` | `text`, `thinking`, `function_call`, `function_response` |
| `provider_metadata["adk.tool_progress.stream"]` | Live tool stdout/stderr progress |

Non-2xx responses return `API error (<status>): <body>`.

## Artifacts

| Method | Path | Purpose |
| ------ | ---- | ------- |
| GET | `/api/sessions/{app}/{user}/{session}/artifacts` | List artifact names |
| GET | `/api/sessions/{app}/{user}/{session}/artifacts/{name}` | Fetch artifact content |

Read-only over HTTP — writes happen through tools and the REPL. Details in
[artifacts.md](../explanation/artifacts.md).

## Background runs

| Method | Path | Purpose |
| ------ | ---- | ------- |
| POST | `/api/runs` | Submit a durable run |
| GET | `/api/runs` | List runs |
| GET | `/api/runs/{run_id}` | Run status |
| DELETE | `/api/runs/{run_id}` | Cancel a run |
| POST | `/api/runs/{run_id}/wake` | Wake a parked run |

Durable runs survive the request that created them; see
[run-as-a-service.md](../how-to/run-as-a-service.md) for curl examples.

## Cron jobs

| Method | Path | Purpose |
| ------ | ---- | ------- |
| POST | `/api/cron` | Schedule a job (cron expression + prompt) |
| GET | `/api/cron` | List jobs |
| GET | `/api/cron/{job_id}` | Read a job |
| PATCH | `/api/cron/{job_id}` | Update a job |
| DELETE | `/api/cron/{job_id}` | Delete a job |
| POST | `/api/cron/{job_id}/run` | Run a job immediately |

The scheduler starts with the server and shares the background-run registry, so governance freezes
cancel scheduled runs as well.

## UI bridge

Used by the Web UI at `/ui/`:

| Method | Path |
| ------ | ---- |
| GET | `/api/apps`, `/api/list-apps`, `/api/ui/agents/{name}` |
| GET | `/api/ui/capabilities` |
| POST | `/api/ui/initialize`, `/api/ui/message`, `/api/ui/update-model-context` |
| POST | `/api/ui/notifications/poll`, `…/resources-list-changed`, `…/tools-list-changed` |
| GET | `/api/ui/resources`, `/api/ui/resources/read` |
| POST | `/api/ui/resources/register` |

## Surface API

`adk_surface` routes merged under `/api/surface/*`. Highlights:

| Method | Path | Purpose |
| ------ | ---- | ------- |
| GET | `/api/surface/status` | Surface status |
| GET | `/api/surface/openapi.json` | **Machine-readable description of this whole surface** |
| GET | `/api/surface/sessions/{session}/thread` | Message thread |
| GET | `/api/surface/sessions/{session}/feed` | Event feed |
| GET | `/api/surface/sessions/{session}/queued` | Queued items |
| GET | `/api/surface/agents`, `/api/surface/agents/{id}` | Agent roster |
| GET | `/api/surface/answers`, `/api/surface/briefing` | Answers and briefing |
| POST | `/api/surface/commands` | Dispatch a surface command |
| GET | `/api/surface/decisions`, `/api/surface/decisions/{id}` | Held-call decisions |
| GET | `/api/surface/vision/{session}/images/{image}` | Session image evidence |
| GET | `/api/surface/cameras`, `/api/surface/cameras/{camera}` | Camera grid and viewer |

Nami builds `adk-surface` with only the `web` feature, so this is the complete surface router:
the workflow observer, GenUI, verb-ui, website desk, and paired-device routes (`/surface/stop`,
`/surface/decisions/{id}/answer`, take-over) live in feature-gated sub-routers that are not compiled
into the `nami` binary. The authoritative list is `GET /api/surface/openapi.json` on a running
server.

## Debug

| Method | Path | Purpose |
| ------ | ---- | ------- |
| GET | `/api/debug/trace/session/{session_id}` | Traces for a session |
| GET | `/api/debug/graph/{app}/{user}/{session}/{event_id}` | Execution graph |
| GET | `/api/apps/{app}/users/{user}/sessions/{session}/events/{event_id}` | Single event |
| GET | `/api/apps/{app}/eval_sets` | Eval sets |

`GET /api/debug/trace/{event_id}` is only mounted when no request-context extractor is configured or
`security.expose_admin_debug` is on — Nami configures an extractor, so it is absent by default.

## Root routes (outside `/api`)

| Method | Path | Purpose |
| ------ | ---- | ------- |
| GET | `/` | Redirect to `/ui/` |
| GET | `/ui` | Redirect to `/ui/` |
| GET | `/ui/` | Web UI home (embedded `index.html`) |
| GET | `/ui/{path}` | Embedded UI static assets |

## Conventions

- JSON payloads are camelCase (`appName`, `userId`, `sessionId`, `newMessage`).
- Errors use the `AdkError` envelope (`component`, `category`, `code`, `message`, …) and the
  problem-JSON shape where the SDK applies it.
- SSE frames carry `Event` JSON, not named event types — clients dispatch on payload shape.
