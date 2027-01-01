//! vaultwarden.rs：纯 Rust 实现 Bitwarden / Vaultwarden 客户端端到端加密与双向同步（SRP）。
//! 支持 PBKDF2-SHA256 (kdf=0)、Argon2id (kdf=1)、HKDF-Expand、AES-256-CBC + HMAC-SHA256 EncString。
//! 依赖：reqwest、aes、cbc、hmac、sha2、pbkdf2、argon2、VaultStore。

use std::collections::BTreeMap;
use std::time::Duration;

use aes::cipher::{block_padding::Pkcs7, BlockDecryptMut, BlockEncryptMut, KeyIvInit};
use argon2::{Algorithm, Argon2, Params, Version};
use base64::engine::general_purpose::{STANDARD as B64, URL_SAFE_NO_PAD as B64URL};
use base64::Engine;
use chrono::Utc;
use hmac::{Hmac, Mac};
use pbkdf2::pbkdf2_hmac_array;
use rand::RngCore;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;

use crate::config::AppConfig;
use crate::domain::{
    SecretMetadata, SecretPayload, SecretRecord, SyncReport, VaultError,
};
use crate::storage::{CreateRowInput, UpdateRowInput, VaultStore};

type HmacSha256 = Hmac<Sha256>;
type Aes256CbcEnc = cbc::Encryptor<aes::Aes256>;
type Aes256CbcDec = cbc::Decryptor<aes::Aes256>;

#[derive(Debug, Clone)]
pub struct SymmetricKeyPair {
    pub enc_key: [u8; 32],
    pub mac_key: [u8; 32],
}

#[derive(Debug, Clone)]
pub struct KdfParams {
    pub kdf: u8,
    pub iterations: u32,
    pub memory_mib: Option<u32>,
    pub parallelism: Option<u32>,
}

/// RFC 5869 HKDF-Expand (SHA-256)，匹配 Bitwarden 密钥扩展规范
pub fn hkdf_expand_sha256(prk: &[u8], info: &[u8]) -> [u8; 32] {
    let mut mac = <HmacSha256 as Mac>::new_from_slice(prk).expect("hmac accepts any key length");
    mac.update(info);
    mac.update(&[1u8]);
    let res = mac.finalize().into_bytes();
    let mut out = [0u8; 32];
    out.copy_from_slice(&res);
    out
}

pub fn derive_master_key(password: &str, email: &str, params: &KdfParams) -> Result<[u8; 32], VaultError> {
    let salt = email.trim().to_lowercase();
    match params.kdf {
        0 => Ok(pbkdf2_hmac_array::<Sha256, 32>(
            password.as_bytes(),
            salt.as_bytes(),
            params.iterations,
        )),
        1 => {
            let mut hasher = Sha256::new();
            hasher.update(salt.as_bytes());
            let salt_hash = hasher.finalize();
            let mem_kib = params.memory_mib.unwrap_or(64).saturating_mul(1024);
            let para = params.parallelism.unwrap_or(4);
            let argon_params = Params::new(mem_kib, params.iterations, para, Some(32))
                .map_err(|e| VaultError::Crypto(format!("invalid argon2 params: {}", e)))?;
            let argon = Argon2::new(Algorithm::Argon2id, Version::V0x13, argon_params);
            let mut out = [0u8; 32];
            argon
                .hash_password_into(password.as_bytes(), &salt_hash, &mut out)
                .map_err(|e| VaultError::Crypto(format!("argon2id derive failed: {}", e)))?;
            Ok(out)
        }
        other => Err(VaultError::Crypto(format!("unsupported Bitwarden KDF: {}", other))),
    }
}

pub fn derive_master_password_hash(master_key: &[u8; 32], password: &str) -> String {
    let hash = pbkdf2_hmac_array::<Sha256, 32>(master_key, password.as_bytes(), 1);
    B64.encode(hash)
}

pub fn stretch_master_key(master_key: &[u8; 32]) -> SymmetricKeyPair {
    SymmetricKeyPair {
        enc_key: hkdf_expand_sha256(master_key, b"enc"),
        mac_key: hkdf_expand_sha256(master_key, b"mac"),
    }
}

