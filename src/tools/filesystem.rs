use crate::workspace::WorkspaceGuard;
use adk_rust::prelude::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::sync::Arc;
use std::time::Duration;

#[derive(JsonSchema, Serialize, Deserialize)]
pub struct ReadFileParams {
    /// Path to the file to read
    pub path: String,
    /// Maximum number of lines to return (optional)
    pub limit: Option<usize>,
    /// 1-based first line to return (optional)
    pub offset: Option<usize>,
}

#[derive(JsonSchema, Serialize, Deserialize)]
pub struct WriteFileParams {
    /// Path relative to the workspace root.
    pub path: String,
    /// The full file content to write.
    pub content: String,
}

#[derive(JsonSchema, Serialize, Deserialize)]
pub struct ListFilesParams {
    /// Optional sub-directory to search within.
    pub path: Option<String>,
    /// Glob pattern, e.g. '**/*.rs'.
    pub pattern: Option<String>,
}

/// Maximum combined output size (bytes) before execute_command automatically
/// saves the complete log to an artifact to prevent context window overflow.
pub const AUTO_CMD_ARTIFACT_THRESHOLD: usize = 4_000;

#[derive(JsonSchema, Serialize, Deserialize)]
pub struct ExecuteCommandParams {
    /// Shell command to execute (e.g. "cargo check", "git status", "cargo test").
    pub command: String,
    /// Optional relative sub-directory path to execute the command in.
    pub path: Option<String>,
    /// Optional artifact name to save the full stdout/stderr log to (e.g. 'build_output.log')
    pub save_as_artifact: Option<String>,
}

/// Create standalone execute_command tool for DevTools integration without tool name collision
pub fn create_execute_command_tool(guard: WorkspaceGuard) -> Arc<dyn Tool> {
    let exec_tool = FunctionTool::new(
        "execute_command",
        "Execute a terminal shell command inside the workspace and return stdout, stderr, and exit code. Large outputs automatically spill over to the artifact store, or specify save_as_artifact explicitly.",
        move |ctx, args| {
            let g = guard.clone();
            async move {
                let cmd_str = match args.get("command").and_then(|v| v.as_str()) {
                    Some(c) => c,
                    None => return Ok(json!({ "error": "Missing required argument: command" })),
                };

                let sub_path = args.get("path").and_then(|v| v.as_str()).unwrap_or(".");
                let work_dir = match g.validate_path(sub_path, true) {
                    Ok(p) => p,
                    Err(e) => return Ok(json!({ "error": e.to_string() })),
                };

                #[cfg(target_os = "windows")]
                let mut command = {
                    let bin = crate::mcp::resolve_executable("cmd");
                    let mut c = tokio::process::Command::new(bin);
                    c.args(["/C", cmd_str]);
                    c
                };

                #[cfg(not(target_os = "windows"))]
                let mut command = {
                    let bin = crate::mcp::resolve_executable("sh");
                    let mut c = tokio::process::Command::new(bin);
                    c.args(["-c", cmd_str]);
                    c
                };

                command.current_dir(work_dir);
                command.stdout(std::process::Stdio::piped());
                command.stderr(std::process::Stdio::piped());
                // kill_on_drop is required on timeout: when future is dropped, child must be killed
                // to avoid leaving orphan processes on the machine
                command.kill_on_drop(true);

                // Command timeout prevents hanging commands (e.g. interactive prompts / infinite loops)
                // in unattended execution where no human can press Ctrl-C
                const COMMAND_TIMEOUT: Duration = Duration::from_secs(600);
                let output = match tokio::time::timeout(COMMAND_TIMEOUT, command.output()).await {
                    Ok(Ok(out)) => out,
                    Ok(Err(e)) => {
                        return Ok(json!({ "error": format!("Failed to execute command: {}", e) }));
                    }
                    Err(_) => {
                        return Ok(json!({
                            "error": format!("Command timed out after {} seconds", COMMAND_TIMEOUT.as_secs())
                        }));
                    }
                };

                let stdout = String::from_utf8_lossy(&output.stdout).to_string();
                let stderr = String::from_utf8_lossy(&output.stderr).to_string();
                let exit_code = output.status.code().unwrap_or(-1);
                let explicit_artifact = args.get("save_as_artifact").and_then(|v| v.as_str());

                // 1. Explicit save_as_artifact requested by caller
                if let Some(art_name) = explicit_artifact
                    && let Some(store) = ctx.artifacts()
                {
                    let full_log = format!("Command: {}\nExit Code: {}\n\n--- STDOUT ---\n{}\n\n--- STDERR ---\n{}", cmd_str, exit_code, stdout, stderr);
                    let part = adk_rust::Part::text_part(&full_log);
                    if let Ok(ver) = store.save(art_name, &part).await {
                        return Ok(json!({
                            "success": output.status.success(),
                            "exit_code": exit_code,
                            "artifact": art_name,
                            "version": ver,
                            "bytes": full_log.len(),
                            "stdout_preview": if stdout.len() > 300 { format!("{}...", &stdout[..300]) } else { stdout },
                            "note": "Command output log saved as artifact in the versioned store."
                        }));
                    }
                }

                // 2. Auto-spillover: If output exceeds threshold and artifact store is available,
                // automatically offload full log to an artifact to protect the LLM context window.
                let combined_len = stdout.len() + stderr.len();
                if explicit_artifact.is_none()
                    && combined_len > AUTO_CMD_ARTIFACT_THRESHOLD
                    && let Some(store) = ctx.artifacts()
                {
                    let auto_art_name = format!("cmd_log_{}.txt", &uuid::Uuid::new_v4().simple().to_string()[..8]);
                    let full_log = format!("Command: {}\nExit Code: {}\n\n--- STDOUT ---\n{}\n\n--- STDERR ---\n{}", cmd_str, exit_code, stdout, stderr);
                    let part = adk_rust::Part::text_part(&full_log);
                    if let Ok(ver) = store.save(&auto_art_name, &part).await {
                        let stdout_preview = if stdout.len() > 1000 {
                            format!("{}...\n[Truncated: full output saved to artifact]", &stdout[..1000])
                        } else {
                            stdout
                        };
                        let stderr_preview = if stderr.len() > 1000 {
                            format!("{}...\n[Truncated: full output saved to artifact]", &stderr[..1000])
                        } else {
                            stderr
                        };
                        return Ok(json!({
                            "success": output.status.success(),
                            "exit_code": exit_code,
                            "stdout": stdout_preview,
                            "stderr": stderr_preview,
                            "auto_saved_artifact": auto_art_name,
                            "version": ver,
                            "bytes": full_log.len(),
                            "note": "Command output exceeded 4,000 bytes and was automatically saved as an artifact in the versioned store."
                        }));
                    }
                }

                Ok(json!({
                    "success": output.status.success(),
                    "exit_code": exit_code,
                    "stdout": stdout,
                    "stderr": stderr
                }))
            }
        },
    )
    .with_parameters_schema::<ExecuteCommandParams>();

    Arc::new(exec_tool)
}

