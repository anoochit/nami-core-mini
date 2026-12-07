# Use Case: Background Automation, Daemons & MCP Tool Integration

Developers often need AI agents that operate beyond interactive terminal sessions:
- Running as a **system daemon or containerized service** accessible via HTTP.
- Executing **scheduled maintenance tasks and cron jobs** (e.g. nightly dependency audits, dead link checks, automated wiki updates).
- Interacting with external enterprise databases, APIs, and cloud services via the **Model Context Protocol (MCP)**.
- Operating safely within sandboxed directories guarded by path confinement.

Nami Mini provides a lightweight single-binary architecture with an embedded **Axum 0.8 HTTP server**, Server-Sent Events (SSE), SQLite state persistence, and native MCP support.

---

## Scenario: An Automated Repository Auditor and MCP-Connected Agent Service

You want to run Nami on a self-hosted VPS or internal build server to:
1. Provide a Web UI and REST API for your engineering team.
2. Run automated nightly security scans and code quality checks at 02:00 UTC via cron.
3. Connect an external PostgreSQL MCP server so Nami can query production metrics without custom code.
4. Confine all agent file access strictly to approved project directories.

---

## Step 1: Configure MCP Servers in `nami.json`

Define external MCP servers under `"mcpServers"` in `nami.json`. Nami supports both local `stdio` subprocesses and remote `http` endpoints:

```json
{
  "workspace": {
    "allowed_paths": [
      "./",
      "/var/log/app"
    ],
    "read_only": false
  },
  "mcpServers": {
    "postgres-db": {
      "command": "npx",
      "args": [
        "-y",
        "@modelcontextprotocol/server-postgres",
        "postgresql://read_only_user:secret@db.internal:5432/analytics"
      ],
      "disabled": false
    },
    "remote-monitoring": {
      "url": "https://mcp.internal.mycompany.com/sse",
      "disabled": false
    }
  }
}
```

### What Happens on Startup:
- Nami launches the `stdio` subprocesses and connects to the remote HTTP endpoints.
- External tools (such as `query_database`, `list_tables`) are registered into Nami's tool catalog.
- Agents can call these tools just like built-in filesystem or search tools.

---

## Step 2: Run Nami as a Background Service

Start Nami in headless server mode:

```bash
cargo run -- serve --port 8080 --url http://127.0.0.1:8080
```

For production deployment with `systemd`:

```ini
# /etc/systemd/system/nami.service
[Unit]
Description=Nami Mini Autonomous Agent Daemon
After=network.target

[Service]
Type=simple
User=nami
WorkingDirectory=/opt/nami
EnvironmentFile=/opt/nami/.env
ExecStart=/opt/nami/target/release/nami serve --port 8080
Restart=always
RestartSec=5

[Install]
WantedBy=multi-user.target
```

Enable and start the service:

```bash
sudo systemctl daemon-reload
sudo systemctl enable --now nami
```

Now, team members can open `http://<server-ip>:8080/ui/` in their web browsers to chat with Nami, inspect artifacts, and run commands.

---

## Step 3: Trigger Background Jobs via HTTP API

You can trigger tasks asynchronously from GitHub Actions, CI/CD pipelines, or curl:

### Submitting a Run:
```bash
curl -X POST http://127.0.0.1:8080/api/runs \
  -H "Content-Type: application/json" \
  -d '{
    "prompt": "Inspect /var/log/app/error.log for spikes, query analytics database for dropped requests, and save an incident summary as an artifact.",
    "stream": true
  }'
```

Nami returns a Server-Sent Events (SSE) stream delivering real-time progress events, tool call updates, and the final response.

---

## Step 4: Scheduled Cron Tasks (`/api/cron`)

Nami features a dedicated endpoint for cron triggers. You can register system cron jobs to trigger automated maintenance:

```bash
# Crontab entry: run nightly at 02:00 AM
0 2 * * * curl -s -X POST http://127.0.0.1:8080/api/cron \
  -H "Content-Type: application/json" \
  -d '{"task": "Run cargo check, update wiki with recent git commits, and prune stale artifacts"}'
```

### What the Nightly Cron Task Accomplishes:
1. **Health Check**: Executes `/check` to ensure the repository builds and passes all tests.
2. **Knowledge Refresh**: Reviews recent git log entries, writes summary notes to `wiki/changelog/`, and updates the wiki index.
3. **Artifact Maintenance**: Executes `/artifact clean` to delete expired session-scoped artifacts while preserving user-promoted documents.

---

## Security Model: Guarding the Daemon

When running Nami as an always-on service, security and isolation are paramount:
- **`WorkspaceGuard`**: Blocks path traversal attacks (`../`, symlinks) outside `workspace.allowed_paths`.
- **`read_only: true`**: When enabled, permanently disallows file writes and shell execution, restricting Nami to read-only analysis and MCP queries.
- **Single Process SQLite**: State is stored in a local SQLite file (`storage.db_path`), eliminating external database exposure.
- **Zero `unsafe`**: The codebase compiles with zero `unsafe` blocks, eliminating memory safety vulnerabilities.

---

## Key Best Practices

- **Use read-only database credentials**: When connecting MCP database servers, always configure read-only database roles to prevent accidental writes or table drops.
- **Set process resource limits**: In `systemd`, set `MemoryMax=2G` and `CPUQuota=200%` to ensure background agent loops do not starve other server processes.
- **Monitor the log stream**: Run `journalctl -u nami -f` or configure structured logging via `RUST_LOG=info` for clear audit trails of every tool execution.