pub fn encrypt_bytes_enc_string(plaintext: &[u8], keys: &SymmetricKeyPair) -> String {
    let mut iv = [0u8; 16];
    rand::thread_rng().fill_bytes(&mut iv);
    let ct = Aes256CbcEnc::new(&keys.enc_key.into(), &iv.into())
        .encrypt_padded_vec_mut::<Pkcs7>(plaintext);
    let mut mac = <HmacSha256 as Mac>::new_from_slice(&keys.mac_key).expect("hmac key");
    mac.update(&iv);
    mac.update(&ct);
    let tag = mac.finalize().into_bytes();
    format!("2.{}|{}|{}", B64.encode(iv), B64.encode(ct), B64.encode(tag))
}

pub fn encrypt_str_enc_string(plaintext: &str, keys: &SymmetricKeyPair) -> String {
    encrypt_bytes_enc_string(plaintext.as_bytes(), keys)
}

pub fn decrypt_enc_string_bytes(enc: &str, keys: &SymmetricKeyPair) -> Result<Vec<u8>, VaultError> {
    let (prefix, rest) = enc
        .split_once('.')
        .ok_or_else(|| VaultError::Crypto("malformed Bitwarden EncString".to_string()))?;
    let parts: Vec<&str> = rest.split('|').collect();

    match prefix {
        "2" => {
            if parts.len() != 3 {
                return Err(VaultError::Crypto("malformed Type 2 EncString".to_string()));
            }
            let iv = B64
                .decode(parts[0])
                .map_err(|e| VaultError::Crypto(e.to_string()))?;
            let ct = B64
                .decode(parts[1])
                .map_err(|e| VaultError::Crypto(e.to_string()))?;
            let provided_mac = B64
                .decode(parts[2])
                .map_err(|e| VaultError::Crypto(e.to_string()))?;

            let mut mac = <HmacSha256 as Mac>::new_from_slice(&keys.mac_key).expect("hmac key");
            mac.update(&iv);
            mac.update(&ct);
            let expected = mac.finalize().into_bytes();
            if provided_mac.len() != expected.len() || !bool::from(provided_mac.ct_eq(&expected)) {
                return Err(VaultError::Crypto("Bitwarden EncString MAC verification failed".to_string()));
            }

            let iv_arr: [u8; 16] = iv
                .try_into()
                .map_err(|_| VaultError::Crypto("invalid CBC IV length".to_string()))?;
            Aes256CbcDec::new(&keys.enc_key.into(), &iv_arr.into())
                .decrypt_padded_vec_mut::<Pkcs7>(&ct)
                .map_err(|_| VaultError::Crypto("AES-CBC unpad failed".to_string()))
        }
        "0" => {
            if parts.len() < 2 {
                return Err(VaultError::Crypto("malformed Type 0 EncString".to_string()));
            }
            let iv = B64
                .decode(parts[0])
                .map_err(|e| VaultError::Crypto(e.to_string()))?;
            let ct = B64
                .decode(parts[1])
                .map_err(|e| VaultError::Crypto(e.to_string()))?;
            let iv_arr: [u8; 16] = iv
                .try_into()
                .map_err(|_| VaultError::Crypto("invalid CBC IV length".to_string()))?;
            Aes256CbcDec::new(&keys.enc_key.into(), &iv_arr.into())
                .decrypt_padded_vec_mut::<Pkcs7>(&ct)
                .map_err(|_| VaultError::Crypto("AES-CBC unpad failed".to_string()))
        }
        other => Err(VaultError::Crypto(format!("unsupported EncString type: {}", other))),
    }
}

pub fn decrypt_enc_string_utf8(enc: Option<&str>, keys: &SymmetricKeyPair) -> Result<String, VaultError> {
    let Some(s) = enc.filter(|v| !v.is_empty()) else {
        return Ok(String::new());
    };
    let bytes = decrypt_enc_string_bytes(s, keys)?;
    String::from_utf8(bytes).map_err(|e| VaultError::Crypto(format!("invalid utf8: {}", e)))
}

pub fn decrypt_user_symmetric_key(protected_key: &str, master_key: &[u8; 32]) -> Result<SymmetricKeyPair, VaultError> {
    let stretched = stretch_master_key(master_key);
    let raw = decrypt_enc_string_bytes(protected_key, &stretched)?;
    if raw.len() != 64 {
        return Err(VaultError::Crypto(format!(
            "unexpected user key length: {} (expected 64)",
            raw.len()
        )));
    }
    let mut enc_key = [0u8; 32];
    let mut mac_key = [0u8; 32];
    enc_key.copy_from_slice(&raw[..32]);
    mac_key.copy_from_slice(&raw[32..64]);
    Ok(SymmetricKeyPair { enc_key, mac_key })
}

// --- Vaultwarden HTTP Client & Sync ---

