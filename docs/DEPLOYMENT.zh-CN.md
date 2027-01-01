# 部署指南

[English](./DEPLOYMENT.md) | **简体中文**

本指南介绍如何通过 Docker Compose 一键部署 **Secret Vault Gateway** 与同编排本机 **Vaultwarden**，或直接使用 Cargo 从源码运行网关。

---

## 前置条件

- **Docker 与 Compose v2**（`docker compose`），支持 Linux、macOS（Docker Desktop / OrbStack / Colima / Kiri）及 Windows WSL2。
- 本机可用回环端口：
  - `127.0.0.1:4789` — `secret-vault-gateway`（REST + Streamable HTTP MCP）
  - `127.0.0.1:8222` — `secret-vault-vaultwarden`（本机 Vaultwarden 界面）
- *（可选，仅源码构建）* Rust `1.80+` 与 `gcc` / C 链接器（用于编译 `rusqlite` 内置 SQLite）。

---

## 方式一：Docker Compose（推荐）

```bash
git clone https://github.com/coinine/secret-vault.git
cd secret-vault
cp -n .env.example .env
```

按需检查 `.env` 后启动两个容器：

```bash
docker compose up -d --build
```

验证健康状态：

```bash
curl -fsS --noproxy '*' http://127.0.0.1:4789/health
```

正常返回示例：

```json
{
  "status": "ok",
  "service": "secret-vault-gateway",
  "secrets_count": 0,
  "approval_mode": "chat",
  "key_backend": "file",
  "vaultwarden_configured": false,
  "data_dir": "/data"
}
```

### 若使用 Kiri Docker（未挂 Compose 插件）

```bash
/Applications/Kiri.app/Contents/Resources/bin/cli-plugins/docker-compose up -d --build
```

---

## 方式二：源码编译运行（无需 Vaultwarden）

```bash
cargo build --release --locked
DATA_DIR=./data BIND_ADDR=127.0.0.1:4789 ./target/release/secret-vault-gateway
```

在宿主机直接运行时请显式设置 `BIND_ADDR=127.0.0.1:4789`，避免监听到宿主机 `0.0.0.0`。（在 Docker Compose 内，容器内部监听 `0.0.0.0:4789`，但宿主机端口映射严格锁定在 `127.0.0.1:4789`。）

---

## 环境变量说明

| 变量名 | 默认值 | 说明 |
| :--- | :--- | :--- |
| `BIND_ADDR` | `0.0.0.0:4789` | Axum 服务绑定地址；宿主机裸跑时请设为 `127.0.0.1:4789`。 |
| `DATA_DIR` | `./data`（容器内 `/data`） | 存放 `vault.sqlite` 与 `.master.key` 的目录。 |
| `APPROVAL_MODE` | `chat` | `chat` 在 `user_confirmed=true` 后直接放行 `ask` 条目；`approve` 额外生成待审单并要求人工调 `POST /api/approvals/{id}/resolve`。 |
| `GATEWAY_API_TOKEN` | *（空）* | 可选：设置后除 `GET /health` 外所有接口均需带 `Authorization: Bearer <token>`。 |
| `MASTER_KEY_HEX` | *（空）* | 可选：64 位十六进制（32 字节）主密钥（KEK）；留空则自动生成 `./data/.master.key`（`0600`）。 |
| `VW_URL` | `https://vaultwarden:80` | 网关可访问的 Vaultwarden 内网 HTTPS 地址。 |
| `VW_EMAIL` | *（空）* | 用于双向加密同步的 Vaultwarden 账号邮箱。 |
| `VW_PASSWORD` | *（空）* | 对应 Vaultwarden 主密码。 |
| `VW_DEFAULT_POLICY` | `ask` | 从 Vaultwarden 新拉取条目的默认 `ai_policy`（`ask` / `auto` / `deny`）。 |
| `VW_TLS_INSECURE` | `true` | 允许本机自签或 `mkcert` TLS 证书连接同编排 Vaultwarden；对接公网 CA 证书时可设为 `false`。 |
| `VW_CLIENT_VERSION` | `2026.11.5` | 发送给 Vaultwarden `1.38+` 的 `Bitwarden-Client-Version` 协议版本头。 |
| `VW_SIGNUPS_ALLOWED` | `true` | 传给 Vaultwarden 的 `SIGNUPS_ALLOWED`；注册完本机账号后建议立即改为 `false`。 |
| `RUST_LOG` | `secret_vault_gateway=info` | 日志级别过滤（如 `secret_vault_gateway=debug`）。 |

生成高强度随机密钥与令牌：

