# 日常操作与运维指南

[English](./OPERATIONS.md) | **简体中文**

本指南覆盖日常凭据录入、搜索与受控取用、审批单/临时租约、Vaultwarden 双向同步、备份恢复、升级回滚及常见排障。

---

## 日常操作流程

### 1. 直接录入高敏感凭据（不经过 AI 对话）

针对生产根密钥、主数据库密码或银行凭据，建议直接在本机终端用 `curl` 录入，避免明文进入对话记录：

```bash
curl -fsS --noproxy '*' -X POST http://127.0.0.1:4789/api/secrets \
  -H 'Content-Type: application/json' \
  -d '{
    "title": "生产计费数据库",
    "description": "billing 服务主库写账号（生产集群）",
    "content": "postgres://app:<PASSWORD>@db.internal:5432/billing",
    "tags": ["postgres", "billing", "prod"],
    "env": "prod",
    "expires_at": "2027-06-30",
    "ai_policy": "deny"
  }'
```

*（如配置了 `GATEWAY_API_TOKEN`，请附带 `-H "Authorization: Bearer $GATEWAY_API_TOKEN"`。）*

### 2. 上传密钥文件 / 证书附件

通过 `files` 字段上传文本（`utf8`）或二进制（`base64`）附件（单文件解码后 ≤ 10 MB；服务端会自动截断路径仅保留纯文件名，并记录 SHA-256 与字节大小）：

```bash
KEY_B64=$(base64 < ~/.ssh/id_ed25519 | tr -d '\n')
curl -fsS --noproxy '*' -X POST http://127.0.0.1:4789/api/secrets \
  -H 'Content-Type: application/json' \
  -d "{\"title\":\"跳板机 SSH 私钥\",\"description\":\"运维跳板机登录私钥\",\"files\":[{\"filename\":\"id_ed25519\",\"mime_type\":\"application/octet-stream\",\"encoding\":\"base64\",\"content\":\"$KEY_B64\"}],\"tags\":[\"ssh\"],\"env\":\"prod\",\"ai_policy\":\"ask\"}"
```

### 3. 列表与中英文自然语言搜索（零明文）

```bash
# 列出全部非 deny 条目
curl -fsS --noproxy '*' 'http://127.0.0.1:4789/api/secrets'

# 包含 deny 条目的非敏感元数据（仍不含明文）
curl -fsS --noproxy '*' 'http://127.0.0.1:4789/api/secrets?include_denied=true'

# 中英文混合自然语言模糊搜索
curl -fsS --noproxy '*' --get --data-urlencode 'q=计费 postgres' http://127.0.0.1:4789/api/secrets/search

# 按环境、标签、策略筛选
curl -fsS --noproxy '*' 'http://127.0.0.1:4789/api/secrets?env=prod&tag=ssh&ai_policy=ask'
```

### 4. 权限矩阵与受控取用

| `ai_policy` | 默认列表/搜索是否可见 | `user_confirmed=false` | `user_confirmed=true`（`chat`） | `user_confirmed=true`（`approve`） |
| :--- | :--- | :--- | :--- | :--- |
| `ask` *（默认）* | 可见 | `needs_user_confirmation` | `granted`（`chat_confirmed`） | `pending_approval`（命中租约则为 `lease`） |
| `auto` | 可见 | `granted`（`auto`） | `granted`（`auto`） | `granted`（`auto`） |
| `deny` | 隐藏*（需 `include_denied=true`）* | `denied` | `denied` | `denied` |

注意：`POST /api/secrets/{id}/get` 对以上五种业务结果均返回 **HTTP `200 OK`**，调用方应根据响应体里的 `status` 字段（`granted` / `needs_user_confirmation` / `pending_approval` / `denied` / `not_found`）分支处理。

### 5. 审批单与 JIT 临时租约（`APPROVAL_MODE=approve`）

```bash
# 1. 查看待审单
curl -fsS --noproxy '*' 'http://127.0.0.1:4789/api/approvals'

# 2. 人工批准并签发 10 分钟（600 秒）临时租约
curl -fsS --noproxy '*' -X POST 'http://127.0.0.1:4789/api/approvals/<apr_id>/resolve' \
  -H 'Content-Type: application/json' \
  -d '{"decision":"approved","lease_seconds":600}'

# 3. 调用方领取已放行凭据
curl -fsS --noproxy '*' 'http://127.0.0.1:4789/api/approvals/<apr_id>/collect'

# 4. 紧急撤销全部临时租约
curl -fsS --noproxy '*' -X POST 'http://127.0.0.1:4789/api/leases/revoke-all'
```

### 6. 更新语义与安全门禁

