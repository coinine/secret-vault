//! storage.rs：SQLite WAL 持久化、FTS5 trigram + 中英文加权检索、审批单、JIT 租约与审计日志仓库（SRP / DIP）。
//! 依赖：rusqlite、PayloadCipher 抽象、domain。不负责：HTTP 路由或 Vaultwarden 网络调用。

use std::collections::HashSet;
use std::fs;
use std::path::Path;
use std::sync::{Arc, Mutex};

use chrono::{Duration, Utc};
use rusqlite::{params, Connection, OptionalExtension};

use crate::crypto::{random_id, PayloadCipher};
use crate::domain::{
    compute_expiration, normalize_tags, AccessLease, AiPolicy, ApprovalRequest, AuditLogEntry,
    SecretFileSummary, SecretListItem, SecretMetadata, SecretPayload, SecretRecord, SearchQuery,
    VaultError,
};

pub struct CreateRowInput {
    pub title: String,
    pub description: String,
    pub tags: Vec<String>,
    pub env: String,
    pub expires_at: Option<String>,
    pub ai_policy: AiPolicy,
    pub storage_backend: String,
    pub vw_cipher_id: Option<String>,
    pub vw_synced_at: Option<String>,
    pub payload: SecretPayload,
}

#[derive(Default)]
pub struct UpdateRowInput {
    pub title: Option<String>,
    pub description: Option<String>,
    pub tags: Option<Vec<String>>,
    pub env: Option<String>,
    pub expires_at: Option<Option<String>>,
    pub ai_policy: Option<AiPolicy>,
    pub storage_backend: Option<String>,
    pub vw_cipher_id: Option<Option<String>>,
    pub vw_synced_at: Option<Option<String>>,
    pub payload: Option<SecretPayload>,
}

pub struct VaultStore {
    conn: Mutex<Connection>,
    cipher: Arc<dyn PayloadCipher>,
}

struct RawSecretRow {
    id: String,
    title: String,
    description: String,
    tags_json: String,
    env: String,
    expires_at: Option<String>,
    ai_policy: String,
    storage_backend: String,
    vw_cipher_id: Option<String>,
    vw_synced_at: Option<String>,
    field_keys_json: String,
    files_json: String,
    encrypted_payload: String,
    created_at: String,
    updated_at: String,
    last_used_at: Option<String>,
}