```bash
# 32 字节十六进制主密钥（64 字符）
openssl rand -hex 32

# Bearer API 令牌
openssl rand -base64 32
```

---

## 启用本机 Vaultwarden 双向同步（可选）

> **本机 HTTPS 说明**：新版 Vaultwarden（Web Vault `2026.6+`）前端强制要求所有请求走 `https://`（否则会提示 `Insecure URL not allowed. All URLs must use HTTPS.`）。`docker-compose.yml` 已在首次启动时自动生成 `./data/tls/{cert.pem,key.pem}` 自签证书并启用 `ROCKET_TLS`。
>
> **（可选）使用 `mkcert` 让浏览器免安全警告直接信任：**
> ```bash
> mkcert -install
> mkdir -p ./data/tls
> mkcert -cert-file ./data/tls/cert.pem -key-file ./data/tls/key.pem 127.0.0.1 localhost ::1 vaultwarden
> docker compose restart vaultwarden
> ```

1. 启动编排（`docker compose up -d --build`）。
2. 浏览器访问 `https://127.0.0.1:8222` 注册本机 Vaultwarden 账号。
3. 编辑 `.env`：
   ```dotenv
   VW_EMAIL=you@example.local
   VW_PASSWORD=<你的本机 Vaultwarden 主密码>
   VW_DEFAULT_POLICY=ask
   VW_SIGNUPS_ALLOWED=false
   ```
4. 重建容器使配置生效：
   ```bash
   docker compose up -d
   ```
5. 验证认证并执行首次同步：
   ```bash
   curl -fsS --noproxy '*' http://127.0.0.1:4789/api/vw/status
   curl -fsS --noproxy '*' -X POST http://127.0.0.1:4789/api/vw/sync
   ```

> 纯 Rust 客户端原生支持 `PBKDF2-SHA256`（`kdf=0`）与 `Argon2id`（`kdf=1`）。

---

## 安全加固模式

### 启用 Bearer Token 认证

在 `.env` 中填入 `GATEWAY_API_TOKEN` 并重启（`docker compose up -d vault-gateway`），调用时携带：

```bash
curl -fsS --noproxy '*' \
  -H "Authorization: Bearer $GATEWAY_API_TOKEN" \
  http://127.0.0.1:4789/api/secrets
```

`GET /health` 保持免认证，确保容器健康检查不受影响。

### 启用审批单模式（`APPROVAL_MODE=approve`）

将 `.env` 中 `APPROVAL_MODE` 改为 `approve` 并重建 `vault-gateway`。即使 AI 传了 `user_confirmed=true`，`ask` 条目仍会生成 5 分钟有效期的审批单（`apr_xxx`），必须人工批准（可同时签发临时租约）后才能领取。

---

## 健康检查耗时说明

两个容器本身通常在 **1 秒内**即可响应 HTTP 请求：

- `secret-vault-gateway` 的 `HEALTHCHECK` 参数为 `--interval=15s --timeout=3s --start-period=5s --retries=3`。
- 官方 `vaultwarden/server:latest` 镜像使用默认探测间隔（首次健康检查通常等待 **60 秒** 才执行）。

因此在 `docker ps` 或容器管理器里看到重启后 `health: starting` 持续约一分钟属于**正常现象**。可用如下命令直接验证实际就绪状态：

```bash
curl -fsS --noproxy '*' http://127.0.0.1:4789/health
curl -fkS --noproxy '*' https://127.0.0.1:8222/alive
```

---

## 本机代理注意事项（`--noproxy '*'`）

若终端设置了 `HTTP_PROXY`、`HTTPS_PROXY` 或 `ALL_PROXY`，`curl` 访问 `127.0.0.1` 可能会误走代理而超时。调用时请加上 `--noproxy '*'`，或将 `127.0.0.1,localhost` 加入 `NO_PROXY`。

---

## 接入 MCP 客户端

```json
{
  "mcpServers": {
    "secret-vault": {
      "url": "http://127.0.0.1:4789/mcp"
    }
  }
}
```

开启 Bearer Token 认证后：

```json
{
  "mcpServers": {
    "secret-vault": {
      "url": "http://127.0.0.1:4789/mcp",
      "headers": {
        "Authorization": "Bearer <你的 GATEWAY_API_TOKEN>"
      }
    }
  }
}
```

验证 MCP 端点：

```bash
curl -fsS --noproxy '*' -X POST http://127.0.0.1:4789/mcp \
  -H 'Content-Type: application/json' \
  -d '{"jsonrpc":"2.0","id":1,"method":"tools/list","params":{}}'
```
