use adk_rust::prelude::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::sync::Arc;

#[derive(JsonSchema, Serialize, Deserialize)]
pub struct SearchParams {
    /// The search query to send to Google (e.g. 'weather in Bangkok today')
    pub query: String,
    /// Optional number of results to return (1-10, default 5)
    pub num: Option<u8>,
    /// Optional artifact name to save the full search payload (e.g. 'search_rust_async.json' or 'user:search_summary.md')
    pub save_as_artifact: Option<String>,
}

/// Tool for Google search via Serper.dev API (requires `SERPER_API_KEY` set in environment).
///
/// Returns only agent-relevant results (`organic`, `answerBox`, `knowledgeGraph`)
/// instead of raw response payloads to minimize token overhead. Supports saving
/// full search result payloads directly to the artifact store.
pub fn create_search_tool() -> Arc<dyn Tool> {
    let tool = FunctionTool::new(
        "google_search",
        "Search Google for information using the Serper.dev API. Returns web results, answer box, and knowledge graph when available. Supports saving the search payload to an artifact via save_as_artifact.",
        |ctx, args| async move {
            let api_key = match std::env::var("SERPER_API_KEY") {
                Ok(key) if !key.is_empty() => key,
                _ => {
                    return Ok(json!({
                        "error": "SERPER_API_KEY not found in environment. Set SERPER_API_KEY in .env to enable Google search."
                    }));
                }
            };

            let query = args
                .get("query")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .trim()
                .to_string();
            if query.is_empty() {
                return Ok(json!({ "error": "Missing required argument: query" }));
            }

            let save_as_artifact = args
                .get("save_as_artifact")
                .and_then(|v| v.as_str())
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(ToString::to_string);

            // Clamp num to range 1-10 with a default of 5
            let num = args
                .get("num")
                .and_then(|v| v.as_u64())
                .unwrap_or(5)
                .clamp(1, 10);

            let client = reqwest::Client::new();
            let response = client
                .post("https://google.serper.dev/search")
                .header("X-API-KEY", api_key)
                .header("Content-Type", "application/json")
                .json(&json!({ "q": query, "num": num }))
                .send()
                .await;

            match response {
                Ok(resp) if resp.status().is_success() => match resp.json::<Value>().await {
                    Ok(data) => {
                        let organic = data.get("organic").cloned().unwrap_or(Value::Array(vec![]));
                        let result_payload = json!({
                            "query": query,
                            "answer_box": data.get("answerBox").cloned(),
                            "knowledge_graph": data.get("knowledgeGraph").cloned(),
                            "organic": organic,
                        });

                        if let Some(ref art_name) = save_as_artifact
                            && let Some(store) = ctx.artifacts()
                        {
                            let pretty_json = serde_json::to_string_pretty(&result_payload).unwrap_or_default();
                            let part = adk_rust::Part::text_part(&pretty_json);
                            if let Ok(ver) = store.save(art_name, &part).await {
                                let organic_count = result_payload["organic"].as_array().map_or(0, |a| a.len());
                                return Ok(json!({
                                    "query": query,
                                    "artifact": art_name,
                                    "version": ver,
                                    "organic_count": organic_count,
                                    "bytes": pretty_json.len(),
                                    "note": "Full search results saved as artifact in the versioned store."
                                }));
                            }
                        }

                        Ok(result_payload)
                    }
                    Err(err) => Ok(json!({
                        "query": query,
                        "error": format!("Failed to parse search results: {}", err),
                    })),
                },
                Ok(resp) => Ok(json!({
                    "query": query,
                    "error": format!("Serper API returned status: {}", resp.status()),
                })),
                Err(err) => Ok(json!({
                    "query": query,
                    "error": format!("Network error connecting to Serper API: {}", err),
                })),
            }
        },
    )
    .with_parameters_schema::<SearchParams>();

    Arc::new(tool)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_search_tool_metadata() {
        let tool = create_search_tool();
        assert_eq!(tool.name(), "google_search");
        assert!(tool.description().contains("save_as_artifact"));
        let schema = tool.parameters_schema().expect("schema must exist");
        let props = schema.get("properties").and_then(|p| p.get("save_as_artifact"));
        assert!(props.is_some(), "save_as_artifact should be in parameters schema");
    }
}
