# Explanation: Security Model

Nami is a local, single-user agent runtime with file and shell access. Its security model is a
**constrained operator tool**, not a multi-tenant sandbox: it defends against accidental reach, not
against a hostile model with a network.

---

## The trust boundary

```text
        untrusted input
   (prompts, web pages, MCP payloads)
              │
              ▼
     ┌────────────────────┐
     │      nami process   │
     │  ┌──────────────┐  │
     │  │ WorkspaceGuard│◄─┼── path policy (allowed_paths, read_only)
     │  └──────┬───────┘  │
     │         ▼          │
     │   tools → model    │
     └────────────────────┘
              │
              ▼
   local filesystem, shell, external APIs
```

Everything the model can do, it does through tools. The guard sits on the path-taking tools; the
model never receives a raw filesystem handle.

## Layer 1: path confinement

`WorkspaceGuard` (`src/workspace.rs`) is the primary control.

**Construction** — for each `workspace.allowed_paths` entry: create it if missing, then
**canonicalize, fail-fast**. The fail-fast matters: a relative root compared with `starts_with()`
against an absolute target would *always* fail, silently denying everything — the code records an
earlier fallback to raw paths as a vulnerability and refuses to repeat it.

**Validation** — `validate_path(target, is_write)`:

1. `is_write && read_only` → `File editing is disabled because the workspace is in Read-Only mode`.
2. Canonicalize the target (or the parent plus file name for a path that does not exist yet).
3. Require `canonical_target.starts_with(root)` for some root, else
   `File access denied: path "<target>" is outside the allowed scope`.

Because containment is checked **after** canonicalization, `../.env`, symlink escapes, and absolute
paths outside the tree all collapse to their real location before the prefix test.

**Coverage:**

| Surface | Control |
| ------- | ------- |
| `read_file`, `write_file`, `list_files`, `execute_command` | `WorkspaceGuard` |
| Media inputs (`reference_image`, assemble inputs) | `WorkspaceGuard`, read intent, rebuilt per invocation |
| DevTools (`read_file`, `glob`, `grep`, `write_file`, `edit_file`, `apply_patch`, `bash`) | `adk-devtools` `Workspace`, rooted at `allowed_paths[0]` |
| `search_wiki` | Registered read-only; touches memory, not files |
| `/artifact promote` destination | **Unguarded** — operator-typed path |
| `/goal --until` verification command | **Unguarded** — spawned directly, 120 s timeout |

Two parallel confinement mechanisms exist because DevTools is a vendored toolset with its own
workspace abstraction; both read the same configuration, but only `WorkspaceGuard` enforces
`read_only` for shell execution.

## Layer 2: read-only mode

`read_only: true` removes the mutating half of the toolset:

- `write_file`/`edit_file`/`apply_patch` are absent from the DevToolset (`Workspace::read_only`).
- `execute_command` validates its working directory with write intent and refuses.
- Reads, globs, greps, and media input reads continue to work.

Read-only composes with the per-agent `tools` allowlist: a sub-agent with no `devtools` cannot
write even in a writable workspace.

## Layer 3: shell execution policy

| Control | Value |
| ------- | ----- |
| Interpreter | `cmd /C` on Windows, `sh -c` elsewhere (resolved via `PATH`/`PATHEXT`) |
| Working directory | Validated through the guard (write intent) |
| Timeout | 600 s, then the child is killed (`kill_on_drop`) |
| Output | stdout/stderr captured, returned to the model |

Shell commands are *not* further restricted: anything the shell can do inside the working directory,
the agent can do. `WorkspaceGuard` confines paths, not syscalls.

## Layer 4: output and data hygiene

| Rule | Effect |
| ---- | ------ |
| Plain-text response policy | Conversation replies carry no markdown — reduces prompt-injection surface from rendered output |
| Artifact-first outputs | Large/binary results never re-enter the context window, so a malicious document cannot echo itself through the conversation |
| Media metadata-only returns | Bytes stay in the store; base64 never appears in tool results |
| Error-as-value tools | Validation failures are data the model reads, not crashes — no stack traces leak into results |
| Retry-and-reflect | Failed tool calls are reflected on (max 3, 100 ms → 10 s) rather than blindly repeated |

## Layer 5: network exposure

`nami serve` has **no authentication**. The `RequestContextExtractor` injects `cli.user_id` with
`operator`/`admin` scopes for every request — the server treats all callers as the local operator.
Consequences:

- Keep `server.host` at `127.0.0.1` (the default). Anything that can reach the port can read
  sessions, submit runs, schedule cron, read artifacts, and `POST /api/shutdown`.
- MCP `autoApprove` is explicitly **not** an authorization bypass — tool authorization comes from
  ADK's tool policy, not from that compatibility field.
- Credentials live in `.env` (git-ignored) and are read at boot; they are never written to the
  database or logs at `info` level.

## Layer 6: process lifecycle

- MCP stdio subprocesses are shut down explicitly on every exit path — no orphans.
- The background server inside `chat`/`ask` is gracefully shut down on `exit`.
- Media scratch directories are removed on success, failure, and cancellation alike.

## Known limits

| Limit | Note |
| ----- | ---- |
| Not a hostile-model sandbox | `WorkspaceGuard` constrains tool arguments, not arbitrary computation; a determined injection inside an allowed root is inside the boundary |
| `/artifact promote` is unguarded | Destination paths are trusted as operator input |
| `/goal --until` runs arbitrary shell | By design — it is the verification mechanism; the command is yours |
| No per-user isolation | One `cli.user_id`, one scope — the model is the operator's agent, not a tenant's |
| DevTools root is `allowed_paths[0]` | The first entry deserves the most thought |

## Hardening checklist

- [ ] Smallest sufficient `allowed_paths`
- [ ] `read_only: true` for inspection-only deployments
- [ ] Loopback bind; reverse proxy with auth if remote access is required
- [ ] `RUST_LOG=warn` in production to keep prompts out of logs
- [ ] Review `mcpServers` entries — every server adds tools to the root agent
- [ ] Keep `media.enabled` off when media generation is not wanted

## Related reading

- [secure-the-workspace.md](../how-to/secure-the-workspace.md) — configuring the guard.
- [run-as-a-service.md](../how-to/run-as-a-service.md) — service hardening.
- [tools.md](../reference/tools.md) — which tools are guarded.
