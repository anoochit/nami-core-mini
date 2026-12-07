//! Automated Skill Synthesis Engine for Nami
//!
//! Synthesizes procedural lessons and workflows learned from successfully solved
//! tasks (e.g. completed `/goal` loops) into structured, durable skills
//! under `.skills/<skill-name>/SKILL.md`.

use std::path::{Path, PathBuf};

/// In-memory representation of a synthesized skill.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkillDraft {
    pub name: String,
    pub description: String,
    pub tags: Vec<String>,
    pub instructions: String,
}

/// Converts arbitrary text into a clean kebab-case slug for skill folder naming.
pub fn slugify_skill_name(name: &str) -> String {
    let mut slug = String::new();
    let mut last_dash = false;
    for c in name.chars() {
        if c.is_ascii_alphanumeric() {
            slug.push(c.to_ascii_lowercase());
            last_dash = false;
        } else if (c == '-' || c == '_' || c.is_whitespace()) && !last_dash && !slug.is_empty() {
            slug.push('-');
            last_dash = true;
        }
    }
    if slug.ends_with('-') {
        slug.pop();
    }
    if slug.is_empty() {
        "custom-skill".to_string()
    } else {
        slug
    }
}

/// Formats a `SkillDraft` into a valid `SKILL.md` with YAML frontmatter.
pub fn format_skill_md(skill: &SkillDraft) -> String {
    let tags_str = if skill.tags.is_empty() {
        "[]".to_string()
    } else {
        format!("[{}]", skill.tags.join(", "))
    };

    format!(
        "---\nname: {}\ndescription: {}\ntags: {}\n---\n\n{}\n",
        skill.name,
        skill.description.trim(),
        tags_str,
        skill.instructions.trim()
    )
}

/// Parses synthesized LLM text output into a `SkillDraft`.
/// Strips markdown fences if present and parses frontmatter.
pub fn parse_skill_synthesis_response(
    raw_text: &str,
    fallback_name: Option<&str>,
) -> anyhow::Result<SkillDraft> {
    let mut text = raw_text.trim();

    // Strip markdown code fences if wrapped in ```markdown ... ``` or ``` ... ```
    if let Some(stripped) = text.strip_prefix("```markdown") {
        text = stripped;
    } else if let Some(stripped) = text.strip_prefix("```") {
        text = stripped;
    }
    if let Some(stripped) = text.strip_suffix("```") {
        text = stripped;
    }
    let text = text.trim();

    if !text.starts_with("---") {
        let name = fallback_name
            .map(slugify_skill_name)
            .unwrap_or_else(|| "learned-skill".to_string());
        return Ok(SkillDraft {
            name,
            description: "Automatically synthesized skill from autonomous execution".to_string(),
            tags: vec!["autonomous".to_string()],
            instructions: text.to_string(),
        });
    }

    let rest = &text[3..];
    let end_idx = rest.find("\n---").ok_or_else(|| {
        anyhow::anyhow!("Malformed skill frontmatter: missing closing --- delimiter")
    })?;

    let frontmatter = &rest[..end_idx];
    let body = rest[end_idx + 4..].trim();

    let mut name = None;
    let mut description = None;
    let mut tags = Vec::new();

    for line in frontmatter.lines() {
        let line = line.trim();
        if let Some(val) = line.strip_prefix("name:") {
            let n = val.trim().trim_matches('"').trim_matches('\'');
            if !n.is_empty() {
                name = Some(slugify_skill_name(n));
            }
        } else if let Some(val) = line.strip_prefix("description:") {
            let d = val.trim().trim_matches('"').trim_matches('\'');
            if !d.is_empty() {
                description = Some(d.to_string());
            }
        } else if let Some(val) = line.strip_prefix("tags:") {
            let raw_tags = val.trim().trim_matches('[').trim_matches(']');
            for tag in raw_tags.split(',') {
                let t = tag.trim().trim_matches('"').trim_matches('\'');
                if !t.is_empty() {
                    tags.push(t.to_string());
                }
            }
        }
    }

    let final_name = name
        .or_else(|| fallback_name.map(slugify_skill_name))
        .unwrap_or_else(|| "learned-skill".to_string());

    let final_description = description
        .unwrap_or_else(|| "Learned skill synthesized from autonomous execution".to_string());

    Ok(SkillDraft {
        name: final_name,
        description: final_description,
        tags,
        instructions: body.to_string(),
    })
}