impl VaultStore {
    pub fn open(db_path: &Path, cipher: Arc<dyn PayloadCipher>) -> Result<Self, VaultError> {
        if let Some(parent) = db_path.parent() {
            fs::create_dir_all(parent)?;
        }
        let conn = Connection::open(db_path)
            .map_err(|e| VaultError::Storage(format!("open sqlite failed: {}", e)))?;
        let store = Self {
            conn: Mutex::new(conn),
            cipher,
        };
        store.migrate()?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = fs::set_permissions(db_path, fs::Permissions::from_mode(0o600));
        }
        Ok(store)
    }

    #[cfg(test)]
    pub fn open_memory(cipher: Arc<dyn PayloadCipher>) -> Result<Self, VaultError> {
        let conn = Connection::open_in_memory()
            .map_err(|e| VaultError::Storage(format!("open memory sqlite failed: {}", e)))?;
        let store = Self {
            conn: Mutex::new(conn),
            cipher,
        };
        store.migrate()?;
        Ok(store)
    }

    fn migrate(&self) -> Result<(), VaultError> {
        let conn = self.lock_conn()?;
        conn.execute_batch(
            "
            PRAGMA journal_mode = WAL;
            PRAGMA foreign_keys = ON;
            PRAGMA busy_timeout = 5000;

            CREATE TABLE IF NOT EXISTS secrets (
                id TEXT PRIMARY KEY,
                title TEXT NOT NULL,
                description TEXT NOT NULL DEFAULT '',
                tags_json TEXT NOT NULL DEFAULT '[]',
                env TEXT NOT NULL DEFAULT 'shared',
                expires_at TEXT,
                ai_policy TEXT NOT NULL DEFAULT 'ask',
                storage_backend TEXT NOT NULL DEFAULT 'local',
                vw_cipher_id TEXT UNIQUE,
                vw_synced_at TEXT,
                field_keys_json TEXT NOT NULL DEFAULT '[]',
                files_json TEXT NOT NULL DEFAULT '[]',
                encrypted_payload TEXT NOT NULL,
                created_at TEXT NOT NULL,
                updated_at TEXT NOT NULL,
                last_used_at TEXT
            );

            CREATE INDEX IF NOT EXISTS idx_secrets_env ON secrets(env);
            CREATE INDEX IF NOT EXISTS idx_secrets_policy ON secrets(ai_policy);
            CREATE INDEX IF NOT EXISTS idx_secrets_expires ON secrets(expires_at);

            CREATE VIRTUAL TABLE IF NOT EXISTS secrets_fts USING fts5(
                secret_id UNINDEXED,
                search_text,
                tokenize = 'trigram'
            );

            CREATE TABLE IF NOT EXISTS approval_requests (
                id TEXT PRIMARY KEY,
                secret_id TEXT NOT NULL,
                secret_title TEXT NOT NULL,
                secret_env TEXT NOT NULL,
                client_name TEXT NOT NULL,
                reason TEXT NOT NULL,
                status TEXT NOT NULL DEFAULT 'pending',
                lease_seconds INTEGER NOT NULL DEFAULT 0,
                created_at TEXT NOT NULL,
                resolved_at TEXT,
                expires_at TEXT NOT NULL
            );

            CREATE INDEX IF NOT EXISTS idx_approvals_status ON approval_requests(status, created_at DESC);

            CREATE TABLE IF NOT EXISTS access_leases (
                id TEXT PRIMARY KEY,
                secret_id TEXT NOT NULL,
                client_name TEXT NOT NULL,
                granted_by TEXT NOT NULL DEFAULT 'user',
                created_at TEXT NOT NULL,
                expires_at TEXT NOT NULL
            );

            CREATE INDEX IF NOT EXISTS idx_leases_lookup ON access_leases(secret_id, client_name, expires_at DESC);

            CREATE TABLE IF NOT EXISTS audit_logs (
                id TEXT PRIMARY KEY,
                timestamp TEXT NOT NULL,
                client_name TEXT NOT NULL,
                secret_id TEXT,
                secret_title TEXT,
                action TEXT NOT NULL,
                decision TEXT NOT NULL,
                reason TEXT NOT NULL DEFAULT '',
                detail TEXT NOT NULL DEFAULT ''
            );

            CREATE INDEX IF NOT EXISTS idx_audit_ts ON audit_logs(timestamp DESC);
            ",
        )
        .map_err(|e| VaultError::Storage(format!("schema migration failed: {}", e)))
    }

    fn lock_conn(&self) -> Result<std::sync::MutexGuard<'_, Connection>, VaultError> {
        self.conn
            .lock()
            .map_err(|_| VaultError::Storage("sqlite mutex poisoned".to_string()))
    }

    pub fn create(&self, input: CreateRowInput) -> Result<SecretMetadata, VaultError> {
        let id = random_id("sec");
        let now = Utc::now().to_rfc3339();
        let tags = normalize_tags(&input.tags);
        let (field_keys, files) = derive_payload_index(&input.payload);
        let encrypted = self.cipher.encrypt_payload(&id, &input.payload)?;

        let meta = SecretMetadata {
            id: id.clone(),
            title: input.title.trim().to_string(),
            description: input.description.trim().to_string(),
            tags,
            env: if input.env.trim().is_empty() {
                "shared".to_string()
            } else {
                input.env.trim().to_lowercase()
            },
            expires_at: input
                .expires_at
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty()),
            ai_policy: input.ai_policy,
            storage_backend: input.storage_backend,
            vw_cipher_id: input.vw_cipher_id,
            vw_synced_at: input.vw_synced_at,
            field_keys,
            files,
            created_at: now.clone(),
            updated_at: now,
            last_used_at: None,
        };

        let search_doc = build_search_doc(&meta);
        let mut conn = self.lock_conn()?;
        let tx = conn
            .transaction()
            .map_err(|e| VaultError::Storage(e.to_string()))?;

        tx.execute(
            "INSERT INTO secrets (
                id, title, description, tags_json, env, expires_at,
                ai_policy, storage_backend, vw_cipher_id, vw_synced_at,
                field_keys_json, files_json, encrypted_payload,
                created_at, updated_at, last_used_at
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16)",
            params![
                meta.id,
                meta.title,
                meta.description,
                serde_json::to_string(&meta.tags).unwrap_or_else(|_| "[]".to_string()),
                meta.env,
                meta.expires_at,
                meta.ai_policy.as_str(),
                meta.storage_backend,
                meta.vw_cipher_id,
                meta.vw_synced_at,
                serde_json::to_string(&meta.field_keys).unwrap_or_else(|_| "[]".to_string()),
                serde_json::to_string(&meta.files).unwrap_or_else(|_| "[]".to_string()),
                encrypted,
                meta.created_at,
                meta.updated_at,
                meta.last_used_at,
            ],
        )
        .map_err(|e| VaultError::Storage(format!("insert secret failed: {}", e)))?;

        tx.execute(
            "INSERT INTO secrets_fts (secret_id, search_text) VALUES (?1, ?2)",
            params![meta.id, search_doc],
        )
        .map_err(|e| VaultError::Storage(format!("insert fts failed: {}", e)))?;

        tx.commit()
            .map_err(|e| VaultError::Storage(e.to_string()))?;
        Ok(meta)
    }

    pub fn update(&self, id: &str, patch: UpdateRowInput) -> Result<Option<SecretMetadata>, VaultError> {
        let existing_row = {
            let conn = self.lock_conn()?;
            fetch_raw_by_id(&conn, id)?
        };
        let Some(row) = existing_row else {
            return Ok(None);
        };

        let current = raw_to_metadata(&row);
        let now = Utc::now().to_rfc3339();

        let (encrypted, field_keys, files) = if let Some(payload) = patch.payload {
            let (fk, fs) = derive_payload_index(&payload);
            let enc = self.cipher.encrypt_payload(id, &payload)?;
            (enc, fk, fs)
        } else {
            (row.encrypted_payload, current.field_keys, current.files)
        };

        let updated = SecretMetadata {
            id: current.id,
            title: patch
                .title
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .unwrap_or(current.title),
            description: patch
                .description
                .map(|s| s.trim().to_string())
                .unwrap_or(current.description),
            tags: patch
                .tags
                .map(|t| normalize_tags(&t))
                .unwrap_or(current.tags),
            env: patch
                .env
                .map(|s| s.trim().to_lowercase())
                .filter(|s| !s.is_empty())
                .unwrap_or(current.env),
            expires_at: patch.expires_at.unwrap_or(current.expires_at),
            ai_policy: patch.ai_policy.unwrap_or(current.ai_policy),
            storage_backend: patch.storage_backend.unwrap_or(current.storage_backend),
            vw_cipher_id: patch.vw_cipher_id.unwrap_or(current.vw_cipher_id),
            vw_synced_at: patch.vw_synced_at.unwrap_or(current.vw_synced_at),
            field_keys,
            files,
            created_at: current.created_at,
            updated_at: now,
            last_used_at: current.last_used_at,
        };

        let search_doc = build_search_doc(&updated);
        let mut conn = self.lock_conn()?;
        let tx = conn
            .transaction()
            .map_err(|e| VaultError::Storage(e.to_string()))?;

        tx.execute(
            "UPDATE secrets SET
                title = ?1, description = ?2, tags_json = ?3, env = ?4, expires_at = ?5,
                ai_policy = ?6, storage_backend = ?7, vw_cipher_id = ?8, vw_synced_at = ?9,
                field_keys_json = ?10, files_json = ?11, encrypted_payload = ?12, updated_at = ?13
            WHERE id = ?14",
            params![
                updated.title,
                updated.description,
                serde_json::to_string(&updated.tags).unwrap_or_else(|_| "[]".to_string()),
                updated.env,
                updated.expires_at,
                updated.ai_policy.as_str(),
                updated.storage_backend,
                updated.vw_cipher_id,
                updated.vw_synced_at,
                serde_json::to_string(&updated.field_keys).unwrap_or_else(|_| "[]".to_string()),
                serde_json::to_string(&updated.files).unwrap_or_else(|_| "[]".to_string()),
                encrypted,
                updated.updated_at,
                id,
            ],
        )
        .map_err(|e| VaultError::Storage(format!("update secret failed: {}", e)))?;

        tx.execute("DELETE FROM secrets_fts WHERE secret_id = ?1", params![id])
            .map_err(|e| VaultError::Storage(e.to_string()))?;
        tx.execute(
            "INSERT INTO secrets_fts (secret_id, search_text) VALUES (?1, ?2)",
            params![id, search_doc],
        )
        .map_err(|e| VaultError::Storage(e.to_string()))?;

        tx.commit()
            .map_err(|e| VaultError::Storage(e.to_string()))?;
        Ok(Some(updated))
    }

    pub fn delete(&self, id: &str) -> Result<bool, VaultError> {
        let mut conn = self.lock_conn()?;
        let tx = conn
            .transaction()
            .map_err(|e| VaultError::Storage(e.to_string()))?;
        let changed = tx
            .execute("DELETE FROM secrets WHERE id = ?1", params![id])
            .map_err(|e| VaultError::Storage(e.to_string()))?;
        tx.execute("DELETE FROM secrets_fts WHERE secret_id = ?1", params![id])
            .map_err(|e| VaultError::Storage(e.to_string()))?;
        tx.execute("DELETE FROM access_leases WHERE secret_id = ?1", params![id])
            .map_err(|e| VaultError::Storage(e.to_string()))?;
        tx.commit()
            .map_err(|e| VaultError::Storage(e.to_string()))?;
        Ok(changed > 0)
    }

    pub fn get_metadata(&self, id: &str) -> Result<Option<SecretMetadata>, VaultError> {
        let conn = self.lock_conn()?;
        Ok(fetch_raw_by_id(&conn, id)?.map(|r| raw_to_metadata(&r)))
    }

    pub fn get_record(&self, id: &str) -> Result<Option<SecretRecord>, VaultError> {
        let raw = {
            let conn = self.lock_conn()?;
            fetch_raw_by_id(&conn, id)?
        };
        let Some(row) = raw else {
            return Ok(None);
        };
        let payload = self.cipher.decrypt_payload(&row.id, &row.encrypted_payload)?;
        Ok(Some(SecretRecord {
            metadata: raw_to_metadata(&row),
            payload,
        }))
    }

    pub fn find_by_vw_cipher_id(&self, vw_cipher_id: &str) -> Result<Option<SecretMetadata>, VaultError> {
        let conn = self.lock_conn()?;
        let mut stmt = conn
            .prepare("SELECT * FROM secrets WHERE vw_cipher_id = ?1")
            .map_err(|e| VaultError::Storage(e.to_string()))?;
        let raw = stmt
            .query_row(params![vw_cipher_id], row_from_sql)
            .optional()
            .map_err(|e| VaultError::Storage(e.to_string()))?;
        Ok(raw.map(|r| raw_to_metadata(&r)))
    }

    pub fn touch_last_used(&self, id: &str) -> Result<(), VaultError> {
        let conn = self.lock_conn()?;
        conn.execute(
            "UPDATE secrets SET last_used_at = ?1 WHERE id = ?2",
            params![Utc::now().to_rfc3339(), id],
        )
        .map_err(|e| VaultError::Storage(e.to_string()))?;
        Ok(())
    }

    pub fn search(&self, query: &SearchQuery) -> Result<Vec<SecretListItem>, VaultError> {
        let conn = self.lock_conn()?;
        let mut stmt = conn
            .prepare("SELECT * FROM secrets ORDER BY updated_at DESC")
            .map_err(|e| VaultError::Storage(e.to_string()))?;
        let rows = stmt
            .query_map([], row_from_sql)
            .map_err(|e| VaultError::Storage(e.to_string()))?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| VaultError::Storage(e.to_string()))?;

        let raw_q = query.q.as_deref().unwrap_or("").trim();
        let fts_ids = if !raw_q.is_empty() {
            query_fts_ids(&conn, raw_q)
        } else {
            HashSet::new()
        };

        let limit = query.limit.unwrap_or(50).clamp(1, 200);
        let env_filter = query.env.as_deref().map(|s| s.trim().to_lowercase());
        let tag_filter = query.tag.as_deref().map(|s| s.trim().to_lowercase());

        let mut results = Vec::new();
        for row in rows {
            let meta = raw_to_metadata(&row);
            if !query.include_denied && meta.ai_policy == AiPolicy::Deny {
                continue;
            }
            if let Some(pol) = query.ai_policy {
                if meta.ai_policy != pol {
                    continue;
                }
            }
            if let Some(ref env) = env_filter {
                if !env.is_empty() && meta.env.to_lowercase() != *env {
                    continue;
                }
            }
            if let Some(ref tag) = tag_filter {
                if !tag.is_empty() && !meta.tags.iter().any(|t| t.to_lowercase() == *tag) {
                    continue;
                }
            }

            let score = if raw_q.is_empty() {
                1.0
            } else {
                score_metadata(&meta, raw_q, fts_ids.contains(&meta.id))
            };
            if !raw_q.is_empty() && score <= 0.0 {
                continue;
            }

            let (expiration_status, days_until_expiry) =
                compute_expiration(meta.expires_at.as_deref(), 30);
            results.push(SecretListItem {
                metadata: meta,
                score,
                expiration_status,
                days_until_expiry,
            });
        }

        if !raw_q.is_empty() {
            results.sort_by(|a, b| {
                b.score
                    .partial_cmp(&a.score)
                    .unwrap_or(std::cmp::Ordering::Equal)
                    .then_with(|| b.metadata.updated_at.cmp(&a.metadata.updated_at))
            });
        }
        results.truncate(limit);
        Ok(results)
    }

    pub fn list_expiring(&self, within_days: i64) -> Result<Vec<SecretListItem>, VaultError> {
        let conn = self.lock_conn()?;
        let mut stmt = conn
            .prepare("SELECT * FROM secrets WHERE expires_at IS NOT NULL ORDER BY expires_at ASC")
            .map_err(|e| VaultError::Storage(e.to_string()))?;
        let rows = stmt
            .query_map([], row_from_sql)
            .map_err(|e| VaultError::Storage(e.to_string()))?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| VaultError::Storage(e.to_string()))?;

        let mut out = Vec::new();
        for row in rows {
            let meta = raw_to_metadata(&row);
            let (status, days) = compute_expiration(meta.expires_at.as_deref(), within_days);
            if status == "expired" || status == "expiring_soon" {
                out.push(SecretListItem {
                    metadata: meta,
                    score: 1.0,
                    expiration_status: status,
                    days_until_expiry: days,
                });
            }
        }
        Ok(out)
    }

    pub fn list_pending_vw_push(&self) -> Result<Vec<SecretMetadata>, VaultError> {
        let conn = self.lock_conn()?;
        let mut stmt = conn
            .prepare("SELECT * FROM secrets WHERE storage_backend = 'vaultwarden' AND vw_cipher_id IS NULL")
            .map_err(|e| VaultError::Storage(e.to_string()))?;
        let rows = stmt
            .query_map([], row_from_sql)
            .map_err(|e| VaultError::Storage(e.to_string()))?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| VaultError::Storage(e.to_string()))?;
        Ok(rows.iter().map(raw_to_metadata).collect())
    }

    pub fn count_secrets(&self) -> Result<usize, VaultError> {
        let conn = self.lock_conn()?;
        let cnt: i64 = conn
            .query_row("SELECT COUNT(*) FROM secrets", [], |r| r.get(0))
            .map_err(|e| VaultError::Storage(e.to_string()))?;
        Ok(cnt as usize)
    }

    // --- Approvals, JIT Leases & Audit Logs ---

    pub fn create_approval(
        &self,
        secret_id: &str,
        secret_title: &str,
        secret_env: &str,
        client_name: &str,
        reason: &str,
        ttl_seconds: i64,
    ) -> Result<ApprovalRequest, VaultError> {
        let now = Utc::now();
        let req = ApprovalRequest {
            id: random_id("apr"),
            secret_id: secret_id.to_string(),
            secret_title: secret_title.to_string(),
            secret_env: secret_env.to_string(),
            client_name: client_name.to_string(),
            reason: reason.to_string(),
            status: "pending".to_string(),
            lease_seconds: 0,
            created_at: now.to_rfc3339(),
            resolved_at: None,
            expires_at: (now + Duration::seconds(ttl_seconds.max(30))).to_rfc3339(),
        };
        let conn = self.lock_conn()?;
        conn.execute(
            "INSERT INTO approval_requests (
                id, secret_id, secret_title, secret_env, client_name,
                reason, status, lease_seconds, created_at, resolved_at, expires_at
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
            params![
                req.id,
                req.secret_id,
                req.secret_title,
                req.secret_env,
                req.client_name,
                req.reason,
                req.status,
                req.lease_seconds,
                req.created_at,
                req.resolved_at,
                req.expires_at,
            ],
        )
        .map_err(|e| VaultError::Storage(e.to_string()))?;
        Ok(req)
    }

    pub fn get_approval(&self, id: &str) -> Result<Option<ApprovalRequest>, VaultError> {
        self.expire_stale_approvals()?;
        let conn = self.lock_conn()?;
        let mut stmt = conn
            .prepare("SELECT * FROM approval_requests WHERE id = ?1")
            .map_err(|e| VaultError::Storage(e.to_string()))?;
        let res = stmt
            .query_row(params![id], approval_from_sql)
            .optional()
            .map_err(|e| VaultError::Storage(e.to_string()))?;
        Ok(res)
    }

    pub fn list_approvals(&self, limit: usize) -> Result<Vec<ApprovalRequest>, VaultError> {
        self.expire_stale_approvals()?;
        let conn = self.lock_conn()?;
        let mut stmt = conn
            .prepare("SELECT * FROM approval_requests ORDER BY created_at DESC LIMIT ?1")
            .map_err(|e| VaultError::Storage(e.to_string()))?;
        let rows = stmt
            .query_map(params![limit.clamp(1, 200) as i64], approval_from_sql)
            .map_err(|e| VaultError::Storage(e.to_string()))?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| VaultError::Storage(e.to_string()))?;
        Ok(rows)
    }

    pub fn resolve_approval(
        &self,
        id: &str,
        decision: &str,
        lease_seconds: i64,
        granted_by: &str,
    ) -> Result<Option<ApprovalRequest>, VaultError> {
        self.expire_stale_approvals()?;
        let existing = self.get_approval(id)?;
        let Some(req) = existing else {
            return Ok(None);
        };
        if req.status != "pending" {
            return Ok(Some(req));
        }

        let now = Utc::now();
        let now_iso = now.to_rfc3339();
        let lease_secs = if decision == "approved" {
            lease_seconds.max(0)
        } else {
            0
        };

        let mut conn = self.lock_conn()?;
        let tx = conn
            .transaction()
            .map_err(|e| VaultError::Storage(e.to_string()))?;
        tx.execute(
            "UPDATE approval_requests SET status = ?1, lease_seconds = ?2, resolved_at = ?3 WHERE id = ?4 AND status = 'pending'",
            params![decision, lease_secs, now_iso, id],
        )
        .map_err(|e| VaultError::Storage(e.to_string()))?;

        if decision == "approved" && lease_secs > 0 {
            let lease_exp = (now + Duration::seconds(lease_secs)).to_rfc3339();
            tx.execute(
                "INSERT INTO access_leases (id, secret_id, client_name, granted_by, created_at, expires_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![random_id("lse"), req.secret_id, req.client_name, granted_by, now_iso, lease_exp],
            )
            .map_err(|e| VaultError::Storage(e.to_string()))?;
        }
        tx.commit()
            .map_err(|e| VaultError::Storage(e.to_string()))?;
        drop(conn);

        self.get_approval(id)
    }

    pub fn expire_stale_approvals(&self) -> Result<(), VaultError> {
        let now = Utc::now().to_rfc3339();
        let conn = self.lock_conn()?;
        conn.execute(
            "UPDATE approval_requests SET status = 'expired', resolved_at = ?1 WHERE status = 'pending' AND expires_at <= ?1",
            params![now],
        )
        .map_err(|e| VaultError::Storage(e.to_string()))?;
        Ok(())
    }

    pub fn find_active_lease(&self, secret_id: &str, client_name: &str) -> Result<Option<AccessLease>, VaultError> {
        let now = Utc::now().to_rfc3339();
        let conn = self.lock_conn()?;
        let mut stmt = conn
            .prepare(
                "SELECT * FROM access_leases WHERE secret_id = ?1 AND (client_name = ?2 OR client_name = '*') AND expires_at > ?3 ORDER BY expires_at DESC LIMIT 1",
            )
            .map_err(|e| VaultError::Storage(e.to_string()))?;
        let res = stmt
            .query_row(params![secret_id, client_name, now], |r| {
                Ok(AccessLease {
                    id: r.get("id")?,
                    secret_id: r.get("secret_id")?,
                    client_name: r.get("client_name")?,
                    granted_by: r.get("granted_by")?,
                    created_at: r.get("created_at")?,
                    expires_at: r.get("expires_at")?,
                })
            })
            .optional()
            .map_err(|e| VaultError::Storage(e.to_string()))?;
        Ok(res)
    }

    pub fn revoke_all_leases(&self) -> Result<usize, VaultError> {
        let conn = self.lock_conn()?;
        let n = conn
            .execute("DELETE FROM access_leases", [])
            .map_err(|e| VaultError::Storage(e.to_string()))?;
        Ok(n)
    }

    pub fn record_audit(
        &self,
        client_name: &str,
        secret_id: Option<&str>,
        secret_title: Option<&str>,
        action: &str,
        decision: &str,
        reason: &str,
        detail: &str,
    ) -> Result<(), VaultError> {
        let conn = self.lock_conn()?;
        conn.execute(
            "INSERT INTO audit_logs (id, timestamp, client_name, secret_id, secret_title, action, decision, reason, detail)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![
                random_id("aud"),
                Utc::now().to_rfc3339(),
                client_name,
                secret_id,
                secret_title,
                action,
                decision,
                reason,
                detail,
            ],
        )
        .map_err(|e| VaultError::Storage(e.to_string()))?;
        Ok(())
    }

    pub fn list_audits(&self, limit: usize) -> Result<Vec<AuditLogEntry>, VaultError> {
        let conn = self.lock_conn()?;
        let mut stmt = conn
            .prepare("SELECT * FROM audit_logs ORDER BY timestamp DESC LIMIT ?1")
            .map_err(|e| VaultError::Storage(e.to_string()))?;
        let rows = stmt
            .query_map(params![limit.clamp(1, 500) as i64], |r| {
                Ok(AuditLogEntry {
                    id: r.get("id")?,
                    timestamp: r.get("timestamp")?,
                    client_name: r.get("client_name")?,
                    secret_id: r.get("secret_id")?,
                    secret_title: r.get("secret_title")?,
                    action: r.get("action")?,
                    decision: r.get("decision")?,
                    reason: r.get("reason")?,
                    detail: r.get("detail")?,
                })
            })
            .map_err(|e| VaultError::Storage(e.to_string()))?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| VaultError::Storage(e.to_string()))?;
        Ok(rows)
    }
}

