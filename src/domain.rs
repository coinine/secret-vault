//! domain.rs：定义密码库核心领域模型、AI 权限策略、过期计算规则与统一错误类型（SRP / DRY）。
//! 依赖：serde、chrono、thiserror。不负责：加密算法、SQLite SQL 或 HTTP 协议。

use std::collections::BTreeMap;

use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Deserializer, Serialize};
use thiserror::Error;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum AiPolicy {
    Ask,
    Auto,
    Deny,
}

impl AiPolicy {
    pub fn as_str(&self) -> &'static str {
        match self {
            AiPolicy::Ask => "ask",
            AiPolicy::Auto => "auto",
            AiPolicy::Deny => "deny",
        }
    }

    pub fn parse_loose(raw: &str) -> Option<Self> {
        match raw.trim().to_lowercase().as_str() {
            "ask" => Some(AiPolicy::Ask),
            "auto" => Some(AiPolicy::Auto),
            "deny" => Some(AiPolicy::Deny),
            _ => None,
        }
    }
}

impl<'de> Deserialize<'de> for AiPolicy {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let raw = String::deserialize(deserializer)?;
        AiPolicy::parse_loose(&raw).ok_or_else(|| {
            serde::de::Error::custom(format!(
                "invalid ai_policy '{}': expected ask, auto, or deny",
                raw
            ))
        })
    }
}

