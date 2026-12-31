//! service.rs：核心应用服务，编排自由格式存取、列表、自然语言检索、两阶段 AI 确认/审批门禁与 Vaultwarden 同步（SRP）。
//! 依赖：VaultStore、VaultwardenBridge、AppConfig、domain。不负责：HTTP 序列化或底层 SQL。

use std::path::Path;
use std::sync::Arc;

use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine;

use crate::config::AppConfig;
use crate::crypto::sha256_hex;
use crate::domain::{
    compute_expiration, AiPolicy, ApprovalMode, ApprovalRequest, AuditLogEntry, GetSecretInput,
    GetSecretOutcome, SaveSecretInput, SearchQuery, SecretFile, SecretListItem, SecretMetadata,
    SecretPayload, SyncReport, UpdateSecretInput, VaultError,
};
use crate::storage::{CreateRowInput, UpdateRowInput, VaultStore};
use crate::vaultwarden::{VaultwardenBridge, VwStatus};

pub struct VaultService {
    store: Arc<VaultStore>,
    vw: Arc<VaultwardenBridge>,
    config: AppConfig,
    key_backend: &'static str,
}

impl VaultService {
    pub fn new(
        store: Arc<VaultStore>,
        vw: Arc<VaultwardenBridge>,
        config: AppConfig,
        key_backend: &'static str,
    ) -> Self {
        Self {
            store,
            vw,
            config,
            key_backend,
        }
    }

    pub fn health_info(&self) -> Result<serde_json::Value, VaultError> {
        let count = self.store.count_secrets()?;
        Ok(serde_json::json!({
            "status": "ok",
            "service": "secret-vault-gateway",
            "secrets_count": count,
            "approval_mode": self.config.approval_mode.as_str(),
            "key_backend": self.key_backend,
            "vaultwarden_configured": self.config.vw_configured(),
            "data_dir": self.config.data_dir.display().to_string(),
        }))
    }

    pub async fn save(&self, input: SaveSecretInput) -> Result<SecretMetadata, VaultError> {
        let title = input.title.trim();
        if title.is_empty() {
            return Err(VaultError::Validation("title 不能为空".to_string()));
        }

        let has_content = input
            .content
            .as_deref()
            .map(str::trim)
            .is_some_and(|s| !s.is_empty());
        let has_fields = input.fields.values().any(|v| !v.trim().is_empty());
        let files = normalize_files(input.files)?;

        if !has_content && !has_fields && files.is_empty() {
            return Err(VaultError::Validation(
                "请至少提供 content（任意自由文本）、fields 或 files 之一".to_string(),
            ));
        }

        let client = input
            .client_name
            .as_deref()
            .unwrap_or("ai-agent")
            .trim()
            .to_string();

        let created = self.store.create(CreateRowInput {
            title: title.to_string(),
            description: input.description,
            tags: input.tags,
            env: input.env,
            expires_at: input.expires_at,
            ai_policy: input.ai_policy,
            storage_backend: if input.sync_to_vaultwarden {
                "vaultwarden".to_string()
            } else {
                "local".to_string()
            },
            vw_cipher_id: None,
            vw_synced_at: None,
            payload: SecretPayload {
                content: if has_content { input.content } else { None },
                fields: input.fields,
                files,
            },
        })?;

        let _ = self.store.record_audit(
            &client,
            Some(&created.id),
            Some(&created.title),
            "save",
            "allowed",
            "save secret",
            &format!("policy={}, env={}", created.ai_policy.as_str(), created.env),
        );

        if input.sync_to_vaultwarden {
            if let Some(record) = self.store.get_record(&created.id)? {
                return self.vw.push_record(&self.store, &record).await;
            }
        }

        Ok(created)
    }

    pub fn list(&self, query: &SearchQuery, client_name: &str) -> Result<Vec<SecretListItem>, VaultError> {
        let items = self.store.search(query)?;
        let _ = self.store.record_audit(
            client_name,
            None,
            None,
            if query.q.as_deref().map(str::trim).is_some_and(|s| !s.is_empty()) {
                "search"
            } else {
                "list"
            },
            "allowed",
            query.q.as_deref().unwrap_or(""),
            &format!("hits={}", items.len()),
        );
        Ok(items)
    }

    pub fn describe(&self, id: &str) -> Result<Option<SecretListItem>, VaultError> {
        let Some(meta) = self.store.get_metadata(id)? else {
            return Ok(None);
        };
        let (expiration_status, days_until_expiry) =
            compute_expiration(meta.expires_at.as_deref(), 30);
        Ok(Some(SecretListItem {
            metadata: meta,
            score: 1.0,
            expiration_status,
            days_until_expiry,
        }))
    }

