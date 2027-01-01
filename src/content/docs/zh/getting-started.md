---
title: 快速开始与 Docker 部署
description: 30 秒通过 Docker Compose 拉起本机 Rust Axum 密码网关与 Vaultwarden，并验证回环健康状态。
lang: zh
slugId: getting-started
order: 1
section: 入门指南
---

Secret Vault Gateway 是一个**仅限本机回环（`127.0.0.1`）**运行的密码与密钥网关，使用 **Rust + Axum + SQLite（AES-256-GCM）** 编写，无网关 Web 界面，专为 AI Agent 协作设计。

## 前置要求

- **Docker 与 Compose v2**（支持 Docker Desktop、OrbStack、Colima、Kiri 或 Linux Docker）。
- 本机可用回环端口：
  - `127.0.0.1:4789` — `secret-vault-gateway`（Streamable HTTP MCP + REST API）
  - `127.0.0.1:8222` — `secret-vault-vaultwarden`（本机 Vaultwarden 界面）

## 方式一：使用预构建多架构镜像（推荐）

仓库内置 GitHub Actions 自动编译 `linux/amd64` 与 `linux/arm64` 镜像并发布至 GHCR。克隆仓库后可直接拉取启动：

```bash
git clone https://github.com/coinine/secret-vault.git
cd secret-vault
cp -n .env.example .env

# 拉取预构建镜像并后台启动
docker compose up -d
```

若需要从本地源码重新编译镜像：

```bash
docker compose up -d --build
```

### 使用 Kiri Docker 启动

如果本机使用 Kiri 且未挂载 `docker compose` 子命令：

```bash
/Applications/Kiri.app/Contents/Resources/bin/cli-plugins/docker-compose up -d
```

两个容器均配置了 `restart: unless-stopped`，只要执行 `kiri start` 启动引擎，容器就会自动拉起。

## 验证服务就绪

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

> **本机代理提示**：如果终端设置了 `HTTP_PROXY` / `HTTPS_PROXY`，调用 `127.0.0.1` 时务必加上 `--noproxy '*'`，或将 `127.0.0.1,localhost` 加入 `NO_PROXY`。

> **健康检查耗时说明**：网关和 Vaultwarden 通常在 **1 秒内**即可响应 HTTP 请求；若重启后看到 `health: starting` 持续 15–60 秒，只是在等待容器首次定时 `HEALTHCHECK` 探测。

## 数据持久化目录

所有本机数据严格保存在宿主机 `./data/` 目录下（已被 `.gitignore` 与 `.dockerignore` 排除，绝不会上传至 Git）：

| 路径 | 用途 | 备份建议 |
| :--- | :--- | :--- |
| `./data/vault.sqlite` | 加密密文信封、FTS5 元数据索引、审批单与审计日志 | 定期冷备 |
| `./data/.master.key` | 自动生成的 `0600` 权限 256-bit 主密钥（KEK） | **与数据库分开离线备份** |
| `./data/vaultwarden/` | 本机 Vaultwarden 数据文件 | 随 `./data/` 一并备份 |

## 常用环境变量（`.env`）

| 变量名 | 默认值 | 说明 |
| :--- | :--- | :--- |
| `VAULT_IMAGE` | `ghcr.io/coinine/secret-vault:latest` | 网关镜像地址，可切换为自定义镜像仓库 |
| `APPROVAL_MODE` | `chat` | `chat`（对话确认后放行）或 `approve`（额外生成人工审批单与租约） |
| `GATEWAY_API_TOKEN` | *（空）* | 可选 Bearer Token；设置后除 `/health` 外所有接口均需鉴权 |
| `MASTER_KEY_HEX` | *（空）* | 可选 64 位十六进制主密钥；留空则自动生成 `./data/.master.key` |
| `VW_EMAIL` / `VW_PASSWORD` | *（空）* | 本机 Vaultwarden 双向同步账号凭据 |
| `VW_SIGNUPS_ALLOWED` | `true` | 注册完本机 Vaultwarden 账号后建议立即改为 `false` |
