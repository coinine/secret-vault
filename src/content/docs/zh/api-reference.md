---
title: REST API 与 MCP 工具参考
description: 10 个 Streamable HTTP MCP 工具与全量 REST 端点速查，以及 OpenAPI 3.1 规范下载。
lang: zh
slugId: api-reference
order: 5
section: 接口参考
---

网关同时暴露 **Streamable HTTP MCP**（`POST /mcp`）与等价的 **REST JSON API**（`/api/*`），并内嵌完整 OpenAPI 3.1 规范：

- 下载中文规范：[openapi.zh-CN.yaml](/secret-vault/openapi.zh-CN.yaml)
- 下载英文规范：[openapi.yaml](/secret-vault/openapi.yaml)
- 运行态实时获取：`GET http://127.0.0.1:4789/openapi.yaml`

## 全量能力对照表

| 能力 | REST 接口 | MCP 工具 | 是否含明文 |
| :--- | :--- | :--- | :--- |
| 健康检查 | `GET /health` | — | 否 |
| OpenAPI 3.1 规范 | `GET /openapi.yaml` | — | 否 |
| 自由格式存入 | `POST /api/secrets` | `vault_save` | 请求体含密文载荷 |
| 列出全部条目 | `GET /api/secrets` | `vault_list` | 否（零明文） |
| 自然语言模糊搜索 | `GET /api/secrets/search?q=...` | `vault_search` | 否（零明文） |
| 查看单条介绍 | `GET /api/secrets/{id}` | — | 否（零明文） |
| 受控解密取出 | `POST /api/secrets/{id}/get` | `vault_get` | 放行时返回 |
| 更新条目/策略 | `PUT /api/secrets/{id}` | `vault_update` | 否 |
| 删除条目（需确认） | `DELETE /api/secrets/{id}?user_confirmed=true` | `vault_delete` | 否 |
| 过期预警 | `GET /api/secrets/expiring?days=30` | `vault_list_expiring` | 否（零明文） |
| 审批单管理 | `GET /api/approvals` / `POST /api/approvals/{id}/resolve` / `GET /api/approvals/{id}/collect` | — | 领取时返回 |
| 撤销全部租约 | `POST /api/leases/revoke-all` | — | 否 |
| 审计日志 | `GET /api/audits?limit=50` | `vault_audit` | 否（零明文） |
| Vaultwarden 同步 | `GET /api/vw/status` / `POST /api/vw/sync` / `POST /api/vw/push/{id}` | `vault_vw_status` / `vault_vw_sync` | 否 |

## 常用 REST 示例

### 存入自由格式凭据与附件

```bash
curl -fsS --noproxy '*' -X POST http://127.0.0.1:4789/api/secrets \
  -H 'Content-Type: application/json' \
  -d '{
    "title": "Cloudflare 主域名 DNS Key",
    "description": "用于修改 example.com DNS 记录与清缓存，仅 Zone:Read + DNS:Edit 权限",
    "content": "Token: <YOUR_TOKEN>\nZone: example.com",
    "files": [
      {
        "filename": "origin-ca.pem",
        "encoding": "utf8",
        "content": "-----BEGIN CERTIFICATE-----\n...\n-----END CERTIFICATE-----"
      }
    ],
    "tags": ["cloudflare", "dns"],
    "env": "prod",
    "expires_at": "2027-12-31",
    "ai_policy": "ask"
  }'
```

### 中英文模糊搜索（零明文）

```bash
curl -fsS --noproxy '*' --get \
  --data-urlencode 'q=cloudflare 改解析' \
  http://127.0.0.1:4789/api/secrets/search
```

### 受控取用（`vault_get` / `POST /api/secrets/{id}/get`）

```bash
curl -fsS --noproxy '*' -X POST http://127.0.0.1:4789/api/secrets/<id>/get \
  -H 'Content-Type: application/json' \
  -d '{
    "reason": "更新 example.com A 记录",
    "user_confirmed": true,
    "client_name": "ai-agent"
  }'
```

`POST /api/secrets/{id}/get` 根据策略返回 HTTP `200 OK`，调用方按响应体 `status` 字段分发：
- `granted`：已放行并解密返回 `content`、`fields`、`files`
- `needs_user_confirmation`：`ask` 条目尚未获得用户确认，附带候选元数据卡片
- `pending_approval`：`APPROVAL_MODE=approve` 下已生成审批单 `approval_id`
- `denied`：`deny` 条目禁止 AI 读取
- `not_found`：条目不存在