    pub fn get(&self, id: &str, input: GetSecretInput) -> Result<GetSecretOutcome, VaultError> {
        let client = input
            .client_name
            .as_deref()
            .unwrap_or("ai-agent")
            .trim()
            .to_string();
        let reason = input.reason.trim().to_string();

        let Some(meta) = self.store.get_metadata(id)? else {
            let _ = self.store.record_audit(
                &client,
                Some(id),
                None,
                "get",
                "not_found",
                &reason,
                "secret not found",
            );
            return Ok(GetSecretOutcome::NotFound {
                message: format!("未找到凭据 ID: {}", id),
            });
        };

        match meta.ai_policy {
            AiPolicy::Deny => {
                let _ = self.store.record_audit(
                    &client,
                    Some(&meta.id),
                    Some(&meta.title),
                    "get",
                    "denied",
                    &reason,
                    "blocked by ai_policy=deny",
                );
                Ok(GetSecretOutcome::Denied {
                    message: format!(
                        "凭据「{}」策略为 deny（禁止 AI 读取）。请由用户本人处理或显式修改其策略。",
                        meta.title
                    ),
                })
            }
            AiPolicy::Auto => {
                let record = self
                    .store
                    .get_record(&meta.id)?
                    .ok_or_else(|| VaultError::NotFound(meta.id.clone()))?;
                self.store.touch_last_used(&meta.id)?;
                let _ = self.store.record_audit(
                    &client,
                    Some(&meta.id),
                    Some(&meta.title),
                    "get",
                    "auto",
                    &reason,
                    "ai_policy=auto direct read",
                );
                Ok(build_granted(
                    record,
                    "auto",
                    format!("「{}」为高权限（auto），已直接放行并记录审计日志。", meta.title),
                    None,
                ))
            }
            AiPolicy::Ask => {
                if !input.user_confirmed {
                    let _ = self.store.record_audit(
                        &client,
                        Some(&meta.id),
                        Some(&meta.title),
                        "get",
                        "needs_confirm",
                        &reason,
                        "requires user confirmation in chat first",
                    );
                    let (expiration_status, days_until_expiry) =
                        compute_expiration(meta.expires_at.as_deref(), 30);
                    let msg = format!(
                        "请先向用户确认以下凭据是不是目标项、是否允许取用：\n- ID: {}\n- 名称: {}\n- 环境: {}\n- 介绍: {}\n- 过期时间: {}\n用户明确同意后，请再次调用 vault_get 并设置 user_confirmed=true。",
                        meta.id,
                        meta.title,
                        meta.env,
                        if meta.description.is_empty() { "未填" } else { &meta.description },
                        meta.expires_at.as_deref().unwrap_or("无")
                    );
                    return Ok(GetSecretOutcome::NeedsUserConfirmation {
                        message: msg,
                        candidate: SecretListItem {
                            metadata: meta,
                            score: 1.0,
                            expiration_status,
                            days_until_expiry,
                        },
                    });
                }

                // Active JIT lease always grants
                if let Some(lease) = self.store.find_active_lease(&meta.id, &client)? {
                    let record = self
                        .store
                        .get_record(&meta.id)?
                        .ok_or_else(|| VaultError::NotFound(meta.id.clone()))?;
                    self.store.touch_last_used(&meta.id)?;
                    let _ = self.store.record_audit(
                        &client,
                        Some(&meta.id),
                        Some(&meta.title),
                        "get",
                        "lease",
                        &reason,
                        &format!("lease={} until {}", lease.id, lease.expires_at),
                    );
                    return Ok(build_granted(
                        record,
                        "lease",
                        format!("命中有效临时授权租约（截止 {}），已放行。", lease.expires_at),
                        Some(lease.expires_at),
                    ));
                }

                match self.config.approval_mode {
                    ApprovalMode::Chat => {
                        let record = self
                            .store
                            .get_record(&meta.id)?
                            .ok_or_else(|| VaultError::NotFound(meta.id.clone()))?;
                        self.store.touch_last_used(&meta.id)?;
                        let _ = self.store.record_audit(
                            &client,
                            Some(&meta.id),
                            Some(&meta.title),
                            "get",
                            "chat_confirmed",
                            &reason,
                            "granted after user chat confirmation",
                        );
                        Ok(build_granted(
                            record,
                            "chat_confirmed",
                            format!("用户已在对话中确认允许读取「{}」，已放行并记录审计。", meta.title),
                            None,
                        ))
                    }
                    ApprovalMode::Approve => {
                        let req = self.store.create_approval(
                            &meta.id,
                            &meta.title,
                            &meta.env,
                            &client,
                            if reason.is_empty() { "AI 请求读取" } else { &reason },
                            300,
                        )?;
                        let _ = self.store.record_audit(
                            &client,
                            Some(&meta.id),
                            Some(&meta.title),
                            "get",
                            "pending_approval",
                            &reason,
                            &format!("approval_id={}", req.id),
                        );
                        Ok(GetSecretOutcome::PendingApproval {
                            message: format!(
                                "已创建审批单 {}，请人工调用 POST /api/approvals/{}/resolve 批准后再调用 GET /api/approvals/{}/collect 获取。",
                                req.id, req.id, req.id
                            ),
                            request: req,
                        })
                    }
                }
            }
        }
    }

