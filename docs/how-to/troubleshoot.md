# How-to: Troubleshoot

Failures you are most likely to hit, with the fix. Boot errors print to stderr before the REPL
appears; runtime tool failures appear in the stream as `❌ <tool>: <message>` or as an `{"error"}`
result the model reports.

---

## Startup

| Symptom | Cause | Fix |
| ------- | ----- | --- |
| `Config file nami.json not found` | Nami loads `./nami.json` from the working directory only | Run from the repository root, or copy `nami.json` into your working directory |
| `temperature <x> in nami.json is out of range; use a value from 0.0 to 2.0` | Startup validation | Correct `temperature` |
| `Failed to bind to 127.0.0.1:8080: ... Port may already be in use` | Port occupied | `--port <n>`, set `PORT`, or attach with `--url http://127.0.0.1:<existing>` |
| `Server failed to become healthy within 5 seconds` | Boot slower than the health window or a crash loop | Check `RUST_LOG=debug` output; raise nothing — fix the underlying error |
| `Failed to canonicalize workspace root: ...` | An `allowed_paths` entry cannot be resolved | Fix or remove the path; missing directories are created, unresolvable ones abort |
| `GOOGLE_API_KEY not set...` warning at boot | Missing/placeholder key for the `google` provider | Set `GOOGLE_API_KEY` in `.env` |

## Tools

| Symptom | Cause | Fix |
| ------- | ----- | --- |
| `SERPER_API_KEY not found in environment...` | `google_search` has no credential | Set `SERPER_API_KEY`, or accept that search falls back to `web_fetch` |
| `File access denied: path "..." is outside the allowed scope` | Target resolved outside every canonical root | Add the root to `workspace.allowed_paths`, or move the file inside the sandbox |
| `File editing is disabled because the workspace is in Read-Only mode` | Write attempted under `read_only: true` | Set `read_only: false` if writes are intended |
| `Command timed out after 600 seconds` | `execute_command` hit its hard timeout | Split the command; long jobs belong in `/goal` iterations |
| `Invalid URL scheme for '...' — only 'http://' and 'https://' URLs are supported` | `web_fetch` refuses other schemes | Use an http(s) URL |
| Tool error `ArtifactService not available` / `artifact store is not configured` | `storage.artifacts_dir` failed to initialize | Check the path exists and is writable |

## Wiki and memory

| Symptom | Cause | Fix |
| ------- | ----- | ----- |
| A page you just wrote is not found | Indexing runs at boot only | Restart Nami |
| `Failed to read wiki document: <path>` at boot | Unreadable file during the walk | Fix permissions or remove the file |
| Search returns nothing at all | Wrong `storage.wiki_dir`, or no `.md` files under it | Verify the path; indexing only walks `*.md` at any depth |

## Media

| Symptom | Cause | Fix |
| ------- | ----- | ----- |
| `ffmpeg not found in PATH — install ffmpeg (https://ffmpeg.org)` | Assembly or mp3 conversion needs ffmpeg | Install ffmpeg, restart the shell |
| `output_format=mp3 requires ffmpeg: ...` | Same, on the TTS path | Use `wav`, or install ffmpeg |
| `Unsupported aspect_ratio "..."` | Image ratio not in the whitelist | Use `1:1, 2:3, 3:2, 3:4, 4:3, 4:5, 5:4, 9:16, 16:9, 21:9` |
| `unsupported duration_seconds 5 — supported: 4, 6, 8` | Video duration whitelist | Pick 4, 6, or 8 |
| `video generation timed out after 600s` | Render exceeded `media.timeout_secs` | Raise `media.timeout_secs`; renders genuinely take minutes |
| Sub-agent says it has no media tools | `media.enabled` is `false` | Set `"media": { "enabled": true }`; the boot log names the skipped agent |
| `GOOGLE_API_KEY not set — media generation requires a Google API key in .env` | Media tools need a real key | Fix `.env` (the `.env.example` placeholder is rejected) |

## MCP

| Symptom | Cause | Fix |
| ------- | ----- | ----- |
| `MCP Server [<id>] failed to start: ...` | Command missing or crashed | Verify `command`/`args`; the server is skipped, Nami continues |
| `MCP remote server [<id>] failed to connect (<url>): ...` | Wrong URL, auth, or network | Check `headers`/`bearerToken`; skipped servers do not block boot |
| Tool not found under the name you expected | Name collision across servers | Look for the `{server_id}__{tool}` prefix |

## REPL

| Symptom | Cause | Fix |
| ------- | ----- | ----- |
| `Unknown command: /x. Type '/help' for available commands.` | Not a builtin and not in `commands` | Add it to `nami.json`, or fix the spelling |
| A shortcut does nothing | Config read once at boot | Restart `nami chat` |
| `/session foo` sends a prompt instead of erroring | Exact-match builtins fall through with extra args | Type `/session` alone |
| `Failed to create new session: ...` | Server unreachable | Check the server is running; `/session` shows the URL |
| Stats look empty | Only main-loop turns with usage metadata count; `/grill`, `/plan`, `/goal`, and `/swarm` are excluded | Expected behaviour |

## Diagnostics checklist

1. `RUST_LOG=debug cargo run -- chat` — boot, MCP, indexing, and compaction all log.
2. `/session` — confirm URL, app name, session ID, provider, and model.
3. `/skills` — confirm the skill index loaded.
4. `/stats` — confirm the turn produced usage metadata.
5. `curl http://127.0.0.1:8080/api/health` — confirm the server half is alive.
6. `cargo check && cargo clippy && cargo test` — before suspecting an environment problem, confirm
   the tree itself is healthy.

## Related reading

- [configuration.md](../reference/configuration.md) — every key and default.
- [cli.md](../reference/cli.md) — exit codes and port resolution.
- [tools.md](../reference/tools.md) — tool-level limits and timeouts.