fn fetch_raw_by_id(conn: &Connection, id: &str) -> Result<Option<RawSecretRow>, VaultError> {
    conn.prepare("SELECT * FROM secrets WHERE id = ?1")
        .map_err(|e| VaultError::Storage(e.to_string()))?
        .query_row(params![id], row_from_sql)
        .optional()
        .map_err(|e| VaultError::Storage(e.to_string()))
}

fn row_from_sql(r: &rusqlite::Row<'_>) -> rusqlite::Result<RawSecretRow> {
    Ok(RawSecretRow {
        id: r.get("id")?,
        title: r.get("title")?,
        description: r.get("description")?,
        tags_json: r.get("tags_json")?,
        env: r.get("env")?,
        expires_at: r.get("expires_at")?,
        ai_policy: r.get("ai_policy")?,
        storage_backend: r.get("storage_backend")?,
        vw_cipher_id: r.get("vw_cipher_id")?,
        vw_synced_at: r.get("vw_synced_at")?,
        field_keys_json: r.get("field_keys_json")?,
        files_json: r.get("files_json")?,
        encrypted_payload: r.get("encrypted_payload")?,
        created_at: r.get("created_at")?,
        updated_at: r.get("updated_at")?,
        last_used_at: r.get("last_used_at")?,
    })
}

