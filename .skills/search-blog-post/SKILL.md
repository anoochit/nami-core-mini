---
name: search-blog-post
description: Searches, ranks, and retrieves technical blog posts and raw Markdown from https://blog.redlinesoft.net — use when asked to search, summarize, or cite articles on ADK, Rust, Dart, Flutter, multi-agent systems, or Redlinesoft blog content.
tags: [blog, search, redlinesoft, llms-txt, research, articles, dart, adk, rust]
---

# Search Blog Post Skill

Search, rank, and retrieve full-fidelity technical articles from the Redlinesoft blog (**https://blog.redlinesoft.net**) using static index endpoints and raw Markdown sources.

## Static Endpoints

| URL | Purpose | Details |
|---|---|---|
| `https://blog.redlinesoft.net/search.json` | Complete post index: `[{title, description, slug, tags}]` | Over 1,600 articles with full metadata. |
| `https://blog.redlinesoft.net/llms.txt` | One line per post: `[Title](html) — [Markdown source](md)` | Fast fallback index (~385 KB). |
| `https://blog.redlinesoft.net/posts/<slug>.md` | Raw article Markdown with frontmatter | Exact source markdown with code blocks, tables, and frontmatter. |
| `https://blog.redlinesoft.net/posts/<slug>` | Published HTML web page | Canonical web address for readers. |
| `https://blog.redlinesoft.net/tags/<tag>` | Tag listing page | Hyphenated lowercase tags (e.g., `google-adk`, `flutter`). |

---

## Recommended Execution Workflows for Nami

### Workflow 1: Instant Ranking via Script (Preferred)

Use the built-in zero-dependency Node helper script via the workspace shell / devtools. The script caches `search.json` to OS temporary storage for 24 hours, making repeated queries instant (<50ms), and supports Unicode / Thai queries:

```bash
node .skills/search-blog-post/scripts/rank.mjs "<query>" --top 5
```

**Common Flags:**
- `--top N` or `-n N`: Number of ranked results to return (default 5).
- `--md`: Also fetch and print the raw Markdown body of the top ranked post.
- `--json`: Output machine-readable JSON (`{ query, fromCache, results, topMarkdown }`).
- `--refresh`: Force a fresh download of `search.json`, ignoring local cache.
- `--urls`: Print only clean HTML and Markdown URLs.

**Examples:**
```bash
# Search for ADK and A2A multi-agent articles
node .skills/search-blog-post/scripts/rank.mjs "ADK A2A multi-agent" --top 3

# Search and directly fetch top post markdown
node .skills/search-blog-post/scripts/rank.mjs "dart null assertion bang" --top 1 --md

# Force cache refresh
node .skills/search-blog-post/scripts/rank.mjs "vector database" --refresh
```

### Workflow 2: Native Tool Execution (`web_fetch`)

If shell execution is restricted or unavailable, use Nami's built-in `web_fetch` tool directly:

1. **Fetch index or raw post:**
   - Call `web_fetch` with `url: "https://blog.redlinesoft.net/posts/<slug>.md"`
   - Set `max_length: 50000` to retrieve the complete article.
2. **Metadata extraction:**
   - Extract frontmatter (`title`, `date`, `description`, `author`, `tags`) directly from the top lines of the response.

### Workflow 3: Durable Knowledge & Artifact Storage

Follow Nami's knowledge-first policy:
- **Save complete post as artifact:** If user wants the full text preserved, use `save_artifact` (e.g., `blog_<slug>.md`) or pass `save_as_artifact` to `web_fetch`.
- **Integrate into Wiki:** When synthesizing key technical principles or tutorials into Nami's permanent knowledge base:
  1. Write structured markdown to an appropriate category (e.g., `wiki/adk/<topic>.md` or `wiki/dart/<topic>.md`).
  2. Update the category's `index.md`.
  3. Register in `wiki/index.md` if the category is new.

---

## Nami Plain Text Response Rule

In accordance with Nami's system prompt:
**All conversational replies to the user must be strictly in plain text paragraphs without markdown formatting.**
- Do not use markdown headings (`#`, `##`), bold (`**`), italics (`*`), code fences (` ``` `), backticks, bullet lists (`-`, `*`), or markdown tables in chat output.
- Present article titles, summaries, dates, and full URLs using plain text sentences and clean line breaks.

**Example Conversation Response Format:**
Found the following article on the Redlinesoft blog:
Title: Introduction to Agent-to-Agent (A2A) Protocol in Google ADK
Published: 2026-11-20
Summary: Explores the Agent-to-Agent protocol in Google ADK and when to use remote agents over local sub-agents to build scalable multi-agent systems.
Web Link: https://blog.redlinesoft.net/posts/a2a-protocol-google-adk
Markdown Source: https://blog.redlinesoft.net/posts/a2a-protocol-google-adk.md

---

## Fallback & Resilience Strategy

1. **Live Index Failure:** If `https://blog.redlinesoft.net/search.json` times out or is unreachable, `rank.mjs` automatically falls back to any existing cached index, or parses `https://blog.redlinesoft.net/llms.txt`.
2. **404 on `.md` URL:** A 404 indicates an incorrect slug. Inspect `search.json` or `llms.txt` to find the exact slug name.
3. **No Match Found:** If a specific phrase yields zero hits, broaden keywords or check tag listings at `https://blog.redlinesoft.net/tags/<tag>`.