    pub fn collect_approval(&self, request_id: &str) -> Result<GetSecretOutcome, VaultError> {
        let Some(req) = self.store.get_approval(request_id)? else {
            return Ok(GetSecretOutcome::NotFound {
                message: format!("未找到审批单: {}", request_id),
            });
        };
        match req.status.as_str() {
            "pending" => Ok(GetSecretOutcome::PendingApproval {
                message: format!("审批单 {} 仍在等待人工批准。", req.id),
                request: req,
            }),
            "approved" => {
                let record = self
                    .store
                    .get_record(&req.secret_id)?
                    .ok_or_else(|| VaultError::NotFound(req.secret_id.clone()))?;
                self.store.touch_last_used(&req.secret_id)?;
                let _ = self.store.record_audit(
                    &req.client_name,
                    Some(&req.secret_id),
                    Some(&req.secret_title),
                    "get",
                    "approved",
                    &req.reason,
                    &format!("approval_id={}", req.id),
                );
                Ok(build_granted(
                    record,
                    "approved",
                    format!("审批单 {} 已批准，已放行。", req.id),
                    None,
                ))
            }
            other => Ok(GetSecretOutcome::Denied {
                message: format!("审批单 {} 状态为 {}，无法取用。", req.id, other),
            }),
        }
    }

    pub async fn update(&self, id: &str, input: UpdateSecretInput) -> Result<SecretMetadata, VaultError> {
        let existing = self
            .store
            .get_record(id)?
            .ok_or_else(|| VaultError::NotFound(format!("未找到凭据: {}", id)))?;

        if input.ai_policy == Some(AiPolicy::Auto)
            && existing.metadata.ai_policy != AiPolicy::Auto
            && !input.user_confirmed
        {
            let client = input.client_name.as_deref().unwrap_or("ai-agent");
            let _ = self.store.record_audit(
                client,
                Some(&existing.metadata.id),
                Some(&existing.metadata.title),
                "update",
                "denied",
                "promote ai_policy to auto",
                "blocked: missing user_confirmed=true",
            );
            return Err(VaultError::Forbidden(
                "将凭据设为高权限（auto）前必须先经用户明确确认并传 user_confirmed=true".to_string(),
            ));
        }

        let need_payload = input.content.is_some() || input.fields.is_some() || input.files.is_some();
        let new_payload = if need_payload {
            let mut merged_fields = existing.payload.fields.clone();
            if let Some(patch_fields) = input.fields {
                for (k, v) in patch_fields {
                    if v.trim().is_empty() {
                        merged_fields.remove(&k);
                    } else {
                        merged_fields.insert(k, v);
                    }
                }
            }
            let merged_files = if let Some(files) = input.files {
                normalize_files(files)?
            } else {
                existing.payload.files.clone()
            };
            let merged_content = match input.content {
                Some(c) if c.trim().is_empty() => None,
                Some(c) => Some(c),
                None => existing.payload.content.clone(),
            };
            Some(SecretPayload {
                content: merged_content,
                fields: merged_fields,
                files: merged_files,
            })
        } else {
            None
        };

        let expires_patch = input.expires_at.map(|s| {
            let t = s.trim().to_string();
            if t.is_empty() { None } else { Some(t) }
        });

        let updated = self
            .store
            .update(
                id,
                UpdateRowInput {
                    title: input.title,
                    description: input.description,
                    tags: input.tags,
                    env: input.env,
                    expires_at: expires_patch,
                    ai_policy: input.ai_policy,
                    payload: new_payload,
                    ..Default::default()
                },
            )?
            .ok_or_else(|| VaultError::NotFound(format!("未找到凭据: {}", id)))?;

        let client = input.client_name.as_deref().unwrap_or("ai-agent");
        let _ = self.store.record_audit(
            client,
            Some(&updated.id),
            Some(&updated.title),
            "update",
            "allowed",
            "update secret",
            &format!("policy={}, env={}", updated.ai_policy.as_str(), updated.env),
        );

        if input.sync_to_vaultwarden {
            if let Some(rec) = self.store.get_record(&updated.id)? {
                return self.vw.push_record(&self.store, &rec).await;
            }
        }

        Ok(updated)
    }