impl Default for AiPolicy {
    fn default() -> Self {
        AiPolicy::Ask
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ApprovalMode {
    Chat,
    Approve,
}

impl ApprovalMode {
    pub fn as_str(&self) -> &'static str {
        match self {
            ApprovalMode::Chat => "chat",
            ApprovalMode::Approve => "approve",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SecretFile {
    pub filename: String,
    #[serde(default = "default_mime")]
    pub mime_type: String,
    #[serde(default = "default_encoding")]
    pub encoding: String, // "utf8" | "base64"
    pub content: String,
    #[serde(default)]
    pub sha256: String,
    #[serde(default)]
    pub size_bytes: usize,
}

fn default_mime() -> String {
    "application/octet-stream".to_string()
}

fn default_encoding() -> String {
    "utf8".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SecretFileSummary {
    pub filename: String,
    pub mime_type: String,
    pub sha256: String,
    pub size_bytes: usize,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct SecretPayload {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub content: Option<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub fields: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub files: Vec<SecretFile>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SecretMetadata {
    pub id: String,
    pub title: String,
    pub description: String,
    pub tags: Vec<String>,
    pub env: String,
    pub expires_at: Option<String>,
    pub ai_policy: AiPolicy,
    pub storage_backend: String, // "local" | "vaultwarden"
    pub vw_cipher_id: Option<String>,
    pub vw_synced_at: Option<String>,
    pub field_keys: Vec<String>,
    pub files: Vec<SecretFileSummary>,
    pub created_at: String,
    pub updated_at: String,
    pub last_used_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SecretRecord {
    pub metadata: SecretMetadata,
    pub payload: SecretPayload,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SecretListItem {
    #[serde(flatten)]
    pub metadata: SecretMetadata,
    pub score: f64,
    pub expiration_status: String, // "none" | "valid" | "expiring_soon" | "expired"
    pub days_until_expiry: Option<i64>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct SaveSecretInput {
    pub title: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub content: Option<String>,
    #[serde(default)]
    pub fields: BTreeMap<String, String>,
    #[serde(default)]
    pub files: Vec<SecretFile>,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default = "default_env")]
    pub env: String,
    #[serde(default)]
    pub expires_at: Option<String>,
    #[serde(default)]
    pub ai_policy: AiPolicy,
    #[serde(default)]
    pub sync_to_vaultwarden: bool,
    #[serde(default)]
    pub client_name: Option<String>,
}

fn default_env() -> String {
    "shared".to_string()
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct UpdateSecretInput {
    pub title: Option<String>,
    pub description: Option<String>,
    pub content: Option<String>,
    pub fields: Option<BTreeMap<String, String>>,
    pub files: Option<Vec<SecretFile>>,
    pub tags: Option<Vec<String>>,
    pub env: Option<String>,
    /// Use Some("") to clear expiration date
    pub expires_at: Option<String>,
    pub ai_policy: Option<AiPolicy>,
    #[serde(default)]
    pub sync_to_vaultwarden: bool,
    #[serde(default)]
    pub user_confirmed: bool,
    pub client_name: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct SearchQuery {
    pub q: Option<String>,
    pub env: Option<String>,
    pub tag: Option<String>,
    pub ai_policy: Option<AiPolicy>,
    #[serde(default)]
    pub include_denied: bool,
    pub limit: Option<usize>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct GetSecretInput {
    #[serde(default)]
    pub reason: String,
    #[serde(default)]
    pub user_confirmed: bool,
    #[serde(default)]
    pub client_name: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum GetSecretOutcome {
    Granted {
        decision: String,
        message: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        lease_expires_at: Option<String>,
        id: String,
        title: String,
        description: String,
        env: String,
        tags: Vec<String>,
        expires_at: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        content: Option<String>,
        #[serde(skip_serializing_if = "BTreeMap::is_empty")]
        fields: BTreeMap<String, String>,
        #[serde(skip_serializing_if = "Vec::is_empty")]
        files: Vec<SecretFile>,
    },
    NeedsUserConfirmation {
        message: String,
        candidate: SecretListItem,
    },
    PendingApproval {
        message: String,
        request: ApprovalRequest,
    },
    Denied {
        message: String,
    },
    NotFound {
        message: String,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApprovalRequest {
    pub id: String,
    pub secret_id: String,
    pub secret_title: String,
    pub secret_env: String,
    pub client_name: String,
    pub reason: String,
    pub status: String, // "pending" | "approved" | "denied" | "expired"
    pub lease_seconds: i64,
    pub created_at: String,
    pub resolved_at: Option<String>,
    pub expires_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AccessLease {
    pub id: String,
    pub secret_id: String,
    pub client_name: String,
    pub granted_by: String,
    pub created_at: String,
    pub expires_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuditLogEntry {
    pub id: String,
    pub timestamp: String,
    pub client_name: String,
    pub secret_id: Option<String>,
    pub secret_title: Option<String>,
    pub action: String,
    pub decision: String,
    pub reason: String,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct SyncReport {
    pub pulled_created: usize,
    pub pulled_updated: usize,
    pub pushed_count: usize,
    pub skipped_count: usize,
    pub synced_at: String,
}

#[derive(Debug, Error)]
pub enum VaultError {
    #[error("validation error: {0}")]
    Validation(String),
    #[error("not found: {0}")]
    NotFound(String),
    #[error("forbidden: {0}")]
    Forbidden(String),
    #[error("crypto error: {0}")]
    Crypto(String),
    #[error("storage error: {0}")]
    Storage(String),
    #[error("vaultwarden error: {0}")]
    Vaultwarden(String),
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
}

/// 统一计算凭据过期状态（单处权威规则，DRY）。支持 `YYYY-MM-DD` 与 RFC3339 时间戳。
pub fn compute_expiration(expires_at: Option<&str>, soon_days: i64) -> (String, Option<i64>) {
    let Some(raw) = expires_at.map(str::trim).filter(|s| !s.is_empty()) else {
        return ("none".to_string(), None);
    };

    let days_opt: Option<i64> = if let Ok(date) = NaiveDate::parse_from_str(raw, "%Y-%m-%d") {
        Some((date - Utc::now().date_naive()).num_days())
    } else if let Ok(dt) = DateTime::parse_from_rfc3339(raw) {
        let secs = (dt.with_timezone(&Utc) - Utc::now()).num_seconds();
        Some((secs as f64 / 86400.0).ceil() as i64)
    } else {
        None
    };

    let Some(days) = days_opt else {
        return ("none".to_string(), None);
    };

    if days <= 0 {
        ("expired".to_string(), Some(days))
    } else if days <= soon_days {
        ("expiring_soon".to_string(), Some(days))
    } else {
        ("valid".to_string(), Some(days))
    }
}

pub fn normalize_tags(tags: &[String]) -> Vec<String> {
    let mut seen = std::collections::HashSet::new();
    let mut out = Vec::new();
    for raw in tags {
        for part in raw.split(|c| c == ',' || c == '，') {
            let trimmed = part.trim();
            if !trimmed.is_empty() && seen.insert(trimmed.to_lowercase()) {
                out.push(trimmed.to_string());
            }
        }
    }
    out
}