fn approval_from_sql(r: &rusqlite::Row<'_>) -> rusqlite::Result<ApprovalRequest> {
    Ok(ApprovalRequest {
        id: r.get("id")?,
        secret_id: r.get("secret_id")?,
        secret_title: r.get("secret_title")?,
        secret_env: r.get("secret_env")?,
        client_name: r.get("client_name")?,
        reason: r.get("reason")?,
        status: r.get("status")?,
        lease_seconds: r.get("lease_seconds")?,
        created_at: r.get("created_at")?,
        resolved_at: r.get("resolved_at")?,
        expires_at: r.get("expires_at")?,
    })
}

fn raw_to_metadata(row: &RawSecretRow) -> SecretMetadata {
    SecretMetadata {
        id: row.id.clone(),
        title: row.title.clone(),
        description: row.description.clone(),
        tags: serde_json::from_str(&row.tags_json).unwrap_or_default(),
        env: row.env.clone(),
        expires_at: row.expires_at.clone(),
        ai_policy: AiPolicy::parse_loose(&row.ai_policy).unwrap_or(AiPolicy::Ask),
        storage_backend: row.storage_backend.clone(),
        vw_cipher_id: row.vw_cipher_id.clone(),
        vw_synced_at: row.vw_synced_at.clone(),
        field_keys: serde_json::from_str(&row.field_keys_json).unwrap_or_default(),
        files: serde_json::from_str(&row.files_json).unwrap_or_default(),
        created_at: row.created_at.clone(),
        updated_at: row.updated_at.clone(),
        last_used_at: row.last_used_at.clone(),
    }
}

