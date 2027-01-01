---
title: 架构与安全模型
description: 深入了解逐条 DEK AES-256-GCM 信封加密、AAD 绑定、FTS5 零明文索引与回环网络隔离边界。
lang: zh
slugId: architecture
order: 4
section: 核心原理
---

Secret Vault Gateway 的设计前提是：**让 AI 方便地帮人管理五花八门的凭据，同时用硬编码在 Rust 网关里的加密与策略边界兜底风险。**

## 1. 逐条独立 DEK 信封加密

每条凭据在写入 SQLite 前，都会经历独立的两层信封加密：

1. **主密钥（KEK）**：从 `MASTER_KEY_HEX` 环境变量读取，或首次启动时自动生成 32 字节（256-bit）随机密钥写入 `./data/.master.key`（POSIX 权限 `0600`）。
2. **数据密钥（DEK）**：每条记录独立生成随机 256-bit DEK，用 KEK 通过 **AES-256-GCM** 加密保存，附加认证数据（AAD）绑定为 `dek:{secret_id}`。
3. **敏感载荷密文**：`content`、`fields` 与 `files` 序列化后，使用该条目的 DEK 通过 **AES-256-GCM** 加密，AAD 绑定为 `data:{secret_id}`。

这种设计保证：
- 即使有人直接拷贝 `vault.sqlite` 文件，缺少 `.master.key` 也无法解密任何敏感字段。
- AAD 绑定杜绝了跨记录替换密文（ciphertext swapping）攻击。

## 2. 零明文元数据与 FTS5 检索

数据库将**非敏感检索元数据**与**加密载荷**严格拆分：

- **明文索引列**（支持 SQLite FTS5 `trigram` 中英文混合模糊检索）：`title`、`description`、`tags`、`env`、`field_keys`、`files[].filename`、`expires_at`、`ai_policy`。
- **密文载荷列**：`content`、`fields` 的值、`files[].content`。

> **重要安全约定**：切勿把真实密码、Token 或私钥写进 `title`、`description` 或 `tags`。

## 3. 多层访问防护

| 防护层 | 机制 | 作用 |
| :--- | :--- | :--- |
| 网络边界 | Docker 端口仅映射 `127.0.0.1:4789` 与 `127.0.0.1:8222` | 拒绝局域网与公网直接访问 |
| Host 头校验 | 中间件白名单：`127.0.0.1`、`localhost`、`[::1]`、`::1`、`vault-gateway` | 阻止恶意网页的 DNS Rebinding 攻击（非白名单返回 `403`） |
| Bearer 鉴权 | 可选 `GATEWAY_API_TOKEN` | 防止本机其他未授权进程调用 |
| 策略门禁 | `deny` / `ask` / `auto` + `user_confirmed=true` | 防止 AI 未经确认偷读或越权提权、误删 |
| 审批单与租约 | `APPROVAL_MODE=approve` | 人工审批后签发限时 JIT 租约，支持一键全部撤销 |
| 零明文审计 | `audit_logs` 表记录每次访问的客户端、原因与决策 | 完整溯源且审计日志本身绝不记录任何明文 |

## 4. 高敏感凭据最佳实践

对于生产根密钥、主数据库写账号或个人网银等极高敏感信息，建议直接在本机终端通过 `curl` 调用 `POST /api/secrets` 写入并设置 `ai_policy: "deny"`，避免明文进入任何 AI 对话上下文。