#[derive(Debug, Clone, Serialize)]
pub struct VwStatus {
    pub configured: bool,
    pub server_url: String,
    pub email: String,
    pub reachable: bool,
    pub authenticated: bool,
    pub detail: String,
}

#[derive(Debug, Deserialize)]
struct PreloginResp {
    #[serde(alias = "Kdf", default)]
    kdf: u8,
    #[serde(alias = "KdfIterations", default = "default_iters")]
    kdf_iterations: u32,
    #[serde(alias = "KdfMemory")]
    kdf_memory: Option<u32>,
    #[serde(alias = "KdfParallelism")]
    kdf_parallelism: Option<u32>,
}

fn default_iters() -> u32 {
    600_000
}

#[derive(Debug, Deserialize)]
struct TokenResp {
    access_token: Option<String>,
    #[serde(rename = "Key", alias = "key")]
    key: Option<String>,
}

#[derive(Debug, Deserialize)]
struct SyncResp {
    #[serde(alias = "Ciphers", default)]
    ciphers: Vec<RawCipher>,
}

#[derive(Debug, Deserialize)]
struct RawCipher {
    #[serde(alias = "Id", default)]
    id: String,
    #[serde(alias = "Type", default = "default_cipher_type")]
    r#type: u8,
    #[serde(alias = "Name")]
    name: Option<String>,
    #[serde(alias = "Notes")]
    notes: Option<String>,
    #[serde(alias = "DeletedDate")]
    deleted_date: Option<String>,
    #[serde(alias = "Login")]
    login: Option<RawLogin>,
    #[serde(alias = "Fields", default)]
    fields: Option<Vec<RawField>>,
}

fn default_cipher_type() -> u8 {
    2
}

#[derive(Debug, Deserialize)]
struct RawLogin {
    #[serde(alias = "Username")]
    username: Option<String>,
    #[serde(alias = "Password")]
    password: Option<String>,
    #[serde(alias = "Totp")]
    totp: Option<String>,
    #[serde(alias = "Uris", default)]
    uris: Option<Vec<RawUri>>,
}

#[derive(Debug, Deserialize)]
struct RawUri {
    #[serde(alias = "Uri")]
    uri: Option<String>,
}

#[derive(Debug, Deserialize)]
struct RawField {
    #[serde(alias = "Name")]
    name: Option<String>,
    #[serde(alias = "Value")]
    value: Option<String>,
}

pub struct VaultwardenBridge {
    http: reqwest::Client,
    config: AppConfig,
}

impl VaultwardenBridge {
    /// is_local_vw_url：判断目标地址是否为本机回环或同编排内网容器，用于自动绕过外部系统代理（单一职责）。
    pub fn is_local_vw_url(url: &str) -> bool {
        let rest = url
            .strip_prefix("https://")
            .or_else(|| url.strip_prefix("http://"))
            .unwrap_or(url);
        let authority = rest.split('/').next().unwrap_or("");
        let host = if authority.starts_with('[') {
            authority
                .split(']')
                .next()
                .map(|h| format!("{}]", h))
                .unwrap_or_default()
        } else {
            authority.split(':').next().unwrap_or("").to_ascii_lowercase()
        };
        matches!(
            host.as_str(),
            "127.0.0.1" | "localhost" | "[::1]" | "vaultwarden" | "secret-vault-vaultwarden"
        )
    }

    /// build_http_client：统一构建携带 Bitwarden 协议头、本机 TLS 策略及代理绕过规则的 HTTP 客户端（单一职责 / DRY）。
    /// 依赖：AppConfig、reqwest。不负责：认证状态与密文加解密。
    fn build_http_client(config: &AppConfig) -> reqwest::Client {
        let mut headers = reqwest::header::HeaderMap::new();
        headers.insert(
            reqwest::header::HeaderName::from_static("bitwarden-client-name"),
            reqwest::header::HeaderValue::from_static("web"),
        );
        let version_val = reqwest::header::HeaderValue::from_str(&config.vw_client_version)
            .unwrap_or_else(|_| reqwest::header::HeaderValue::from_static("2026.11.5"));
        headers.insert(
            reqwest::header::HeaderName::from_static("bitwarden-client-version"),
            version_val,
        );

        let mut builder = reqwest::Client::builder()
            .timeout(Duration::from_secs(12))
            .default_headers(headers)
            .danger_accept_invalid_certs(config.vw_tls_insecure);

        if Self::is_local_vw_url(&config.vw_url) {
            builder = builder.no_proxy();
        }

        builder.build().expect("reqwest client build")
    }

