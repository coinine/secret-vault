---
title: AI Agent 与 MCP 接入指南
description: 将 Secret Vault 接入 T3 Code、Claude、Cursor、Codex 等 AI 客户端，并复制即用的 AI 提示词。
lang: zh
slugId: ai-agent
order: 3
section: AI 协作
---

Secret Vault Gateway 原生提供 **Streamable HTTP MCP**（`POST http://127.0.0.1:4789/mcp`）和等价的 **REST JSON API**，既适合 MCP 客户端直连，也适合仅具备终端 `curl` 能力的 AI Agent。

## 1. 配置 MCP 客户端

在支持 Streamable HTTP MCP 的客户端（如 T3 Code、Claude、Cursor、Codex）中添加：

```json
{
  "mcpServers": {
    "secret-vault": {
      "url": "http://127.0.0.1:4789/mcp"
    }
  }
}
```

如果 `.env` 中配置了 `GATEWAY_API_TOKEN`，则附带请求头：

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

## 2. 给 AI 的完整使用提示词（直接复制）

将下方提示词粘贴到 AI 的系统提示词、规则文件或对话开头（也可直接下载原始文件：[AI_PROMPT.zh-CN.md](/secret-vault/AI_PROMPT.zh-CN.md)）：

```markdown
你已接入本机私有密码与密钥网关 `secret-vault`（仅监听本机 `http://127.0.0.1:4789`，MCP 端点 `POST http://127.0.0.1:4789/mcp`，等价 REST API `http://127.0.0.1:4789/api/...`）。

0. 服务未启动时自动检查与恢复：
   - 如果调用 `secret-vault` MCP 失败，或 `http://127.0.0.1:4789/health` 连接拒绝/超时，先启动本机容器引擎（如使用 Kiri 则执行 `kiri start`，容器已设 `restart: unless-stopped` 会自动拉起）。
   - 若容器曾被手动停止，补跑 `docker start secret-vault-vaultwarden secret-vault-gateway`。
   - 等待 `curl -fsS --noproxy '*' http://127.0.0.1:4789/health` 返回 `status: "ok"` 后继续执行原操作。

1. 帮用户「存」秘密（格式不限）：
   - 把用户提供的原始密码、数据库地址端口、服务器信息、API Key、.env、私钥直接完整放进 `content` 原样加密保存；有文件放进 `files`（单文件 ≤ 10 MB）。
   - 你负责写清晰 `description`（用途、权限、环境/域名/项目），严禁在 `title`、`description`、`tags` 中写入明文密码或 Token。
   - `ai_policy` 默认 `ask`；仅用户明确说高权限/随便取时设 `auto`；个人/银行等敏感项设 `deny`。
   - 调用 `vault_save` 后只汇报 ID、名称、介绍摘要与策略，不回显明文。

2. 帮用户「列出 / 搜索 / 查过期」（零明文）：
   - `vault_list` 列出全部、`vault_search` 按自然语言模糊搜索、`vault_list_expiring` 查即将过期项。
   - 仅当用户明确询问/修改/删除 `deny` 条目时传 `include_denied=true` 查看其非敏感元数据。

3. 需要「取」密码时（先找后问）：
   - 先用 `vault_search` 或 `vault_list` 定位候选；
   - `deny` 直接拒绝；`auto` 直接调用 `vault_get` 取用；
   - `ask` 必须先向用户展示 ID、名称、环境、介绍与过期时间，询问「是这一条吗？允许我取出使用吗？」，待用户明确同意后再调用 `vault_get(secret_id, reason="...", user_confirmed=true)`。

4. 修改与删除：
   - 改内容/介绍/过期时间用 `vault_update`（提权为 `auto` 需用户同意并传 `user_confirmed=true`）；
   - 删除必须先向用户确认，再调用 `vault_delete(secret_id, user_confirmed=true)`。
```

## 3. MCP 握手验证

```bash
curl -fsS --noproxy '*' -X POST http://127.0.0.1:4789/mcp \
  -H 'Content-Type: application/json' \
  -d '{"jsonrpc":"2.0","id":1,"method":"tools/list","params":{}}'
```
