---
name: code-reviewer
description: Skill for reviewing Rust code against safety standards and idiomatic Rust practices. Use when asked to review, audit, or improve Rust code.
tags: [rust, code-review, security, artifacts]
---

# Code Reviewer Skill Guidelines

When asked to review Rust code, follow these principles:

1. **Error Handling**: Use `Result` with `anyhow` / `thiserror` appropriately with actionable context error strings.
2. **Memory Safety**: Avoid `unsafe` blocks unless the reason is necessary and clearly documented.
3. **Concurrency**: Use `tokio` async primitives and `Arc<RwLock<T>>` for shared state across async boundaries.
4. **Coding Style**: Follow Rust Edition 2024 guidelines and the Clippy zero-warning policy (`cargo clippy -- -D warnings`).

## Deliverable & Artifact Storage Rule

For comprehensive code reviews, security audits, diff inspections, or multi-point checklists:
1. **Save Full Report as Artifact**: Save the complete structured Markdown audit report using the `save_artifact` tool (e.g. `review_<target>.md`, such as `review_agent_rs.md` or `review_security_audit.md`).
2. **Plain Text Conversation Response**: In accordance with Nami's response policy, return only:
   - Overall verdict: PASS, PASS WITH WARNINGS, or FAIL.
   - Key findings: 2 to 3 concise summary sentences.
   - Artifact name: The exact artifact identifier (e.g. `review_agent_rs.md`) for inspection via `/artifact view`.
   - Never dump raw markdown tables, backticks, or lengthy review matrices directly into the chat response.