    pub fn new(config: AppConfig) -> Self {
        let http = Self::build_http_client(&config);
        Self { http, config }
    }

    pub async fn status(&self) -> VwStatus {
        let url = self.config.vw_url.clone();
        let configured = self.config.vw_configured();
        let alive_res = self.http.get(format!("{}/alive", url)).send().await;

        let reachable = matches!(alive_res, Ok(ref r) if r.status().is_success());
        if !reachable {
            return VwStatus {
                configured,
                server_url: url,
                email: self.config.vw_email.clone(),
                reachable: false,
                authenticated: false,
                detail: "本机 Vaultwarden 未可达（请确认 docker compose 中的 vaultwarden 容器已启动）"
                    .to_string(),
            };
        }

        if !configured {
            return VwStatus {
                configured: false,
                server_url: url,
                email: self.config.vw_email.clone(),
                reachable: true,
                authenticated: false,
                detail: "Vaultwarden 容器运行中，尚未在环境变量配置 VW_EMAIL / VW_PASSWORD（可先访问 https://127.0.0.1:8222 注册本地账号）".to_string(),
            };
        }

        match self.login().await {
            Ok(_) => VwStatus {
                configured: true,
                server_url: url,
                email: self.config.vw_email.clone(),
                reachable: true,
                authenticated: true,
                detail: "已连接并认证本机 Vaultwarden，可双向同步。".to_string(),
            },
            Err(e) => VwStatus {
                configured: true,
                server_url: url,
                email: self.config.vw_email.clone(),
                reachable: true,
                authenticated: false,
                detail: e.to_string(),
            },
        }
    }

    async fn login(&self) -> Result<(String, SymmetricKeyPair), VaultError> {
        if !self.config.vw_configured() {
            return Err(VaultError::Vaultwarden(
                "未配置 VW_EMAIL / VW_PASSWORD，无法登录本机 Vaultwarden。".to_string(),
            ));
        }

        let email_lower = self.config.vw_email.to_lowercase();
        let pre_res = self
            .http
            .post(format!("{}/identity/accounts/prelogin", self.config.vw_url))
            .json(&serde_json::json!({ "email": email_lower }))
            .send()
            .await
            .map_err(|e| VaultError::Vaultwarden(format!("prelogin failed: {}", e)))?;

        if !pre_res.status().is_success() {
            let status = pre_res.status();
            let txt = pre_res.text().await.unwrap_or_default();
            return Err(VaultError::Vaultwarden(format!(
                "prelogin HTTP {}: {}",
                status, txt
            )));
        }

        let pre: PreloginResp = pre_res
            .json()
            .await
            .map_err(|e| VaultError::Vaultwarden(format!("prelogin parse failed: {}", e)))?;

        let master_key = derive_master_key(
            &self.config.vw_password,
            &email_lower,
            &KdfParams {
                kdf: pre.kdf,
                iterations: pre.kdf_iterations,
                memory_mib: pre.kdf_memory,
                parallelism: pre.kdf_parallelism,
            },
        )?;
        let password_hash = derive_master_password_hash(&master_key, &self.config.vw_password);

        let mut hasher = Sha256::new();
        hasher.update(b"rust-secret-vault-gateway");
        let device_id = hex::encode(hasher.finalize())[..32].to_string();

        let tok_res = self
            .http
            .post(format!("{}/identity/connect/token", self.config.vw_url))
            .header("Auth-Email", B64URL.encode(email_lower.as_bytes()))
            .form(&[
                ("grant_type", "password"),
                ("username", email_lower.as_str()),
                ("password", password_hash.as_str()),
                ("scope", "api offline_access"),
                ("client_id", "web"),
                ("deviceType", "10"),
                ("deviceIdentifier", device_id.as_str()),
                ("deviceName", "secret-vault-gateway"),
            ])
            .send()
            .await
            .map_err(|e| VaultError::Vaultwarden(format!("token request failed: {}", e)))?;

        if !tok_res.status().is_success() {
            let status = tok_res.status();
            let txt = tok_res.text().await.unwrap_or_default();
            return Err(VaultError::Vaultwarden(format!(
                "Vaultwarden login HTTP {}: {}",
                status, txt
            )));
        }

        let tok: TokenResp = tok_res
            .json()
            .await
            .map_err(|e| VaultError::Vaultwarden(format!("token parse failed: {}", e)))?;
        let access_token = tok
            .access_token
            .ok_or_else(|| VaultError::Vaultwarden("missing access_token".to_string()))?;
        let protected_key = tok
            .key
            .ok_or_else(|| VaultError::Vaultwarden("missing protected Key".to_string()))?;
        let user_keys = decrypt_user_symmetric_key(&protected_key, &master_key)?;
        Ok((access_token, user_keys))
    }

