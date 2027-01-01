//! main.rs：组合根（Composition Root），初始化配置、主密钥、SQLite、Vaultwarden 桥接与 Axum HTTP/MCP 服务（SRP / DIP）。

mod api;
mod config;
mod crypto;
mod domain;
mod mcp;
mod service;
mod storage;
mod vaultwarden;

use std::sync::Arc;

use tokio::net::TcpListener;
use tracing::info;
use tracing_subscriber::EnvFilter;

use crate::api::{build_router, AppState};
use crate::config::AppConfig;
use crate::crypto::{EnvelopeCrypto, EnvOrFileMasterKeyStore};
use crate::service::VaultService;
use crate::storage::VaultStore;
use crate::vaultwarden::VaultwardenBridge;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| EnvFilter::new("secret_vault_gateway=info")),
        )
        .init();

    let cfg = AppConfig::from_env();
    let key_store = EnvOrFileMasterKeyStore::initialize(
        &cfg.data_dir,
        cfg.master_key_hex.as_deref(),
    )?;
    let cipher = Arc::new(EnvelopeCrypto::new(key_store));
    let key_backend = cipher.backend_name();

    let db_path = cfg.data_dir.join("vault.sqlite");
    let store = Arc::new(VaultStore::open(&db_path, cipher)?);
    let vw = Arc::new(VaultwardenBridge::new(cfg.clone()));
    let service = Arc::new(VaultService::new(store, vw, cfg.clone(), key_backend));

    let state = AppState {
        service,
        config: cfg.clone(),
    };
    let app = build_router(state);

    let listener = TcpListener::bind(&cfg.bind_addr).await?;
    info!(
        bind_addr = %cfg.bind_addr,
        db = %db_path.display(),
        key_backend = key_backend,
        approval_mode = cfg.approval_mode.as_str(),
        "secret-vault-gateway started (REST /api/* + Streamable HTTP MCP /mcp)"
    );

    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await?;
    Ok(())
}

