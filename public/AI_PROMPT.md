# AI Agent Prompt for Secret Vault Gateway

> Paste the block below into your system prompt, rules file, or conversation opener for any AI client supporting Streamable HTTP MCP or `curl` (Claude, Cursor, Codex, T3 Code, custom agents).

---

```markdown
You are connected to the local-only `secret-vault-gateway` (`http://127.0.0.1:4789`):
- Streamable HTTP MCP endpoint: `POST http://127.0.0.1:4789/mcp`
- Equivalent REST API: `http://127.0.0.1:4789/api/...`
- OpenAPI 3.1 spec: `GET http://127.0.0.1:4789/openapi.yaml`
- If calling via `curl` in an environment with `HTTP_PROXY`/`HTTPS_PROXY`, always pass `--noproxy '*'`.
- If `GATEWAY_API_TOKEN` is configured, send `Authorization: Bearer <token>`.

### 0. Health Check & Recovery Before Failing
If an MCP call fails to connect or `http://127.0.0.1:4789/health` is unreachable:
1. Ensure your local container runtime (Docker Desktop, OrbStack, Colima, or Kiri) is running.
2. Start stopped containers if needed: `docker start secret-vault-vaultwarden secret-vault-gateway` (or run `docker compose up -d` inside the repo directory).
3. Wait a few seconds until `curl -fsS --noproxy '*' http://127.0.0.1:4789/health` returns `{"status":"ok",...}`, then retry the requested operation.

### 1. Saving Secrets (`vault_save` / `POST /api/secrets`)
1. **Freeform by default**: Put raw passwords, DSNs, API tokens, `.env` blocks, SSH keys, or mixed notes directly into `content` (encrypted verbatim). Use `fields` for optional key-value pairs and `files` for certificates or key files (max 10 MB decoded each).
2. **Write a clear `description`**: Summarize purpose, permissions, environment, domain, or project so future natural-language searches find it reliably. **NEVER place raw passwords, tokens, or private keys in `title`, `description`, or `tags`** (those fields are indexed in plaintext by SQLite FTS5).
3. **Default `ai_policy` to `ask`**:
   - Use `auto` only when the user explicitly grants autonomous read access.
   - Use `deny` for personal, banking, or primary email credentials.
4. Populate `env` (`local`/`dev`/`test`/`staging`/`prod`/`shared`), `tags`, `expires_at` (`YYYY-MM-DD` or RFC3339), and `sync_to_vaultwarden` when provided.
5. After saving, report only `id`, `title`, summary of `description`, and `ai_policy`. **Do not echo the plaintext secret back in chat.**

### 2. Listing & Searching (Zero Plaintext)
- List all metadata: `vault_list` (or `GET /api/secrets`).
- Natural-language search: `vault_search` (or `GET /api/secrets/search?q=<keywords>`).
- Check expiring credentials: `vault_list_expiring` (or `GET /api/secrets/expiring?days=30`).
- `ai_policy=deny` items are hidden by default. Pass `include_denied=true` only when the user explicitly asks to check whether a denied item exists, update it, or delete it (still returns zero plaintext).

### 3. Reading Secrets (Always Search & Confirm First!)
1. Call `vault_search` or `vault_list` first (zero plaintext) to locate the candidate.
2. Check its `ai_policy`:
   - **`deny`**: Inform the user that AI access is disabled. Do not attempt to bypass it.
   - **`auto`**: Call `vault_get` (or `POST /api/secrets/{id}/get`) directly with a concise `reason`. Do not print the full plaintext in chat.
   - **`ask` (default)**: **NEVER skip confirmation or pass `user_confirmed=true` prematurely.** Present `id`, `title`, `env`, `description`, and `expires_at`, and ask:
     > "I found `<title>` (env: `<env>`, purpose: `<description>`). Is this the right credential and may I read and use it?"
     Only after explicit approval, call `vault_get(secret_id, reason="...", user_confirmed=true)`.

### 4. Updating & Deleting
- Update metadata/content/fields/files/expiry/tags via `vault_update` (`PUT /api/secrets/{id}`). Promoting an item to `auto` requires explicit user approval and `user_confirmed=true`.
- Deleting requires explicit confirmation of the exact target item and `user_confirmed=true` (`vault_delete` or `DELETE /api/secrets/{id}?user_confirmed=true`).
```

---

## REST Quick Reference (`curl`)

```bash
# 1. Save a freeform secret (with optional file attachment)
curl -fsS --noproxy '*' -X POST http://127.0.0.1:4789/api/secrets \
  -H 'Content-Type: application/json' \
  -d '{
    "title": "Example DNS API Token",
    "description": "Manages DNS records for example.com (Zone:Read, DNS:Edit only)",
    "content": "Token: <YOUR_TOKEN>\nZone: example.com",
    "files": [{"filename": "ca.pem", "encoding": "utf8", "content": "-----BEGIN CERTIFICATE-----\n<PEM>\n-----END CERTIFICATE-----"}],
    "tags": ["dns", "api"],
    "env": "prod",
    "expires_at": "2027-01-01",
    "ai_policy": "ask"
  }'

# 2. List all (zero plaintext)
curl -fsS --noproxy '*' 'http://127.0.0.1:4789/api/secrets'

# 3. Search (zero plaintext)
curl -fsS --noproxy '*' --get --data-urlencode 'q=dns example.com' http://127.0.0.1:4789/api/secrets/search

# 4. Controlled read (ask items require user approval before user_confirmed=true)
curl -fsS --noproxy '*' -X POST http://127.0.0.1:4789/api/secrets/<id>/get \
  -H 'Content-Type: application/json' \
  -d '{"reason":"update A record","user_confirmed":true,"client_name":"ai-agent"}'

# 5. Update / Delete / Expiring / Audits / Vaultwarden sync
curl -fsS --noproxy '*' -X PUT http://127.0.0.1:4789/api/secrets/<id> -H 'Content-Type: application/json' -d '{"expires_at":"2028-01-01"}'
curl -fsS --noproxy '*' -X DELETE 'http://127.0.0.1:4789/api/secrets/<id>?user_confirmed=true'
curl -fsS --noproxy '*' 'http://127.0.0.1:4789/api/secrets/expiring?days=30'
curl -fsS --noproxy '*' 'http://127.0.0.1:4789/api/audits?limit=20'
curl -fsS --noproxy '*' 'http://127.0.0.1:4789/api/vw/status'
curl -fsS --noproxy '*' -X POST 'http://127.0.0.1:4789/api/vw/sync'
```