    pub async fn push_record(
        &self,
        store: &VaultStore,
        record: &SecretRecord,
    ) -> Result<SecretMetadata, VaultError> {
        let (token, keys) = self.login().await?;
        let body = build_encrypted_cipher_body(record, &keys);

        let req = if let Some(ref cid) = record.metadata.vw_cipher_id {
            self.http
                .put(format!("{}/api/ciphers/{}", self.config.vw_url, cid))
                .bearer_auth(&token)
                .json(&body)
        } else {
            self.http
                .post(format!("{}/api/ciphers", self.config.vw_url))
                .bearer_auth(&token)
                .json(&body)
        };

        let res = req
            .send()
            .await
            .map_err(|e| VaultError::Vaultwarden(format!("push cipher failed: {}", e)))?;
        if !res.status().is_success() {
            let status = res.status();
            let txt = res.text().await.unwrap_or_default();
            return Err(VaultError::Vaultwarden(format!(
                "push cipher HTTP {}: {}",
                status, txt
            )));
        }

        let saved: RawCipher = res
            .json()
            .await
            .map_err(|e| VaultError::Vaultwarden(format!("push response parse failed: {}", e)))?;
        let now = Utc::now().to_rfc3339();
        let updated = store
            .update(
                &record.metadata.id,
                UpdateRowInput {
                    storage_backend: Some("vaultwarden".to_string()),
                    vw_cipher_id: Some(Some(saved.id.clone())),
                    vw_synced_at: Some(Some(now)),
                    ..Default::default()
                },
            )?
            .unwrap_or_else(|| record.metadata.clone());

        let _ = store.record_audit(
            "vaultwarden-sync",
            Some(&record.metadata.id),
            Some(&record.metadata.title),
            "sync",
            "allowed",
            "push to local Vaultwarden",
            &format!("vw_cipher_id={}", saved.id),
        );
        Ok(updated)
    }