fn derive_payload_index(payload: &SecretPayload) -> (Vec<String>, Vec<SecretFileSummary>) {
    let mut keys: Vec<String> = payload
        .fields
        .iter()
        .filter(|(_, v)| !v.trim().is_empty())
        .map(|(k, _)| k.clone())
        .collect();
    if payload.content.as_deref().map(str::trim).is_some_and(|s| !s.is_empty()) {
        keys.push("content".to_string());
    }
    let files = payload
        .files
        .iter()
        .map(|f| SecretFileSummary {
            filename: f.filename.clone(),
            mime_type: f.mime_type.clone(),
            sha256: f.sha256.clone(),
            size_bytes: f.size_bytes,
        })
        .collect();
    (keys, files)
}

fn build_search_doc(meta: &SecretMetadata) -> String {
    let file_names: Vec<&str> = meta.files.iter().map(|f| f.filename.as_str()).collect();
    [
        meta.title.as_str(),
        meta.description.as_str(),
        &meta.tags.join(" "),
        meta.env.as_str(),
        &meta.field_keys.join(" "),
        &file_names.join(" "),
    ]
    .join("\n")
    .to_lowercase()
}

fn query_fts_ids(conn: &Connection, query: &str) -> HashSet<String> {
    let mut ids = HashSet::new();
    let tokens: Vec<String> = query
        .to_lowercase()
        .split(|c: char| c.is_whitespace() || matches!(c, ',' | '，' | '、' | '/' | '|'))
        .map(|t| t.replace('"', "").trim().to_string())
        .filter(|t| t.chars().count() >= 3)
        .collect();
    if tokens.is_empty() {
        return ids;
    }
    let expr = tokens
        .iter()
        .map(|t| format!("\"{}\"", t))
        .collect::<Vec<_>>()
        .join(" OR ");
    if let Ok(mut stmt) =
        conn.prepare("SELECT secret_id FROM secrets_fts WHERE secrets_fts MATCH ?1 LIMIT 100")
    {
        if let Ok(rows) = stmt.query_map(params![expr], |r| r.get::<_, String>(0)) {
            for id in rows.flatten() {
                ids.insert(id);
            }
        }
    }
    ids
}

