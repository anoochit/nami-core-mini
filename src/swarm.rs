//! Autonomous Peer-to-Peer Multi-Agent Swarm Orchestrator for Nami
//!
//! Enables specialists (`coder`, `reviewer`, `tester`, `researcher`, `media`)
//! to collaborate in automated pipelines with review iteration gates before
//! presenting the final verified deliverable.

use crate::api_client::NamiApiClient;

/// Verdict returned by a reviewer specialist in a swarm pipeline.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SwarmVerdict {
    Approved,
    NeedsRevision(String),
}

/// Specification for a swarm pipeline run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SwarmSpec {
    pub task: String,
    pub pipeline: Vec<String>,
    pub max_rounds: u32,
}

impl Default for SwarmSpec {
    fn default() -> Self {
        Self {
            task: String::new(),
            pipeline: vec![
                "coder".to_string(),
                "reviewer".to_string(),
                "tester".to_string(),
            ],
            max_rounds: 3,
        }
    }
}

/// Tokenizes `/swarm "<task>" [--pipeline a,b,c] [--max-rounds N]`.
pub fn tokenize_swarm_args(input: &str) -> anyhow::Result<Option<SwarmSpec>> {
    let trimmed = input.trim();
    if trimmed.is_empty() || trimmed == "--help" || trimmed == "-h" || trimmed == "help" {
        return Ok(None);
    }

    let mut tokens = Vec::new();
    let mut current = String::new();
    let mut in_quote: Option<char> = None;
    let mut chars = trimmed.chars().peekable();

    while let Some(c) = chars.next() {
        match c {
            '\\' => {
                if let Some(next) = chars.next() {
                    current.push(next);
                }
            }
            '"' | '\'' => {
                if let Some(q) = in_quote {
                    if q == c {
                        in_quote = None;
                    } else {
                        current.push(c);
                    }
                } else {
                    in_quote = Some(c);
                }
            }
            ' ' | '\t' if in_quote.is_none() => {
                if !current.is_empty() {
                    tokens.push(current);
                    current = String::new();
                }
            }
            _ => current.push(c),
        }
    }
    if let Some(q) = in_quote {
        anyhow::bail!("Unterminated quote: missing closing {}", q);
    }
    if !current.is_empty() {
        tokens.push(current);
    }

    let mut task_parts = Vec::new();
    let mut pipeline = vec![
        "coder".to_string(),
        "reviewer".to_string(),
        "tester".to_string(),
    ];
    let mut max_rounds: u32 = 3;

    let mut idx = 0;
    while idx < tokens.len() {
        let tok = &tokens[idx];
        if tok == "--pipeline" {
            idx += 1;
            if idx >= tokens.len() {
                anyhow::bail!("Missing value for --pipeline");
            }
            pipeline = tokens[idx]
                .split(',')
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect();
        } else if let Some(val) = tok.strip_prefix("--pipeline=") {
            pipeline = val
                .split(',')
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect();
        } else if tok == "--max-rounds" {
            idx += 1;
            if idx >= tokens.len() {
                anyhow::bail!("Missing value for --max-rounds");
            }
            max_rounds = tokens[idx]
                .parse::<u32>()
                .map_err(|_| anyhow::anyhow!("Invalid number for --max-rounds: {}", tokens[idx]))?;
        } else if let Some(val) = tok.strip_prefix("--max-rounds=") {
            max_rounds = val
                .parse::<u32>()
                .map_err(|_| anyhow::anyhow!("Invalid number for --max-rounds: {}", val))?;
        } else if tok.starts_with('-') {
            anyhow::bail!("Unknown option: {}", tok);
        } else {
            task_parts.push(tok.clone());
        }
        idx += 1;
    }

    if task_parts.is_empty() {
        anyhow::bail!("Missing task description. Usage: /swarm \"<task>\" [--pipeline a,b,c] [--max-rounds N]");
    }
    if pipeline.is_empty() {
        anyhow::bail!("Pipeline must contain at least one specialist agent.");
    }
    if max_rounds < 1 {
        anyhow::bail!("--max-rounds must be at least 1");
    }

    let task = task_parts.join(" ");

    Ok(Some(SwarmSpec {
        task,
        pipeline,
        max_rounds,
    }))
}

