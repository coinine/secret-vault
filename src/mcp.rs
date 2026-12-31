//! mcp.rs：实现标准 Streamable HTTP MCP 端点（POST /mcp，JSON-RPC 2.0）（SRP）。
//! 面向 AI 暴露极简、自由格式的存/列/查/取/改/删/过期/审计/Vaultwarden 同步工具。
//! 依赖：axum、serde_json、VaultService。不直接接触 SQLite 或加密实现。

use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::api::AppState;
use crate::domain::{
    GetSecretInput, GetSecretOutcome, SaveSecretInput, SearchQuery, UpdateSecretInput,
};

#[derive(Debug, Deserialize)]
pub struct JsonRpcRequest {
    #[allow(dead_code)]
    jsonrpc: Option<String>,
    id: Option<Value>,
    method: String,
    #[serde(default)]
    params: Value,
}

#[derive(Debug, Serialize)]
struct JsonRpcResponse {
    jsonrpc: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    id: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    result: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<JsonRpcError>,
}

#[derive(Debug, Serialize)]
struct JsonRpcError {
    code: i32,
    message: String,
}

pub async fn handle_mcp(
    State(state): State<AppState>,
    Json(req): Json<JsonRpcRequest>,
) -> Response {
    // Notifications have no id and expect 202 Accepted with empty body
    if req.id.is_none() && req.method.starts_with("notifications/") {
        return StatusCode::ACCEPTED.into_response();
    }

    let id = req.id.clone();
    let result = match req.method.as_str() {
        "initialize" => Ok(json!({
            "protocolVersion": "2025-03-26",
            "capabilities": {
                "tools": { "listChanged": false }
            },
            "serverInfo": {
                "name": "secret-vault-gateway",
                "version": "0.1.0"
            },
            "instructions": "本机密码与密钥网关。用户可直接丢给你任意格式的密码/密钥/配置文本让你用 vault_save 存入（你负责总结清晰 description）。取用时先调用 vault_search 或 vault_list（零明文）找到候选，若 ai_policy=ask 则先向用户确认是不是这条、允不允许取用，用户同意后再调用 vault_get(user_confirmed=true)；若 ai_policy=auto（高权限）可直接取用。"
        })),
        "ping" => Ok(json!({})),
        "tools/list" => Ok(json!({ "tools": tool_definitions() })),
        "tools/call" => dispatch_tool_call(&state, req.params).await,
        other => Err((
            -32601,
            format!("method not found: {}", other),
        )),
    };

    let resp = match result {
        Ok(val) => JsonRpcResponse {
            jsonrpc: "2.0",
            id,
            result: Some(val),
            error: None,
        },
        Err((code, message)) => JsonRpcResponse {
            jsonrpc: "2.0",
            id,
            result: None,
            error: Some(JsonRpcError { code, message }),
        },
    };

    (StatusCode::OK, Json(resp)).into_response()
}