fn extract_tokens(raw: &str) -> Vec<String> {
    let lower = raw.trim().to_lowercase();
    let mut set = HashSet::new();
    let mut tokens = Vec::new();
    let mut push = |s: String| {
        if !s.is_empty() && set.insert(s.clone()) {
            tokens.push(s);
        }
    };

    for part in lower.split(|c: char| {
        c.is_whitespace() || matches!(c, ',' | '，' | '、' | '/' | '|' | ':' | '：' | ';' | '(' | ')' | '（' | '）')
    }) {
        if !part.is_empty() {
            push(part.to_string());
        }
    }

    // Separate ASCII runs and CJK runs so mixed prompts like "cloudflare改解析" tokenize cleanly
    let mut ascii_buf = String::new();
    let mut cjk_buf: Vec<char> = Vec::new();
    let flush_ascii = |buf: &mut String, push: &mut dyn FnMut(String)| {
        if buf.len() >= 2 {
            push(buf.clone());
        }
        buf.clear();
    };
    let flush_cjk = |buf: &mut Vec<char>, push: &mut dyn FnMut(String)| {
        if !buf.is_empty() {
            push(buf.iter().collect());
            if buf.len() >= 3 {
                for w in buf.windows(2) {
                    push(w.iter().collect());
                }
            }
            buf.clear();
        }
    };

    for ch in lower.chars() {
        if ch.is_ascii_alphanumeric() || matches!(ch, '.' | '_' | '-') {
            flush_cjk(&mut cjk_buf, &mut push);
            ascii_buf.push(ch);
        } else if ('\u{4e00}'..='\u{9fff}').contains(&ch) {
            flush_ascii(&mut ascii_buf, &mut push);
            cjk_buf.push(ch);
        } else {
            flush_ascii(&mut ascii_buf, &mut push);
            flush_cjk(&mut cjk_buf, &mut push);
        }
    }
    flush_ascii(&mut ascii_buf, &mut push);
    flush_cjk(&mut cjk_buf, &mut push);
    tokens
}

