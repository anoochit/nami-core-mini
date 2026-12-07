//! REPL CLI mode for Nami Mini (HTTP client)

use adk_rust::{Event, EventTextDeltas, Part, UsageMetadata};
use futures::StreamExt;
use serde_json::Value;
use std::collections::HashMap;
use std::io::{self, BufRead, Write};
use std::time::{Duration, Instant};

use crate::api_client::{NamiApiClient, SseParser};

#[derive(PartialEq, Clone, Copy)]
enum Section {
    None,
    Thinking,
    Answer,
    Tool,
}

/// Print a section header on its own line, preceded by a blank line
/// (except before the very first output). Content follows on the next line.
fn print_section_header(label: &str, first_output: &mut bool) {
    if *first_output {
        print!("\n{label}:\n\n");
        *first_output = false;
    } else {
        print!("\n{label}:\n\n");
    }
    io::stdout().flush().ok();
}

/// Token totals for a turn (summed across all model calls in the turn)
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct TokenTotals {
    pub prompt: i64,
    pub output: i64,
    pub thinking: i64,
    pub total: i64,
}

/// Turn metrics displayed after answer in chat mode: model thinking time and token usage
#[derive(Debug, Default)]
pub struct TurnStats {
    /// Thinking duration for the turn — sum of thinking phases when measured,
    /// or time from stream start to first output as fallback when model emits no thinking
    thought: Duration,
    /// true when `thought` duration is available to display
    thinking_seen: bool,
    /// `None` when provider returns no usage metadata
    tokens: Option<TokenTotals>,
}

impl TokenTotals {
    /// Add the turn's usage into a session accumulator.
    ///
    /// Field-wise addition mirrors `TurnTracker::finish`: provider totals are
    /// summed per model call, so a session total is the sum of per-turn totals.
    fn accumulate(&mut self, other: &TokenTotals) {
        self.prompt += other.prompt;
        self.output += other.output;
        self.thinking += other.thinking;
        self.total += other.total;
    }

    /// Displayed grand total: `total` when the provider reports it, otherwise
    /// the sum of the three component fields (same fallback as `stats_line`).
    fn reported_total(&self) -> i64 {
        if self.total > 0 {
            self.total
        } else {
            self.prompt + self.output + self.thinking
        }
    }
}

/// Formats the `/stats` session report — one string per output line
fn session_stats_report(turns: u32, tokens: &TokenTotals) -> Vec<String> {
    vec![
        "Session token usage:".to_string(),
        format!("  turns     {}", turns),
        format!("  prompt    {}", fmt_int(tokens.prompt)),
        format!("  output    {}", fmt_int(tokens.output)),
        format!("  thinking  {}", fmt_int(tokens.thinking)),
        format!("  total     {}", fmt_int(tokens.reported_total())),
    ]
}

/// Tracks timing and token usage during a turn stream
struct TurnTracker {
    stats: TurnStats,
    /// Usage stored by event id: partial chunks for the same model call share an id,
    /// so the latest overwrites previous ones before final summation
    usage_by_event: HashMap<String, UsageMetadata>,
    /// Start instant of an open thinking phase (`None` if not currently thinking)
    thinking_started: Option<Instant>,
    /// First output of the turn (answer or tool call) used as thinking time fallback
    first_output_at: Option<Instant>,
}

impl TurnTracker {
    fn new() -> Self {
        Self {
            stats: TurnStats::default(),
            usage_by_event: HashMap::new(),
            thinking_started: None,
            first_output_at: None,
        }
    }

    /// Record event usage (skipped if provider sends no usage)
    fn on_event(&mut self, event: &Event) {
        if let Some(usage) = &event.llm_response.usage_metadata {
            self.usage_by_event.insert(event.id.clone(), usage.clone());
        }
    }

    /// Start timing thinking phase when first thinking delta arrives
    fn on_thinking(&mut self, now: Instant) {
        if self.thinking_started.is_none() {
            self.thinking_started = Some(now);
            self.stats.thinking_seen = true;
        }
    }

    /// Close thinking phase when output (answer or tool call) follows —
    /// tool execution time is excluded from thinking time
    fn on_output(&mut self, now: Instant) {
        if self.first_output_at.is_none() {
            self.first_output_at = Some(now);
        }
        self.close_thinking_phase(now);
    }

    /// Accumulate any active thinking phase into `thought`
    fn close_thinking_phase(&mut self, now: Instant) {
        if let Some(started) = self.thinking_started.take() {
            self.stats.thought += now.saturating_duration_since(started);
        }
    }

    /// Close remaining thinking phase and summarize token usage for all events
    ///
    /// `started` is the stream start instant — used as fallback thinking duration when
    /// thinking cannot be measured directly (e.g. model emits no thinking deltas)
    fn finish(&mut self, started: Instant, now: Instant) {
        self.close_thinking_phase(now);
        if self.stats.thought.is_zero()
            && let Some(first_output) = self.first_output_at
        {
            self.stats.thought = first_output.saturating_duration_since(started);
            self.stats.thinking_seen = true;
        }
        if self.usage_by_event.is_empty() {
            return;
        }

        let mut totals = TokenTotals::default();
        for usage in self.usage_by_event.values() {
            totals.prompt += i64::from(usage.prompt_token_count);
            totals.output += i64::from(usage.candidates_token_count);
            totals.thinking += i64::from(usage.thinking_token_count.unwrap_or(0));
            totals.total += i64::from(usage.total_token_count);
        }
        self.stats.tokens = Some(totals);
    }
}

/// Formats summary line "thought time + token count" — returns `None` when nothing to display
///
/// Example output: `💭 thought 1.8s · tokens 1,240 (prompt 900 · output 160 · thinking 180)`
pub fn stats_line(stats: &TurnStats) -> Option<String> {
    let mut parts: Vec<String> = Vec::new();

    if stats.thinking_seen {
        parts.push(format!("💭 thought {}", format_duration(stats.thought)));
    }

    if let Some(tokens) = stats.tokens {
        let mut breakdown = Vec::new();
        if tokens.prompt > 0 {
            breakdown.push(format!("prompt {}", fmt_int(tokens.prompt)));
        }
        if tokens.output > 0 {
            breakdown.push(format!("output {}", fmt_int(tokens.output)));
        }
        if tokens.thinking > 0 {
            breakdown.push(format!("thinking {}", fmt_int(tokens.thinking)));
        }

        let total = if tokens.total > 0 {
            tokens.total
        } else {
            tokens.prompt + tokens.output + tokens.thinking
        };
        if total > 0 {
            parts.push(if breakdown.is_empty() {
                format!("tokens {}", fmt_int(total))
            } else {
                format!("tokens {} ({})", fmt_int(total), breakdown.join(" · "))
            });
        }
    }

    if parts.is_empty() {
        None
    } else {
        Some(parts.join(" · "))
    }
}

