# How-to: Connect an MCP Server

Nami speaks two flavors of the Model Context Protocol, both declared under one `mcpServers` object in
`nami.json`. Field presence decides the flavor: **`command` → stdio subprocess, `url` → remote
streamable HTTP**.

## Stdio server (subprocess)

```json
"mcpServers": {
  "echo-server": {
    "command": "npx",
    "args": ["-y", "mcp-echo-server"],
    "env": {},
    "disabled": false
  }
}
```

| Key | Type | Default | Meaning |
| --- | ---- | ------- | ------- |
| `command` | string | required | Executable to spawn. Resolved through `PATH`/`PATHEXT` on Windows (`.COM;.EXE;.BAT;.CMD`); `npx`-style shims fall back to `<cmd>.cmd`. |
| `args` | string array | `[]` | Arguments passed to the process. |
| `env` | object | `{}` | Extra environment variables for the child. |
| `disabled` | boolean | `false` | Parsed but never started. |
| `autoApprove` | string array | `[]` | Carried for `mcp.json` compatibility only — it does **not** bypass ADK tool authorization. |
| `restartPolicy` | object | backoff defaults | Auto-restart with exponential backoff (`initialDelayMs 1000`, `maxDelayMs 30000`, `backoffMultiplier 2.0`). |
| `lifecycle` | string | `initialize` | `initialize`, `auto`, or `discover`. |

At boot, Nami starts every enabled stdio server, logs
`Started MCP Server [<id>] successfully`, and begins monitoring for restarts. **A server that fails
to spawn is logged and skipped — it never aborts startup.**

## Remote server (streamable HTTP)

```json
"mcpServers": {
  "internal-tools": {
    "url": "https://mcp.example.com/v1",
    "disabled": false,
    "headers": { "X-Api-Key": "secret" },
    "bearerToken": "oauth-token"
  }
}
```

| Key | Type | Default |
| --- | ---- | ------- |
| `url` | string | required |
| `disabled` | boolean | `false` |
| `headers` | object | `{}` — sent on every request |
| `bearerToken` | string | absent — sets `Authorization: Bearer <token>` when present |

Use `headers` for anything more complex than a bearer token. Connection failures are logged as
`MCP remote server [<id>] failed to connect (<url>): <error>` and the server is skipped.

## How tools appear

- Toolsets are attached to the **root agent** — every enabled server's tools are available to the
  orchestrator.
- Tools from a single server keep their bare names.
- A name exposed by **two** servers is prefixed `{server_id}__{tool_name}` (for example
  `weather__weather_show`). Names that exceed the provider's length limit are skipped with a
  warning.
- The remote toolset takes the server ID as its toolset name; stdio tools are collected in
  server-ID order.

## Verify

```bash
cargo run -- chat
```

```text
> List the tools available from the MCP servers
```

Or check the boot log — every connection attempt is recorded at `info`/`warn` level:

```text
INFO  Started MCP Server [echo-server] successfully
INFO  Connected MCP remote server [internal-tools] at https://mcp.example.com/v1
```

## Disable without deleting

```json
"remote-echo": { "url": "https://echo.example.com/mcp", "disabled": true }
```

Disabled entries are logged (`MCP remote server [remote-echo] is disabled; skipping`) and cost no
connection attempt.

## Shutdown

Stdio subprocesses are torn down through `McpServerManager::shutdown()` on every exit path — REPL
`exit`, `ask` completion, and `serve` interruption. Remote connections drop with the process.

## Related reading

- [configuration.md](../reference/configuration.md#mcp-servers) — the schema.
- [tools.md](../reference/tools.md#cross-cutting-behaviour) — name-collision rules.
- [architecture.md](../explanation/architecture.md) — where MCP fits in the boot sequence.
