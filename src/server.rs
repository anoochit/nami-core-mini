use adk_artifact::ArtifactService;
use adk_runner::Runner;
use adk_rust::Agent;
use adk_rust::server::auth_bridge::{RequestContext, RequestContextError, RequestContextExtractor};
use adk_rust::server::background::{BackgroundState, CronState, start_cron_scheduler};
use adk_rust::server::{ServerBuilder, ServerConfig};
use adk_session::SqliteSessionService;
use adk_surface::{LocalSource, SurfaceEngine};
use axum::Router;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::config::NamiConfig;

/// Single-user local identity extractor so `/api/surface/*` routes receive a `RequestContext`.
struct LocalUserExtractor {
    user_id: String,
}

#[adk_rust::async_trait]
impl RequestContextExtractor for LocalUserExtractor {
    async fn extract(
        &self,
        _parts: &axum::http::request::Parts,
    ) -> Result<RequestContext, RequestContextError> {
        Ok(RequestContext {
            user_id: self.user_id.clone(),
            scopes: vec!["operator".to_string(), "admin".to_string()],
            metadata: HashMap::new(),
        })
    }
}

pub struct NamiServer {
    pub base_url: String,
    shutdown: Option<tokio::sync::oneshot::Sender<()>>,
    task: Option<tokio::task::JoinHandle<Result<(), std::io::Error>>>,
}

pub fn build_server_config(
    agent: Arc<dyn Agent>,
    session_service: Arc<SqliteSessionService>,
    artifact_service: Option<Arc<dyn ArtifactService>>,
    config: &NamiConfig,
) -> anyhow::Result<ServerConfig> {
    let mut server_config = ServerConfig::new(
        Arc::new(adk_rust::SingleAgentLoader::new(agent)),
        session_service,
    )
    .with_request_context(Arc::new(LocalUserExtractor {
        user_id: config.cli.user_id.clone(),
    }));
    if let Some(artifact_svc) = artifact_service {
        server_config = server_config.with_artifact_service(artifact_svc);
    }
    if let Some(compaction) = crate::compaction::build_compaction_config(config)? {
        tracing::info!(
            interval = compaction.compaction_interval,
            "Enabled Context Compaction (post-run, every {} turns)",
            compaction.compaction_interval
        );
        server_config = server_config.with_compaction(compaction);
    }
    Ok(server_config)
}

pub fn build_app(
    agent: Arc<dyn Agent>,
    session_service: Arc<SqliteSessionService>,
    artifact_service: Option<Arc<dyn ArtifactService>>,
    config: &NamiConfig,
) -> anyhow::Result<Router> {
    let server_config = build_server_config(
        agent.clone(),
        session_service.clone(),
        artifact_service.clone(),
        config,
    )?;

    let mut runner_builder = Runner::builder()
        .app_name("nami")
        .agent(agent.clone())
        .session_service(session_service.clone());

    if let Some(ref artifact_svc) = artifact_service {
        runner_builder = runner_builder.artifact_service(artifact_svc.clone());
    }

    let runner = Arc::new(runner_builder.build()?);

    let agent_name = agent.name();
    let mut background = BackgroundState::new().with_agent(agent_name, runner.clone());

    if agent_name != "nami" {
        background = background.with_agent("nami", runner.clone());
    }

    let cron = CronState::new(background.clone());
    start_cron_scheduler(cron.clone());

    // สร้าง LocalSource และ SurfaceEngine สำหรับเชื่อมต่อ Web Home UI (/ui/) และ API (/api/surface/*)
    let source = LocalSource::builder("nami")
        .sessions(session_service)
        .runner(runner)
        .build()?;
    let engine = SurfaceEngine::builder(Arc::new(source)).build();

    let app = ServerBuilder::new(server_config)
        .add_api_routes(adk_surface::web::router(engine))
        .add_root_routes(adk_surface::web::home())
        .with_background_runs(background)
        .with_cron_jobs(cron)
        .enable_shutdown_endpoint()
        .build();

    Ok(app)
}