/// Duration formatting: milliseconds when < 1 second, else decimal seconds to 1 decimal place
fn format_duration(duration: Duration) -> String {
    if duration.as_millis() < 1000 {
        format!("{}ms", duration.as_millis())
    } else {
        format!("{:.1}s", duration.as_secs_f64())
    }
}

/// Format integer with thousands commas, e.g., `1240` → `1,240`
fn fmt_int(value: i64) -> String {
    let digits = value.abs().to_string();
    let mut grouped = String::with_capacity(digits.len() + digits.len() / 3);
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            grouped.push(',');
        }
        grouped.push(digit);
    }
    if value < 0 {
        format!("-{grouped}")
    } else {
        grouped
    }
}

/// Summarize tool response into lines for the `tool:` section
///
/// - `error` (Nami tool convention) → `❌` line
/// - `outputs` (media tools: artifact + bytes + duration) → `✅` line + artifact names
/// - other → `✅` line + short JSON (truncated at 160 chars)
fn tool_result_lines(name: &str, response: &Value) -> Vec<String> {
    if let Some(err) = response.get("error").and_then(Value::as_str) {
        return vec![format!("❌ {name}: {}", truncate_line(err, 200))];
    }

    if let Some(outputs) = response.get("outputs").and_then(Value::as_array) {
        let mut lines = vec![format!("✅ {name}")];
        for output in outputs {
            let artifact = output
                .get("artifact")
                .and_then(Value::as_str)
                .unwrap_or("?");
            let mut meta: Vec<String> = Vec::new();
            if let Some(version) = output.get("version").and_then(Value::as_i64) {
                meta.push(format!("v{version}"));
            }
            if let Some(bytes) = output.get("bytes").and_then(Value::as_u64) {
                meta.push(fmt_bytes(bytes));
            }
            if let Some(secs) = output.get("duration_seconds").and_then(Value::as_f64) {
                meta.push(format!("{secs:.1}s"));
            }
            if let Some(file) = output.get("file").and_then(Value::as_str) {
                meta.push(format!("saved to {file}"));
            }
            if meta.is_empty() {
                lines.push(format!("  {artifact}"));
            } else {
                lines.push(format!("  {artifact} ({})", meta.join(" · ")));
            }
        }
        return lines;
    }

    let text = if let Some(s) = response.as_str() {
        s.to_string()
    } else {
        response.to_string()
    };
    vec![format!("✅ {name}: {}", truncate_line(&text, 160))]
}

/// Format progress chunk to single line: trim + newlines → spaces
///
/// Example: `"still rendering — 30s elapsed\n"` → `"… still rendering — 30s elapsed"`
fn format_progress_chunk(text: &str) -> String {
    let flat = text.replace(['\n', '\r'], " ");
    format!(
        "… {}",
        flat.split_whitespace().collect::<Vec<_>>().join(" ")
    )
}

/// Truncate long line: collapse whitespace and truncate at `max` characters (char boundary)
fn truncate_line(text: &str, max: usize) -> String {
    let flat = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if flat.chars().count() <= max {
        flat
    } else {
        let cut: String = flat.chars().take(max).collect();
        format!("{cut}…")
    }
}

/// Human-readable file size: B / KB / MB
fn fmt_bytes(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = 1024.0 * 1024.0;
    if bytes < 1024 {
        format!("{bytes} B")
    } else if bytes < 1024 * 1024 {
        format!("{:.1} KB", bytes as f64 / KB)
    } else {
        format!("{:.1} MB", bytes as f64 / MB)
    }
}

use crate::config::DisplayOptions;

/// Render streamed SSE events from an HTTP response to stdout.
/// Configured via [`DisplayOptions`] to show/hide thinking, tool calls, and tool results.
///
/// Returns [`TurnStats`] for the turn (thinking duration + token count) for caller display
pub async fn render_stream_response(
    response: reqwest::Response,
    display: DisplayOptions,
) -> (TurnStats, String) {
    let mut bytes_stream = response.bytes_stream();
    let mut parser = SseParser::new();
    let mut text_deltas = EventTextDeltas::default();
    let mut tracker = TurnTracker::new();
    let started = Instant::now();
    let mut section = Section::None;
    let mut first_output = true;
    let mut accumulated_answer = String::new();

    while let Some(chunk_res) = bytes_stream.next().await {
        let chunk = match chunk_res {
            Ok(c) => c,
            Err(e) => {
                eprintln!("\n[error] Stream error: {}", e);
                tracker.finish(started, Instant::now());
                return (tracker.stats, accumulated_answer);
            }
        };

        let events = parser.push_bytes(&chunk);
        for evt in events {
            if let Some(msg) = &evt.llm_response.error_message
                && !msg.is_empty()
            {
                eprintln!("\n[error] {}", msg);
                tracker.finish(started, Instant::now());
                return (tracker.stats, accumulated_answer);
            }

            tracker.on_event(&evt);
            let now = Instant::now();

            let evt = text_deltas.push(&evt);

            // Tool progress chunk (e.g. video render) — rendered directly in tool section
            // without modifying stats (no usage / no output timing)
            if evt.tool_progress_stream().is_some() {
                if (display.show_tool_call || display.show_tool_result)
                    && let Some(content) = evt.content()
                {
                    for part in &content.parts {
                        if let Part::Text { text } = part
                            && !text.is_empty()
                        {
                            if section != Section::Tool {
                                print_section_header("🛠️ tool", &mut first_output);
                                section = Section::Tool;
                            }
                            println!("{}", format_progress_chunk(text));
                            io::stdout().flush().ok();
                        }
                    }
                }
                continue;
            }

            if let Some(content) = evt.content() {
                for part in &content.parts {
                    match part {
                        Part::Text { text } if !text.is_empty() => {
                            accumulated_answer.push_str(text);
                            tracker.on_output(now);
                            if display.show_answer && section != Section::Answer {
                                print_section_header("💬 answer", &mut first_output);
                                section = Section::Answer;
                            }
                            print!("{text}");
                            io::stdout().flush().ok();
                        }
                        Part::Thinking { thinking, .. } if !thinking.is_empty() => {
                            tracker.on_thinking(now);
                            if display.show_thinking {
                                if section != Section::Thinking {
                                    print_section_header("🤔 thinking", &mut first_output);
                                    section = Section::Thinking;
                                }
                                print!("{thinking}");
                                io::stdout().flush().ok();
                            }
                        }
                        Part::FunctionCall { name, args, .. } => {
                            // Partial event of model stream — final (non-partial) event will
                            // carry same call, so print only on committed event
                            if evt.llm_response.partial {
                                continue;
                            }
                            tracker.on_output(now);
                            if display.show_tool_call {
                                if section != Section::Tool {
                                    print_section_header("🛠️ tool", &mut first_output);
                                    section = Section::Tool;
                                }
                                println!("🔧 {name}({args})");
                                io::stdout().flush().ok();
                            }
                        }
                        // Tool result (media: path + metadata, other: short JSON)
                        Part::FunctionResponse {
                            function_response, ..
                        } => {
                            if evt.llm_response.partial {
                                continue;
                            }
                            tracker.on_output(now);
                            if display.show_tool_result {
                                if section != Section::Tool {
                                    print_section_header("🛠️ tool", &mut first_output);
                                    section = Section::Tool;
                                }
                                for line in tool_result_lines(
                                    &function_response.name,
                                    &function_response.response,
                                ) {
                                    println!("{line}");
                                }
                                io::stdout().flush().ok();
                            }
                        }
                        _ => {}
                    }
                }
            }
        }
    }

    tracker.finish(started, Instant::now());
    (tracker.stats, accumulated_answer)
}