    pub fn delete(&self, id: &str, user_confirmed: bool, client_name: &str) -> Result<bool, VaultError> {
        let meta = self.store.get_metadata(id)?;
        if !user_confirmed {
            let _ = self.store.record_audit(
                client_name,
                Some(id),
                meta.as_ref().map(|m| m.title.as_str()),
                "delete",
                "denied",
                "delete secret",
                "blocked: missing user_confirmed=true",
            );
            return Err(VaultError::Forbidden(
                "删除凭据必须先向用户确认并传 user_confirmed=true".to_string(),
            ));
        }
        let deleted = self.store.delete(id)?;
        if deleted {
            let _ = self.store.record_audit(
                client_name,
                Some(id),
                meta.as_ref().map(|m| m.title.as_str()),
                "delete",
                "allowed",
                "delete secret",
                "user confirmed",
            );
        }
        Ok(deleted)
    }

    pub fn list_expiring(&self, days: i64) -> Result<Vec<SecretListItem>, VaultError> {
        self.store.list_expiring(days.clamp(1, 365))
    }

    pub fn list_audits(&self, limit: usize) -> Result<Vec<AuditLogEntry>, VaultError> {
        self.store.list_audits(limit)
    }

    pub fn list_approvals(&self, limit: usize) -> Result<Vec<ApprovalRequest>, VaultError> {
        self.store.list_approvals(limit)
    }

    pub fn resolve_approval(
        &self,
        id: &str,
        decision: &str,
        lease_seconds: i64,
    ) -> Result<ApprovalRequest, VaultError> {
        if decision != "approved" && decision != "denied" {
            return Err(VaultError::Validation(
                "decision 必须为 approved 或 denied".to_string(),
            ));
        }
        let req = self
            .store
            .resolve_approval(id, decision, lease_seconds, "local-owner")?
            .ok_or_else(|| VaultError::NotFound(format!("未找到审批单: {}", id)))?;
        let _ = self.store.record_audit(
            "local-owner",
            Some(&req.secret_id),
            Some(&req.secret_title),
            if decision == "approved" { "approve" } else { "deny" },
            decision,
            &req.reason,
            &format!("approval_id={}, lease_seconds={}", req.id, req.lease_seconds),
        );
        Ok(req)
    }

    pub fn revoke_all_leases(&self) -> Result<usize, VaultError> {
        self.store.revoke_all_leases()
    }

    pub async fn vw_status(&self) -> VwStatus {
        self.vw.status().await
    }

    pub async fn vw_sync(&self) -> Result<SyncReport, VaultError> {
        self.vw.sync_all(&self.store).await
    }

    pub async fn vw_push(&self, id: &str) -> Result<SecretMetadata, VaultError> {
        let record = self
            .store
            .get_record(id)?
            .ok_or_else(|| VaultError::NotFound(format!("未找到凭据: {}", id)))?;
        self.vw.push_record(&self.store, &record).await
    }
}

fn build_granted(
    record: crate::domain::SecretRecord,
    decision: &str,
    message: String,
    lease_expires_at: Option<String>,
) -> GetSecretOutcome {
    GetSecretOutcome::Granted {
        decision: decision.to_string(),
        message,
        lease_expires_at,
        id: record.metadata.id,
        title: record.metadata.title,
        description: record.metadata.description,
        env: record.metadata.env,
        tags: record.metadata.tags,
        expires_at: record.metadata.expires_at,
        content: record.payload.content,
        fields: record.payload.fields,
        files: record.payload.files,
    }
}

fn normalize_files(files: Vec<SecretFile>) -> Result<Vec<SecretFile>, VaultError> {
    let mut out = Vec::with_capacity(files.len());
    for f in files {
        let safe_name = Path::new(&f.filename)
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("secret.key")
            .to_string();
        let raw_bytes = if f.encoding.eq_ignore_ascii_case("base64") {
            B64.decode(f.content.trim())
                .map_err(|e| VaultError::Validation(format!("文件 {} base64 无效: {}", safe_name, e)))?
        } else {
            f.content.as_bytes().to_vec()
        };
        if raw_bytes.len() > 10 * 1024 * 1024 {
            return Err(VaultError::Validation(format!(
                "文件 {} 超过 10MB 限制",
                safe_name
            )));
        }
        out.push(SecretFile {
            filename: safe_name,
            mime_type: if f.mime_type.trim().is_empty() {
                "application/octet-stream".to_string()
            } else {
                f.mime_type
            },
            encoding: if f.encoding.eq_ignore_ascii_case("base64") {
                "base64".to_string()
            } else {
                "utf8".to_string()
            },
            content: f.content,
            sha256: sha256_hex(&raw_bytes),
            size_bytes: raw_bytes.len(),
        });
    }
    Ok(out)
}