impl NamiServer {
    /// Binds, spawns the server, and polls /api/health until it answers.
    pub async fn start(app: axum::Router, host: &str, port: u16) -> anyhow::Result<Self> {
        let addr_str = format!("{}:{}", host, port);
        let listener = match tokio::net::TcpListener::bind(&addr_str).await {
            Ok(l) => l,
            Err(e) => {
                anyhow::bail!(
                    "Failed to bind to {}: {}. Port may already be in use. Try passing --port <port> or --url <base_url>.",
                    addr_str,
                    e
                );
            }
        };

        let local_addr = listener.local_addr()?;
        let effective_ip = if local_addr.ip().is_unspecified() {
            "127.0.0.1".to_string()
        } else {
            local_addr.ip().to_string()
        };
        let base_url = format!("http://{}:{}", effective_ip, local_addr.port());

        let (shutdown_tx, shutdown_rx) = tokio::sync::oneshot::channel::<()>();

        let task = tokio::spawn(async move {
            axum::serve(listener, app)
                .with_graceful_shutdown(async move {
                    let _ = shutdown_rx.await;
                })
                .await
        });

        let client = reqwest::Client::builder()
            .timeout(Duration::from_millis(500))
            .build()?;

        let health_url = format!("{}/api/health", base_url);
        let start_time = Instant::now();
        let timeout = Duration::from_secs(5);
        let mut healthy = false;

        while start_time.elapsed() < timeout {
            if let Ok(resp) = client.get(&health_url).send().await
                && resp.status().is_success()
            {
                healthy = true;
                break;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }

        if !healthy {
            let _ = shutdown_tx.send(());
            let _ = task.await;
            anyhow::bail!(
                "Server failed to become healthy within 5 seconds at {}",
                health_url
            );
        }

        Ok(Self {
            base_url,
            shutdown: Some(shutdown_tx),
            task: Some(task),
        })
    }

    /// Signals graceful shutdown and awaits the task.
    pub async fn shutdown(mut self) {
        if let Some(tx) = self.shutdown.take() {
            let _ = tx.send(());
        }
        if let Some(task) = self.task.take() {
            let _ = task.await;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_server_ephemeral_port_readiness() {
        let app = axum::Router::new().route("/api/health", axum::routing::get(|| async { "ok" }));
        let server = NamiServer::start(app, "127.0.0.1", 0).await.unwrap();
        assert!(server.base_url.starts_with("http://127.0.0.1:"));

        let client = reqwest::Client::new();
        let resp = client
            .get(format!("{}/api/health", server.base_url))
            .send()
            .await
            .unwrap();
        assert!(resp.status().is_success());

        server.shutdown().await;
    }

    #[tokio::test]
    async fn test_build_server_config_with_artifacts() {
        let temp_dir = std::env::temp_dir().join(format!("nami_srv_art_{}", uuid::Uuid::new_v4()));
        let artifact_svc = crate::artifact::create_file_artifact_service(&temp_dir).unwrap();
        let session_svc = Arc::new(SqliteSessionService::new(":memory:").await.unwrap());

        struct DummyAgent;
        #[adk_rust::async_trait]
        impl Agent for DummyAgent {
            fn name(&self) -> &str {
                "dummy"
            }
            fn description(&self) -> &str {
                "dummy agent"
            }
            fn sub_agents(&self) -> &[Arc<dyn Agent>] {
                &[]
            }
            async fn run(
                &self,
                _ctx: Arc<dyn adk_rust::InvocationContext>,
            ) -> adk_rust::Result<adk_rust::EventStream> {
                Ok(Box::pin(futures::stream::empty()))
            }
        }

        let config = NamiConfig::load_default().unwrap();
        let server_config = build_server_config(
            Arc::new(DummyAgent),
            session_svc,
            Some(artifact_svc),
            &config,
        );
        assert!(server_config.is_ok());

        let _ = std::fs::remove_dir_all(&temp_dir);
    }

    #[tokio::test]
    async fn test_build_app_mounts_surface_web_and_api() {
        let session_svc = Arc::new(SqliteSessionService::new(":memory:").await.unwrap());

        struct DummyAgent;
        #[adk_rust::async_trait]
        impl Agent for DummyAgent {
            fn name(&self) -> &str {
                "nami"
            }
            fn description(&self) -> &str {
                "dummy agent"
            }
            fn sub_agents(&self) -> &[Arc<dyn Agent>] {
                &[]
            }
            async fn run(
                &self,
                _ctx: Arc<dyn adk_rust::InvocationContext>,
            ) -> adk_rust::Result<adk_rust::EventStream> {
                Ok(Box::pin(futures::stream::empty()))
            }
        }

        let config = NamiConfig::load_default().unwrap();
        let app = build_app(Arc::new(DummyAgent), session_svc, None, &config).unwrap();
        let server = NamiServer::start(app, "127.0.0.1", 0).await.unwrap();

        let client = reqwest::Client::new();

        let ui_resp = client
            .get(format!("{}/ui/", server.base_url))
            .send()
            .await
            .unwrap();
        assert!(ui_resp.status().is_success());

        let status_resp = client
            .get(format!("{}/api/surface/status", server.base_url))
            .send()
            .await
            .unwrap();
        assert!(status_resp.status().is_success());

        server.shutdown().await;
    }
}