/// Expands a custom slash command from `config.commands`.
///
/// Returns `Some(expanded_prompt)` if `cmd_name` matches a configured shortcut.
/// Supports optional `{args}` placeholder in template, or appends args on a new line.
pub fn expand_custom_command(commands: &HashMap<String, String>, line: &str) -> Option<String> {
    if !line.starts_with('/') {
        return None;
    }
    let rest = line[1..].trim();
    if rest.is_empty() {
        return None;
    }
    let mut parts = rest.splitn(2, char::is_whitespace);
    let cmd_name = parts.next()?;
    let args = parts.next().unwrap_or("").trim();

    let template = commands.get(cmd_name)?;

    if template.contains("{args}") {
        Some(template.replace("{args}", args))
    } else if !args.is_empty() {
        Some(format!("{template}\n\nContext: {args}"))
    } else {
        Some(template.clone())
    }
}

/// Lists auto-loaded skills exactly the way the agent loads them:
/// `load_skill_index(root)` walks `.skills/`, `.claude/skills/`, and convention
/// files (`AGENTS.md`, `CLAUDE.md`, ...) — the same call `with_auto_skills()`
/// makes at agent build time. Returns one display line per skill, in index
/// order (sorted by name).
pub fn list_skills(root: &std::path::Path) -> anyhow::Result<Vec<String>> {
    let index = adk_rust::skill::load_skill_index(root)
        .map_err(|e| anyhow::anyhow!("Failed to load skill index from {:?}: {e}", root))?;
    Ok(index
        .skills()
        .iter()
        .map(|skill| {
            let mut line = format!("{} - {}", skill.name, truncate_line(&skill.description, 70));
            if !skill.tags.is_empty() {
                line.push_str(&format!(" [{}]", skill.tags.join(", ")));
            }
            line
        })
        .collect())
}

/// Checks if a slash command is a built-in REPL command.
pub fn is_builtin_command(line: &str) -> bool {
    let cmd = line.split_whitespace().next().unwrap_or("");
    matches!(
        cmd,
        "exit"
            | "quit"
            | "/exit"
            | "/quit"
            | "/new"
            | "/session"
            | "/stats"
            | "/skills"
            | "/help"
            | "/grill"
            | "/plan"
            | "/goal"
            | "/swarm"
            | "/artifact"
            | "/agent"
    )
}

/// Commands parsed from `/agent <subcommand>`.
#[derive(Debug, PartialEq, Eq)]
pub enum AgentCliCommand {
    List,
    Reload,
    Add(crate::config::SubAgentConfig),
    Help,
}

/// Tokenizes a string respecting quotes for CLI slash command arguments.
pub fn tokenize_words_with_quotes(input: &str) -> anyhow::Result<Vec<String>> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Ok(Vec::new());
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
        anyhow::bail!("Unterminated quote: missing closing {q}");
    }
    if !current.is_empty() {
        tokens.push(current);
    }
    Ok(tokens)
}

/// Tokenizes `/agent [list|reload|add <name> "<instruction>" ...]`.
pub fn tokenize_agent_args(input: &str) -> anyhow::Result<AgentCliCommand> {
    let tokens = tokenize_words_with_quotes(input)?;
    if tokens.is_empty() {
        return Ok(AgentCliCommand::List);
    }

    match tokens[0].to_lowercase().as_str() {
        "list" | "ls" => Ok(AgentCliCommand::List),
        "reload" => Ok(AgentCliCommand::Reload),
        "help" | "--help" | "-h" => Ok(AgentCliCommand::Help),
        "add" | "new" | "create" => {
            if tokens.len() < 2 {
                anyhow::bail!(
                    "Missing agent name. Usage: /agent add <name> \"<instruction>\" [--description \"<desc>\"] [--tools a,b,...]"
                );
            }
            let name = tokens[1].clone();
            let mut instruction: Option<String> = None;
            let mut description: Option<String> = None;
            let mut tools: Vec<crate::config::AgentTool> = Vec::new();
            let mut provider: Option<String> = None;
            let mut model: Option<String> = None;

            let mut idx = 2;
            while idx < tokens.len() {
                let tok = &tokens[idx];
                if tok == "--instruction" {
                    idx += 1;
                    if idx >= tokens.len() {
                        anyhow::bail!("Missing value for --instruction");
                    }
                    instruction = Some(tokens[idx].clone());
                } else if let Some(val) = tok.strip_prefix("--instruction=") {
                    instruction = Some(val.to_string());
                } else if tok == "--description" || tok == "--desc" {
                    idx += 1;
                    if idx >= tokens.len() {
                        anyhow::bail!("Missing value for --description");
                    }
                    description = Some(tokens[idx].clone());
                } else if let Some(val) = tok
                    .strip_prefix("--description=")
                    .or_else(|| tok.strip_prefix("--desc="))
                {
                    description = Some(val.to_string());
                } else if tok == "--tools" {
                    idx += 1;
                    if idx >= tokens.len() {
                        anyhow::bail!("Missing value for --tools");
                    }
                    for t in tokens[idx].split(',') {
                        let t_trim = t.trim();
                        if !t_trim.is_empty() {
                            tools.push(crate::config::AgentTool::parse(t_trim)?);
                        }
                    }
                } else if let Some(val) = tok.strip_prefix("--tools=") {
                    for t in val.split(',') {
                        let t_trim = t.trim();
                        if !t_trim.is_empty() {
                            tools.push(crate::config::AgentTool::parse(t_trim)?);
                        }
                    }
                } else if tok == "--provider" {
                    idx += 1;
                    if idx >= tokens.len() {
                        anyhow::bail!("Missing value for --provider");
                    }
                    provider = Some(tokens[idx].clone());
                } else if let Some(val) = tok.strip_prefix("--provider=") {
                    provider = Some(val.to_string());
                } else if tok == "--model" {
                    idx += 1;
                    if idx >= tokens.len() {
                        anyhow::bail!("Missing value for --model");
                    }
                    model = Some(tokens[idx].clone());
                } else if let Some(val) = tok.strip_prefix("--model=") {
                    model = Some(val.to_string());
                } else if tok.starts_with('-') {
                    anyhow::bail!("Unknown option: {tok}");
                } else if instruction.is_none() {
                    instruction = Some(tok.clone());
                } else {
                    anyhow::bail!("Unexpected argument: {tok}");
                }
                idx += 1;
            }

            let instruction = instruction.ok_or_else(|| {
                anyhow::anyhow!(
                    "Missing instruction. Usage: /agent add <name> \"<instruction>\" [--description \"<desc>\"] [--tools a,b,...]"
                )
            })?;

            Ok(AgentCliCommand::Add(crate::config::SubAgentConfig {
                name,
                description,
                instruction,
                tools,
                provider,
                model,
                disabled: false,
            }))
        }
        other => {
            anyhow::bail!("Unknown /agent subcommand '{other}'. Available: list, add, reload, help")
        }
    }
}