    pub async fn sync_all(&self, store: &VaultStore) -> Result<SyncReport, VaultError> {
        let (token, keys) = self.login().await?;
        let res = self
            .http
            .get(format!("{}/api/sync", self.config.vw_url))
            .bearer_auth(&token)
            .send()
            .await
            .map_err(|e| VaultError::Vaultwarden(format!("sync request failed: {}", e)))?;
        if !res.status().is_success() {
            let status = res.status();
            let txt = res.text().await.unwrap_or_default();
            return Err(VaultError::Vaultwarden(format!(
                "/api/sync HTTP {}: {}",
                status, txt
            )));
        }

        let sync_resp: SyncResp = res
            .json()
            .await
            .map_err(|e| VaultError::Vaultwarden(format!("sync parse failed: {}", e)))?;
        let now = Utc::now().to_rfc3339();

        let mut pulled_created = 0usize;
        let mut pulled_updated = 0usize;
        let mut pushed_count = 0usize;
        let mut skipped_count = 0usize;

        for raw in sync_resp.ciphers {
            if raw.deleted_date.is_some() || (raw.r#type != 1 && raw.r#type != 2) {
                skipped_count += 1;
                continue;
            }
            let title = decrypt_enc_string_utf8(raw.name.as_deref(), &keys)?;
            let notes = decrypt_enc_string_utf8(raw.notes.as_deref(), &keys)?;
            let mut fields = BTreeMap::new();

            if let Some(ref login) = raw.login {
                let u = decrypt_enc_string_utf8(login.username.as_deref(), &keys)?;
                let p = decrypt_enc_string_utf8(login.password.as_deref(), &keys)?;
                let t = decrypt_enc_string_utf8(login.totp.as_deref(), &keys)?;
                if !u.is_empty() {
                    fields.insert("username".to_string(), u);
                }
                if !p.is_empty() {
                    fields.insert("password".to_string(), p);
                }
                if !t.is_empty() {
                    fields.insert("totp".to_string(), t);
                }
                if let Some(ref uris) = login.uris {
                    let dec_uris: Vec<String> = uris
                        .iter()
                        .filter_map(|u| decrypt_enc_string_utf8(u.uri.as_deref(), &keys).ok())
                        .filter(|s| !s.is_empty())
                        .collect();
                    if !dec_uris.is_empty() {
                        fields.insert("url".to_string(), dec_uris.join(", "));
                    }
                }
            }
            if let Some(ref extra) = raw.fields {
                for f in extra {
                    let k = decrypt_enc_string_utf8(f.name.as_deref(), &keys)?;
                    let v = decrypt_enc_string_utf8(f.value.as_deref(), &keys)?;
                    if !k.is_empty() && !v.is_empty() {
                        fields.insert(k, v);
                    }
                }
            }

            let content = if notes.trim().is_empty() {
                None
            } else {
                Some(notes)
            };

            if let Some(existing) = store.find_by_vw_cipher_id(&raw.id)? {
                let full = store.get_record(&existing.id)?;
                let mut merged_fields = full.as_ref().map(|r| r.payload.fields.clone()).unwrap_or_default();
                for (k, v) in fields {
                    merged_fields.insert(k, v);
                }
                let preserved_files = full.map(|r| r.payload.files).unwrap_or_default();
                // Keep custom SQLite AI description, tags, env, ai_policy intact!
                store.update(
                    &existing.id,
                    UpdateRowInput {
                        title: Some(if title.is_empty() { existing.title } else { title }),
                        storage_backend: Some("vaultwarden".to_string()),
                        vw_synced_at: Some(Some(now.clone())),
                        payload: Some(SecretPayload {
                            content,
                            fields: merged_fields,
                            files: preserved_files,
                        }),
                        ..Default::default()
                    },
                )?;
                pulled_updated += 1;
            } else {
                let desc = if raw.r#type == 1 {
                    format!(
                        "来自本机 Vaultwarden 的网站账号（{}）",
                        fields.get("url").cloned().unwrap_or_else(|| title.clone())
                    )
                } else {
                    "来自本机 Vaultwarden 的安全笔记".to_string()
                };
                store.create(CreateRowInput {
                    title: if title.is_empty() { "(未命名)".to_string() } else { title },
                    description: desc,
                    tags: vec!["vaultwarden".to_string()],
                    env: "shared".to_string(),
                    expires_at: None,
                    ai_policy: self.config.vw_default_policy,
                    storage_backend: "vaultwarden".to_string(),
                    vw_cipher_id: Some(raw.id),
                    vw_synced_at: Some(now.clone()),
                    payload: SecretPayload {
                        content,
                        fields,
                        files: Vec::new(),
                    },
                })?;
                pulled_created += 1;
            }
        }

        // Push any local secrets marked storage_backend='vaultwarden' that lack a vw_cipher_id
        for meta in store.list_pending_vw_push()? {
            if let Some(rec) = store.get_record(&meta.id)? {
                self.push_record(store, &rec).await?;
                pushed_count += 1;
            }
        }

        let _ = store.record_audit(
            "vaultwarden-sync",
            None,
            None,
            "sync",
            "allowed",
            "bidirectional sync",
            &format!(
                "created={}, updated={}, pushed={}",
                pulled_created, pulled_updated, pushed_count
            ),
        );

        Ok(SyncReport {
            pulled_created,
            pulled_updated,
            pushed_count,
            skipped_count,
            synced_at: now,
        })
    }
}

fn build_encrypted_cipher_body(record: &SecretRecord, keys: &SymmetricKeyPair) -> serde_json::Value {
    let enc_opt = |v: Option<&str>| -> serde_json::Value {
        match v.filter(|s| !s.is_empty()) {
            Some(s) => serde_json::Value::String(encrypt_str_enc_string(s, keys)),
            None => serde_json::Value::Null,
        }
    };

    let notes_text = record
        .payload
        .content
        .as_deref()
        .filter(|s| !s.is_empty())
        .or_else(|| {
            if record.metadata.description.is_empty() {
                None
            } else {
                Some(record.metadata.description.as_str())
            }
        });

    let fields_json: Vec<serde_json::Value> = record
        .payload
        .fields
        .iter()
        .filter(|(_, v)| !v.is_empty())
        .map(|(k, v)| {
            serde_json::json!({
                "name": encrypt_str_enc_string(k, keys),
                "value": encrypt_str_enc_string(v, keys),
                "type": 1
            })
        })
        .collect();

    // Use Secure Note (type=2) for freeform/mixed secrets so arbitrary content & fields round-trip losslessly
    serde_json::json!({
        "type": 2,
        "name": encrypt_str_enc_string(&record.metadata.title, keys),
        "notes": enc_opt(notes_text),
        "favorite": false,
        "reprompt": 0,
        "secureNote": { "type": 0 },
        "fields": fields_json
    })
}
