# Operations & Maintenance Guide

**English** | [简体中文](./OPERATIONS.zh-CN.md)

This guide covers daily secret management, approval/lease workflows, Vaultwarden synchronization, backups, upgrades, and troubleshooting.

---

## Daily Workflows

### 1. Saving a High-Sensitivity Secret Directly (Bypassing AI Chat)

For root keys, production database passwords, or banking credentials, post directly from your terminal so plaintext never appears in an AI transcript:

```bash
curl -fsS --noproxy '*' -X POST http://127.0.0.1:4789/api/secrets \
  -H 'Content-Type: application/json' \
  -d '{
    "title": "Production Payment DB",
    "description": "Primary PostgreSQL writer for billing service (prod cluster)",
    "content": "postgres://app:<PASSWORD>@db.internal:5432/billing",
    "tags": ["postgres", "billing", "prod"],
    "env": "prod",
    "expires_at": "2027-06-30",
    "ai_policy": "deny"
  }'
```

*(If `GATEWAY_API_TOKEN` is set, add `-H "Authorization: Bearer $GATEWAY_API_TOKEN"`.)*

### 2. Saving Files (Certificates / SSH Keys)

Pass text (`utf8`) or binary (`base64`) attachments in `files` (max 10 MB decoded per file; server strips path prefixes and keeps only the basename, recording SHA-256 and byte size in metadata):

```bash
KEY_B64=$(base64 < ~/.ssh/id_ed25519 | tr -d '\n')
curl -fsS --noproxy '*' -X POST http://127.0.0.1:4789/api/secrets \
  -H 'Content-Type: application/json' \
  -d "{\"title\":\"Bastion SSH Key\",\"description\":\"Ops jump host key\",\"files\":[{\"filename\":\"id_ed25519\",\"mime_type\":\"application/octet-stream\",\"encoding\":\"base64\",\"content\":\"$KEY_B64\"}],\"tags\":[\"ssh\"],\"env\":\"prod\",\"ai_policy\":\"ask\"}"
```

### 3. Searching & Listing (Zero Plaintext)

```bash
# List all non-deny items
curl -fsS --noproxy '*' 'http://127.0.0.1:4789/api/secrets'

# Include metadata (still zero plaintext) for deny items
curl -fsS --noproxy '*' 'http://127.0.0.1:4789/api/secrets?include_denied=true'

# Mixed Chinese + English natural-language search
curl -fsS --noproxy '*' --get --data-urlencode 'q=postgres billing' http://127.0.0.1:4789/api/secrets/search

# Filter by env, tag, or policy
curl -fsS --noproxy '*' 'http://127.0.0.1:4789/api/secrets?env=prod&tag=ssh&ai_policy=ask'
```

### 4. Policy Matrix & Controlled Retrieval

| `ai_policy` | Visible in default list/search? | `user_confirmed=false` | `user_confirmed=true` (`chat`) | `user_confirmed=true` (`approve`) |
| :--- | :--- | :--- | :--- | :--- |
| `ask` *(default)* | Yes | `needs_user_confirmation` | `granted` (`chat_confirmed`) | `pending_approval` (or `lease` if active) |
| `auto` | Yes | `granted` (`auto`) | `granted` (`auto`) | `granted` (`auto`) |
| `deny` | No *(unless `include_denied=true`)* | `denied` | `denied` | `denied` |

Note that `POST /api/secrets/{id}/get` returns HTTP `200 OK` for all five outcomes — branch on the response body's `status` field (`granted`, `needs_user_confirmation`, `pending_approval`, `denied`, `not_found`).

### 5. Ticketed Approval & JIT Lease Workflow (`APPROVAL_MODE=approve`)

```bash
# 1. List pending approval tickets
curl -fsS --noproxy '*' 'http://127.0.0.1:4789/api/approvals'

# 2. Approve and optionally grant a 10-minute (600s) lease to the requesting client
curl -fsS --noproxy '*' -X POST 'http://127.0.0.1:4789/api/approvals/<apr_id>/resolve' \
  -H 'Content-Type: application/json' \
  -d '{"decision":"approved","lease_seconds":600}'

# 3. Caller collects the granted secret
curl -fsS --noproxy '*' 'http://127.0.0.1:4789/api/approvals/<apr_id>/collect'

# 4. Emergency: immediately revoke all active leases
curl -fsS --noproxy '*' -X POST 'http://127.0.0.1:4789/api/leases/revoke-all'
```

### 6. Update Semantics & Safety Gates

