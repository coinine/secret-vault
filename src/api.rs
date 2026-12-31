//! api.rs：Axum REST 网关路由、本机安全中间件与统一 HTTP 错误映射（SRP）。
//! 依赖：axum、VaultService、AppConfig、domain。不负责：底层 SQLite 或加解密。

use std::sync::Arc;

use axum::extract::{Path, Query, Request, State};
use axum::http::{header, HeaderMap, StatusCode};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::Deserialize;

use crate::config::AppConfig;
use crate::domain::{
    GetSecretInput, SaveSecretInput, SearchQuery, UpdateSecretInput, VaultError,
};
use crate::mcp;
use crate::service::VaultService;

#[derive(Clone)]
pub struct AppState {
    pub service: Arc<VaultService>,
    pub config: AppConfig,
}

impl IntoResponse for VaultError {
    fn into_response(self) -> Response {
        let status = match &self {
            VaultError::Validation(_) => StatusCode::BAD_REQUEST,
            VaultError::NotFound(_) => StatusCode::NOT_FOUND,
            VaultError::Forbidden(_) => StatusCode::FORBIDDEN,
            VaultError::Vaultwarden(_) => StatusCode::BAD_GATEWAY,
            VaultError::Crypto(_) | VaultError::Storage(_) | VaultError::Io(_) => {
                StatusCode::INTERNAL_SERVER_ERROR
            }
        };
        (status, Json(serde_json::json!({ "error": self.to_string() }))).into_response()
    }
}

const OPENAPI_YAML: &str = include_str!("../openapi.yaml");

pub fn build_router(state: AppState) -> Router {
    let api_and_mcp = Router::new()
        .route("/openapi.yaml", get(openapi_spec))
        .route("/mcp", post(mcp::handle_mcp))
        .route("/api/secrets", get(list_secrets).post(save_secret))
        .route("/api/secrets/search", get(search_secrets))
        .route("/api/secrets/expiring", get(list_expiring))
        .route(
            "/api/secrets/{id}",
            get(describe_secret).put(update_secret).delete(delete_secret),
        )
        .route("/api/secrets/{id}/get", post(get_secret))
        .route("/api/approvals", get(list_approvals))
        .route("/api/approvals/{id}/resolve", post(resolve_approval))
        .route("/api/approvals/{id}/collect", get(collect_approval))
        .route("/api/leases/revoke-all", post(revoke_all_leases))
        .route("/api/audits", get(list_audits))
        .route("/api/vw/status", get(vw_status))
        .route("/api/vw/sync", post(vw_sync))
        .route("/api/vw/push/{id}", post(vw_push))
        .layer(middleware::from_fn_with_state(state.clone(), security_guard));

    Router::new()
        .route("/health", get(health))
        .merge(api_and_mcp)
        .with_state(state)
}

/// 安全守卫：防止跨站 DNS 重绑定，并在配置了 GATEWAY_API_TOKEN 时强制校验 Bearer 令牌
async fn security_guard(
    State(state): State<AppState>,
    req: Request,
    next: Next,
) -> Result<Response, Response> {
    let headers = req.headers();
    if let Some(host) = headers.get("host").and_then(|v| v.to_str().ok()) {
        let bare = host
            .split(':')
            .next()
            .unwrap_or("")
            .trim()
            .to_lowercase();
        let allowed_host = matches!(
            bare.as_str(),
            "127.0.0.1" | "localhost" | "[::1]" | "::1" | "vault-gateway"
        );
        if !allowed_host {
            return Err((
                StatusCode::FORBIDDEN,
                Json(serde_json::json!({ "error": "forbidden: non-local Host header rejected" })),
            )
                .into_response());
        }
    }

    if let Some(ref expected) = state.config.api_token {
        let auth = headers
            .get("authorization")
            .and_then(|v| v.to_str().ok())
            .unwrap_or("");
        let token = auth.strip_prefix("Bearer ").unwrap_or("");
        if token != expected {
            return Err((
                StatusCode::UNAUTHORIZED,
                Json(serde_json::json!({ "error": "unauthorized: invalid Bearer token" })),
            )
                .into_response());
        }
    }

    Ok(next.run(req).await)
}

async fn health(State(state): State<AppState>) -> Result<impl IntoResponse, VaultError> {
    Ok(Json(state.service.health_info()?))
}

async fn openapi_spec() -> impl IntoResponse {
    (
        StatusCode::OK,
        [(header::CONTENT_TYPE, "application/yaml; charset=utf-8")],
        OPENAPI_YAML,
    )
}

async fn save_secret(
    State(state): State<AppState>,
    Json(input): Json<SaveSecretInput>,
) -> Result<impl IntoResponse, VaultError> {
    let saved = state.service.save(input).await?;
    Ok((
        StatusCode::CREATED,
        Json(serde_json::json!({ "saved": true, "secret": saved })),
    ))
}