fn score_metadata(meta: &SecretMetadata, raw_query: &str, fts_boost: bool) -> f64 {
    let full = raw_query.trim().to_lowercase();
    let tokens = extract_tokens(raw_query);
    let title = meta.title.to_lowercase();
    let desc = meta.description.to_lowercase();
    let tags = meta.tags.join(" ").to_lowercase();
    let env = meta.env.to_lowercase();
    let files = meta
        .files
        .iter()
        .map(|f| f.filename.to_lowercase())
        .collect::<Vec<_>>()
        .join(" ");

    let fields: [(&str, f64); 5] = [
        (&title, 10.0),
        (&tags, 7.0),
        (&desc, 6.0),
        (&files, 5.0),
        (&env, 3.5),
    ];

    let mut score = if fts_boost { 8.0 } else { 0.0 };
    if title == full {
        score += 40.0;
    } else if title.contains(&full) {
        score += 20.0;
    } else if desc.contains(&full) {
        score += 12.0;
    }

    for tok in &tokens {
        let mut best = 0.0_f64;
        for (text, weight) in fields {
            if text.is_empty() {
                continue;
            }
            if text == tok {
                best = best.max(weight * 1.5);
            } else if text.contains(tok.as_str()) {
                best = best.max(weight);
            }
        }
        score += best;
    }

    (score * 100.0).round() / 100.0
}
