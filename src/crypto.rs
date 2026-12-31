//! crypto.rs：主密钥加载（环境变量或 0600 本地密钥文件）与每条记录独立随机 DEK + AES-256-GCM 信封加密（SRP / DIP）。
//! 依赖：aes-gcm、sha2、rand、base64、hex、domain。不负责：SQLite 存储或 Vaultwarden 通信。

use std::fs;
use std::path::PathBuf;

use aes_gcm::aead::{Aead, KeyInit, Payload};
use aes_gcm::{Aes256Gcm, Nonce};
use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine;
use rand::RngCore;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::domain::{SecretPayload, VaultError};

/// DIP 抽象：主密钥（KEK）存储接口
pub trait MasterKeyStore: Send + Sync {
    fn backend_name(&self) -> &'static str;
    fn master_key(&self) -> Result<[u8; 32], VaultError>;
}

/// DIP 抽象：业务载荷加解密接口
pub trait PayloadCipher: Send + Sync {
    fn encrypt_payload(&self, secret_id: &str, payload: &SecretPayload) -> Result<String, VaultError>;
    fn decrypt_payload(&self, secret_id: &str, envelope_json: &str) -> Result<SecretPayload, VaultError>;
}

pub struct EnvOrFileMasterKeyStore {
    key: [u8; 32],
    backend: &'static str,
}

impl EnvOrFileMasterKeyStore {
    pub fn initialize(data_dir: &PathBuf, env_hex: Option<&str>) -> Result<Self, VaultError> {
        if let Some(hex_str) = env_hex {
            let key = parse_hex_key(hex_str, "MASTER_KEY_HEX")?;
            return Ok(Self {
                key,
                backend: "env",
            });
        }

        fs::create_dir_all(data_dir)?;
        set_unix_mode(data_dir, 0o700);
        let key_path = data_dir.join(".master.key");

        if key_path.exists() {
            let content = fs::read_to_string(&key_path)?;
            let key = parse_hex_key(&content, &key_path.display().to_string())?;
            return Ok(Self {
                key,
                backend: "file",
            });
        }

        let mut key = [0u8; 32];
        rand::thread_rng().fill_bytes(&mut key);
        fs::write(&key_path, format!("{}\n", hex::encode(key)))?;
        set_unix_mode(&key_path, 0o600);
        Ok(Self {
            key,
            backend: "file",
        })
    }

    #[cfg(test)]
    pub fn from_bytes(key: [u8; 32]) -> Self {
        Self {
            key,
            backend: "test-memory",
        }
    }
}

impl MasterKeyStore for EnvOrFileMasterKeyStore {
    fn backend_name(&self) -> &'static str {
        self.backend
    }

    fn master_key(&self) -> Result<[u8; 32], VaultError> {
        Ok(self.key)
    }
}

fn parse_hex_key(raw: &str, source: &str) -> Result<[u8; 32], VaultError> {
    let bytes = hex::decode(raw.trim())
        .map_err(|e| VaultError::Crypto(format!("invalid hex master key from {}: {}", source, e)))?;
    if bytes.len() != 32 {
        return Err(VaultError::Crypto(format!(
            "master key from {} must be 32 bytes (64 hex chars), got {} bytes",
            source,
            bytes.len()
        )));
    }
    let mut arr = [0u8; 32];
    arr.copy_from_slice(&bytes);
    Ok(arr)
}

#[cfg(unix)]
fn set_unix_mode(path: &PathBuf, mode: u32) {
    use std::os::unix::fs::PermissionsExt;
    let _ = fs::set_permissions(path, fs::Permissions::from_mode(mode));
}

#[cfg(not(unix))]
fn set_unix_mode(_path: &PathBuf, _mode: u32) {}

#[derive(Serialize, Deserialize)]
struct EnvelopeV1 {
    v: u8,
    alg: String,
    dek_iv: String,
    dek_ct: String,
    data_iv: String,
    data_ct: String,
}

pub struct EnvelopeCrypto<K: MasterKeyStore> {
    key_store: K,
}

impl<K: MasterKeyStore> EnvelopeCrypto<K> {
    pub fn new(key_store: K) -> Self {
        Self { key_store }
    }

    pub fn backend_name(&self) -> &'static str {
        self.key_store.backend_name()
    }
}

