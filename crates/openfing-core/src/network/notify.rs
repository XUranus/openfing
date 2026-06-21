use lettre::AsyncTransport;
use serde::{Deserialize, Serialize};
use tracing::{info, warn};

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
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WebhookConfig {
    pub enabled: bool,
    pub url: String,
    pub secret: Option<String>,
}

impl Default for WebhookConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            url: String::new(),
            secret: None,
        }
    }
}

/// Notification settings
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct NotificationConfig {
    pub email: EmailConfig,
    pub webhook: WebhookConfig,
}

/// Send an email notification via SMTP
pub fn send_email(config: &EmailConfig, subject: &str, body: &str) -> anyhow::Result<()> {
    if !config.enabled {
        return Ok(());
    }

    // Build SMTP connection
    let builder = lettre::Message::builder()
        .from(config.from_address.parse()?)
        .to(config.to_address.parse()?)
        .subject(subject);

    let message = builder.body(body.to_string())?;

    let credentials = lettre::transport::smtp::authentication::Credentials::new(
        config.smtp_username.clone(),
        config.smtp_password.clone(),
    );

    let smtp_server = &config.smtp_server;
    let smtp_port = config.smtp_port;

    if config.use_tls {
        let transport = lettre::AsyncSmtpTransport::<lettre::Tokio1Executor>::starttls_relay(smtp_server)?
            .port(smtp_port)
            .credentials(credentials)
            .build();

        // Block on async send
        let rt = tokio::runtime::Runtime::new()?;
        rt.block_on(transport.send(message))?;
    } else {
        let transport = lettre::AsyncSmtpTransport::<lettre::Tokio1Executor>::builder_dangerous(smtp_server)
            .port(smtp_port)
            .credentials(credentials)
            .build();

        let rt = tokio::runtime::Runtime::new()?;
        rt.block_on(transport.send(message))?;
    }

    info!("Email notification sent: {}", subject);
    Ok(())
}

/// Send a webhook notification (HTTP POST with JSON body)
pub async fn send_webhook(config: &WebhookConfig, event_type: &str, message: &str) -> anyhow::Result<()> {
    if !config.enabled || config.url.is_empty() {
        return Ok(());
    }

    let client = reqwest::Client::new();
    let payload = serde_json::json!({
        "event": event_type,
        "message": message,
        "timestamp": std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs(),
    });

    let body = serde_json::to_string(&payload)?;
    let mut req = client.post(&config.url)
        .header("Content-Type", "application/json")
        .body(body);

    if let Some(ref secret) = config.secret {
        req = req.header("X-Webhook-Secret", secret);
    }

    let resp = req.send().await?;
    if !resp.status().is_success() {
        warn!("Webhook returned status: {}", resp.status());
    } else {
        info!("Webhook notification sent: {}", event_type);
    }

    Ok(())
}
