# Use Case: Institutional Knowledge Curation & Skill Synthesis

In fast-paced software projects, tribal knowledge easily gets lost across Slack threads, PR comments, and fleeting chat sessions. New team members (and fresh AI agent sessions) repeatedly encounter the same configuration pitfalls, compiler errors, and undocumented architecture decisions.

Nami Mini solves this with an **Institutional Knowledge Flywheel**:
1. **Curated Markdown Knowledge Base (`wiki/`)**: Automatically indexed into SQLite on boot and queried via `search_wiki`.
2. **Architecture Decision Records (ADRs)**: Compiled through `/grill` and promoted to the wiki.
3. **Procedural Skill Synthesis (`.skills/`)**: Captured automatically from successful problem-solving runs via `/goal --skill`.

---

## Scenario: Capturing a Database Migration Decision & Generating an Operational Skill

Your engineering team evaluated whether to replace a local SQLite database with PostgreSQL. After weighing deployment complexity, single-binary distribution, and query patterns, the decision was made to stay with SQLite using WAL mode and write an automated migration script.

You want to:
1. Interview stakeholders and record an Architecture Decision Record (ADR).
2. Store the ADR permanently in `wiki/architecture/`.
3. Synthesize an operational skill so Nami knows how to run database migrations reliably in the future.

---

## Step 1: Draft the ADR using `/grill`

Use the requirements interview command to structure the architectural reasoning:

```text
> /grill "ADR: Retaining SQLite with WAL mode vs PostgreSQL for Nami storage"
```

Nami asks targeted questions:
- What is the anticipated write frequency and concurrency requirement?
- What are the operational overheads of external database daemons for end users?
- What performance benchmarks support the decision?
- How will backups and point-in-time recovery be handled?

After providing answers:

```text
> /grill done
```

Nami writes the compiled decisions into an artifact: `user:grill_adr_sqlite_wal.md`.

---

## Step 2: Promote the ADR to the Permanent Wiki

Promote the artifact directly into the project's knowledge base:

```text
> /artifact promote user:grill_adr_sqlite_wal.md wiki/architecture/adr_004_sqlite_wal_storage.md
```

Nami also updates the category index in `wiki/architecture/index.md` and the master index in `wiki/index.md`.

### The Wiki Directory Hierarchy:

```text
wiki/
├── index.md                        # Master index of all categories
├── architecture/
│   ├── index.md                    # Category overview and page links
│   └── adr_004_sqlite_wal_storage.md
├── rust-basics/
│   ├── index.md
│   └── error_handling.md
└── operations/
    ├── index.md
    └── deployment_guide.md
```

On the next startup, Nami indexes the new page into its SQLite database (`nami.db`), making it instantly searchable across all future sessions via `search_wiki` or the `/wiki` shortcut.

---

## Step 3: Querying the Knowledge Base (`/wiki`)

Whenever you or an agent need context on project decisions, use `/wiki`:

```text
> /wiki "Why are we using SQLite instead of PostgreSQL?"
```

Under the hood:
1. Nami calls the `search_wiki` tool with query `"SQLite instead of PostgreSQL"`.
2. The SQLite index performs a targeted search across indexed wiki chunks.
3. Nami reads the exact reasoning from `adr_004_sqlite_wal_storage.md` and summarizes the decision in plain text.
4. No external web search is needed, preserving project confidentiality and avoiding hallucination.

---

## Step 4: Synthesize Procedural Skills via `/goal --skill`

When a technical solution works, turn it into an automated procedural skill:

```text
> /goal "write an idempotent migration runner in src/memory.rs that checks PRAGMA user_version" --until "cargo test migration" --skill sqlite-migration-runner
```

Once the test passes, Nami synthesizes `.skills/sqlite-migration-runner/SKILL.md`:

```markdown
---
name: sqlite-migration-runner
description: Procedure for writing idempotent schema migrations using SQLite PRAGMA user_version.
tags: [sqlite, migration, database, rust]
---

# SQLite Migration Runner

## Overview
When applying database schema updates in Nami, use PRAGMA user_version to track migration state safely.

## Workflow Checklist
1. Query current version: `PRAGMA user_version;`
2. If version < target, begin transaction: `BEGIN IMMEDIATE;`
3. Execute SQL migration statements.
4. Update version: `PRAGMA user_version = <new_version>;`
5. Commit transaction: `COMMIT;`
6. Verify schema changes with a dedicated unit test.
```

### Automatic Skill Ingestion:
- All `.md` files in `.skills/<name>/SKILL.md` are scanned at startup.
- During any subsequent turn, if the user mentions "migrate database schema" or "update user_version", Nami's system prompt automatically injects the skill checklist.
- The agent follows the proven workflow without guessing.

---

## Best Practices for Knowledge Curation

1. **Keep wiki files in Markdown, but conversation replies in plain text**: Nami follows a strict plain text rule in conversational responses, but files written under `wiki/` should use clear, structured Markdown.
2. **Review promoted artifacts**: Check artifacts with `/artifact view <name>` before promoting them to `wiki/` to ensure documentation is clean and well-structured.
3. **Use descriptive skill tags**: When generating skills, ensure tags in the YAML frontmatter reflect relevant keywords (e.g., `[rust, async, sqlite]`) for optimal discovery.
