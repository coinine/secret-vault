---
title: Vaultwarden 双向加密同步
description: 使用纯 Rust Bitwarden 客户端加解密协议，在本机 Compose 内网与 Vaultwarden 安全双向同步。
lang: zh
slugId: vaultwarden
order: 6
section: 进阶配置
---

Secret Vault Gateway 在 `docker-compose.yml` 中同编排了本机 **Vaultwarden**（仅绑定 `127.0.0.1:8222`），并在 Rust 网关内部原生实现了 Bitwarden 客户端端到端加密（无需安装 `bw` CLI）：

- 支持 **PBKDF2-SHA256**（`kdf=0`）与 **Argon2id**（`kdf=1`）主密钥派生
- **HKDF-Expand** 派生加密密钥与 MAC 密钥
- **AES-256-CBC + HMAC-SHA256** 完整 EncString 加解密校验

## 启用步骤

> **本机 HTTPS 说明**：新版 Vaultwarden（Web Vault `2026.6+`）前端要求所有请求必须走 `https://`（否则提示 `Insecure URL not allowed. All URLs must use HTTPS.`）。`docker-compose.yml` 会在首次启动时自动生成 `./data/tls/{cert.pem,key.pem}` 自签证书并启用 `ROCKET_TLS`；如需浏览器免安全警告，可使用 `mkcert -cert-file ./data/tls/cert.pem -key-file ./data/tls/key.pem 127.0.0.1 localhost ::1 vaultwarden` 生成本机受信任证书后重启 `vaultwarden`。

1. 启动双容器：
   ```bash
   docker compose up -d
   ```
2. 浏览器访问 `https://127.0.0.1:8222` 注册你的本机 Vaultwarden 账号。
3. 编辑本地 `.env`：
   ```dotenv
   VW_URL=https://vaultwarden:80
   VW_EMAIL=you@example.local
   VW_PASSWORD=<你的本机 Vaultwarden 主密码>
   VW_DEFAULT_POLICY=ask
   VW_TLS_INSECURE=true
   VW_CLIENT_VERSION=2026.11.5
   VW_SIGNUPS_ALLOWED=false
   ```
4. 重建容器使配置生效并关闭公开注册：
   ```bash
   docker compose up -d
   ```
5. 检查连通性并执行首次同步：
   ```bash
   curl -fsS --noproxy '*' http://127.0.0.1:4789/api/vw/status
   curl -fsS --noproxy '*' -X POST http://127.0.0.1:4789/api/vw/sync
   ```

## 同步行为与元数据保护

- **拉取（Vaultwarden → SQLite）**：同步 Vaultwarden 中的登录项（`type=1`）与安全笔记（`type=2`）。新拉取条目默认套用 `VW_DEFAULT_POLICY`（建议 `ask` 或 `deny`）。
- **本地 AI 元数据保留**：后续再次同步更新密文内容时，**自动保留**你在本地整理好的 `description`、`tags`、`env`、`ai_policy` 与本地附件 `files`，不会覆盖你的 AI 检索备注。
- **推送（SQLite → Vaultwarden）**：
  - 存入时设置 `sync_to_vaultwarden: true`，或事后调用 `POST /api/vw/push/{id}` 即可将条目以加密安全笔记（`type=2`）推送到 Vaultwarden。
