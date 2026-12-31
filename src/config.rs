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
}

impl AppConfig {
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
            .unwrap_or_else(|_| "http://vaultwarden:80".to_string())
            .trim()
            .trim_end_matches('/')
            .to_string();
        let vw_email = env::var("VW_EMAIL").unwrap_or_default().trim().to_string();
        let vw_password = env::var("VW_PASSWORD").unwrap_or_default();
        let vw_default_policy = AiPolicy::parse_loose(
            &env::var("VW_DEFAULT_POLICY").unwrap_or_else(|_| "ask".to_string()),
        )
        .unwrap_or(AiPolicy::Ask);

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
        }
    }

    pub fn vw_configured(&self) -> bool {
        !self.vw_url.is_empty() && !self.vw_email.is_empty() && !self.vw_password.is_empty()
    }
}
