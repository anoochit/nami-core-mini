use adk_rust::prelude::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::sync::Arc;

/// Parameters for `save_artifact`
#[derive(JsonSchema, Serialize, Deserialize, Debug)]
pub struct SaveArtifactParams {
    /// Unique name of the artifact (e.g. 'research_topic.md', 'review_server.md', or 'user:plan.md')
    pub name: String,
    /// The full text or Markdown content to store in the versioned artifact
    pub content: String,
}

/// Creates `save_artifact` tool — saves text/markdown deliverables directly to `adk-artifact`.
pub fn create_save_artifact_tool() -> Arc<dyn Tool> {
    let tool = FunctionTool::new(
        "save_artifact",
        "Save a text or Markdown deliverable as a versioned artifact in the artifact store. \
         Pass name (e.g. 'research_topic.md' or 'user:plan_topic.md') and content. \
         Returns artifact name, version, and byte count. Use this tool for all major reports, \
         audits, and research deliverables instead of dumping raw text into the conversation.",
        |ctx, args| async move {
            let Some(store) = ctx.artifacts() else {
                return Ok(json!({ "error": "artifact store is not configured" }));
            };
            let name = match args.get("name").and_then(|v| v.as_str()) {
                Some(n) => n.trim().to_string(),
                None => return Ok(json!({ "error": "Missing required argument: name" })),
            };
            if name.is_empty() {
                return Ok(json!({ "error": "Artifact name cannot be empty" }));
            }
            let content = match args.get("content").and_then(|v| v.as_str()) {
                Some(c) => c.to_string(),
                None => return Ok(json!({ "error": "Missing required argument: content" })),
            };

            let part = adk_rust::Part::text_part(&content);
            match store.save(&name, &part).await {
                Ok(version) => Ok(json!({
                    "success": true,
                    "artifact": name,
                    "version": version,
                    "bytes": content.len(),
                    "note": "Artifact saved successfully in the versioned artifact store."
                })),
                Err(e) => Ok(json!({ "error": format!("Failed to save artifact `{name}`: {e}") })),
            }
        },
    )
    .with_parameters_schema::<SaveArtifactParams>();

    Arc::new(tool)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_save_artifact_tool_metadata() {
        let tool = create_save_artifact_tool();
        assert_eq!(tool.name(), "save_artifact");
        assert!(tool.description().contains("versioned artifact"));
        assert!(tool.parameters_schema().is_some());
    }
}