/// Detects whether a reviewer stage requested revisions or approved the deliverable.
pub fn extract_swarm_verdict(text: &str) -> SwarmVerdict {
    // Check for <revision>...</revision>
    if let Some(start) = text.find("<revision>")
        && let Some(end) = text.find("</revision>")
        && end > start
    {
        let comment = text[start + 10..end].trim();
        return SwarmVerdict::NeedsRevision(comment.to_string());
    }

    // Check for <reject>...</reject>
    if let Some(start) = text.find("<reject>")
        && let Some(end) = text.find("</reject>")
        && end > start
    {
        let comment = text[start + 8..end].trim();
        return SwarmVerdict::NeedsRevision(comment.to_string());
    }

    SwarmVerdict::Approved
}

/// Constructs the prompt for a specific stage agent in a swarm pipeline.
pub fn build_swarm_stage_prompt(
    spec: &SwarmSpec,
    stage_agent: &str,
    stage_idx: usize,
    total_stages: usize,
    round: u32,
    previous_stage_output: Option<&str>,
    revision_feedback: Option<&str>,
) -> String {
    let mut prompt = String::new();

    prompt.push_str(&format!(
        "# Autonomous Multi-Agent Swarm [Stage {}/{}: `{}` | Round {}/{}]\n\n",
        stage_idx + 1,
        total_stages,
        stage_agent,
        round,
        spec.max_rounds
    ));

    prompt.push_str("## Overall Swarm Task\n");
    prompt.push_str(&spec.task);
    prompt.push_str("\n\n");

    if let Some(fb) = revision_feedback {
        prompt.push_str("## Required Revisions from Peer Reviewer\n");
        prompt.push_str("A specialist peer reviewed earlier changes and requested the following corrections:\n");
        prompt.push_str(fb);
        prompt.push_str("\n\nYou must explicitly address each of these points in your solution.\n\n");
    }

    if let Some(prev) = previous_stage_output {
        prompt.push_str("## Handoff from Previous Specialist\n");
        prompt.push_str(prev);
        prompt.push_str("\n\n");
    }

    prompt.push_str("## Specialist Role & Instructions\n");
    match stage_agent {
        "reviewer" => {
            prompt.push_str(
                "You are the Peer Reviewer in this swarm pipeline.\n\
                Thoroughly inspect the workspace changes and output from the previous specialist.\n\
                - If you find security issues, broken logic, compiler/lint warnings, or omissions, output your required fixes wrapped in `<revision>your detailed feedback</revision>`.\n\
                - If the deliverable meets quality and correctness standards, output `<approved>` and summarize your assessment.\n\
                Respond strictly in plain text paragraphs without markdown text formatting in your explanation.\n",
            );
        }
        "tester" => {
            prompt.push_str(
                "You are the QA and Test Engineer in this swarm pipeline.\n\
                Run the project's test suite or execute tools to verify workspace correctness.\n\
                Provide a concise plain text summary of the test verification outcomes.\n",
            );
        }
        "coder" => {
            prompt.push_str(
                "You are the Software Engineer in this swarm pipeline.\n\
                Implement the requested feature or fix in workspace files using available tools.\n\
                Ensure zero clippy warnings and clean colocated tests.\n",
            );
        }
        _ => {
            prompt.push_str(&format!(
                "You are the `{}` specialist in this swarm pipeline.\n\
                Perform your specialized discipline on the task and provide clear handoff notes for subsequent stages.\n",
                stage_agent
            ));
        }
    }

    prompt
}

/// Executes an autonomous swarm pipeline.
pub async fn run_swarm_pipeline(
    client: &mut NamiApiClient,
    spec: SwarmSpec,
) -> anyhow::Result<()> {
    tokio::select! {
        res = run_swarm_pipeline_inner(client, spec) => res,
        _ = tokio::signal::ctrl_c() => {
            println!("\n\nInterrupted (Ctrl-C). Stopping swarm pipeline. Workspace changes preserved.\n");
            let _ = client.new_session().await;
            Ok(())
        }
    }
}

