//! Webhook alerts for agent status changes and newly synced events.

use crate::db::{AgentSummary, SyncEvent};
use reqwest::Client;
use serde_json::{json, Value};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tracing::{debug, warn};

fn now_epoch() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

#[derive(Clone)]
pub struct AlertService {
    webhook_url: Option<String>,
    client: Client,
}

impl AlertService {
    pub fn new(webhook_url: Option<String>) -> Self {
        let client = Client::builder()
            .timeout(Duration::from_secs(10))
            .user_agent(format!("openfing-hub/{}", env!("CARGO_PKG_VERSION")))
            .build()
            .unwrap_or_else(|_| Client::new());
        Self {
            webhook_url: webhook_url.filter(|u| !u.trim().is_empty()),
            client,
        }
    }

    pub fn enabled(&self) -> bool {
        self.webhook_url.is_some()
    }

    fn base_payload(kind: &str, agent: &AgentSummary, message: String) -> Value {
        json!({
            "source": "openfing-hub",
            "type": kind,
            "timestamp": now_epoch(),
            "message": message,
            "agent": {
                "id": agent.id,
                "name": agent.name,
                "site": agent.site,
                "hostname": agent.hostname,
                "interface": agent.interface,
                "version": agent.version,
                "status": agent.status,
            }
        })
    }

    pub async fn agent_online(&self, agent: &AgentSummary) {
        let site = agent.site.as_deref().unwrap_or("default");
        let message = format!("Agent {} ({}) is online", agent.name, site);
        let payload = Self::base_payload("agent_online", agent, message);
        self.send(payload).await;
    }

    pub async fn agent_offline(&self, agent: &AgentSummary) {
        let site = agent.site.as_deref().unwrap_or("default");
        let message = format!("Agent {} ({}) is offline", agent.name, site);
        let payload = Self::base_payload("agent_offline", agent, message);
        self.send(payload).await;
    }

    pub async fn sync_event(&self, agent: &AgentSummary, event: &SyncEvent) {
        let mut payload = Self::base_payload(
            &event.event_type,
            agent,
            event
                .detail
                .clone()
                .unwrap_or_else(|| format!("{} event from {}", event.event_type, agent.name)),
        );
        if let Some(object) = payload.as_object_mut() {
            object.insert(
                "event".to_string(),
                json!({
                    "timestamp": event.timestamp,
                    "event_type": event.event_type,
                    "ip": event.ip,
                    "detail": event.detail,
                }),
            );
        }
        self.send(payload).await;
    }

    async fn send(&self, payload: Value) {
        let Some(url) = self.webhook_url.as_deref() else {
            return;
        };
        match self.client.post(url).json(&payload).send().await {
            Ok(response) if response.status().is_success() => {
                debug!("Hub webhook delivered ({})", payload["type"]);
            }
            Ok(response) => {
                warn!("Hub webhook returned HTTP {}", response.status());
            }
            Err(e) => warn!("Hub webhook failed: {e}"),
        }
    }
}