/// Runs interactive REPL, reads lines from stdin and sends requests via NamiApiClient
pub async fn run_repl(
    client: &mut NamiApiClient,
    config: &mut crate::config::NamiConfig,
    artifacts: Option<std::sync::Arc<dyn adk_artifact::ArtifactService>>,
) -> anyhow::Result<()> {
    println!();
    println!("  Nami - ({})", client.app_name());
    println!("  Type a message to chat. Type 'exit' to quit or '/help' for options.");
    println!();

    let mut grill_session = crate::grill::GrillSessionState::default();
    // Session-scoped token usage across chat turns — fed by the main loop's
    // TurnStats only (grill/plan/goal/swarm render their own streams internally),
    // and reset by `/new` so the counter follows the current session.
    let mut session_tokens = TokenTotals::default();
    let mut session_turns: u32 = 0;

    let (tx, mut rx) = tokio::sync::mpsc::channel::<String>(32);
    std::thread::spawn(move || {
        let stdin = io::stdin();
        let mut lines = stdin.lock().lines();
        while let Some(Ok(line)) = lines.next() {
            if tx.blocking_send(line).is_err() {
                break;
            }
        }
    });

    loop {
        print!("> ");
        io::stdout().flush().ok();

        let Some(line) = rx.recv().await else { break };
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }

        if matches!(trimmed, "exit" | "quit" | "/exit" | "/quit") {
            println!("\nGoodbye.\n");
            break;
        }

        if trimmed == "/new" {
            grill_session.active = false;
            session_tokens = TokenTotals::default();
            session_turns = 0;
            match client.new_session().await {
                Ok(_) => println!("Switched to new session: {}\n", client.session_id()),
                Err(e) => eprintln!("Failed to create new session: {}\n", e),
            }
            continue;
        }

        if trimmed == "/session" {
            println!("URL:        {}", client.base_url());
            println!("App Name:   {}", client.app_name());
            println!("Session ID: {}\n", client.session_id());
            println!("Provider:   {}", config.provider);
            println!("Model:      {}", config.model);
            continue;
        }

        if trimmed == "/stats" {
            if session_turns == 0 {
                println!("No token usage recorded in this session yet.\n");
            } else {
                for line in session_stats_report(session_turns, &session_tokens) {
                    println!("{line}");
                }
                println!();
            }
            continue;
        }

        if trimmed == "/help" {
            println!("Commands:");
            println!("  /new      - Start a new conversation session");
            println!("  /session  - Show current session info");
            println!("  /stats    - Show session token usage (prompt, output, thinking)");
            println!("  /skills   - List auto-loaded skills (.skills/)");
            println!(
                "  /grill    - Interview to clarify requirements and save a user:grill_<topic>.md artifact"
            );
            println!(
                "  /plan     - Generate structured implementation plan in a user:plan_<topic>.md artifact"
            );
            println!("  /goal     - Run autonomous Ralph Wiggum development loop");
            println!("  /swarm    - Run autonomous peer-to-peer multi-agent swarm pipeline");
            println!("  /agent    - Manage dynamic specialist agents (list, add, reload)");
            println!("  /artifact - List, view, promote, or clean generated artifacts");
            println!("  /help     - Show this help message");
            println!("  exit      - Exit Nami");
            if !config.commands.is_empty() {
                println!();
                println!("Custom Shortcuts (nami.json):");
                for (name, template) in &config.commands {
                    println!("  /{:<8} - {}", name, template);
                }
            }
            println!();
            continue;
        }

        if trimmed == "/grill" || trimmed.starts_with("/grill ") {
            let rest = trimmed.strip_prefix("/grill").unwrap().trim();
            match crate::grill::tokenize_grill_args(rest) {
                Ok(crate::grill::GrillCommand::Help) => {
                    println!("Grilling Interview Commands:");
                    println!(
                        "  /grill \"<topic>\" [--out <name>] - Start an architectural interview (default: user:grill_<topic>.md)"
                    );
                    println!(
                        "  /grill done [--out <name>]       - Compile decisions into an artifact"
                    );
                    println!(
                        "  /grill status                    - Show active grilling session state"
                    );
                    println!(
                        "  /grill reset                     - Discard active grilling session"
                    );
                    println!("  /grill --help                    - Show this help message\n");
                }
                Ok(crate::grill::GrillCommand::Status) => {
                    if grill_session.active {
                        println!("Active Grilling Session:");
                        println!("  Topic:  {}", grill_session.topic);
                        println!("  Output: {}\n", grill_session.out_name);
                    } else {
                        println!(
                            "No active grilling session. Start one with /grill \"<topic>\".\n"
                        );
                    }
                }
                Ok(crate::grill::GrillCommand::Reset) => {
                    grill_session = crate::grill::GrillSessionState::default();
                    println!("Active grilling session reset.\n");
                }
                Ok(crate::grill::GrillCommand::Done { out_name }) => {
                    crate::grill::finish_grill(client, &mut grill_session, out_name, &artifacts)
                        .await?;
                }
                Ok(crate::grill::GrillCommand::Start { topic, out_name }) => {
                    grill_session = crate::grill::start_grill(client, &topic, out_name).await?;
                }
                Err(e) => {
                    eprintln!("Error: {}\n", e);
                }
            }
            continue;
        }

        if trimmed == "/plan" || trimmed.starts_with("/plan ") {
            let rest = trimmed.strip_prefix("/plan").unwrap().trim();
            let spec = match crate::plan::tokenize_plan_args(rest) {
                Ok(Some(s)) => s,
                Ok(None) => {
                    println!("Plan Commands:");
                    println!(
                        "  /plan \"<task>\" [--out <name>]  - Create an implementation plan (default: user:plan_<topic>.md)"
                    );
                    println!(
                        "  --out <name>                   - Destination artifact name (default: user:plan_<topic>.md)"
                    );
                    println!("  /plan --help                   - Show this help message\n");
                    continue;
                }
                Err(e) => {
                    eprintln!("Error: {}\n", e);
                    continue;
                }
            };

            crate::plan::run_plan(client, spec, &artifacts).await?;
            continue;
        }

        if trimmed == "/goal" || trimmed.starts_with("/goal ") {
            let rest = trimmed.strip_prefix("/goal").unwrap().trim();
            let spec = match crate::goal::tokenize_goal_args(rest) {
                Ok(Some(s)) => s,
                Ok(None) => {
                    println!("Ralph Loop Commands:");
                    println!(
                        "  /goal \"<text>\" [--until \"<cmd|criteria>\"] [--max-iters N] [--promise TAG]"
                    );
                    println!(
                        "                               - Start autonomous Ralph Wiggum goal loop"
                    );
                    println!(
                        "  --until \"<cmd>\"              - Exit 0 shell command (e.g. \"cargo test\")"
                    );
                    println!(
                        "  --until \"<criteria>\"         - Natural language acceptance criteria (e.g. \"has 5 lines\")"
                    );
                    println!("  --max-iters <N>              - Maximum iterations (default 10)");
                    println!(
                        "  --promise <TAG>              - Completion tag (default DONE -> <promise>DONE</promise>)"
                    );
                    println!(
                        "  --skill <name>               - Synthesize learned skill to .skills/<name>/SKILL.md upon success"
                    );
                    println!("  /goal --help                 - Show this help message\n");
                    continue;
                }
                Err(e) => {
                    eprintln!("Error: {}\n", e);
                    continue;
                }
            };

            crate::goal::run_ralph_loop(client, spec).await?;
            continue;
        }

        if trimmed == "/swarm" || trimmed.starts_with("/swarm ") {
            let rest = trimmed.strip_prefix("/swarm").unwrap().trim();
            let spec = match crate::swarm::tokenize_swarm_args(rest) {
                Ok(Some(s)) => s,
                Ok(None) => {
                    println!("Swarm Pipeline Commands:");
                    println!("  /swarm \"<task>\" [--pipeline a,b,c] [--max-rounds N]");
                    println!(
                        "                               - Start autonomous multi-agent swarm pipeline"
                    );
                    println!(
                        "  --pipeline <a,b,...>         - Specialist sequence (default: coder,reviewer,tester)"
                    );
                    println!(
                        "  --max-rounds <N>             - Max review feedback rounds (default: 3)"
                    );
                    println!("  /swarm --help                - Show this help message\n");
                    continue;
                }
                Err(e) => {
                    eprintln!("Error: {}\n", e);
                    continue;
                }
            };

            if let Err(e) = crate::swarm::validate_swarm_spec(&spec, config) {
                eprintln!("Error: {}\n", e);
                continue;
            }

            crate::swarm::run_swarm_pipeline(client, config, spec).await?;
            continue;
        }

        if trimmed == "/artifact" || trimmed.starts_with("/artifact ") {
            let rest = trimmed.strip_prefix("/artifact").unwrap().trim();
            match crate::artifact::tokenize_artifact_args(rest) {
                Ok(crate::artifact::ArtifactCommand::Help) => {
                    println!("Artifact Commands:");
                    println!(
                        "  /artifact list                      - List artifact names in this session"
                    );
                    println!("  /artifact view <name> [version]     - Preview artifact content");
                    println!(
                        "  /artifact versions <name>           - List stored versions of an artifact"
                    );
                    println!(
                        "  /artifact promote <name> <wiki_dst> - Promote artifact to wiki knowledge base"
                    );
                    println!(
                        "  /artifact export <name> [target] [v] - Export artifact to file on disk"
                    );
                    println!(
                        "  /artifact clean <name>              - Remove every version of an artifact"
                    );
                    println!("  /artifact --help                    - Show this help message\n");
                }
                Ok(cmd) => {
                    let Some(service) = artifacts.as_ref() else {
                        eprintln!("Artifact store is not configured — cannot run `/artifact`.\n");
                        continue;
                    };
                    let scope = crate::artifact::ArtifactScope::from_client(client);
                    match cmd {
                        crate::artifact::ArtifactCommand::Help => unreachable!(),
                        crate::artifact::ArtifactCommand::List => {
                            match crate::artifact::list_names(service.as_ref(), &scope).await {
                                Ok(names) if names.is_empty() => {
                                    println!("No artifacts found in the current session.\n");
                                }
                                Ok(names) => {
                                    println!("Artifacts ({} items):", names.len());
                                    for name in names {
                                        println!("  {name}");
                                    }
                                    println!();
                                }
                                Err(e) => eprintln!("Error listing artifacts: {}\n", e),
                            }
                        }
                        crate::artifact::ArtifactCommand::View { name, version } => {
                            match crate::artifact::load_text(
                                service.as_ref(),
                                &scope,
                                &name,
                                version,
                            )
                            .await
                            {
                                Ok(content) => {
                                    let label = match version {
                                        Some(v) => format!("{name} (v{v})"),
                                        None => name,
                                    };
                                    println!("--- Artifact: {label} ---");
                                    println!("{content}");
                                    println!("--- End of Artifact ---\n");
                                }
                                Err(e) => eprintln!("Error viewing artifact: {}\n", e),
                            }
                        }
                        crate::artifact::ArtifactCommand::Versions { name } => {
                            match crate::artifact::list_versions(service.as_ref(), &scope, &name)
                                .await
                            {
                                Ok(versions) if versions.is_empty() => {
                                    println!("No versions stored for `{name}`.\n");
                                }
                                Ok(versions) => {
                                    let list = versions
                                        .iter()
                                        .map(|v| v.to_string())
                                        .collect::<Vec<_>>()
                                        .join(", ");
                                    println!("Versions of `{name}`: {list}\n");
                                }
                                Err(e) => eprintln!("Error listing versions: {}\n", e),
                            }
                        }
                        crate::artifact::ArtifactCommand::Clean { name } => {
                            match crate::artifact::delete_artifact(service.as_ref(), &scope, &name)
                                .await
                            {
                                Ok(()) => println!("Removed every version of `{name}`.\n"),
                                Err(e) => eprintln!("Error cleaning artifacts: {}\n", e),
                            }
                        }
                        crate::artifact::ArtifactCommand::Promote { src, target } => {
                            match crate::artifact::promote_artifact(
                                service.as_ref(),
                                &scope,
                                &src,
                                &target,
                            )
                            .await
                            {
                                Ok(()) => println!(
                                    "Successfully promoted artifact `{}` -> `{}`.\n",
                                    src,
                                    target.display()
                                ),
                                Err(e) => eprintln!("Error promoting artifact: {}\n", e),
                            }
                        }
                        crate::artifact::ArtifactCommand::Export {
                            src,
                            target,
                            version,
                        } => {
                            match crate::artifact::export_artifact(
                                service.as_ref(),
                                &scope,
                                &src,
                                target.as_deref(),
                                version,
                            )
                            .await
                            {
                                Ok((path, bytes)) => println!(
                                    "Successfully exported artifact `{}` -> `{}` ({}).\n",
                                    src,
                                    path.display(),
                                    fmt_bytes(bytes)
                                ),
                                Err(e) => eprintln!("Error exporting artifact: {}\n", e),
                            }
                        }
                    }
                }
                Err(e) => {
                    eprintln!("Error: {}\n", e);
                }
            }
            continue;
        }

        if trimmed == "/agent" || trimmed.starts_with("/agent ") {
            let rest = trimmed.strip_prefix("/agent").unwrap().trim();
            match tokenize_agent_args(rest) {
                Ok(AgentCliCommand::Help) => {
                    println!("Specialist Agent Management Commands:");
                    println!(
                        "  /agent list                      - List all registered specialist agents"
                    );
                    println!(
                        "  /agent add <name> \"<instruction>\" [--description \"<desc>\"] [--tools a,b,...]"
                    );
                    println!(
                        "                                   - Create dynamic specialist saved in .agents/<name>.json"
                    );
                    println!(
                        "  /agent reload                    - Reload dynamic agents from .agents/"
                    );
                    println!("  /agent --help                    - Show this help message\n");
                }
                Ok(AgentCliCommand::List) => {
                    println!(
                        "Registered Specialist Agents ({} total):",
                        config.agents.len()
                    );
                    for agent in &config.agents {
                        let status = if agent.disabled { " [disabled]" } else { "" };
                        let desc = agent.description.as_deref().unwrap_or(&agent.name);
                        let tools_str = if agent.tools.is_empty() {
                            "no tools".to_string()
                        } else {
                            agent
                                .tools
                                .iter()
                                .map(|t| t.as_str())
                                .collect::<Vec<_>>()
                                .join(", ")
                        };
                        let dynamic_file =
                            std::path::Path::new(".agents").join(format!("{}.json", agent.name));
                        let source = if dynamic_file.exists() {
                            format!(".agents/{}.json", agent.name)
                        } else {
                            "nami.json".to_string()
                        };
                        println!(
                            "  • {:<16} - {} [tools: {}] ({}){}",
                            agent.name, desc, tools_str, source, status
                        );
                    }
                    println!();
                }
                Ok(AgentCliCommand::Reload) => {
                    match config.load_dynamic_agents(std::path::Path::new(".agents")) {
                        Ok(count) => {
                            println!(
                                "🔄 Reloaded {count} dynamic agent(s) from .agents/ ({} enabled total).\n",
                                config.enabled_agents().count()
                            );
                        }
                        Err(e) => {
                            eprintln!("Error reloading agents: {e}\n");
                        }
                    }
                }
                Ok(AgentCliCommand::Add(agent_cfg)) => {
                    let name = agent_cfg.name.clone();
                    let desc = agent_cfg.effective_description().to_string();
                    let tools_str = if agent_cfg.tools.is_empty() {
                        "none".to_string()
                    } else {
                        agent_cfg
                            .tools
                            .iter()
                            .map(|t| t.as_str())
                            .collect::<Vec<_>>()
                            .join(", ")
                    };
                    match config.save_dynamic_agent(std::path::Path::new(".agents"), agent_cfg) {
                        Ok(path) => {
                            println!(
                                "✅ Dynamic specialist agent '{name}' created and registered!"
                            );
                            println!("   File:        {}", path.display());
                            println!("   Description: {desc}");
                            println!("   Tools:       {tools_str}");
                            println!("   Available immediately in /swarm --pipeline {name},...\n");
                        }
                        Err(e) => {
                            eprintln!("Error saving agent: {e}\n");
                        }
                    }
                }
                Err(e) => {
                    eprintln!("Error: {}\n", e);
                }
            }
            continue;
        }

        if trimmed == "/skills" || trimmed.starts_with("/skills ") {
            match list_skills(std::path::Path::new(".")) {
                Ok(lines) if lines.is_empty() => {
                    println!("No skills found. Create .skills/<name>/SKILL.md to add one.\n");
                }
                Ok(lines) => {
                    println!("Skills (auto-loaded from .skills/):");
                    for line in lines {
                        println!("  {line}");
                    }
                    println!();
                }
                Err(e) => {
                    eprintln!("Error: {}\n", e);
                }
            }
            continue;
        }

        let prompt_text = if let Some(expanded) = expand_custom_command(&config.commands, trimmed) {
            let cmd_name = trimmed.split_whitespace().next().unwrap_or("")[1..].to_string();
            println!("⚡ Shortcut /{} -> {}\n", cmd_name, &expanded);
            expanded
        } else if trimmed.starts_with('/') && !is_builtin_command(trimmed) {
            eprintln!("Unknown command: {trimmed}. Type '/help' for available commands.\n");
            continue;
        } else {
            trimmed.to_string()
        };

        let stream_fut = async {
            let response = client.run_stream(&prompt_text).await?;
            let (stats, ans) = render_stream_response(response, config.cli.display_options()).await;
            Ok::<_, anyhow::Error>((stats, ans))
        };

        tokio::select! {
            res = stream_fut => {
                match res {
                    Ok((stats, _)) => {
                        if let Some(tokens) = stats.tokens {
                            session_tokens.accumulate(&tokens);
                            session_turns += 1;
                        }
                        if let Some(line) = stats_line(&stats) {
                            print!("\n\n{line}");
                            io::stdout().flush().ok();
                        }
                    }
                    Err(e) => {
                        eprintln!("\n[error] {}\n", e);
                    }
                }
            }
            _ = tokio::signal::ctrl_c() => {
                // Cancel current turn when user presses Ctrl-C without exiting the Nami REPL
                println!("\n\n⏹️  Turn cancelled (Ctrl-C). Returning to chat.");
            }
        }
        println!("\n");
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn usage(prompt: i32, output: i32, thinking: i32, total: i32) -> UsageMetadata {
        UsageMetadata {
            prompt_token_count: prompt,
            candidates_token_count: output,
            thinking_token_count: Some(thinking).filter(|count| *count > 0),
            total_token_count: total,
            ..Default::default()
        }
    }

    fn event_with_usage(id: &str, usage: UsageMetadata) -> Event {
        let mut event = Event::with_id(id, "invocation");
        event.llm_response.usage_metadata = Some(usage);
        event
    }

    #[test]
    fn thought_time_sums_each_thinking_phase_and_skips_tool_waits() {
        let mut tracker = TurnTracker::new();
        let start = Instant::now();

        tracker.on_thinking(start);
        tracker.on_output(start + Duration::from_millis(1200));
        // Tool wait time between thinking and output is excluded from thinking duration
        tracker.on_output(start + Duration::from_secs(3));
        tracker.on_thinking(start + Duration::from_secs(4));
        tracker.on_output(start + Duration::from_secs(5));
        tracker.finish(start, start + Duration::from_secs(6));

        assert!(tracker.stats.thinking_seen);
        assert_eq!(tracker.stats.thought, Duration::from_millis(2200));
    }

    #[test]
    fn unfinished_thinking_phase_is_closed_by_finish() {
        let mut tracker = TurnTracker::new();
        let start = Instant::now();
        tracker.on_thinking(start);
        tracker.finish(start, start + Duration::from_millis(500));
        assert_eq!(tracker.stats.thought, Duration::from_millis(500));
    }

    /// Models that send no thinking deltas (e.g. gemini-3.5-flash-lite)
    /// fall back to duration until first output
    #[test]
    fn thought_falls_back_to_time_of_first_output_without_thinking() {
        let mut tracker = TurnTracker::new();
        let start = Instant::now();

        tracker.on_output(start + Duration::from_millis(900));
        tracker.on_output(start + Duration::from_secs(4));
        tracker.finish(start, start + Duration::from_secs(5));

        assert!(tracker.stats.thinking_seen);
        assert_eq!(tracker.stats.thought, Duration::from_millis(900));
    }

    /// Thinking arriving with answer in same event (phase unmeasurable)
    /// falls back to first output time
    #[test]
    fn thought_falls_back_when_thinking_arrives_with_the_answer() {
        let mut tracker = TurnTracker::new();
        let start = Instant::now();

        tracker.on_thinking(start + Duration::from_millis(700));
        tracker.on_output(start + Duration::from_millis(700));
        tracker.finish(start, start + Duration::from_secs(2));

        assert!(tracker.stats.thinking_seen);
        assert_eq!(tracker.stats.thought, Duration::from_millis(700));
    }

    /// No output at all (error from start) must not report turn duration as thinking time
    #[test]
    fn no_output_means_no_thought_time() {
        let mut tracker = TurnTracker::new();
        let start = Instant::now();
        tracker.finish(start, start + Duration::from_secs(3));
        assert!(!tracker.stats.thinking_seen);
        assert_eq!(stats_line(&tracker.stats), None);
    }

    #[test]
    fn usage_is_summed_across_events_and_latest_chunk_wins_per_event() {
        let mut tracker = TurnTracker::new();

        tracker.on_event(&event_with_usage("evt-1", usage(100, 20, 5, 125)));
        // Partial chunks for same model call share event id:
        // latest overwrites earlier value instead of adding
        tracker.on_event(&event_with_usage("evt-1", usage(100, 30, 5, 135)));
        tracker.on_event(&event_with_usage("evt-2", usage(50, 10, 0, 60)));
        tracker.finish(Instant::now(), Instant::now());

        assert_eq!(
            tracker.stats.tokens,
            Some(TokenTotals {
                prompt: 150,
                output: 40,
                thinking: 5,
                total: 195,
            })
        );
    }

    #[test]
    fn no_usage_from_provider_means_no_token_part() {
        let mut tracker = TurnTracker::new();
        tracker.finish(Instant::now(), Instant::now());
        assert!(tracker.stats.tokens.is_none());
        assert_eq!(stats_line(&tracker.stats), None);
    }

    #[test]
    fn stats_line_omits_missing_pieces() {
        let mut stats = TurnStats {
            thought: Duration::from_millis(1840),
            thinking_seen: true,
            tokens: None,
        };
        assert_eq!(stats_line(&stats).as_deref(), Some("💭 thought 1.8s"));

        stats.tokens = Some(TokenTotals {
            prompt: 900,
            output: 160,
            thinking: 180,
            total: 1240,
        });
        assert_eq!(
            stats_line(&stats).as_deref(),
            Some("💭 thought 1.8s · tokens 1,240 (prompt 900 · output 160 · thinking 180)")
        );

        // No actual thinking (provider does not stream thinking) → do not show thought
        let tokens_only = TurnStats {
            thought: Duration::ZERO,
            thinking_seen: false,
            tokens: Some(TokenTotals {
                prompt: 12,
                output: 7,
                thinking: 0,
                total: 19,
            }),
        };
        assert_eq!(
            stats_line(&tokens_only).as_deref(),
            Some("tokens 19 (prompt 12 · output 7)")
        );
    }

    #[test]
    fn stats_line_uses_milliseconds_below_one_second() {
        let stats = TurnStats {
            thought: Duration::from_millis(420),
            thinking_seen: true,
            tokens: None,
        };
        assert_eq!(stats_line(&stats).as_deref(), Some("💭 thought 420ms"));
    }

    #[test]
    fn fmt_int_groups_thousands() {
        assert_eq!(fmt_int(0), "0");
        assert_eq!(fmt_int(999), "999");
        assert_eq!(fmt_int(1240), "1,240");
        assert_eq!(fmt_int(1_048_576), "1,048,576");
        assert_eq!(fmt_int(-1234), "-1,234");
    }

    // ---- Phase 6: tool progress + result rendering ----

    #[test]
    fn format_progress_chunk_flattens_newlines_to_one_line() {
        assert_eq!(
            format_progress_chunk("still rendering — 30s elapsed\n"),
            "… still rendering — 30s elapsed"
        );
        assert_eq!(format_progress_chunk("a\r\nb"), "… a b");
    }

    #[test]
    fn truncate_line_flattens_whitespace_and_cuts_at_char_boundary() {
        assert_eq!(truncate_line("  a\n  b  ", 100), "a b");
        // Cut at max chars + ellipsis (no panic mid-char — slice with chars())
        let long = "x".repeat(300);
        let cut = truncate_line(&long, 10);
        assert_eq!(cut.chars().count(), 11); // 10 + …
        assert!(cut.ends_with('…'));
    }

    #[test]
    fn fmt_bytes_human_readable() {
        assert_eq!(fmt_bytes(0), "0 B");
        assert_eq!(fmt_bytes(512), "512 B");
        assert_eq!(fmt_bytes(1024), "1.0 KB");
        assert_eq!(fmt_bytes(245_000), "239.3 KB");
        assert_eq!(fmt_bytes(1_258_291), "1.2 MB");
    }

    #[test]
    fn tool_result_lines_media_outputs_list_artifacts_with_size_and_duration() {
        let response = serde_json::json!({
            "status": "ok",
            "manifest": "run-abc12345-manifest.json",
            "outputs": [
                {"artifact": "run-abc12345-video-1.mp4", "version": 1, "bytes": 1_258_291, "duration_seconds": 8.03}
            ]
        });
        let lines = tool_result_lines("generate_video", &response);
        assert_eq!(lines[0], "✅ generate_video");
        assert_eq!(lines[1], "  run-abc12345-video-1.mp4 (v1 · 1.2 MB · 8.0s)");
    }

    #[test]
    fn tool_result_lines_error_short_line() {
        let response = serde_json::json!({"error": "model not found: veo-x"});
        let lines = tool_result_lines("generate_video", &response);
        assert_eq!(lines, vec!["❌ generate_video: model not found: veo-x"]);
    }

    #[test]
    fn tool_result_lines_generic_json_is_truncated_single_line() {
        let response = serde_json::json!({"results": ["a".repeat(500)]});
        let lines = tool_result_lines("search", &response);
        assert_eq!(lines.len(), 1);
        assert!(lines[0].starts_with("✅ search: "));
        assert!(lines[0].ends_with('…'));
        // Total line length does not exceed prefix + 160 + ellipsis
        assert!(lines[0].chars().count() < "✅ search: ".len() + 162);
    }

    #[test]
    fn tool_result_lines_plain_string_response() {
        let response = serde_json::json!("file saved");
        let lines = tool_result_lines("create_file", &response);
        assert_eq!(lines, vec!["✅ create_file: file saved"]);
    }

    #[test]
    fn test_expand_custom_command_simple() {
        let mut commands = HashMap::new();
        commands.insert(
            "review".to_string(),
            "Inspect the codebase changes".to_string(),
        );

        let expanded = expand_custom_command(&commands, "/review").unwrap();
        assert_eq!(expanded, "Inspect the codebase changes");
    }

    #[test]
    fn test_expand_custom_command_with_args_placeholder() {
        let mut commands = HashMap::new();
        commands.insert("review".to_string(), "Inspect file: {args}".to_string());

        let expanded = expand_custom_command(&commands, "/review src/main.rs").unwrap();
        assert_eq!(expanded, "Inspect file: src/main.rs");
    }

    #[test]
    fn test_expand_custom_command_appends_args_when_no_placeholder() {
        let mut commands = HashMap::new();
        commands.insert(
            "review".to_string(),
            "Inspect the codebase changes".to_string(),
        );

        let expanded = expand_custom_command(&commands, "/review src/main.rs").unwrap();
        assert_eq!(
            expanded,
            "Inspect the codebase changes\n\nContext: src/main.rs"
        );
    }

    #[test]
    fn test_expand_custom_command_unknown_returns_none() {
        let commands = HashMap::new();
        assert!(expand_custom_command(&commands, "/unknown").is_none());
        assert!(expand_custom_command(&commands, "hello").is_none());
    }

    #[test]
    fn test_is_builtin_command() {
        assert!(is_builtin_command("/new"));
        assert!(is_builtin_command("/session"));
        assert!(is_builtin_command("/stats"));
        assert!(is_builtin_command("/skills"));
        assert!(is_builtin_command("/grill"));
        assert!(is_builtin_command("/plan"));
        assert!(is_builtin_command("/goal"));
        assert!(is_builtin_command("/swarm"));
        assert!(is_builtin_command("/agent"));
        assert!(is_builtin_command("exit"));
        assert!(!is_builtin_command("/review"));
    }

    /// Session accumulation is field-wise addition of per-turn totals
    #[test]
    fn test_token_totals_accumulate_fieldwise() {
        let mut session = TokenTotals::default();
        session.accumulate(&TokenTotals {
            prompt: 900,
            output: 160,
            thinking: 180,
            total: 1240,
        });
        session.accumulate(&TokenTotals {
            prompt: 1000,
            output: 250,
            thinking: 0,
            total: 1250,
        });

        assert_eq!(session.prompt, 1900);
        assert_eq!(session.output, 410);
        assert_eq!(session.thinking, 180);
        assert_eq!(session.reported_total(), 2490);
    }

    /// When the provider omits `total`, the displayed grand total falls back
    /// to prompt + output + thinking (exact same fallback `stats_line` uses)
    #[test]
    fn test_reported_total_falls_back_to_component_sum() {
        let tokens = TokenTotals {
            prompt: 4,
            output: 3,
            thinking: 2,
            total: 0,
        };
        assert_eq!(tokens.reported_total(), 9);
    }

    #[test]
    fn test_session_stats_report_lists_all_components() {
        let report = session_stats_report(
            2,
            &TokenTotals {
                prompt: 1890,
                output: 410,
                thinking: 180,
                total: 2480,
            },
        );

        let text = report.join("\n");
        assert!(text.starts_with("Session token usage:"));
        assert!(text.contains("turns     2"));
        assert!(
            text.contains("prompt    1,890"),
            "thousands grouping: {text}"
        );
        assert!(text.contains("output    410"));
        assert!(text.contains("thinking  180"));
        assert!(text.contains("total     2,480"));
    }

    /// `/skills` must list exactly what the agents auto-load — the shipped
    /// `.skills/` directory contains code-reviewer and multimodal-pipeline,
    /// and the index sorts by skill name.
    #[test]
    fn test_list_skills_lists_dot_skills_directory() {
        let lines = list_skills(std::path::Path::new(".")).unwrap();
        assert!(lines.len() >= 2, "expected repo skills in list: {lines:?}");
        let names: Vec<&str> = lines
            .iter()
            .map(|l| l.split(" - ").next().unwrap())
            .collect();
        let reviewer = names
            .iter()
            .position(|n| *n == "code-reviewer")
            .expect("code-reviewer must be listed");
        let pipeline = names
            .iter()
            .position(|n| *n == "multimodal-pipeline")
            .expect("multimodal-pipeline must be listed");

        // The index is sorted by name — entries appear in that order
        let reviewer_line = &lines[reviewer];
        let pipeline_line = &lines[pipeline];
        assert!(
            reviewer_line.contains("review") && pipeline_line.contains("multimodal"),
            "lines should carry descriptions: {reviewer_line:?} / {pipeline_line:?}"
        );
        assert!(
            reviewer_line.contains("["),
            "tags bracket expected: {reviewer_line:?}"
        );
    }

    /// A root without `.skills/` or convention files yields an empty list,
    /// not an error.
    #[test]
    fn test_list_skills_missing_root_is_empty() {
        let lines = list_skills(std::path::Path::new("./this-path-does-not-exist"))
            .expect("missing root must not be an error");
        assert!(lines.is_empty(), "expected no skills: {lines:?}");
    }

    #[test]
    fn test_tokenize_agent_args() {
        // Defaults to List when empty or list/ls
        assert_eq!(tokenize_agent_args("").unwrap(), AgentCliCommand::List);
        assert_eq!(tokenize_agent_args("list").unwrap(), AgentCliCommand::List);
        assert_eq!(tokenize_agent_args("ls").unwrap(), AgentCliCommand::List);

        // Reload
        assert_eq!(
            tokenize_agent_args("reload").unwrap(),
            AgentCliCommand::Reload
        );

        // Help
        assert_eq!(
            tokenize_agent_args("--help").unwrap(),
            AgentCliCommand::Help
        );
        assert_eq!(tokenize_agent_args("help").unwrap(), AgentCliCommand::Help);

        // Add
        let cmd = tokenize_agent_args(
            r#"add security_auditor "Audit for security vulnerabilities" --description "Security auditor" --tools devtools,wiki"#,
        )
        .unwrap();
        match cmd {
            AgentCliCommand::Add(agent) => {
                assert_eq!(agent.name, "security_auditor");
                assert_eq!(agent.instruction, "Audit for security vulnerabilities");
                assert_eq!(agent.description.as_deref(), Some("Security auditor"));
                assert_eq!(
                    agent.tools,
                    vec![
                        crate::config::AgentTool::Devtools,
                        crate::config::AgentTool::Wiki
                    ]
                );
            }
            other => panic!("expected Add, got {other:?}"),
        }

        // Add with equal signs
        let cmd_eq =
            tokenize_agent_args(r#"new doc_writer --instruction="Write clean docs" --tools=wiki"#)
                .unwrap();
        match cmd_eq {
            AgentCliCommand::Add(agent) => {
                assert_eq!(agent.name, "doc_writer");
                assert_eq!(agent.instruction, "Write clean docs");
                assert_eq!(agent.tools, vec![crate::config::AgentTool::Wiki]);
            }
            other => panic!("expected Add, got {other:?}"),
        }
    }
}
