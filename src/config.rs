//! config.rs：从环境变量解析网关运行配置（SRP）。
//! 依赖：std::env、std::path、domain。不负责：数据库或网络初始化。

use std::env;
use std::path::PathBuf;

use crate::domain::{AiPolicy, ApprovalMode};

#[derive(Debug, Clone)]
pub struct AppConfig {
    pub bind_addr: String,
    pub data_dir: PathBuf,
    pub approval_mode: ApprovalMode,
    pub api_token: Option<String>,
    pub master_key_hex: Option<String>,
    pub vw_url: String,
    pub vw_email: String,
    pub vw_password: String,
    pub vw_default_policy: AiPolicy,
    pub vw_tls_insecure: bool,
    pub vw_client_version: String,
}

impl AppConfig {
    /// parse_bool：解析布尔环境变量字符串（单一职责）。依赖：无。不负责：读取进程环境或副作用。
    pub fn parse_bool(raw: Option<&str>, default: bool) -> bool {
        match raw.map(|s| s.trim().to_ascii_lowercase()) {
            Some(v) if matches!(v.as_str(), "1" | "true" | "yes" | "on") => true,
            Some(v) if matches!(v.as_str(), "0" | "false" | "no" | "off") => false,
            _ => default,
        }
    }

    /// from_env：从进程环境变量构建不可变运行配置（单一职责）。依赖：std::env、AiPolicy。不负责：网络或存储初始化。
    pub fn from_env() -> Self {
        let bind_addr = env::var("BIND_ADDR").unwrap_or_else(|_| "0.0.0.0:4789".to_string());
        let data_dir = PathBuf::from(env::var("DATA_DIR").unwrap_or_else(|_| "./data".to_string()));
        let approval_mode = match env::var("APPROVAL_MODE")
            .unwrap_or_else(|_| "chat".to_string())
            .trim()
            .to_lowercase()
            .as_str()
        {
            "approve" => ApprovalMode::Approve,
            _ => ApprovalMode::Chat,
        };
        let api_token = env::var("GATEWAY_API_TOKEN")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        let master_key_hex = env::var("MASTER_KEY_HEX")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        let vw_url = env::var("VW_URL")
            .unwrap_or_else(|_| "https://vaultwarden:80".to_string())
            .trim()
            .trim_end_matches('/')
            .to_string();
        let vw_email = env::var("VW_EMAIL").unwrap_or_default().trim().to_string();
        let vw_password = env::var("VW_PASSWORD").unwrap_or_default();
        let vw_default_policy = AiPolicy::parse_loose(
            &env::var("VW_DEFAULT_POLICY").unwrap_or_else(|_| "ask".to_string()),
        )
        .unwrap_or(AiPolicy::Ask);
        let vw_tls_insecure = Self::parse_bool(env::var("VW_TLS_INSECURE").ok().as_deref(), true);
        let vw_client_version = env::var("VW_CLIENT_VERSION")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "2026.11.5".to_string());

        Self {
            bind_addr,
            data_dir,
            approval_mode,
            api_token,
            master_key_hex,
            vw_url,
            vw_email,
            vw_password,
            vw_default_policy,
            vw_tls_insecure,
            vw_client_version,
        }
    }

    pub fn vw_configured(&self) -> bool {
        !self.vw_url.is_empty() && !self.vw_email.is_empty() && !self.vw_password.is_empty()
    }
}
