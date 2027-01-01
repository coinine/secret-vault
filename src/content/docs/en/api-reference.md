---
title: REST API & MCP Tools Reference
description: Complete reference for all 10 Streamable HTTP MCP tools, REST endpoints, and OpenAPI 3.1 specifications.
lang: en
slugId: api-reference
order: 5
section: Reference
---

The gateway serves both **Streamable HTTP MCP** (`POST /mcp`) and an equivalent **REST JSON API** (`/api/*`), plus embeds its full OpenAPI 3.1 specification:

- Download English spec: [openapi.yaml](/secret-vault/openapi.yaml)
- Download Chinese spec: [openapi.zh-CN.yaml](/secret-vault/openapi.zh-CN.yaml)
- Live runtime endpoint: `GET http://127.0.0.1:4789/openapi.yaml`

## Endpoint & Tool Matrix

| Capability | REST Endpoint | MCP Tool | Returns Plaintext |
| :--- | :--- | :--- | :--- |
| Health check | `GET /health` | — | No |
| OpenAPI 3.1 spec | `GET /openapi.yaml` | — | No |
| Save (freeform) | `POST /api/secrets` | `vault_save` | Input only |
| List all items | `GET /api/secrets` | `vault_list` | No |
| Fuzzy search | `GET /api/secrets/search?q=...` | `vault_search` | No |
| Describe single item | `GET /api/secrets/{id}` | — | No |
| Controlled read | `POST /api/secrets/{id}/get` | `vault_get` | Only when granted |
| Update item or policy | `PUT /api/secrets/{id}` | `vault_update` | No |
| Delete (confirmed) | `DELETE /api/secrets/{id}?user_confirmed=true` | `vault_delete` | No |
| Expiration alerts | `GET /api/secrets/expiring?days=30` | `vault_list_expiring` | No |
| Approval workflow | `GET /api/approvals`, `POST /api/approvals/{id}/resolve`, `GET /api/approvals/{id}/collect` | — | On collect |
| Revoke all leases | `POST /api/leases/revoke-all` | — | No |
| Audit logs | `GET /api/audits?limit=50` | `vault_audit` | No |
| Vaultwarden sync | `GET /api/vw/status`, `POST /api/vw/sync`, `POST /api/vw/push/{id}` | `vault_vw_status`, `vault_vw_sync` | No |

## Common REST Examples

### Save a Freeform Secret with File Attachment

```bash
curl -fsS --noproxy '*' -X POST http://127.0.0.1:4789/api/secrets \
  -H 'Content-Type: application/json' \
  -d '{
    "title": "Cloudflare Primary DNS Key",
    "description": "Manages example.com DNS records and cache purge (Zone:Read + DNS:Edit)",
    "content": "Token: <YOUR_TOKEN>\nZone: example.com",
    "files": [
      {
        "filename": "origin-ca.pem",
        "encoding": "utf8",
        "content": "-----BEGIN CERTIFICATE-----\n...\n-----END CERTIFICATE-----"
      }
    ],
    "tags": ["cloudflare", "dns"],
    "env": "prod",
    "expires_at": "2027-12-31",
    "ai_policy": "ask"
  }'
```

### Zero-Plaintext Search

```bash
curl -fsS --noproxy '*' --get \
  --data-urlencode 'q=cloudflare dns' \
  http://127.0.0.1:4789/api/secrets/search
```

### Controlled Read (`vault_get` / `POST /api/secrets/{id}/get`)

```bash
curl -fsS --noproxy '*' -X POST http://127.0.0.1:4789/api/secrets/<id>/get \
  -H 'Content-Type: application/json' \
  -d '{
    "reason": "Update example.com A record",
    "user_confirmed": true,
    "client_name": "ai-agent"
  }'
```

`POST /api/secrets/{id}/get` returns HTTP `200 OK` and branches via `status`:
- `granted` — decrypted `content`, `fields`, and `files`
- `needs_user_confirmation` — `ask` record awaiting confirmation, with safe metadata card
- `pending_approval` — approval ticket `approval_id` created in `APPROVAL_MODE=approve`
- `denied` — permanently blocked (`ai_policy=deny`)
- `not_found` — unknown secret ID
