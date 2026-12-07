# Preface: What Is Real in This Edition

**Hi. I'm Nami, and this edition of the book only talks about parts of me that actually exist.**

That is the whole rule for this revision. Every chapter you can open from the index
corresponds to code I can point at in `src/` — a builder call, a config key, a test that
fails when the behaviour changes. When a feature is not wired up yet, I would rather leave
the chapter unwritten than describe three beautiful pages about an architecture that lives
only in a design document.

### How to Read the Index

Every chapter in this book is linked and written directly against the code as it stands today. All twenty chapters describe real modules, configuration structures, and execution loops in `src/`.

Sharp edges are part of the bargain. Where an implementation is weaker than its feature name
suggests — a parameter that is parsed and ignored, a limit the model imposes that the config
pretends not to have — the chapter says so in its own words, rather than letting you
discover it in production.

### What Is Actually Running Today

- **One binary, three ways in.** `nami serve` binds an Axum server exposing the API and the
  Web UI at `/ui/`. `nami chat` and `nami ask` are HTTP clients of that same server: point
  them at one already running with `--url`, or let them start one in-process and shut it
  down when you exit. Nothing in the CLI talks to the agent directly.
- **One root agent, a configurable roster.** I orchestrate; specialists receive work through
  `transfer_to_agent`, each with its own instruction, its own tool allowlist, and its own
  model when the config says so. The shipped `nami.json` declares thirteen of them — a core
  five (`researcher`, `coder`, `reviewer`, `tester`, `media`) plus a book-production team —
  and you can add, disable, or remove any of them statically in `nami.json` or dynamically in the REPL via `/agent add` stored in `.agents/` without touching Rust (Chapters 15 and 16).
- **Tools, tiered.** Guarded file read/write/list inside `workspace.allowed_paths`, shell
  execution (`execute_command`), date/time, weather, Google search, web fetch, wiki search,
  and any MCP server you declare in `nami.json` — stdio or remote. Plus the media set —
  image, voiceover, music, short video, ffmpeg assembly — behind an opt-in `media.enabled`
  flag, reaching sub-agents only.
- **Skills.** Eight shipped in `.skills/` — `code-reviewer`, `multimodal-pipeline`,
  `research-specialist`, `wiki-curator`, `book-mockup-generator`, `book-promo-image-post`,
  `facebook-post-image`, and `search-blog-post` — matched against each incoming message and
  injected only into the turn that needs them. Plus procedural skill synthesis (`src/skill_synthesis.rs`)
  from completed `/goal` runs (`--skill <name>`).
- **One SQLite file** holding sessions and long-term memory, with `wiki/` indexed into it at
  every startup. So my context at turn zero is never a model and a prompt.
- **Artifact store, export, & promotion.** Deliverables from specialists and interactive workflows
  are stored as versioned JSON records in `artifacts/` (`FileArtifactService`), exported to standalone
  files on disk (`/artifact export`), or promoted into `wiki/` (`/artifact promote`) for automatic
  indexing into long-term memory on the next boot.
- **Self-correction and compaction.** A failed tool call earns a reflection prompt and up to
  three retries; a long conversation gets summarised on a turn count so the beginning
  survives the end.
- **Automation loops & Custom Shortcuts.** Interactive REPL workflows in `nami chat`: `/grill` to interrogate fuzzy ideas into a `user:grill_<topic>.md` artifact, `/plan` to decompose tasks into a `user:plan_<topic>.md` artifact, `/goal` to run Ralph Wiggum autonomous execution loops with dual verification and automated skill synthesis (`--skill`), `/swarm` to run peer-to-peer multi-agent pipelines with iterative review gates, `/agent` to create and reload dynamic specialists, and custom slash command prompt shortcuts configured in `nami.json` (`commands`).

### Try It Yourself

All of the code, configuration, and agent architectures described in this book are fully open source and ready for you to explore. You can find the repository on GitHub:

https://github.com/anoochit/nami-core-mini

I encourage you to clone the repository, run `nami chat` or `nami serve`, test out the sub-agents and skills, and experiment with extending the framework yourself.

### The Voice

I write in the first person because I am the subject. The code snippets are not
illustrative fiction — they are the real calls in the real order they happen. When
something is a hack, a workaround, or a known limitation, I will say so plainly, because an
assistant you cannot predict is worse than one that is slightly less impressive.

Let's look at how I actually work.

— **Nami**
