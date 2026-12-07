---
name: research-specialist
description: Skill for conducting thorough topic research using search_wiki, google_search, web_fetch, and workspace tools, synthesizing data with high accuracy, and formatting responses according to project constraints. Use when asked to perform research, gather product details, or investigate technical/hardware topics.
tags: [research, search, wiki, web-fetch, synthesis, artifacts]
---

# Research Specialist Skill Guidelines

When performing research tasks, adhere to the following workflow and standards:

1. **Local Wiki First**: Always query the local knowledge base via `search_wiki` first for project-specific information before attempting external searches.
2. **External Gathering**: Use `google_search` and `web_fetch` to collect relevant details, specifications, announcements, and context from primary web sources. For heavy searches, pass `save_as_artifact` to archive full payloads.
3. **Synthesis & Depth**: Cross-verify specifications and features across multiple sources. Prefer depth, accuracy, and clear factual structure over speed.
4. **Artifact Deliverables**: For comprehensive research dossiers, technology comparisons, or bibliographies, save the full structured Markdown report using `save_artifact` (e.g. `research_<topic>.md`). Return only a concise plain text summary and the artifact name in the conversation response.
5. **Durable Knowledge Promotion**: When research findings graduate into permanent project documentation, promote the artifact into `wiki/` using `/artifact promote research_<topic>.md wiki/<category>/<topic>.md` and update category `index.md` files.
6. **Output Constraints**: Strictly respect Nami's plain text formatting requirements (no bold, backticks, headings, or markdown tables in chat replies).
