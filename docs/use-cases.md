# Practical Use Cases for Nami Mini

Nami Mini is designed for high-autonomy engineering, media production, research, and daemon automation. This document provides an overview of primary use cases, with links to detailed operational guides.

---

## Use Case Directory

For complete guides with step-by-step terminal sessions and configuration examples:

1. [**Autonomous Software Engineering & TDD**](use-cases/autonomous-software-engineering.md)
   - Architectural interviews via `/grill`.
   - Task decomposition plans via `/plan`.
   - Autonomous Ralph Wiggum bug-fixing loops via `/goal --until "<cmd>"`.
   - Automatic skill synthesis via `/goal --skill <name>`.
   - Multi-agent peer review pipelines via `/swarm --pipeline coder,reviewer,tester`.

2. [**Multimodal Content Production & Video Automation**](use-cases/multimodal-content-production.md)
   - End-to-end promotional and educational video generation.
   - High-res image generation via Imagen (`generate_image`).
   - Natural voiceover narration via Gemini Speech (`generate_tts`).
   - Synthwave/orchestral background music tracks via Lyria (`generate_music`).
   - Short motion video sequences via Veo (`generate_video`).
   - Automated FFmpeg assembly and audio ducking via `assemble_audio_video`.
   - Distribution copy generation for X, LinkedIn, and developer forums via `/post`.

3. [**Institutional Knowledge Curation & Skill Synthesis**](use-cases/institutional-knowledge-curation.md)
   - SQLite-backed Markdown wiki (`wiki/`) indexed at startup and queried via `search_wiki`.
   - Architecture Decision Records (ADRs) compiled through `/grill` and promoted via `/artifact promote`.
   - Automatic skill capture into `.skills/<name>/SKILL.md` to prevent repeated errors across sessions.

4. [**Deep Technical Research & Artifact Isolation**](use-cases/deep-research-and-artifacts.md)
   - Deep web and codebase research via the `researcher` specialist.
   - Comprehensive comparative reports saved as SQLite artifacts (`save_artifact`).
   - Strict Plain Text Policy prevents context window bloat and reduces inference costs.
   - Paged deliverable inspection with `/artifact list`, `/artifact view`, and `/artifact versions`.

5. [**Collaborative Book & Technical Documentation Publishing**](use-cases/multi-agent-publishing.md)
   - Multi-agent authoring pipeline powered by 8 specialized sub-agents in `nami.json`.
   - Structural outlining (`project_overview`), narrative writing (`content_writer`), fact-checking (`research_assistant`).
   - Runnable code generation with test verification (`code_example_generator`).
   - Mermaid diagram generation (`diagram_illustration`), style auditing (`editor_proofreader`).
   - Pandoc publishing to PDF, ePub, and HTML (`publishing_formatting`) with QA link/asset checking (`quality_assurance`).

6. [**Background Automation, Daemons & MCP Tool Integration**](use-cases/background-automation-and-mcp.md)
   - Running Nami as an always-on system daemon (`nami serve`).
   - Axum 0.8 REST API and Server-Sent Events (SSE) streaming at `/api/runs`.
   - Nightly scheduled repository audits and maintenance via `/api/cron`.
   - Model Context Protocol (MCP) stdio and HTTP server tool integration.
   - Directory sandboxing and path confinement via `WorkspaceGuard`.

---

## Quick Reference: Choosing the Right Tool

| Need | Recommended Command | Primary Benefit |
| ---- | ------------------- | --------------- |
| Clarify complex requirements | `/grill "<topic>"` | Prevents scope creep and ambiguous code changes. |
| Break down a large task | `/plan "<task>"` | Creates a step-by-step implementation guide before editing files. |
| Fix a bug with a known test | `/goal "<task>" --until "<cmd>"` | Deterministic loop that stops only when the test passes. |
| Quality audit before merging | `/swarm "<task>" --pipeline coder,reviewer,tester` | Independent peer review gates with automatic revision loops. |
| Generate images, audio, video | `/media "<prompt>"` | Parallel asset generation assembled with FFmpeg into MP4. |
| Search project facts | `/wiki "<query>"` | Fast local SQLite retrieval with zero web latency or external leaks. |
| Store large reports or logs | `save_artifact` / `/artifact` | Keeps conversation context clean, responsive, and affordable. |
| Headless API and Web UI | `cargo run -- serve --port 8080` | Multi-user web access and automated background execution. |