fn gcm_encrypt(key: &[u8; 32], plaintext: &[u8], aad: &[u8]) -> Result<(String, String), VaultError> {
    let cipher = Aes256Gcm::new_from_slice(key)
        .map_err(|e| VaultError::Crypto(format!("cipher init failed: {}", e)))?;
    let mut iv = [0u8; 12];
    rand::thread_rng().fill_bytes(&mut iv);
    let ct = cipher
        .encrypt(
            Nonce::from_slice(&iv),
            Payload {
                msg: plaintext,
                aad,
            },
        )
        .map_err(|e| VaultError::Crypto(format!("aes-gcm encrypt failed: {}", e)))?;
    Ok((B64.encode(iv), B64.encode(ct)))
}

fn gcm_decrypt(key: &[u8; 32], iv_b64: &str, ct_b64: &str, aad: &[u8]) -> Result<Vec<u8>, VaultError> {
    let iv = B64
        .decode(iv_b64)
        .map_err(|e| VaultError::Crypto(format!("invalid iv base64: {}", e)))?;
    if iv.len() != 12 {
        return Err(VaultError::Crypto("invalid aes-gcm nonce length".to_string()));
    }
    let ct = B64
        .decode(ct_b64)
        .map_err(|e| VaultError::Crypto(format!("invalid ct base64: {}", e)))?;
    let cipher = Aes256Gcm::new_from_slice(key)
        .map_err(|e| VaultError::Crypto(format!("cipher init failed: {}", e)))?;
    cipher
        .decrypt(
            Nonce::from_slice(&iv),
            Payload { msg: &ct, aad },
        )
        .map_err(|_| VaultError::Crypto("aes-gcm authentication failed (tampered or wrong key)".to_string()))
}

impl<K: MasterKeyStore> PayloadCipher for EnvelopeCrypto<K> {
    fn encrypt_payload(&self, secret_id: &str, payload: &SecretPayload) -> Result<String, VaultError> {
        let kek = self.key_store.master_key()?;
        let mut dek = [0u8; 32];
        rand::thread_rng().fill_bytes(&mut dek);

        let plaintext = serde_json::to_vec(payload)
            .map_err(|e| VaultError::Crypto(format!("payload serialize failed: {}", e)))?;

        let (dek_iv, dek_ct) = gcm_encrypt(&kek, &dek, format!("dek:{}", secret_id).as_bytes())?;
        let (data_iv, data_ct) =
            gcm_encrypt(&dek, &plaintext, format!("data:{}", secret_id).as_bytes())?;

        // Zeroize DEK on stack
        dek.fill(0);

        let env = EnvelopeV1 {
            v: 1,
            alg: "aes-256-gcm".to_string(),
            dek_iv,
            dek_ct,
            data_iv,
            data_ct,
        };
        serde_json::to_string(&env)
            .map_err(|e| VaultError::Crypto(format!("envelope serialize failed: {}", e)))
    }

    fn decrypt_payload(&self, secret_id: &str, envelope_json: &str) -> Result<SecretPayload, VaultError> {
        let env: EnvelopeV1 = serde_json::from_str(envelope_json)
            .map_err(|e| VaultError::Crypto(format!("envelope parse failed: {}", e)))?;
        if env.v != 1 || env.alg != "aes-256-gcm" {
            return Err(VaultError::Crypto(format!(
                "unsupported envelope v={} alg={}",
                env.v, env.alg
            )));
        }

        let kek = self.key_store.master_key()?;
        let mut dek_vec = gcm_decrypt(
            &kek,
            &env.dek_iv,
            &env.dek_ct,
            format!("dek:{}", secret_id).as_bytes(),
        )?;
        if dek_vec.len() != 32 {
            return Err(VaultError::Crypto("invalid unwrapped DEK length".to_string()));
        }
        let mut dek = [0u8; 32];
        dek.copy_from_slice(&dek_vec);
        dek_vec.fill(0);

        let plaintext = gcm_decrypt(
            &dek,
            &env.data_iv,
            &env.data_ct,
            format!("data:{}", secret_id).as_bytes(),
        )?;
        dek.fill(0);

        serde_json::from_slice(&plaintext)
            .map_err(|e| VaultError::Crypto(format!("payload deserialize failed: {}", e)))
    }
}

pub fn sha256_hex(data: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(data);
    hex::encode(hasher.finalize())
}

pub fn random_id(prefix: &str) -> String {
    let mut bytes = [0u8; 8];
    rand::thread_rng().fill_bytes(&mut bytes);
    format!("{}_{}", prefix, hex::encode(bytes))
}