async fn dispatch_tool_call(state: &AppState, params: Value) -> Result<Value, (i32, String)> {
    let name = params
        .get("name")
        .and_then(Value::as_str)
        .ok_or_else(|| (-32602, "missing tool name".to_string()))?;
    let args = params.get("arguments").cloned().unwrap_or_else(|| json!({}));

    let (payload_val, is_error) = match name {
        "vault_save" => match serde_json::from_value::<SaveSecretInput>(args) {
            Ok(mut input) => {
                if input.client_name.is_none() {
                    input.client_name = Some("mcp-ai".to_string());
                }
                match state.service.save(input).await {
                    Ok(saved) => (
                        json!({
                            "saved": true,
                            "id": saved.id,
                            "title": saved.title,
                            "description": saved.description,
                            "ai_policy": saved.ai_policy,
                            "env": saved.env,
                            "expires_at": saved.expires_at,
                            "files": saved.files.iter().map(|f| &f.filename).collect::<Vec<_>>(),
                            "storage_backend": saved.storage_backend,
                            "message": format!("已加密保存「{}」（策略：{}）。", saved.title, saved.ai_policy.as_str())
                        }),
                        false,
                    ),
                    Err(e) => (json!({ "error": e.to_string() }), true),
                }
            }
            Err(e) => (json!({ "error": format!("参数错误: {}", e) }), true),
        },

        "vault_list" => {
            let query: SearchQuery = serde_json::from_value(args).unwrap_or_default();
            match state.service.list(&query, "mcp-ai") {
                Ok(items) => (
                    json!({
                        "total": items.len(),
                        "items": items
                    }),
                    false,
                ),
                Err(e) => (json!({ "error": e.to_string() }), true),
            }
        }

        "vault_search" => {
            let mut query: SearchQuery = serde_json::from_value(args.clone()).unwrap_or_default();
            if query.q.is_none() {
                query.q = args
                    .get("query")
                    .and_then(Value::as_str)
                    .map(ToString::to_string);
            }
            match state.service.list(&query, "mcp-ai") {
                Ok(items) => (
                    json!({
                        "total": items.len(),
                        "next_step": if items.is_empty() {
                            "未找到匹配项。可以调用 vault_list 查看全部条目，或询问用户后用 vault_save 存入。"
                        } else {
                            "请核对候选条目的 title 与 description。若 ai_policy=ask，请先向用户确认是不是这条、允不允许读取，同意后再调用 vault_get(user_confirmed=true)；若 ai_policy=auto 可直接调用 vault_get。"
                        },
                        "candidates": items
                    }),
                    false,
                ),
                Err(e) => (json!({ "error": e.to_string() }), true),
            }
        }

        "vault_get" => {
            let secret_id = match args.get("secret_id").and_then(Value::as_str) {
                Some(id) if !id.trim().is_empty() => id.trim().to_string(),
                _ => return Ok(tool_text(json!({ "error": "缺少 secret_id" }), true)),
            };
            let input = GetSecretInput {
                reason: args
                    .get("reason")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string(),
                user_confirmed: args
                    .get("user_confirmed")
                    .and_then(Value::as_bool)
                    .unwrap_or(false),
                client_name: args
                    .get("client_name")
                    .and_then(Value::as_str)
                    .map(ToString::to_string)
                    .or_else(|| Some("mcp-ai".to_string())),
            };
            match state.service.get(&secret_id, input) {
                Ok(outcome) => {
                    let is_err = matches!(
                        outcome,
                        GetSecretOutcome::Denied { .. } | GetSecretOutcome::NotFound { .. }
                    );
                    (serde_json::to_value(outcome).unwrap_or(json!({})), is_err)
                }
                Err(e) => (json!({ "error": e.to_string() }), true),
            }
        }

        "vault_update" => {
            let secret_id = match args.get("secret_id").and_then(Value::as_str) {
                Some(id) if !id.trim().is_empty() => id.trim().to_string(),
                _ => return Ok(tool_text(json!({ "error": "缺少 secret_id" }), true)),
            };
            match serde_json::from_value::<UpdateSecretInput>(args) {
                Ok(mut input) => {
                    if input.client_name.is_none() {
                        input.client_name = Some("mcp-ai".to_string());
                    }
                    match state.service.update(&secret_id, input).await {
                        Ok(updated) => (json!({ "updated": true, "secret": updated }), false),
                        Err(e) => (json!({ "error": e.to_string() }), true),
                    }
                }
                Err(e) => (json!({ "error": format!("参数错误: {}", e) }), true),
            }
        }

        "vault_delete" => {
            let secret_id = match args.get("secret_id").and_then(Value::as_str) {
                Some(id) if !id.trim().is_empty() => id.trim().to_string(),
                _ => return Ok(tool_text(json!({ "error": "缺少 secret_id" }), true)),
            };
            let confirmed = args
                .get("user_confirmed")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            match state.service.delete(&secret_id, confirmed, "mcp-ai") {
                Ok(true) => (json!({ "deleted": true, "id": secret_id }), false),
                Ok(false) => (json!({ "error": format!("未找到凭据: {}", secret_id) }), true),
                Err(e) => (json!({ "error": e.to_string() }), true),
            }
        }

        "vault_list_expiring" => {
            let days = args.get("days").and_then(Value::as_i64).unwrap_or(30);
            match state.service.list_expiring(days) {
                Ok(items) => (
                    json!({ "within_days": days, "total": items.len(), "items": items }),
                    false,
                ),
                Err(e) => (json!({ "error": e.to_string() }), true),
            }
        }

        "vault_audit" => {
            let limit = args.get("limit").and_then(Value::as_u64).unwrap_or(30) as usize;
            match state.service.list_audits(limit) {
                Ok(items) => (json!({ "total": items.len(), "items": items }), false),
                Err(e) => (json!({ "error": e.to_string() }), true),
            }
        }

        "vault_vw_status" => {
            let st = state.service.vw_status().await;
            (serde_json::to_value(st).unwrap_or(json!({})), false)
        }

        "vault_vw_sync" => match state.service.vw_sync().await {
            Ok(report) => (serde_json::to_value(report).unwrap_or(json!({})), false),
            Err(e) => (json!({ "error": e.to_string() }), true),
        },

        unknown => return Err((-32602, format!("unknown tool: {}", unknown))),
    };

    Ok(tool_text(payload_val, is_error))
}

