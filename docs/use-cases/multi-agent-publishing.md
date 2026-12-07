# Use Case: Collaborative Book & Technical Documentation Publishing

Authoring a comprehensive technical book, developer documentation site, or API reference manual is typically an arduous multi-discipline project. It demands an outline architect, subject matter researchers, technical writers, code engineers who write and verify runnable snippets, visual designers for architecture diagrams, style editors, and QA reviewers.

Nami Mini includes a pre-configured team of **8 publishing specialist sub-agents** in `nami.json`, capable of orchestrating full-length technical manuscripts from initial outline to published PDF, ePub, or HTML.

---

## The 8-Specialist Publishing Roster

Each specialist has a distinct domain of responsibility and toolset:

```text
  ┌──────────────────────────────────────────────────────────────┐
  │                 1. project_overview                          │
  │          Chapter Outline & Consistency Coordinator           │
  └──────────────┬───────────────────────────────┬───────────────┘
                 │                               │
                 ▼                               ▼
  ┌──────────────────────────────┐  ┌────────────────────────────┐
  │     2. research_assistant    │  │     3. content_writer      │
  │   Fact-Checking & Citations  │  │   Core Narrative & Lessons │
  └──────────────┬───────────────┘  └────────────┬───────────────┘
                 │                               │
                 ▼                               ▼
  ┌──────────────────────────────┐  ┌────────────────────────────┐
  │  4. code_example_generator   │  │  5. diagram_illustration   │
  │   Runnable Code & Test Stubs │  │  Mermaid & Media Visuals   │
  └──────────────┬───────────────┘  └────────────┬───────────────┘
                 │                               │
                 ▼                               ▼
  ┌──────────────────────────────┐  ┌────────────────────────────┐
  │    6. editor_proofreader     │  │ 7. publishing_formatting   │
  │  Style, Voice & Grammar Edit │  │   Pandoc PDF/ePub/HTML     │
  └──────────────┬───────────────┘  └────────────┬───────────────┘
                 │                               │
                 └───────────────┬───────────────┘
                                 ▼
                 ┌───────────────────────────────┐
                 │     8. quality_assurance      │
                 │   Link, Asset & Build Review  │
                 └───────────────────────────────┘
```

1. **`project_overview`**: Coordinates structural progression, chapter objectives, and Table of Contents consistency.
2. **`research_assistant`**: Gathers up-to-date benchmarks, specs, and APA citations via `google_search` and `web_fetch`.
3. **`content_writer`**: Drafts engaging, pedagogically sound chapter narrative and real-world case studies.
4. **`code_example_generator`**: Writes, tests, and verifies runnable code snippets in the workspace, ensuring tests pass before code is published.
5. **`diagram_illustration`**: Generates Mermaid diagrams and visual assets (PNG/SVG) using devtools and media tools.
6. **`editor_proofreader`**: Audits drafts against the project style guide, flags ambiguities, and fixes grammar directly with `edit_file`.
7. **`publishing_formatting`**: Manages heading hierarchies, front-matter, and runs Pandoc to generate final PDF, ePub, or HTML targets.
8. **`quality_assurance`**: Runs link-checkers, verifies asset paths, and performs final quality audits.

---

## Scenario: Producing a Complete Guide to Async Concurrency in Rust

Suppose you want to publish a comprehensive 5-chapter handbook titled *"Mastering Async Rust with Tokio and Nami"*.

---

## Step 1: Establish the Outline with `project_overview`

In `nami chat`:

```text
> Ask project_overview to design a 5-chapter outline for 'Mastering Async Rust' covering async basics, Tokio runtime internals, channels and actors, error handling, and production observability. Save the outline in book/outline.md.
```

The coordinator agent writes `book/outline.md` establishing:
- Objectives for each chapter.
- Key concepts to cover.
- Required runnable code samples.
- Planned architecture diagrams.

---

## Step 2: Orchestrate Drafting via Swarm Pipelines (`/swarm`)

You can execute chapters using collaborative peer review pipelines. For Chapter 2 (*Tokio Runtime Internals*):

```text
> /swarm "draft chapter 2 on Tokio runtime internals with runnable reactor/executor code examples and mermaid diagrams" --pipeline research_assistant,content_writer,code_example_generator,diagram_illustration,editor_proofreader --max-rounds 2
```

### Collaborative Execution Sequence:
1. **`research_assistant`**: Pulls recent documentation and design notes on Tokio's multi-threaded work-stealing scheduler.
2. **`content_writer`**: Drafts `book/02_tokio_runtime_internals.md` integrating the researched findings.
3. **`code_example_generator`**: Writes a standalone example in `examples/tokio_scheduler_demo.rs` and runs `cargo test --example tokio_scheduler_demo` to ensure zero compilation or runtime errors.
4. **`diagram_illustration`**: Embeds a Mermaid flowchart illustrating task queues, worker threads, and the Mio poll reactor.
5. **`editor_proofreader`**: Reviews the chapter, refines awkward phrasing, and standardizes terminology.

---

## Step 3: Compile the Manuscript with `publishing_formatting`

Once all chapters are drafted and reviewed, compile the book into publishing formats:

```text
> Ask publishing_formatting to assemble the chapters in book/ into a unified manuscript and compile it to PDF and ePub using Pandoc.
```

The agent runs:
```bash
pandoc book/*.md -o output/mastering_async_rust.pdf --toc --pdf-engine=xelatex
pandoc book/*.md -o output/mastering_async_rust.epub --toc
```

The resulting files are saved to `output/`.

---

## Step 4: Final Verification with `quality_assurance`

Before distributing the handbook, trigger a final quality pass:

```text
> Ask quality_assurance to inspect output/mastering_async_rust.pdf and book/*.md for broken links, missing diagram references, unformatted code blocks, and typos.
```

The QA specialist inspects file links, validates asset paths, runs a markdown linter, and returns a pass/fail report with any remaining action items.

---

## Key Best Practices

- **Verify code before publishing**: Always have `code_example_generator` run the test suite for snippets. Never publish unverified code examples.
- **Use artifacts for long chapters**: When reviewing massive drafts, have agents save revision comments to `save_artifact` so the conversation context remains lightweight.
- **Enforce Workspace boundaries**: If your book repository is in a subfolder, configure `workspace.allowed_paths: ["./book", "./examples"]` in `nami.json` to keep agents focused.