`PUT /api/secrets/{id}` 仅更新传入的字段：
- `content: ""` 清空原 `content`；不传则保留。
- `fields` 按 key 合并；某 key 的值为空字符串时会删除该 key。
- `files` 传入数组时整体替换原有附件列表。
- `expires_at: ""` 清除过期日期。
- 将非 `auto` 条目提升为 `ai_policy: "auto"` 必须传 `user_confirmed: true`（否则返回 `403 Forbidden`）。

### 7. 过期预警与审计日志

```bash
# 查询已过期或 30 天内即将过期的条目（含 deny 元数据，零明文）
curl -fsS --noproxy '*' 'http://127.0.0.1:4789/api/secrets/expiring?days=30'

# 查询最近 50 条审计日志（零明文）
curl -fsS --noproxy '*' 'http://127.0.0.1:4789/api/audits?limit=50'
```

---

## Vaultwarden 双向加密同步

- **连接检查**：`GET /api/vw/status`（或 MCP `vault_vw_status`）
- **全量双向同步**：`POST /api/vw/sync`（或 MCP `vault_vw_sync`）
  - 拉取 Vaultwarden 的登录项（`type=1`）与安全笔记（`type=2`）。
  - 后续拉取会保留本地 AI 整理好的 `description`、`tags`、`env`、`ai_policy` 与附件 `files`。
  - 自动推送本地标记为 `storage_backend="vaultwarden"` 且尚无 `vw_cipher_id` 的条目。
- **单条推送**：`POST /api/vw/push/{id}`（以安全笔记 `type=2` 加密推送，完整保留自由格式内容与键值）。

---

## 备份与恢复

### 一致性备份

短暂停止容器以确保 SQLite WAL 落盘后再打包：

```bash
mkdir -p ./backups
STAMP=$(date -u +%Y%m%dT%H%M%SZ)

docker compose stop vault-gateway vaultwarden
tar -czf "./backups/secret-vault-${STAMP}.tar.gz" ./data/
docker compose start vaultwarden vault-gateway
chmod 600 "./backups/secret-vault-${STAMP}.tar.gz"
```

建议将 `./data/.master.key` 单独备份至离线密码管理器或加密冷备介质中。

### 恢复

```bash
docker compose down
rm -rf ./data
tar -xzf "./backups/secret-vault-<TIMESTAMP>.tar.gz"
docker compose up -d
curl -fsS --noproxy '*' http://127.0.0.1:4789/health
```

---

## 升级与回滚

```bash
# 1. 先备份 ./data（见上文）
# 2. 拉取最新代码并重建
git pull --ff-only
docker compose up -d --build

# 3. 验证健康状态与条目数量
curl -fsS --noproxy '*' http://127.0.0.1:4789/health
```

如需回滚，切回上一个稳定提交/标签后重新执行 `docker compose up -d --build`（必要时从备份恢复 `./data/`）。

---

## 常见问题排查

| 现象 | 常见原因 | 处理方式 |
| :--- | :--- | :--- |
| `403 forbidden: non-local Host header rejected` | 请求头 `Host` 不是 `127.0.0.1`、`localhost`、`[::1]`、`::1` 或 `vault-gateway` | 请通过 `http://127.0.0.1:4789` 本机地址调用。 |
| `401 unauthorized: invalid Bearer token` | `.env` 配置了 `GATEWAY_API_TOKEN` | 请求头携带 `Authorization: Bearer <token>`。 |
| 访问 `127.0.0.1` 卡住或报代理错误 | 终端环境变量设了 `HTTP_PROXY` / `HTTPS_PROXY` | 加上 `--noproxy '*'`，或配置 `NO_PROXY=127.0.0.1,localhost`。 |
| 重启后 `health: starting` 持续约一分钟 | 容器首次 `HEALTHCHECK` 尚未触发（`vaultwarden` 默认 60s） | 直接请求 `http://127.0.0.1:4789/health` 或 `https://127.0.0.1:8222/alive`（`curl -fkS`）验证。 |
| `aes-gcm authentication failed` | `.master.key` / `MASTER_KEY_HEX` 与数据库不匹配 | 恢复加密该数据库时对应的原始主密钥。 |
| Vaultwarden 同步返回 HTTP 401/400 | 账号尚未注册或密码不匹配 | 访问 `https://127.0.0.1:8222` 确认账号，核对 `.env` 后执行 `docker compose up -d`。 |
| 录入返回 `400 validation error` | `title` 为空、`content`/`fields`/`files` 全空、base64 非法或单文件 > 10 MB | 补齐必填项，确保附件解码后 ≤ 10 MB。 |
| 删除或升级为 `auto` 返回 `403` | 缺失 `user_confirmed=true` | 先经用户明确确认，再传 `user_confirmed=true`。 |