fn tool_text(val: Value, is_error: bool) -> Value {
    json!({
        "isError": is_error,
        "content": [
            {
                "type": "text",
                "text": serde_json::to_string_pretty(&val).unwrap_or_else(|_| val.to_string())
            }
        ]
    })
}

fn tool_definitions() -> Value {
    json!([
        {
            "name": "vault_save",
            "description": "替用户加密保存一条任意格式的秘密信息（密码、API Key、数据库信息、服务器 SSH、内部网站多环境账号、.env、私钥/证书文本或附件）。无需固定表单字段：把用户原始秘密放进 content（自由文本），由 AI 总结清晰用途/权限/环境写进 description（不要把密码明文写进 description）。ai_policy 默认 ask（用前问用户）；仅用户明确允许高权限时设 auto；个人敏感项设 deny。",
            "inputSchema": {
                "type": "object",
                "required": ["title", "description"],
                "properties": {
                    "title": { "type": "string", "description": "简明名称，如 Cloudflare 域名解析 Key、测试库 Postgres" },
                    "description": { "type": "string", "description": "给未来 AI 和用户看的清晰介绍：干什么用、有什么权限、对应什么环境/地址（不含明文密码）" },
                    "content": { "type": "string", "description": "任意自由格式的秘密内容（原样加密保存）" },
                    "fields": { "type": "object", "additionalProperties": { "type": "string" }, "description": "可选的自由键值对象" },
                    "files": {
                        "type": "array",
                        "description": "可选的密钥文件/证书附件列表",
                        "items": {
                            "type": "object",
                            "required": ["filename", "content"],
                            "properties": {
                                "filename": { "type": "string" },
                                "encoding": { "type": "string", "enum": ["utf8", "base64"] },
                                "content": { "type": "string" },
                                "mime_type": { "type": "string" }
                            }
                        }
                    },
                    "tags": { "type": "array", "items": { "type": "string" } },
                    "env": { "type": "string", "description": "环境标签：local/dev/test/staging/prod/shared" },
                    "expires_at": { "type": "string", "description": "可选过期日期，如 2027-01-01" },
                    "ai_policy": { "type": "string", "enum": ["ask", "auto", "deny"], "default": "ask" },
                    "sync_to_vaultwarden": { "type": "boolean", "default": false }
                }
            }
        },
        {
            "name": "vault_list",
            "description": "列出密码库中全部条目（绝不返回明文），只返回 ID、名称、介绍、环境、标签、过期状态与 ai_policy。",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "env": { "type": "string" },
                    "tag": { "type": "string" },
                    "ai_policy": { "type": "string", "enum": ["ask", "auto", "deny"] },
                    "include_denied": { "type": "boolean", "default": false },
                    "limit": { "type": "integer", "default": 50 }
                }
            }
        },
        {
            "name": "vault_search",
            "description": "按中英文自然语言提示词模糊搜索候选凭据（绝不返回明文）。命中后，若 ai_policy=ask 请先向用户确认「是不是这一条、允许我取吗？」再调用 vault_get。",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "query": { "type": "string", "description": "自然语言搜索词，如 cloudflare 改解析、测试库、阿里云 ssh" },
                    "env": { "type": "string" },
                    "tag": { "type": "string" },
                    "include_denied": { "type": "boolean", "default": false },
                    "limit": { "type": "integer", "default": 10 }
                }
            }
        },
        {
            "name": "vault_get",
            "description": "受控取出凭据明文内容。deny=拒绝；auto=高权限直取；ask=必须先向用户展示候选并征得同意，再传 user_confirmed=true 才放行。",
            "inputSchema": {
                "type": "object",
                "required": ["secret_id", "reason"],
                "properties": {
                    "secret_id": { "type": "string" },
                    "reason": { "type": "string", "description": "本次取用理由（记入审计日志）" },
                    "user_confirmed": { "type": "boolean", "default": false, "description": "是否已在对话中向用户确认过「是这条且允许取用」" }
                }
            }
        },
        {
            "name": "vault_update",
            "description": "更新已有条目的标题、介绍、自由内容、附件、标签、环境、过期时间或 ai_policy（提升为 auto 必须 user_confirmed=true）。",
            "inputSchema": {
                "type": "object",
                "required": ["secret_id"],
                "properties": {
                    "secret_id": { "type": "string" },
                    "title": { "type": "string" },
                    "description": { "type": "string" },
                    "content": { "type": "string" },
                    "fields": { "type": "object", "additionalProperties": { "type": "string" } },
                    "files": {
                        "type": "array",
                        "description": "可选：替换该条目的密钥文件/证书附件列表",
                        "items": {
                            "type": "object",
                            "required": ["filename", "content"],
                            "properties": {
                                "filename": { "type": "string" },
                                "encoding": { "type": "string", "enum": ["utf8", "base64"] },
                                "content": { "type": "string" },
                                "mime_type": { "type": "string" }
                            }
                        }
                    },
                    "tags": { "type": "array", "items": { "type": "string" } },
                    "env": { "type": "string" },
                    "expires_at": { "type": "string", "description": "传空字符串清除过期日期" },
                    "ai_policy": { "type": "string", "enum": ["ask", "auto", "deny"] },
                    "sync_to_vaultwarden": { "type": "boolean" },
                    "user_confirmed": { "type": "boolean", "default": false }
                }
            }
        },
        {
            "name": "vault_delete",
            "description": "删除指定凭据（必须先经用户确认并传 user_confirmed=true）。",
            "inputSchema": {
                "type": "object",
                "required": ["secret_id", "user_confirmed"],
                "properties": {
                    "secret_id": { "type": "string" },
                    "user_confirmed": { "type": "boolean" }
                }
            }
        },
        {
            "name": "vault_list_expiring",
            "description": "列出已过期或 N 天内即将过期的凭据（仅非敏感信息）。",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "days": { "type": "integer", "default": 30 }
                }
            }
        },
        {
            "name": "vault_audit",
            "description": "查看最近的存入、检索、取用审计日志（不含任何明文）。",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "limit": { "type": "integer", "default": 30 }
                }
            }
        },
        {
            "name": "vault_vw_status",
            "description": "检查同编排内本机 Vaultwarden 容器的连接与登录状态。",
            "inputSchema": { "type": "object", "properties": {} }
        },
        {
            "name": "vault_vw_sync",
            "description": "与本机 Vaultwarden 执行加密双向同步（拉取保留本地 AI 介绍与策略）。",
            "inputSchema": { "type": "object", "properties": {} }
        }
    ])
}