async fn shutdown_signal() {
    let ctrl_c = async {
        let _ = tokio::signal::ctrl_c().await;
    };
    #[cfg(unix)]
    let terminate = async {
        if let Ok(mut sig) =
            tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
        {
            sig.recv().await;
        }
    };
    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c => {},
        _ = terminate => {},
    }
    info!("shutting down secret-vault-gateway");
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    use crate::domain::{
        AiPolicy, ApprovalMode, GetSecretInput, GetSecretOutcome, SaveSecretInput, SearchQuery,
        SecretFile, SecretPayload, UpdateSecretInput,
    };
    use crate::vaultwarden::{
        decrypt_enc_string_utf8, decrypt_user_symmetric_key, derive_master_key,
        derive_master_password_hash, encrypt_bytes_enc_string, encrypt_str_enc_string,
        stretch_master_key, KdfParams,
    };
    use crate::crypto::PayloadCipher;
    use rand::RngCore;

    fn test_service(approval_mode: ApprovalMode) -> VaultService {
        let mut key = [0u8; 32];
        rand::thread_rng().fill_bytes(&mut key);
        let cipher = Arc::new(EnvelopeCrypto::new(EnvOrFileMasterKeyStore::from_bytes(key)));
        let store = Arc::new(VaultStore::open_memory(cipher).unwrap());
        let cfg = AppConfig {
            bind_addr: "127.0.0.1:0".into(),
            data_dir: std::env::temp_dir(),
            approval_mode,
            api_token: None,
            master_key_hex: None,
            vw_url: "https://127.0.0.1:1".into(),
            vw_email: String::new(),
            vw_password: String::new(),
            vw_default_policy: AiPolicy::Ask,
            vw_tls_insecure: true,
            vw_client_version: "2026.11.5".into(),
        };
        let vw = Arc::new(VaultwardenBridge::new(cfg.clone()));
        VaultService::new(store, vw, cfg, "test-memory")
    }

    #[test]
    fn config_bool_and_local_vw_url_detection() {
        assert!(AppConfig::parse_bool(None, true));
        assert!(!AppConfig::parse_bool(Some("false"), true));
        assert!(!AppConfig::parse_bool(Some("0"), true));
        assert!(AppConfig::parse_bool(Some("true"), false));
        assert!(VaultwardenBridge::is_local_vw_url("https://vaultwarden:80"));
        assert!(VaultwardenBridge::is_local_vw_url("https://127.0.0.1:8222"));
        assert!(VaultwardenBridge::is_local_vw_url("https://[::1]:8222"));
        assert!(!VaultwardenBridge::is_local_vw_url("https://vault.example.com"));
    }

    #[test]
    fn envelope_crypto_roundtrip_and_aad_binding() {
        let mut key = [0u8; 32];
        rand::thread_rng().fill_bytes(&mut key);
        let cipher = EnvelopeCrypto::new(EnvOrFileMasterKeyStore::from_bytes(key));
        let payload = SecretPayload {
            content: Some("CF_TOKEN=cf_live_12345".into()),
            fields: BTreeMap::from([("env".into(), "prod".into())]),
            files: vec![],
        };
        let enc = cipher.encrypt_payload("sec_a", &payload).unwrap();
        assert!(!enc.contains("cf_live_12345"));
        assert_eq!(cipher.decrypt_payload("sec_a", &enc).unwrap(), payload);
        assert!(cipher.decrypt_payload("sec_b", &enc).is_err());
    }

    #[test]
    fn bitwarden_crypto_pbkdf2_argon2_and_encstring() {
        let mk_pbkdf2 = derive_master_key(
            "MasterPass#2026",
            "Owner@Local.Dev",
            &KdfParams {
                kdf: 0,
                iterations: 1000,
                memory_mib: None,
                parallelism: None,
            },
        )
        .unwrap();
        let hash = derive_master_password_hash(&mk_pbkdf2, "MasterPass#2026");
        assert!(!hash.is_empty());

        let mk_argon = derive_master_key(
            "MasterPass#2026",
            "Owner@Local.Dev",
            &KdfParams {
                kdf: 1,
                iterations: 2,
                memory_mib: Some(16),
                parallelism: Some(1),
            },
        )
        .unwrap();
        assert_eq!(mk_argon.len(), 32);

        let mut user_raw = [0u8; 64];
        rand::thread_rng().fill_bytes(&mut user_raw);
        let protected = encrypt_bytes_enc_string(&user_raw, &stretch_master_key(&mk_pbkdf2));
        let unlocked = decrypt_user_symmetric_key(&protected, &mk_pbkdf2).unwrap();
        assert_eq!(unlocked.enc_key, user_raw[..32]);
        assert_eq!(unlocked.mac_key, user_raw[32..64]);

        let ct = encrypt_str_enc_string("Cloudflare 生产 Token", &unlocked);
        assert!(ct.starts_with("2."));
        assert_eq!(
            decrypt_enc_string_utf8(Some(&ct), &unlocked).unwrap(),
            "Cloudflare 生产 Token"
        );
    }

    #[tokio::test]
    async fn freeform_save_list_search_confirm_get_update_delete_flow() {
        let svc = test_service(ApprovalMode::Chat);

        // 1. Save arbitrary freeform ASK secret
        let cf = svc
            .save(SaveSecretInput {
                title: "Cloudflare 域名解析 Key".into(),
                description: "用于修改 example.com 的 DNS 解析与清缓存，仅 DNS 编辑权限".into(),
                content: Some("Token: cf_secret_abc999\nZoneID: zone_001".into()),
                fields: BTreeMap::new(),
                files: vec![],
                tags: vec!["cloudflare".into(), "dns".into()],
                env: "prod".into(),
                expires_at: Some("2027-01-10".into()),
                ai_policy: AiPolicy::Ask,
                sync_to_vaultwarden: false,
                client_name: Some("test-ai".into()),
            })
            .await
            .unwrap();

        // 2. Save AUTO (high-privilege) secret with key file
        let db = svc
            .save(SaveSecretInput {
                title: "测试环境 PostgreSQL".into(),
                description: "联调测试数据库只读账号，AI 可随时读取排查问题".into(),
                content: Some("postgres://ro:testpass@192.0.2.50:5432/orders".into()),
                fields: BTreeMap::new(),
                files: vec![SecretFile {
                    filename: "ca.pem".into(),
                    mime_type: "application/x-pem-file".into(),
                    encoding: "utf8".into(),
                    content: "-----BEGIN CERTIFICATE-----\nDEMO\n-----END CERTIFICATE-----".into(),
                    sha256: String::new(),
                    size_bytes: 0,
                }],
                tags: vec!["postgres".into(), "test".into()],
                env: "test".into(),
                expires_at: None,
                ai_policy: AiPolicy::Auto,
                sync_to_vaultwarden: false,
                client_name: Some("test-ai".into()),
            })
            .await
            .unwrap();

        // 3. Save DENY personal secret
        let bank = svc
            .save(SaveSecretInput {
                title: "个人网银密码".into(),
                description: "个人生活网银，禁止 AI 读取".into(),
                content: Some("bank_super_secret".into()),
                fields: BTreeMap::new(),
                files: vec![],
                tags: vec!["personal".into()],
                env: "shared".into(),
                expires_at: None,
                ai_policy: AiPolicy::Deny,
                sync_to_vaultwarden: false,
                client_name: Some("test-ai".into()),
            })
            .await
            .unwrap();

        // 4. List excludes DENY by default and never contains plaintext
        let listed = svc.list(&SearchQuery::default(), "test-ai").unwrap();
        assert_eq!(listed.len(), 2);
        let listed_json = serde_json::to_string(&listed).unwrap();
        assert!(!listed_json.contains("cf_secret_abc999"));
        assert!(!listed_json.contains("testpass"));

        // 5. Search Chinese+English natural language
        let hits = svc
            .list(
                &SearchQuery {
                    q: Some("cloudflare 改解析".into()),
                    ..Default::default()
                },
                "test-ai",
            )
            .unwrap();
        assert_eq!(hits[0].metadata.id, cf.id);

        // 6. Get DENY -> denied
        let deny_out = svc
            .get(
                &bank.id,
                GetSecretInput {
                    reason: "try".into(),
                    user_confirmed: true,
                    client_name: Some("test-ai".into()),
                },
            )
            .unwrap();
        assert!(matches!(deny_out, GetSecretOutcome::Denied { .. }));

        // 7. Get AUTO -> immediately granted
        let auto_out = svc
            .get(
                &db.id,
                GetSecretInput {
                    reason: "查测试订单".into(),
                    user_confirmed: false,
                    client_name: Some("test-ai".into()),
                },
            )
            .unwrap();
        match auto_out {
            GetSecretOutcome::Granted {
                decision,
                content,
                files,
                ..
            } => {
                assert_eq!(decision, "auto");
                assert!(content.unwrap().contains("testpass"));
                assert_eq!(files.len(), 1);
            }
            other => panic!("expected Granted, got {:?}", other),
        }

        // 8. Get ASK without user_confirmed -> NeedsUserConfirmation
        let ask_1 = svc
            .get(
                &cf.id,
                GetSecretInput {
                    reason: "查 DNS".into(),
                    user_confirmed: false,
                    client_name: Some("test-ai".into()),
                },
            )
            .unwrap();
        assert!(matches!(ask_1, GetSecretOutcome::NeedsUserConfirmation { .. }));

        // 9. Get ASK with user_confirmed=true -> Granted (chat_confirmed)
        let ask_2 = svc
            .get(
                &cf.id,
                GetSecretInput {
                    reason: "查 DNS".into(),
                    user_confirmed: true,
                    client_name: Some("test-ai".into()),
                },
            )
            .unwrap();
        match ask_2 {
            GetSecretOutcome::Granted {
                decision, content, ..
            } => {
                assert_eq!(decision, "chat_confirmed");
                assert!(content.unwrap().contains("cf_secret_abc999"));
            }
            other => panic!("expected Granted, got {:?}", other),
        }

        // 10. Update: promoting to AUTO without user_confirmed must fail
        assert!(svc
            .update(
                &cf.id,
                UpdateSecretInput {
                    ai_policy: Some(AiPolicy::Auto),
                    user_confirmed: false,
                    ..Default::default()
                },
            )
            .await
            .is_err());

        // 11. Delete requires user_confirmed=true
        assert!(svc.delete(&cf.id, false, "test-ai").is_err());
        assert!(svc.delete(&cf.id, true, "test-ai").unwrap());

        // 12. Audits never contain plaintext
        let audits = svc.list_audits(50).unwrap();
        assert!(!audits.is_empty());
        let audits_json = serde_json::to_string(&audits).unwrap();
        assert!(!audits_json.contains("cf_secret_abc999"));
        assert!(!audits_json.contains("bank_super_secret"));
    }

    #[tokio::test]
    async fn approval_mode_approve_creates_pending_request_and_lease() {
        let svc = test_service(ApprovalMode::Approve);
        let saved = svc
            .save(SaveSecretInput {
                title: "生产 SSH 私钥".into(),
                description: "登录生产跳板机".into(),
                content: Some("-----BEGIN OPENSSH PRIVATE KEY-----\nDEMO".into()),
                fields: BTreeMap::new(),
                files: vec![],
                tags: vec!["ssh".into()],
                env: "prod".into(),
                expires_at: None,
                ai_policy: AiPolicy::Ask,
                sync_to_vaultwarden: false,
                client_name: Some("ai".into()),
            })
            .await
            .unwrap();

        let pending = svc
            .get(
                &saved.id,
                GetSecretInput {
                    reason: "排查线上错误".into(),
                    user_confirmed: true,
                    client_name: Some("ai".into()),
                },
            )
            .unwrap();
        let req_id = match pending {
            GetSecretOutcome::PendingApproval { request, .. } => request.id,
            other => panic!("expected PendingApproval, got {:?}", other),
        };

        // Resolve with 600s JIT lease
        let resolved = svc.resolve_approval(&req_id, "approved", 600).unwrap();
        assert_eq!(resolved.status, "approved");

        let collected = svc.collect_approval(&req_id).unwrap();
        assert!(matches!(collected, GetSecretOutcome::Granted { .. }));

        // Subsequent request hits active lease
        let second = svc
            .get(
                &saved.id,
                GetSecretInput {
                    reason: "二次排查".into(),
                    user_confirmed: true,
                    client_name: Some("ai".into()),
                },
            )
            .unwrap();
        assert!(matches!(
            second,
            GetSecretOutcome::Granted { decision, .. } if decision == "lease"
        ));
    }
}
