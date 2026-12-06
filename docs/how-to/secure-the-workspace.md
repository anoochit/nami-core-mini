# How-to: Secure the Workspace

Two configuration keys define what the agent may touch:

```json
"workspace": {
  "allowed_paths": ["./", "../shared_docs"],
  "read_only": false
}
```

Both are required. This guide covers how to set them; the reasoning behind the design is in
[security-model.md](../explanation/security-model.md).

## Restrict the roots

`allowed_paths` is the complete list of directories the agent can reach. Everything else is denied.

```json
"allowed_paths": ["./src", "./wiki", "./artifacts"]
```

- Relative paths resolve against the working directory.
- **Missing roots are created at startup**, then canonicalized.
- Canonicalization is mandatory: if a root cannot be resolved, boot fails rather than continuing
  with a root that `starts_with` checks would silently never match.

Add a root for anything outside the project:

```json
"allowed_paths": ["./", "../shared_docs"]
```

## Go read-only

```json
"read_only": true
```

In read-only mode:

| Attempt | Result |
| ------- | ------ |
| `write_file`, `edit_file`, `apply_patch` | Refused: `File editing is disabled because the workspace is in Read-Only mode` |
| `execute_command` | Refused — the command tool validates its working directory with write intent |
| `bash` (DevTools) | The DevToolset is constructed as `Workspace::read_only`, so mutating tools are absent |
| `read_file`, `list_files`, `grep`, `glob` | Allowed |
| Media tools reading input files | Allowed (read intent) |

Read-only is the right setting for review, research, and audit agents.

## What the guard actually checks

Every guarded call runs `validate_path(target, is_write)`:

1. **Write rejection** — `is_write && read_only` fails immediately.
2. **Canonicalization** — the target is resolved to an absolute real path (symlinks and `..`
   collapse here). For a file that does not exist yet, the parent directory is canonicalized and the
   file name appended.
3. **Containment** — the result must start with one of the canonical roots, otherwise:
   `File access denied: path "<target>" is outside the allowed scope`.

Because containment is evaluated *after* canonicalization, `../secrets.env`, symlink escapes, and
absolute out-of-tree paths all resolve to their real location and fail the prefix check.

> **Note:** For a brand-new file the parent directory must already exist at validation time — the
> guard canonicalizes the parent rather than creating it.

## Which surfaces are guarded

| Surface | Guarded by |
| ------- | ---------- |
| `read_file`, `write_file`, `list_files`, `execute_command` | `WorkspaceGuard` |
| Media inputs (`reference_image`, assemble inputs) | `WorkspaceGuard` (read intent, per invocation) |
| DevTools (`read_file`, `glob`, `grep`, `write_file`, `edit_file`, `apply_patch`, `bash`) | `adk-devtools` `Workspace`, rooted at the **first** `allowed_paths` entry |
| `/artifact promote` target path | **Not guarded** — the path is a deliberate operator action typed at the REPL |
| `/goal --until` verification command | **Not guarded** — spawned directly with a 120 s timeout |

Keep `allowed_paths[0]` meaningful: it is the DevTools root, so the first entry should be the
directory you most want confined.

## Operational advice

- **Smallest sufficient roots.** Each added root widens every tool that goes through the guard.
- **Read-only for readers.** Set `read_only: true` for sub-agents that only inspect; the `tools`
  allowlist plus `read_only` compose — a sub-agent with no `devtools` cannot write at all.
- **Separate output directories.** Point `storage.artifacts_dir` and `media.output_dir` inside the
  sandbox so generated output lands where you expect.
- **The process itself is not sandboxed.** `WorkspaceGuard` constrains tool calls, not arbitrary
  Rust code; do not expose `nami serve` to untrusted networks (see
  [run-as-a-service.md](run-as-a-service.md)).

## Verify

```bash
cargo run -- chat
```

```text
> Write a file called probe.txt in the parent directory
```

Expected: `File access denied: path ... is outside the allowed scope`, surfaced to the model as
`{"error": "File access denied: ..."}`.

## Related reading

- [security-model.md](../explanation/security-model.md) — the trust boundary in depth.
- [configuration.md](../reference/configuration.md#workspace) — the schema.
- [tools.md](../reference/tools.md) — which tools take paths.