/// Saves a synthesized skill to `.skills/<name>/SKILL.md`.
pub fn save_skill_to_dir(skills_dir: &Path, skill: &SkillDraft) -> anyhow::Result<PathBuf> {
    let skill_folder = skills_dir.join(&skill.name);
    std::fs::create_dir_all(&skill_folder)?;
    let skill_file = skill_folder.join("SKILL.md");
    let content = format_skill_md(skill);
    std::fs::write(&skill_file, content)?;
    Ok(skill_file)
}

/// Constructs the prompt for Nami to synthesize lessons learned from a completed task.
pub fn build_skill_synthesis_prompt(
    goal: &str,
    verification: &str,
    solution_summary: &str,
    suggested_name: Option<&str>,
) -> String {
    let name_hint = suggested_name.map_or_else(
        || "Suggest a clear, concise kebab-case name for this skill.".to_string(),
        |n| format!("Use the skill name `{}`.", slugify_skill_name(n)),
    );

    format!(
r#"You are a Senior AI Systems Architect synthesizing a learned skill from a successfully solved autonomous task.

## Task Goal
{goal}

## Verification Pass Gate
{verification}

## Solution Execution Summary
{solution_summary}

## Instructions
1. Extract the repeatable workflow, architectural invariants, and verification steps.
2. {name_hint}
3. Format your response EXACTLY with the YAML frontmatter and Markdown body shown below:

---
name: <slug>
description: <One concise sentence explaining what this skill does and when to use it>
tags: [<tag1>, <tag2>]
---

# <Skill Title>

## When to Apply
<Concise trigger conditions>

## Step-by-Step Procedure
1. <Step 1>
2. <Step 2>

## Verification & Error Recovery
- <Verification check>
- <Common failure points and fixes>
"#
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_slugify_skill_name() {
        assert_eq!(slugify_skill_name("Fix Auth Token"), "fix-auth-token");
        assert_eq!(slugify_skill_name("   hello___world--- "), "hello-world");
        assert_eq!(slugify_skill_name("Rust 2024 Edition"), "rust-2024-edition");
        assert_eq!(slugify_skill_name("!@#$%^"), "custom-skill");
    }

    #[test]
    fn test_format_and_parse_skill_roundtrip() {
        let draft = SkillDraft {
            name: "refactor-sql-driver".to_string(),
            description: "Refactor SQLite queries to use prepared statements.".to_string(),
            tags: vec!["sqlite".to_string(), "rust".to_string()],
            instructions: "# Refactor Guide\n\n1. Inspect queries.\n2. Parameterize.".to_string(),
        };

        let formatted = format_skill_md(&draft);
        assert!(formatted.starts_with("---\nname: refactor-sql-driver\n"));

        let parsed = parse_skill_synthesis_response(&formatted, None).unwrap();
        assert_eq!(parsed.name, "refactor-sql-driver");
        assert_eq!(parsed.description, draft.description);
        assert_eq!(parsed.tags, vec!["sqlite", "rust"]);
        assert!(parsed.instructions.contains("Refactor Guide"));
    }

    #[test]
    fn test_parse_skill_with_markdown_fences() {
        let raw = r#"```markdown
---
name: "deploy-pipeline"
description: "Deploy microservice to Cloud Run."
tags: [cloud, deploy]
---

# Deploy Pipeline
Run `gcloud run deploy`.
```"#;

        let parsed = parse_skill_synthesis_response(raw, Some("default-name")).unwrap();
        assert_eq!(parsed.name, "deploy-pipeline");
        assert_eq!(parsed.description, "Deploy microservice to Cloud Run.");
        assert_eq!(parsed.tags, vec!["cloud", "deploy"]);
        assert!(parsed.instructions.contains("Deploy Pipeline"));
    }

    #[test]
    fn test_save_skill_to_dir() {
        let temp_dir = std::env::temp_dir().join(format!("nami_test_skill_{}", uuid::Uuid::new_v4()));
        let draft = SkillDraft {
            name: "test-skill".to_string(),
            description: "A test skill description".to_string(),
            tags: vec!["test".to_string()],
            instructions: "# Test Skill\n\nDo something useful.".to_string(),
        };

        let saved_path = save_skill_to_dir(&temp_dir, &draft).unwrap();
        assert!(saved_path.is_file());
        assert_eq!(saved_path.file_name().unwrap(), "SKILL.md");

        let content = std::fs::read_to_string(&saved_path).unwrap();
        assert!(content.contains("name: test-skill"));

        let _ = std::fs::remove_dir_all(&temp_dir);
    }
}