async fn list_secrets(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<SearchQuery>,
) -> Result<impl IntoResponse, VaultError> {
    let client = client_header(&headers);
    let items = state.service.list(&query, &client)?;
    Ok(Json(serde_json::json!({
        "total": items.len(),
        "items": items
    })))
}

async fn search_secrets(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<SearchQuery>,
) -> Result<impl IntoResponse, VaultError> {
    let client = client_header(&headers);
    let items = state.service.list(&query, &client)?;
    Ok(Json(serde_json::json!({
        "total": items.len(),
        "workflow_hint": "找到候选后，若 ai_policy=ask，请先向用户确认是不是这条、允不允许取用，用户同意后再调用 POST /api/secrets/{id}/get 并传 user_confirmed=true。",
        "candidates": items
    })))
}

async fn describe_secret(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<impl IntoResponse, VaultError> {
    let item = state
        .service
        .describe(&id)?
        .ok_or_else(|| VaultError::NotFound(format!("未找到凭据: {}", id)))?;
    Ok(Json(item))
}

async fn get_secret(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(input): Json<GetSecretInput>,
) -> Result<impl IntoResponse, VaultError> {
    let outcome = state.service.get(&id, input)?;
    Ok(Json(outcome))
}

async fn update_secret(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(input): Json<UpdateSecretInput>,
) -> Result<impl IntoResponse, VaultError> {
    let updated = state.service.update(&id, input).await?;
    Ok(Json(serde_json::json!({ "updated": true, "secret": updated })))
}

#[derive(Deserialize, Default)]
struct DeleteQuery {
    #[serde(default)]
    user_confirmed: bool,
    client_name: Option<String>,
}

async fn delete_secret(
    State(state): State<AppState>,
    Path(id): Path<String>,
    headers: HeaderMap,
    Query(q): Query<DeleteQuery>,
) -> Result<impl IntoResponse, VaultError> {
    let client = q.client_name.unwrap_or_else(|| client_header(&headers));
    let deleted = state.service.delete(&id, q.user_confirmed, &client)?;
    if !deleted {
        return Err(VaultError::NotFound(format!("未找到凭据: {}", id)));
    }
    Ok(Json(serde_json::json!({ "deleted": true, "id": id })))
}

#[derive(Deserialize)]
struct ExpiringQuery {
    #[serde(default = "default_days")]
    days: i64,
}

fn default_days() -> i64 {
    30
}

async fn list_expiring(
    State(state): State<AppState>,
    Query(q): Query<ExpiringQuery>,
) -> Result<impl IntoResponse, VaultError> {
    let items = state.service.list_expiring(q.days)?;
    Ok(Json(serde_json::json!({
        "within_days": q.days,
        "total": items.len(),
        "items": items
    })))
}

#[derive(Deserialize)]
struct LimitQuery {
    #[serde(default = "default_limit")]
    limit: usize,
}

fn default_limit() -> usize {
    50
}

async fn list_approvals(
    State(state): State<AppState>,
    Query(q): Query<LimitQuery>,
) -> Result<impl IntoResponse, VaultError> {
    let items = state.service.list_approvals(q.limit)?;
    Ok(Json(serde_json::json!({ "items": items })))
}

#[derive(Deserialize)]
struct ResolveBody {
    decision: String,
    #[serde(default)]
    lease_seconds: i64,
}

async fn resolve_approval(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(body): Json<ResolveBody>,
) -> Result<impl IntoResponse, VaultError> {
    let resolved = state
        .service
        .resolve_approval(&id, &body.decision, body.lease_seconds)?;
    Ok(Json(serde_json::json!({ "request": resolved })))
}

async fn collect_approval(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<impl IntoResponse, VaultError> {
    Ok(Json(state.service.collect_approval(&id)?))
}

async fn revoke_all_leases(State(state): State<AppState>) -> Result<impl IntoResponse, VaultError> {
    let revoked = state.service.revoke_all_leases()?;
    Ok(Json(serde_json::json!({ "revoked": revoked })))
}

async fn list_audits(
    State(state): State<AppState>,
    Query(q): Query<LimitQuery>,
) -> Result<impl IntoResponse, VaultError> {
    let items = state.service.list_audits(q.limit)?;
    Ok(Json(serde_json::json!({ "items": items })))
}

async fn vw_status(State(state): State<AppState>) -> impl IntoResponse {
    Json(state.service.vw_status().await)
}

async fn vw_sync(State(state): State<AppState>) -> Result<impl IntoResponse, VaultError> {
    Ok(Json(state.service.vw_sync().await?))
}

async fn vw_push(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<impl IntoResponse, VaultError> {
    let meta = state.service.vw_push(&id).await?;
    Ok(Json(serde_json::json!({ "pushed": true, "secret": meta })))
}

fn client_header(headers: &HeaderMap) -> String {
    headers
        .get("x-client-name")
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("http-client")
        .to_string()
}
