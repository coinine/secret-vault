# Secret Vault Gateway

[English](./README.md) | **简体中文** · [在线文档站点](https://coinine.github.io/secret-vault/zh/) · [OpenAPI 3.1](./openapi.zh-CN.yaml) · [AI 提示词](./AI_PROMPT.zh-CN.md)

面向 AI 协作设计的**仅限本机**密码与密钥网关（无网关前端界面，纯容器化运行），基于 **Rust + Axum + SQLite（AES-256-GCM 信封加密）+ Vaultwarden E2E 双向同步 + Streamable HTTP MCP** 构建。

---

## 核心特性

- **自由格式代存**：不再强迫拆成固定表单字段——直接把五花八门的密码、账号、IP/端口、API Key、`.env`、私钥或文件附件（单文件 ≤ 10 MB）丢给 AI，AI 替你整理清晰介绍并加密写入本地 SQLite。
- **逐条独立信封加密**：每条记录独立生成随机 256-bit DEK 并使用 **AES-256-GCM** 包裹加密，同时通过 `dek:{id}` / `data:{id}` AAD 绑定记录 ID，防止密文串包篡改。
- **中英文零明文检索**：SQLite FTS5 `trigram` 索引结合加权元数据打分，支持中英文自然语言搜索候选；`list` / `search` / `describe` / `expiring` / `audit` 绝不返回任何明文。
- **两阶段 AI 取用门禁**：每条凭据均带 `ai_policy` 策略：
  - `ask` *(默认)*：AI 必须先检索元数据并向用户确认「是不是这条、允不允许」，同意后传 `user_confirmed=true` 才放行；在 `APPROVAL_MODE=approve` 下会额外生成待审批单与可选 JIT 临时租约。
  - `auto`：高权限条目，允许可信 AI 直接读取并写审计（将条目提升为 `auto` 必须传 `user_confirmed=true`）。
  - `deny`：默认在列表/搜索中隐藏，AI 永远无法读取。
- **同编排联动本机 Vaultwarden**：纯 Rust 实现 Bitwarden 客户端 E2E 加密（PBKDF2-SHA256 / Argon2id、HKDF-Expand、AES-256-CBC + HMAC-SHA256），在容器内网安全双向同步，同时保留本地 AI 介绍与 `ai_policy`。
- **原生 MCP + REST + 内置 OpenAPI 3.1**：同时提供 Streamable HTTP MCP（`POST /mcp`，10 个工具）、REST JSON API（`/api/*`）以及运行态 `GET /openapi.yaml`。

---

## 一键启动（Docker Compose）

```bash
git clone https://github.com/coinine/secret-vault.git
cd secret-vault
cp -n .env.example .env   # 可选：自定义镜像地址、审批模式、Bearer Token 或 Vaultwarden 账号

# 默认直接拉取 GHCR 多架构预构建镜像（如需本地源码编译可加 --build）
docker compose up -d
```

验证运行状态：

```bash
curl -fsS --noproxy '*' http://127.0.0.1:4789/health
```

> **启动耗时提示**：`secret-vault-gateway` 与 `secret-vault-vaultwarden` 服务本身通常在 **1 秒内**即可响应请求。如果重启后 Docker 显示 `health: starting` 约 15–60 秒，只是在等待容器首次定时 `HEALTHCHECK` 探测——详见[部署指南](./docs/DEPLOYMENT.zh-CN.md#健康检查耗时说明)。

持久化数据目录（均在宿主机 `./data/` 下，已通过 `.gitignore` 和 `.dockerignore` 严格排除）：

- `./data/vault.sqlite`：SQLite 加密密码库、FTS5 元数据索引、审批单、租约与审计日志
- `./data/.master.key`：自动生成的本机 `0600` 主加密密钥（也可通过环境变量 `MASTER_KEY_HEX` 注入）
- `./data/vaultwarden/`：本机 Vaultwarden 数据目录（浏览器访问 `https://127.0.0.1:8222`）
- `./data/tls/`：Vaultwarden 本机 HTTPS 自签证书与私钥（支持替换为 `mkcert` 受信任证书实现浏览器零警告）

> **重要提醒**：请将 `./data/.master.key` 与 `./data/vault.sqlite` 分开备份；丢失主密钥将无法解密历史数据。

---

## 接入 AI Agent

### 1. Streamable HTTP MCP 接入

```json
{
  "mcpServers": {
    "secret-vault": {
      "url": "http://127.0.0.1:4789/mcp"
    }
  }
}
```

若配置了 `GATEWAY_API_TOKEN`，请在 MCP 客户端请求头中添加 `Authorization: Bearer <token>`。

内置 10 个 MCP 工具：`vault_save`、`vault_list`、`vault_search`、`vault_get`、`vault_update`、`vault_delete`、`vault_list_expiring`、`vault_audit`、`vault_vw_status`、`vault_vw_sync`。

### 2. 粘贴使用提示词

直接复制 [AI_PROMPT.zh-CN.md](./AI_PROMPT.zh-CN.md)（或 [AI_PROMPT.md](./AI_PROMPT.md)）到 AI 的系统提示词、规则文件或对话开头，即可同时兼容 MCP 客户端与仅支持 `curl` 的 Agent。

---

## 接口与文档总览

- 在线交互文档与部署站点：**[https://coinine.github.io/secret-vault/zh/](https://coinine.github.io/secret-vault/zh/)**
- OpenAPI 3.1.0 文件：[openapi.zh-CN.yaml](./openapi.zh-CN.yaml)（中文） · [openapi.yaml](./openapi.yaml)（English）
- 服务运行时直接获取：`GET http://127.0.0.1:4789/openapi.yaml`

| 能力 | REST 接口 | MCP 工具 |
| :--- | :--- | :--- |
| 健康检查 | `GET /health` | — |
| OpenAPI 3.1 文档 | `GET /openapi.yaml` | — |
| 存入（自由格式） | `POST /api/secrets` | `vault_save` |
| 列出全部（零明文） | `GET /api/secrets` | `vault_list` |
| 模糊搜索（零明文） | `GET /api/secrets/search?q=...` | `vault_search` |
| 查看单条介绍（零明文） | `GET /api/secrets/{id}` | — |
| 受控取出 | `POST /api/secrets/{id}/get` | `vault_get` |
| 更新 | `PUT /api/secrets/{id}` | `vault_update` |
| 删除（需确认） | `DELETE /api/secrets/{id}?user_confirmed=true` | `vault_delete` |
| 过期预警 | `GET /api/secrets/expiring?days=30` | `vault_list_expiring` |
| 审批单与租约（`approve` 模式） | `GET /api/approvals`、`POST /api/approvals/{id}/resolve`、`GET /api/approvals/{id}/collect`、`POST /api/leases/revoke-all` | — |
| 审计日志（零明文） | `GET /api/audits?limit=50` | `vault_audit` |
| Vaultwarden 同步 | `GET /api/vw/status`、`POST /api/vw/sync`、`POST /api/vw/push/{id}` | `vault_vw_status`、`vault_vw_sync` |

---

## 完整文档索引

| 文档 | English（默认） | 简体中文 |
| :--- | :--- | :--- |
| 部署与初始化 | [docs/DEPLOYMENT.md](./docs/DEPLOYMENT.md) | [docs/DEPLOYMENT.zh-CN.md](./docs/DEPLOYMENT.zh-CN.md) |
| 镜像仓库与自动化构建 | [docs/CONTAINER_REGISTRY.md](./docs/CONTAINER_REGISTRY.md) | [docs/CONTAINER_REGISTRY.zh-CN.md](./docs/CONTAINER_REGISTRY.zh-CN.md) |
| 日常操作与运维 | [docs/OPERATIONS.md](./docs/OPERATIONS.md) | [docs/OPERATIONS.zh-CN.md](./docs/OPERATIONS.zh-CN.md) |
| AI Agent 提示词 | [AI_PROMPT.md](./AI_PROMPT.md) | [AI_PROMPT.zh-CN.md](./AI_PROMPT.zh-CN.md) |
| OpenAPI 3.1 规范 | [openapi.yaml](./openapi.yaml) | [openapi.zh-CN.yaml](./openapi.zh-CN.yaml) |
| 安全策略 | [SECURITY.md](./SECURITY.md) | — |
| 参与贡献 | [CONTRIBUTING.md](./CONTRIBUTING.md) | — |

---

## 本地测试与校验

```bash
cargo test --locked
python3 scripts/validate_specs.py
```

## 安全提醒

- 默认仅绑定 `127.0.0.1` 回环地址，**切勿直接暴露到公网**。
- **切勿把明文密码/Token 放进 `title`、`description` 或 `tags`**（这些字段会建 FTS5 明文索引）。
- 高敏感生产凭据建议通过本机 `curl` 直接调用 `POST /api/secrets` 录入，避免出现在 AI 对话记录中。

## 开源协议

[MIT](./LICENSE) © 2026-2027 coinine contributors
