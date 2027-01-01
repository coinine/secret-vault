---
title: Operations, Approvals & Troubleshooting
description: Approval tickets and JIT temporary leases, consistent backups, upgrades, and common troubleshooting steps.
lang: en
slugId: operations
order: 7
section: Advanced
---

## 1. Approval Tickets & JIT Leases (`APPROVAL_MODE=approve`)

When `APPROVAL_MODE=approve` is set in `.env`, `ask` secrets create a 5-minute approval ticket (`apr_xxx`) even after `user_confirmed=true`:

```bash
# List pending approval tickets
curl -fsS --noproxy '*' 'http://127.0.0.1:4789/api/approvals'

# Approve and grant a 10-minute (600s) JIT temporary lease
curl -fsS --noproxy '*' -X POST 'http://127.0.0.1:4789/api/approvals/<apr_id>/resolve' \
  -H 'Content-Type: application/json' \
  -d '{"decision":"approved","lease_seconds":600}'

# Collect the released secret
curl -fsS --noproxy '*' 'http://127.0.0.1:4789/api/approvals/<apr_id>/collect'

# Emergency Kill Switch: revoke all active leases immediately
curl -fsS --noproxy '*' -X POST 'http://127.0.0.1:4789/api/leases/revoke-all'
```

## 2. Consistent Backup & Restore

Stop containers briefly to flush SQLite WAL before archiving:

```bash
mkdir -p ./backups
STAMP=$(date -u +%Y%m%dT%H%M%SZ)

docker compose stop vault-gateway vaultwarden
tar -czf "./backups/secret-vault-${STAMP}.tar.gz" ./data/
docker compose start vaultwarden vault-gateway
chmod 600 "./backups/secret-vault-${STAMP}.tar.gz"
```

> Back up `./data/.master.key` separately in an offline password manager or encrypted cold storage.

Restore:

```bash
docker compose down
rm -rf ./data
tar -xzf "./backups/secret-vault-<TIMESTAMP>.tar.gz"
docker compose up -d
curl -fsS --noproxy '*' http://127.0.0.1:4789/health
```

## 3. Upgrades

```bash
docker compose pull vault-gateway
docker compose up -d
curl -fsS --noproxy '*' http://127.0.0.1:4789/health
```

## 4. Troubleshooting

| Symptom | Cause | Fix |
| :--- | :--- | :--- |
| `403 forbidden: non-local Host header rejected` | `Host` header not in loopback allowlist | Call via `http://127.0.0.1:4789` or `http://localhost:4789` |
| `401 unauthorized: invalid Bearer token` | `GATEWAY_API_TOKEN` enabled in `.env` | Pass `Authorization: Bearer <token>` |
| Calls to `127.0.0.1` hang or fail via proxy | `HTTP_PROXY` / `HTTPS_PROXY` set in shell | Add `--noproxy '*'` or set `NO_PROXY=127.0.0.1,localhost` |
| `health: starting` lasts ~60s after boot | Waiting for first scheduled `HEALTHCHECK` | Verify directly via `/health` and Vaultwarden `/alive` |
| `aes-gcm authentication failed` | Mismatched `.master.key` / `MASTER_KEY_HEX` | Restore the original master key that encrypted the database |
| `403` on delete or `auto` promotion | Missing `user_confirmed=true` | Obtain explicit user confirmation and pass `user_confirmed=true` |
