use lettre::Transport;
use serde::{Deserialize, Serialize};
use std::sync::LazyLock;
use tracing::{info, warn};

static HTTP_CLIENT: LazyLock<reqwest::Client> = LazyLock::new(reqwest::Client::new);

/// Email notification configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EmailConfig {
    pub enabled: bool,
    pub smtp_server: String,
    pub smtp_port: u16,
    pub smtp_username: String,
    pub smtp_password: String,
    pub from_address: String,
    pub to_address: String,
    pub use_tls: bool,
}

impl Default for EmailConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            smtp_server: String::new(),
            smtp_port: 587,
            smtp_username: String::new(),
            smtp_password: String::new(),
            from_address: String::new(),
            to_address: String::new(),
            use_tls: true,
        }
    }
}

/// Webhook notification configuration
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct WebhookConfig {
    pub enabled: bool,
    pub url: String,
    pub secret: Option<String>,
}

/// Notification settings
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct NotificationConfig {
    pub email: EmailConfig,
    pub webhook: WebhookConfig,
}

/// Send an email notification via SMTP
pub async fn send_email(config: &EmailConfig, subject: &str, body: &str) -> anyhow::Result<()> {
    if !config.enabled {
        return Ok(());
    }

    // Build SMTP message
    let builder = lettre::Message::builder()
        .from(config.from_address.parse()?)
        .to(config.to_address.parse()?)
        .subject(subject);

    let message = builder.body(body.to_string())?;

    let credentials = if config.smtp_username.is_empty() && config.smtp_password.is_empty() {
        None
    } else {
        Some(lettre::transport::smtp::authentication::Credentials::new(
            config.smtp_username.clone(),
            config.smtp_password.clone(),
        ))
    };

    let smtp_server = config.smtp_server.clone();
    let smtp_port = config.smtp_port;
    let use_tls = config.use_tls;
    let subject = subject.to_string();

    // Run the blocking SMTP send on a dedicated thread via spawn_blocking
    tokio::task::spawn_blocking(move || -> anyhow::Result<()> {
        if use_tls {
            let mut builder = lettre::transport::smtp::SmtpTransport::starttls_relay(&smtp_server)?
                .port(smtp_port);
            if let Some(credentials) = credentials {
                builder = builder.credentials(credentials);
            }
            let transport = builder.build();
            transport.send(&message)?;
        } else {
            let mut builder =
                lettre::transport::smtp::SmtpTransport::builder_dangerous(&smtp_server)
                    .port(smtp_port);
            if let Some(credentials) = credentials {
                builder = builder.credentials(credentials);
            }
            let transport = builder.build();
            transport.send(&message)?;
        }
        Ok(())
    })
    .await??;

    info!("Email notification sent: {}", subject);
    Ok(())
}

/// Send a webhook notification (HTTP POST with JSON body)
pub async fn send_webhook(
    config: &WebhookConfig,
    event_type: &str,
    message: &str,
) -> anyhow::Result<()> {
    if !config.enabled || config.url.is_empty() {
        return Ok(());
    }

    let client = &*HTTP_CLIENT;
    let payload = serde_json::json!({
        "event": event_type,
        "message": message,
        "timestamp": std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs(),
    });

    let body = serde_json::to_string(&payload)?;
    let mut req = client
        .post(&config.url)
        .header("Content-Type", "application/json")
        .body(body);

    if let Some(ref secret) = config.secret {
        req = req.header("X-Webhook-Secret", secret);
    }

    let resp = req.send().await?;
    if !resp.status().is_success() {
        let status = resp.status();
        warn!("Webhook returned status: {}", status);
        return Err(anyhow::anyhow!("Webhook returned HTTP {status}"));
    }

    info!("Webhook notification sent: {}", event_type);
    Ok(())
}