`PUT /api/secrets/{id}` patches only provided fields:
- `content: ""` clears stored `content`; omitting `content` preserves it.
- `fields` merges per key; setting a key to `""` deletes that key.
- `files` replaces the entire attachment list when provided.
- `expires_at: ""` clears the expiration date.
- Promoting a non-`auto` record to `ai_policy: "auto"` requires `user_confirmed: true` (otherwise `403 Forbidden`).

### 7. Expiration Monitoring & Audit Logs

```bash
# Items expired or expiring within 30 days (includes deny metadata, zero plaintext)
curl -fsS --noproxy '*' 'http://127.0.0.1:4789/api/secrets/expiring?days=30'

# Latest 50 audit entries (zero plaintext)
curl -fsS --noproxy '*' 'http://127.0.0.1:4789/api/audits?limit=50'
```

---

## Vaultwarden Bidirectional Sync

- **Status check**: `GET /api/vw/status` (or MCP `vault_vw_status`)
- **Full sync**: `POST /api/vw/sync` (or MCP `vault_vw_sync`)
  - Pulls Login (`type=1`) and Secure Note (`type=2`) ciphers from Vaultwarden.
  - Preserves your local AI-curated `description`, `tags`, `env`, `ai_policy`, and attached `files` on subsequent pulls.
  - Pushes any local record marked `storage_backend="vaultwarden"` without a `vw_cipher_id`.
- **Push one item**: `POST /api/vw/push/{id}` (pushes as Bitwarden Secure Note `type=2` so arbitrary freeform content and fields round-trip cleanly).

---

## Backup & Restore

### Creating a Consistent Backup

Use SQLite's online backup (or stop containers briefly) so WAL pages are flushed cleanly:

```bash
mkdir -p ./backups
STAMP=$(date -u +%Y%m%dT%H%M%SZ)

# Stop gateway briefly for an atomic copy (downtime ~2s)
docker compose stop vault-gateway vaultwarden
tar -czf "./backups/secret-vault-${STAMP}.tar.gz" ./data/
docker compose start vaultwarden vault-gateway
chmod 600 "./backups/secret-vault-${STAMP}.tar.gz"
```

Store `./data/.master.key` separately in an offline password manager or encrypted cold storage.

### Restoring

```bash
docker compose down
rm -rf ./data
tar -xzf "./backups/secret-vault-<TIMESTAMP>.tar.gz"
docker compose up -d
curl -fsS --noproxy '*' http://127.0.0.1:4789/health
```

---

## Upgrading & Rollback

```bash
# 1. Back up ./data first (see above)
# 2. Pull latest repository changes and rebuild
git pull --ff-only
docker compose up -d --build

# 3. Verify health and secret count
curl -fsS --noproxy '*' http://127.0.0.1:4789/health
```

If an upgrade misbehaves, check out the previous commit/tag and run `docker compose up -d --build` (restoring `./data/` from backup if needed).

---

## Troubleshooting

| Symptom | Likely Cause | Fix |
| :--- | :--- | :--- |
| `403 forbidden: non-local Host header rejected` | Request used an IP/hostname other than `127.0.0.1`, `localhost`, `[::1]`, `::1`, or `vault-gateway` | Call via `http://127.0.0.1:4789` directly. |
| `401 unauthorized: invalid Bearer token` | `GATEWAY_API_TOKEN` is set in `.env` | Send `Authorization: Bearer <token>`. |
| `curl` hangs or returns proxy error on `127.0.0.1` | Shell exports `HTTP_PROXY` / `HTTPS_PROXY` | Add `--noproxy '*'` or configure `NO_PROXY=127.0.0.1,localhost`. |
| Container shows `health: starting` for ~60s | Normal wait before Docker's first `HEALTHCHECK` tick (especially `vaultwarden`) | Query `http://127.0.0.1:4789/health` or `https://127.0.0.1:8222/alive` (`curl -fkS`) directly. |
| `aes-gcm authentication failed` | `.master.key` or `MASTER_KEY_HEX` does not match the key used to encrypt `vault.sqlite` | Restore the original `.master.key` or `MASTER_KEY_HEX` that belongs to that database backup. |
| Vaultwarden sync returns HTTP 401/400 | Incorrect `VW_EMAIL` / `VW_PASSWORD` or account not yet created | Register at `https://127.0.0.1:8222`, verify credentials in `.env`, then run `docker compose up -d`. |
| `400 validation error` on save | Empty `title`, missing `content`/`fields`/`files`, invalid base64, or file > 10 MB | Provide non-empty `title` and at least one payload field; keep decoded attachments ≤ 10 MB. |
| `403` on delete or promoting to `auto` | Missing `user_confirmed=true` | Confirm with the user first and pass `user_confirmed=true`. |
