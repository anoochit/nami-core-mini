# How-to: Grow the Wiki Knowledge Base

`wiki/` is Nami's durable, offline knowledge base. Markdown files under `wiki/` are indexed into
SQLite at startup and searched by the model through `search_wiki` — no API key, no network.

## The indexing rule you must know

**The index is rebuilt once per boot.** A page written at runtime becomes searchable only after the
next restart. The system instruction in `nami.json` states this to the model, so Nami will tell you
rather than pretend a fresh page was found.

## Writing a page by hand

Create a Markdown file anywhere under `wiki/`:

```text
wiki/
├── index.md                 # category registry — keep this current
├── rust-basics/
│   ├── index.md             # per-category index
│   └── ownership_notes.md
```

Follow the convention Nami's own system instruction imposes on the model:

1. Put the page in the right category folder; create the folder together with its `index.md` if it
   does not exist.
2. Add a one-line link with a short description to that category's `index.md`.
3. If the category itself is new, register it in `wiki/index.md`.
4. Before saving, run `search_wiki` and **update an existing page instead of creating a duplicate**.

Then restart Nami to index the new page.

## Writing a page through the agent

```text
> Save this decision to the wiki: we use anyhow errors everywhere, no custom error enums
```

The system instruction tells Nami to persist durable knowledge — decisions, conventions, bug fixes,
project facts, workflows — as a Markdown page under `wiki/`. The same index rules apply, and the same
restart requirement.

## Promoting an artifact into the wiki

Long-form deliverables (research reports, review verdicts, grilling specifications) start life in the
artifact store. Promote the ones worth keeping:

```text
/artifact list
/artifact view user:grill_add_rate_limiting.md
/artifact promote user:grill_add_rate_limiting.md wiki/rust-basics/rate_limiting.md
```

`promote` loads the latest version of the artifact and writes it to the target path under `wiki/`.
Restart to index it.

## Searching

```text
> What do we know about rate limiting?
```

`search_wiki` runs against the `nami_app / global_wiki` memory scope with a default limit of 5
results (clamped to 1–10):

| Parameter | Type | Required | Default |
| --------- | ---- | -------- | ------- |
| `query` | string | yes | — |
| `limit` | integer | no | `5` (`1..=10`) |

Response:

```json
{ "results": [{ "text": "Wiki [rate_limiting.md]: ...", "author": "wiki_indexer" }], "count": 1 }
```

Every entry is stored as `Wiki [<file>]: <content>` with author `wiki_indexer`. The tool is
registered read-only and its description instructs the model to prefer it over web search for
project-specific questions.

## Configuration

```json
"storage": {
  "db_path": "./nami.db",
  "wiki_dir": "./wiki"
}
```

Point `wiki_dir` anywhere; missing directories are created at startup.

## Troubleshooting

| Symptom | Fix |
| ------- | --- |
| A new page is not found | Restart Nami — indexing happens at boot only. |
| Search returns nothing | Check `storage.wiki_dir` points at the directory you edited, and that files end in `.md`. |
| Duplicate-looking results | Same-named files in different categories produce same-titled entries — index names come from the file name only. |
| Indexing error at boot | `Failed to read wiki document: <path>` — an unreadable or deleted file mid-scan; the walk skips unreadable entries but a read failure is logged. |

## Related reading

- [memory-and-knowledge.md](../explanation/memory-and-knowledge.md) — how the index works.
- [configuration.md](../reference/configuration.md#storage) — storage keys.