/// Create filesystem toolset consisting of read_file, write_file, list_files, and execute_command with WorkspaceGuard
pub fn create_filesystem_toolset(guard: WorkspaceGuard) -> Vec<Arc<dyn Tool>> {
    let g_read = guard.clone();
    let read_tool = FunctionTool::new(
        "read_file",
        "Read a text file from the workspace and return its contents with line numbers. Supports optional offset and limit.",
        move |_ctx, args| {
            let g = g_read.clone();
            async move {
                let path_str = match args.get("path").and_then(|v| v.as_str()) {
                    Some(p) => p,
                    None => return Ok(json!({ "error": "Missing required argument: path" })),
                };

                let target_path = match g.validate_path(path_str, false) {
                    Ok(p) => p,
                    Err(e) => return Ok(json!({ "error": e.to_string() })),
                };

                let content = match tokio::fs::read_to_string(&target_path).await {
                    Ok(c) => c,
                    Err(e) => return Ok(json!({ "error": format!("Failed to read file: {}", e) })),
                };

                let lines: Vec<&str> = content.lines().collect();
                let offset = args.get("offset").and_then(|v| v.as_u64()).unwrap_or(1) as usize;
                let limit = args.get("limit").and_then(|v| v.as_u64()).map(|l| l as usize);

                let start_idx = if offset > 0 { offset - 1 } else { 0 };
                let end_idx = match limit {
                    Some(l) => std::cmp::min(start_idx + l, lines.len()),
                    None => lines.len(),
                };

                let mut formatted = String::new();
                for (i, line) in lines.iter().enumerate().take(end_idx).skip(start_idx) {
                    formatted.push_str(&format!("{:6}\t{}\n", i + 1, line));
                }

                Ok(json!({
                    "path": path_str,
                    "content": formatted,
                    "total_lines": lines.len()
                }))
            }
        },
    )
    .with_parameters_schema::<ReadFileParams>();

    let g_write = guard.clone();
    let write_tool = FunctionTool::new(
        "write_file",
        "Create a new file or overwrite an existing one with the given content. Parent directories are created automatically.",
        move |_ctx, args| {
            let g = g_write.clone();
            async move {
                let path_str = match args.get("path").and_then(|v| v.as_str()) {
                    Some(p) => p,
                    None => return Ok(json!({ "error": "Missing required argument: path" })),
                };
                let content = match args.get("content").and_then(|v| v.as_str()) {
                    Some(c) => c,
                    None => return Ok(json!({ "error": "Missing required argument: content" })),
                };

                let target_path = match g.validate_path(path_str, true) {
                    Ok(p) => p,
                    Err(e) => return Ok(json!({ "error": e.to_string() })),
                };

                if let Some(parent) = target_path.parent()
                    && !parent.exists()
                    && let Err(e) = tokio::fs::create_dir_all(parent).await
                {
                    return Ok(json!({ "error": format!("Failed to create parent directories: {}", e) }));
                }

                if let Err(e) = tokio::fs::write(&target_path, content).await {
                    return Ok(json!({ "error": format!("Failed to write file: {}", e) }));
                }

                Ok(json!({
                    "success": true,
                    "path": path_str,
                    "bytes_written": content.len()
                }))
            }
        },
    )
    .with_parameters_schema::<WriteFileParams>();

    let g_list = guard.clone();
    let list_tool = FunctionTool::new(
        "list_files",
        "List files matching a glob pattern or in a sub-directory.",
        move |_ctx, args| {
            let g = g_list.clone();
            async move {
                let sub_path = args.get("path").and_then(|v| v.as_str()).unwrap_or(".");
                let pattern = args
                    .get("pattern")
                    .and_then(|v| v.as_str())
                    .unwrap_or("**/*");

                let target_dir = match g.validate_path(sub_path, false) {
                    Ok(p) => p,
                    Err(e) => return Ok(json!({ "error": e.to_string() })),
                };

                let full_pattern = if target_dir.is_dir() {
                    format!(
                        "{}/{}",
                        target_dir.to_string_lossy().replace('\\', "/"),
                        pattern
                    )
                } else {
                    pattern.to_string()
                };

                // glob is a blocking filesystem I/O — run on blocking thread pool
                // to prevent thread starvation on Tokio runtime under heavy load
                let glob_pattern = full_pattern;
                let matches = match tokio::task::spawn_blocking(move || {
                    let mut found = Vec::new();
                    for path in glob::glob(&glob_pattern).into_iter().flatten().flatten() {
                        if path.is_file() {
                            found.push(path.to_string_lossy().to_string());
                        }
                    }
                    Ok::<_, std::io::Error>(found)
                })
                .await
                {
                    Ok(Ok(found)) => found,
                    Ok(Err(e)) => {
                        return Ok(json!({ "error": format!("Glob matching failed: {}", e) }));
                    }
                    Err(e) => {
                        return Ok(json!({ "error": format!("Glob task panicked: {}", e) }));
                    }
                };

                Ok(json!({
                    "matches": matches,
                    "count": matches.len()
                }))
            }
        },
    )
    .with_parameters_schema::<ListFilesParams>();

    let exec_tool = create_execute_command_tool(guard);

    vec![
        Arc::new(read_tool),
        Arc::new(write_tool),
        Arc::new(list_tool),
        exec_tool,
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_create_filesystem_toolset_names() {
        let guard = WorkspaceGuard::new(vec![std::path::PathBuf::from("./")], false).unwrap();
        let tools = create_filesystem_toolset(guard);
        let names: Vec<String> = tools.iter().map(|t| t.name().to_string()).collect();
        assert_eq!(
            names,
            vec!["read_file", "write_file", "list_files", "execute_command"]
        );
    }

    #[tokio::test]
    async fn test_execute_command_echo() {
        let guard = WorkspaceGuard::new(vec![std::path::PathBuf::from("./")], false).unwrap();
        let tools = create_filesystem_toolset(guard);
        let exec_tool = tools
            .into_iter()
            .find(|t| t.name() == "execute_command")
            .unwrap();

        let dummy_ctx = Arc::new(adk_rust::tool::SimpleToolContext::new("test"));
        let res = exec_tool
            .execute(dummy_ctx, json!({ "command": "echo hello_nami_test" }))
            .await
            .unwrap();

        assert_eq!(
            res["success"], true,
            "Expected success in tool result: {:?}",
            res
        );
        assert_eq!(res["exit_code"], 0);
        let stdout = res["stdout"].as_str().unwrap();
        assert!(stdout.contains("hello_nami_test"));
    }

    #[tokio::test]
    async fn test_execute_command_read_only_rejected() {
        let guard = WorkspaceGuard::new(vec![std::path::PathBuf::from("./")], true).unwrap();
        let tools = create_filesystem_toolset(guard);
        let exec_tool = tools
            .into_iter()
            .find(|t| t.name() == "execute_command")
            .unwrap();

        let dummy_ctx = Arc::new(adk_rust::tool::SimpleToolContext::new("test"));
        let res = exec_tool
            .execute(dummy_ctx, json!({ "command": "echo hello" }))
            .await
            .unwrap();

        assert!(res.get("error").is_some());
        let err = res["error"].as_str().unwrap();
        assert!(err.contains("Read-Only mode"));
    }

    use adk_rust::async_trait;

    struct MockArtifactContext {
        store: Arc<dyn adk_rust::Artifacts>,
    }

    #[async_trait]
    impl adk_rust::ReadonlyContext for MockArtifactContext {
        fn invocation_id(&self) -> &str {
            "inv-1"
        }
        fn agent_name(&self) -> &str {
            "test"
        }
        fn user_id(&self) -> &str {
            "user"
        }
        fn app_name(&self) -> &str {
            "nami"
        }
        fn session_id(&self) -> &str {
            "sess-1"
        }
        fn branch(&self) -> &str {
            ""
        }
        fn user_content(&self) -> &adk_rust::Content {
            unimplemented!()
        }
    }

    #[async_trait]
    impl adk_rust::CallbackContext for MockArtifactContext {
        fn artifacts(&self) -> Option<Arc<dyn adk_rust::Artifacts>> {
            Some(Arc::clone(&self.store))
        }
    }

    #[async_trait]
    impl adk_rust::ToolContext for MockArtifactContext {
        fn function_call_id(&self) -> &str {
            "call-1"
        }
        fn actions(&self) -> adk_rust::EventActions {
            Default::default()
        }
        fn set_actions(&self, _: adk_rust::EventActions) {}
        async fn search_memory(&self, _query: &str) -> adk_rust::Result<Vec<adk_rust::MemoryEntry>> {
            Ok(vec![])
        }
    }

    #[tokio::test]
    async fn test_execute_command_save_as_artifact_explicit() {
        use adk_artifact::{InMemoryArtifactService, ScopedArtifacts};

        let guard = WorkspaceGuard::new(vec![std::path::PathBuf::from("./")], false).unwrap();
        let exec_tool = create_execute_command_tool(guard);

        let service = Arc::new(InMemoryArtifactService::new());
        let store: Arc<dyn adk_rust::Artifacts> = Arc::new(ScopedArtifacts::new(
            service,
            "nami".to_string(),
            "user".to_string(),
            "sess-1".to_string(),
        ));
        let ctx = Arc::new(MockArtifactContext {
            store: Arc::clone(&store),
        });

        let res = exec_tool
            .execute(
                ctx,
                json!({
                    "command": "echo test_artifact_explicit",
                    "save_as_artifact": "explicit_log.txt"
                }),
            )
            .await
            .unwrap();

        assert_eq!(res["artifact"], "explicit_log.txt");
        assert_eq!(res["version"], 1);
        let loaded = store.load("explicit_log.txt").await.unwrap();
        let text = loaded.text().expect("artifact text");
        assert!(text.contains("test_artifact_explicit"));
    }

    #[tokio::test]
    async fn test_execute_command_auto_spillover_large_output() {
        use adk_artifact::{InMemoryArtifactService, ScopedArtifacts};

        let guard = WorkspaceGuard::new(vec![std::path::PathBuf::from("./")], false).unwrap();
        let exec_tool = create_execute_command_tool(guard);

        let service = Arc::new(InMemoryArtifactService::new());
        let store: Arc<dyn adk_rust::Artifacts> = Arc::new(ScopedArtifacts::new(
            service,
            "nami".to_string(),
            "user".to_string(),
            "sess-1".to_string(),
        ));
        let ctx = Arc::new(MockArtifactContext {
            store: Arc::clone(&store),
        });

        #[cfg(target_os = "windows")]
        let cmd = "for /L %i in (1,1,160) do @echo line_%i_padding_padding_padding_padding_padding";
        #[cfg(not(target_os = "windows"))]
        let cmd = "for i in $(seq 1 160); do echo line_${i}_padding_padding_padding_padding_padding; done";

        let res = exec_tool
            .execute(ctx, json!({ "command": cmd }))
            .await
            .unwrap();

        assert_eq!(res["success"], true);
        assert!(
            res.get("auto_saved_artifact").is_some(),
            "Expected auto_saved_artifact when output exceeds threshold: {:?}",
            res
        );
        let art_name = res["auto_saved_artifact"].as_str().unwrap();
        let loaded = store.load(art_name).await.unwrap();
        let text = loaded.text().expect("artifact text");
        assert!(text.contains("line_1"));
        assert!(text.contains("line_150"));
    }
}
