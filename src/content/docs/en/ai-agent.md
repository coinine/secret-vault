---
title: AI Agent & MCP Integration
description: Connect T3 Code, Claude, Cursor, or Codex to Secret Vault via Streamable HTTP MCP and copy the ready-to-use agent prompt.
lang: en
slugId: ai-agent
order: 3
section: AI Collaboration
---

Secret Vault Gateway exposes both **Streamable HTTP MCP** (`POST http://127.0.0.1:4789/mcp`) and an equivalent **REST JSON API** (`/api/*`), so both native MCP clients and terminal-only agents work seamlessly.

## 1. MCP Client Configuration

Add the following to your MCP client (T3 Code, Claude, Cursor, Codex):

```json
{
  "mcpServers": {
    "secret-vault": {
      "url": "http://127.0.0.1:4789/mcp"
    }
  }
}
```

If `GATEWAY_API_TOKEN` is enabled in `.env`, include the authorization header:

```json
{
  "mcpServers": {
    "secret-vault": {
      "url": "http://127.0.0.1:4789/mcp",
      "headers": {
        "Authorization": "Bearer <YOUR_GATEWAY_API_TOKEN>"
      }
    }
  }
}
```

## 2. Operating Prompt for AI Agents

Paste this prompt into your agent's system prompt, rules file, or chat opener (raw download: [AI_PROMPT.md](/secret-vault/AI_PROMPT.md)):

```markdown
You are connected to the local-only secret gateway `secret-vault` (`http://127.0.0.1:4789`, MCP `POST http://127.0.0.1:4789/mcp`, REST `http://127.0.0.1:4789/api/...`).

0. Auto-recovery when the service is offline:
   - If MCP calls fail or `http://127.0.0.1:4789/health` refuses/times out, start the local container engine (e.g. `kiri start` — containers have `restart: unless-stopped`).
   - If containers were manually stopped, run `docker start secret-vault-vaultwarden secret-vault-gateway`.
   - Wait until `curl -fsS --noproxy '*' http://127.0.0.1:4789/health` returns `status: "ok"`, then resume.

1. Saving secrets (`vault_save` / `POST /api/secrets`):
   - Freeform: put raw credentials, DSNs, SSH notes, API keys, `.env` snippets, or PEMs directly into `content`; optional structured pairs in `fields`; files in `files` (<= 10 MB each).
   - Write a clear `description` (purpose, scopes, environment, domains). NEVER place plaintext secrets in `title`, `description`, or `tags`.
   - Default `ai_policy` to `ask`. Set `auto` only when the user explicitly requests high-privilege direct access. Set `deny` for personal/banking/root secrets.
   - Report only ID, title, description summary, and policy — never echo plaintext back.

2. Listing, searching, and expiration checks (zero plaintext):
   - Use `vault_list`, `vault_search`, and `vault_list_expiring`.
   - Pass `include_denied=true` only when the user explicitly asks to inspect, update, or delete a `deny` record's metadata.

3. Reading secrets (search first, ask before release):
   - Always locate candidates with `vault_search` or `vault_list` first.
   - `deny`: refuse. `auto`: call `vault_get` directly.
   - `ask`: show `id`, `title`, `env`, `description`, and `expires_at` and ask: "Is this the right secret, and may I read and use it?" Only call `vault_get(secret_id, reason="...", user_confirmed=true)` after explicit approval.

4. Updates and deletions:
   - Use `vault_update` (promoting to `auto` requires user confirmation + `user_confirmed=true`).
   - Deletions always require explicit user confirmation + `vault_delete(secret_id, user_confirmed=true)`.
```

## 3. Verify MCP Handshake

```bash
curl -fsS --noproxy '*' -X POST http://127.0.0.1:4789/mcp \
  -H 'Content-Type: application/json' \
  -d '{"jsonrpc":"2.0","id":1,"method":"tools/list","params":{}}'
```