async fn run_swarm_pipeline_inner(
    client: &mut NamiApiClient,
    spec: SwarmSpec,
) -> anyhow::Result<()> {
    println!();
    println!("  Starting Autonomous Multi-Agent Swarm Pipeline");
    println!("  Task:       {}", spec.task);
    println!("  Pipeline:   {}", spec.pipeline.join(" ➔ "));
    println!("  Max Rounds: {}", spec.max_rounds);
    println!();

    let mut current_round = 1;
    let mut revision_feedback: Option<String> = None;
    let mut previous_output: Option<String> = None;
    let total_stages = spec.pipeline.len();

    while current_round <= spec.max_rounds {
        let mut loop_back = false;

        for (stage_idx, stage_agent) in spec.pipeline.iter().enumerate() {
            println!("━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━");
            println!(
                "  🐝 Swarm Stage {}/{} [`{}`] (Round {}/{})",
                stage_idx + 1,
                total_stages,
                stage_agent,
                current_round,
                spec.max_rounds
            );
            println!("━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━");

            // Fresh session per stage to avoid context rot and cross-agent contamination
            client.new_session().await?;

            let prompt = build_swarm_stage_prompt(
                &spec,
                stage_agent,
                stage_idx,
                total_stages,
                current_round,
                previous_output.as_deref(),
                revision_feedback.as_deref(),
            );

            // Clear feedback once consumed by the first agent in the round
            if stage_idx == 0 {
                revision_feedback = None;
            }

            let response = client.run_stream(&prompt).await?;
            let (stats, answer) = crate::cli::render_stream_response(
                response,
                crate::config::DisplayOptions::all_enabled(),
            )
            .await;

            if let Some(line) = crate::cli::stats_line(&stats) {
                println!("\n{line}");
            }
            println!();

            // Check verdict if reviewer
            if stage_agent == "reviewer" {
                match extract_swarm_verdict(&answer) {
                    SwarmVerdict::NeedsRevision(comments) => {
                        println!(
                            "  🔄 Peer review requested revisions:\n     {}\n",
                            comments.lines().next().unwrap_or("See details above")
                        );
                        revision_feedback = Some(comments);
                        loop_back = true;
                        break;
                    }
                    SwarmVerdict::Approved => {
                        println!("  ✅ Peer review approved deliverable.");
                    }
                }
            }

            previous_output = Some(answer);
        }

        if loop_back {
            current_round += 1;
            if current_round <= spec.max_rounds {
                println!(
                    "  Looping back to pipeline start for round {}/{}...\n",
                    current_round, spec.max_rounds
                );
            }
        } else {
            println!(
                "\n🎉 Swarm pipeline successfully completed in {} round(s)!\n",
                current_round
            );
            break;
        }
    }

    if current_round > spec.max_rounds {
        println!(
            "\n⚠️ Reached maximum swarm rounds ({}) without unanimous peer approval.",
            spec.max_rounds
        );
        println!("  Current deliverable is preserved in workspace.\n");
    }

    client.new_session().await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_tokenize_swarm_args_default() {
        let spec = tokenize_swarm_args(r#""build authentication module""#)
            .unwrap()
            .unwrap();
        assert_eq!(spec.task, "build authentication module");
        assert_eq!(spec.pipeline, vec!["coder", "reviewer", "tester"]);
        assert_eq!(spec.max_rounds, 3);
    }

    #[test]
    fn test_tokenize_swarm_args_custom_pipeline() {
        let spec = tokenize_swarm_args(r#""deep research" --pipeline researcher,reviewer --max-rounds 2"#)
            .unwrap()
            .unwrap();
        assert_eq!(spec.task, "deep research");
        assert_eq!(spec.pipeline, vec!["researcher", "reviewer"]);
        assert_eq!(spec.max_rounds, 2);
    }

    #[test]
    fn test_tokenize_swarm_help() {
        assert!(tokenize_swarm_args("").unwrap().is_none());
        assert!(tokenize_swarm_args("--help").unwrap().is_none());
        assert!(tokenize_swarm_args("-h").unwrap().is_none());
    }

    #[test]
    fn test_extract_swarm_verdict() {
        let approval = "The implementation is sound. <approved>";
        assert_eq!(extract_swarm_verdict(approval), SwarmVerdict::Approved);

        let rejection = "Found a bug in auth. <revision>Fix null pointer in token validation</revision>";
        assert_eq!(
            extract_swarm_verdict(rejection),
            SwarmVerdict::NeedsRevision("Fix null pointer in token validation".into())
        );

        let reject_tag = "Critical security flaw. <reject>Sanitize user input</reject>";
        assert_eq!(
            extract_swarm_verdict(reject_tag),
            SwarmVerdict::NeedsRevision("Sanitize user input".into())
        );
    }
}
