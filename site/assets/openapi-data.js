// Auto-generated from openapi.yaml and openapi.zh-CN.yaml via scripts/build_site_data.py
window.OPENAPI_DATA = {
  "en": {
    "title": "Secret Vault Gateway API",
    "version": "0.1.0",
    "server": "http://127.0.0.1:4789",
    "tags": [
      "System & Docs",
      "Secrets",
      "Approvals & Leases",
      "Audits",
      "Vaultwarden Sync",
      "MCP"
    ],
    "operations": [
      {
        "id": "getHealth",
        "method": "GET",
        "path": "/health",
        "tag": "System & Docs",
        "summary": "Health check",
        "description": "Returns gateway status, secret count, approval mode, master key backend, and Vaultwarden configuration flag.\n**Exempt from the `Host` allowlist and `GATEWAY_API_TOKEN` checks** so container health probes work cleanly.",
        "authOptional": true,
        "parameters": [

        ],
        "requestExample": null,
        "responses": [
          {
            "code": "200",
            "description": "Gateway is healthy"
          },
          {
            "code": "500",
            "description": "Internal crypto, SQLite, or IO error"
          }
        ]
      },
      {
        "id": "getOpenApiSpec",
        "method": "GET",
        "path": "/openapi.yaml",
        "tag": "System & Docs",
        "summary": "Fetch embedded OpenAPI 3.1 specification",
        "description": "Returns the embedded `openapi.yaml` document for Postman, Apifox, Insomnia, or Swagger Editor. Protected by `security_guard` (local `Host` allowlist and optional Bearer token).",
        "authOptional": false,
        "parameters": [

        ],
        "requestExample": null,
        "responses": [
          {
            "code": "200",
            "description": "OpenAPI YAML document"
          },
          {
            "code": "401",
            "description": "Missing or invalid Bearer token when `GATEWAY_API_TOKEN` is enabled"
          },
          {
            "code": "403",
            "description": "Rejected non-local `Host` header or missing `user_confirmed=true`"
          }
        ]
      },
      {
        "id": "listSecrets",
        "method": "GET",
        "path": "/api/secrets",
        "tag": "Secrets",
        "summary": "List all secrets (zero plaintext)",
        "description": "Lists secret metadata (**never includes plaintext `content`, `fields` values, or file bytes**), ordered by `updated_at` descending.\nSupports filtering by `q`, `env`, `tag`, and `ai_policy`; hides `ai_policy=deny` items by default.\nPass `X-Client-Name` to identify the caller in audit logs (defaults to `http-client`).",
        "authOptional": false,
        "parameters": [
          {
            "name": "X-Client-Name",
            "in": "header",
            "required": false,
            "description": "Caller identifier recorded in audit logs (defaults to `http-client`)",
            "type": "string",
            "default": "http-client",
            "enum": null
          },
          {
            "name": "q",
            "in": "query",
            "required": false,
            "description": "CJK or English natural-language fuzzy search query",
            "type": "string",
            "default": null,
            "enum": null
          },
          {
            "name": "env",
            "in": "query",
            "required": false,
            "description": "Exact case-insensitive environment filter (`local`/`dev`/`test`/`staging`/`prod`/`shared`)",
            "type": "string",
            "default": null,
            "enum": null
          },
          {
            "name": "tag",
            "in": "query",
            "required": false,
            "description": "Exact case-insensitive tag filter",
            "type": "string",
            "default": null,
            "enum": null
          },
          {
            "name": "ai_policy",
            "in": "query",
            "required": false,
            "description": "Filter by AI access policy",
            "type": "string",
            "default": "ask",
            "enum": [
              "ask",
              "auto",
              "deny"
            ]
          },
          {
            "name": "include_denied",
            "in": "query",
            "required": false,
            "description": "Include non-sensitive metadata for `ai_policy=deny` items (never plaintext)",
            "type": "boolean",
            "default": false,
            "enum": null
          },
          {
            "name": "limit",
            "in": "query",
            "required": false,
            "description": "Maximum results returned (clamped server-side to 1..=200)",
            "type": "integer",
            "default": 50,
            "enum": null
          }
        ],
        "requestExample": null,
        "responses": [
          {
            "code": "200",
            "description": "Secret metadata list"
          },
          {
            "code": "401",
            "description": "Missing or invalid Bearer token when `GATEWAY_API_TOKEN` is enabled"
          },
          {
            "code": "403",
            "description": "Rejected non-local `Host` header or missing `user_confirmed=true`"
          }
        ]
      },
      {
        "id": "saveSecret",
        "method": "POST",
        "path": "/api/secrets",
        "tag": "Secrets",
        "summary": "Save an encrypted secret",
        "description": "Encrypts and stores a freeform secret in SQLite (per-record random 256-bit DEK + AES-256-GCM envelope encryption, AAD-bound to the record ID).\n- **Required fields**: Non-empty `title`, plus at least one of non-blank `content`, `fields` (at least one non-blank value), or `files` (at least one file).\n- **Security note**: Never put raw passwords or tokens inside `title`, `description`, or `tags` (indexed in plaintext by FTS5).\n- **Attachment limit**: Each file must be ≤ 10 MB decoded; `filename` is sanitized to its basename.\n- **Vaultwarden push**: Pushes immediately only when `VW_EMAIL`/`VW_PASSWORD` are configured and `sync_to_vaultwarden=true`.",
        "authOptional": false,
        "parameters": [

        ],
        "requestExample": {
          "title": "Example DNS API Token",
          "description": "Manages DNS records and cache purging for example.com (Zone:Read, DNS:Edit only)",
          "content": "Token: <YOUR_TOKEN>\nZone: example.com",
          "tags": [
            "dns",
            "api"
          ],
          "env": "prod",
          "expires_at": "2027-01-01",
          "ai_policy": "ask",
          "sync_to_vaultwarden": false
        },
        "responses": [
          {
            "code": "201",
            "description": "Secret saved (metadata only; plaintext is never echoed back)"
          },
          {
            "code": "400",
            "description": "Validation error"
          },
          {
            "code": "401",
            "description": "Missing or invalid Bearer token when `GATEWAY_API_TOKEN` is enabled"
          },
          {
            "code": "403",
            "description": "Rejected non-local `Host` header or missing `user_confirmed=true`"
          },
          {
            "code": "502",
            "description": "Upstream Vaultwarden call failed"
          }
        ]
      },
      {
        "id": "searchSecrets",
        "method": "GET",
        "path": "/api/secrets/search",
        "tag": "Secrets",
        "summary": "Fuzzy CJK + English natural-language search (zero plaintext)",
        "description": "Combines SQLite FTS5 `trigram` matching with weighted metadata scoring to return ranked candidates (**zero plaintext**) and a `workflow_hint`.\nWhen `q` is non-empty, results are sorted by `score` descending (tie-broken by `updated_at` descending); omitting `q` behaves like `GET /api/secrets`.",
        "authOptional": false,
        "parameters": [
          {
            "name": "X-Client-Name",
            "in": "header",
            "required": false,
            "description": "Caller identifier recorded in audit logs (defaults to `http-client`)",
            "type": "string",
            "default": "http-client",
            "enum": null
          },
          {
            "name": "q",
            "in": "query",
            "required": false,
            "description": "CJK or English natural-language fuzzy search query",
            "type": "string",
            "default": null,
            "enum": null
          },
          {
            "name": "env",
            "in": "query",
            "required": false,
            "description": "Exact case-insensitive environment filter (`local`/`dev`/`test`/`staging`/`prod`/`shared`)",
            "type": "string",
            "default": null,
            "enum": null
          },
          {
            "name": "tag",
            "in": "query",
            "required": false,
            "description": "Exact case-insensitive tag filter",
            "type": "string",
            "default": null,
            "enum": null
          },
          {
            "name": "ai_policy",
            "in": "query",
            "required": false,
            "description": "Filter by AI access policy",
            "type": "string",
            "default": "ask",
            "enum": [
              "ask",
              "auto",
              "deny"
            ]
          },
          {
            "name": "include_denied",
            "in": "query",
            "required": false,
            "description": "Include non-sensitive metadata for `ai_policy=deny` items (never plaintext)",
            "type": "boolean",
            "default": false,
            "enum": null
          },
          {
            "name": "limit",
            "in": "query",
            "required": false,
            "description": "Maximum results returned (clamped server-side to 1..=200)",
            "type": "integer",
            "default": 50,
            "enum": null
          }
        ],
        "requestExample": null,
        "responses": [
          {
            "code": "200",
            "description": "Ranked search candidates (zero plaintext)"
          },
          {
            "code": "401",
            "description": "Missing or invalid Bearer token when `GATEWAY_API_TOKEN` is enabled"
          },
          {
            "code": "403",
            "description": "Rejected non-local `Host` header or missing `user_confirmed=true`"
          }
        ]
      },
      {
        "id": "listExpiringSecrets",
        "method": "GET",
        "path": "/api/secrets/expiring",
        "tag": "Secrets",
        "summary": "List expired or soon-expiring secrets (zero plaintext)",
        "description": "Returns metadata for records with `expiration_status` of `expired` or `expiring_soon`, sorted by `expires_at` ascending.\nNote: This endpoint **includes `ai_policy=deny` items** (non-sensitive metadata only).",
        "authOptional": false,
        "parameters": [
          {
            "name": "days",
            "in": "query",
            "required": false,
            "description": "Lookahead window in days (clamped server-side to 1..=365)",
            "type": "integer",
            "default": 30,
            "enum": null
          }
        ],
        "requestExample": null,
        "responses": [
          {
            "code": "200",
            "description": "Expired and expiring secret list"
          },
          {
            "code": "401",
            "description": "Missing or invalid Bearer token when `GATEWAY_API_TOKEN` is enabled"
          },
          {
            "code": "403",
            "description": "Rejected non-local `Host` header or missing `user_confirmed=true`"
          }
        ]
      },
      {
        "id": "describeSecret",
        "method": "GET",
        "path": "/api/secrets/{id}",
        "tag": "Secrets",
        "summary": "Describe a single secret (zero plaintext)",
        "description": "Returns metadata, expiration status, and days until expiry for the specified ID (**no plaintext**).",
        "authOptional": false,
        "parameters": [
          {
            "name": "id",
            "in": "path",
            "required": true,
            "description": "Secret ID (e.g. `sec_0123456789abcdef`)",
            "type": "string",
            "default": null,
            "enum": null
          }
        ],
        "requestExample": null,
        "responses": [
          {
            "code": "200",
            "description": "Secret metadata and expiration status"
          },
          {
            "code": "401",
            "description": "Missing or invalid Bearer token when `GATEWAY_API_TOKEN` is enabled"
          },
          {
            "code": "403",
            "description": "Rejected non-local `Host` header or missing `user_confirmed=true`"
          },
          {
            "code": "404",
            "description": "Resource not found"
          }
        ]
      },
      {
        "id": "updateSecret",
        "method": "PUT",
        "path": "/api/secrets/{id}",
        "tag": "Secrets",
        "summary": "Update secret metadata or payload",
        "description": "Updates only supplied fields; omitted fields remain unchanged. Special merge rules:\n- `content`: Passing `\"\"` (or whitespace) **clears** `content`; omitting preserves it.\n- `fields`: **Merges per key**; setting a key to `\"\"` (or whitespace) **removes** that key.\n- `files`: Providing an array **replaces** the entire attachment list.\n- `expires_at`: Passing `\"\"` **clears** the expiration date.\n- **Safety gate**: Promoting a non-`auto` record to `ai_policy: \"auto\"` requires `user_confirmed: true` (otherwise `403 Forbidden` with a denial audit entry).",
        "authOptional": false,
        "parameters": [
          {
            "name": "id",
            "in": "path",
            "required": true,
            "description": "Secret ID (e.g. `sec_0123456789abcdef`)",
            "type": "string",
            "default": null,
            "enum": null
          }
        ],
        "requestExample": {
          "description": "Updated usage description",
          "expires_at": "2028-01-01"
        },
        "responses": [
          {
            "code": "200",
            "description": "Secret updated"
          },
          {
            "code": "400",
            "description": "Validation error"
          },
          {
            "code": "401",
            "description": "Missing or invalid Bearer token when `GATEWAY_API_TOKEN` is enabled"
          },
          {
            "code": "403",
            "description": "Rejected non-local `Host` header or missing `user_confirmed=true`"
          },
          {
            "code": "404",
            "description": "Resource not found"
          },
          {
            "code": "502",
            "description": "Upstream Vaultwarden call failed"
          }
        ]
      },
      {
        "id": "deleteSecret",
        "method": "DELETE",
        "path": "/api/secrets/{id}",
        "tag": "Secrets",
        "summary": "Delete a secret",
        "description": "Permanently removes the secret, its FTS5 index row, and any active temporary leases.\n**Requires query parameter `user_confirmed=true`**; otherwise returns `403 Forbidden` and logs a denial audit entry.",
        "authOptional": false,
        "parameters": [
          {
            "name": "id",
            "in": "path",
            "required": true,
            "description": "Secret ID (e.g. `sec_0123456789abcdef`)",
            "type": "string",
            "default": null,
            "enum": null
          },
          {
            "name": "X-Client-Name",
            "in": "header",
            "required": false,
            "description": "Caller identifier recorded in audit logs (defaults to `http-client`)",
            "type": "string",
            "default": "http-client",
            "enum": null
          },
          {
            "name": "user_confirmed",
            "in": "query",
            "required": true,
            "description": "Must be `true` to authorize deletion",
            "type": "boolean",
            "default": false,
            "enum": null
          },
          {
            "name": "client_name",
            "in": "query",
            "required": false,
            "description": "Caller identifier (takes precedence over `X-Client-Name`)",
            "type": "string",
            "default": null,
            "enum": null
          }
        ],
        "requestExample": null,
        "responses": [
          {
            "code": "200",
            "description": "Secret deleted"
          },
          {
            "code": "401",
            "description": "Missing or invalid Bearer token when `GATEWAY_API_TOKEN` is enabled"
          },
          {
            "code": "403",
            "description": "Rejected non-local `Host` header or missing `user_confirmed=true`"
          },
          {
            "code": "404",
            "description": "Resource not found"
          }
        ]
      },
      {
        "id": "getSecret",
        "method": "POST",
        "path": "/api/secrets/{id}/get",
        "tag": "Secrets",
        "summary": "Controlled secret retrieval",
        "description": "Evaluates the record's `ai_policy` and the gateway's `APPROVAL_MODE`, returning a `GetSecretOutcome` discriminated by `status`:\n- `granted`: Released plaintext `content`, `fields`, and `files` (`decision` is `auto`, `chat_confirmed`, or `lease`).\n- `needs_user_confirmation`: `ai_policy=ask` without `user_confirmed=true`; includes candidate metadata to show the user.\n- `pending_approval`: Created an approval ticket under `APPROVAL_MODE=approve`; call `GET /api/approvals/{id}/collect` after approval.\n- `denied`: `ai_policy=deny` blocks AI access.\n- `not_found`: No record matches the ID.\n\nAll five outcomes return **HTTP `200 OK`** — callers must inspect the `status` field.",
        "authOptional": false,
        "parameters": [
          {
            "name": "id",
            "in": "path",
            "required": true,
            "description": "Secret ID (e.g. `sec_0123456789abcdef`)",
            "type": "string",
            "default": null,
            "enum": null
          }
        ],
        "requestExample": {
          "reason": "Update DNS A record",
          "user_confirmed": true,
          "client_name": "ai-agent"
        },
        "responses": [
          {
            "code": "200",
            "description": "Policy decision outcome (branch on `status`)"
          },
          {
            "code": "400",
            "description": "Validation error"
          },
          {
            "code": "401",
            "description": "Missing or invalid Bearer token when `GATEWAY_API_TOKEN` is enabled"
          },
          {
            "code": "403",
            "description": "Rejected non-local `Host` header or missing `user_confirmed=true`"
          }
        ]
      },
      {
        "id": "listApprovals",
        "method": "GET",
        "path": "/api/approvals",
        "tag": "Approvals & Leases",
        "summary": "List approval tickets",
        "description": "Only populated when `APPROVAL_MODE=approve`. Automatically expires overdue `pending` tickets before listing.",
        "authOptional": false,
        "parameters": [
          {
            "name": "limit",
            "in": "query",
            "required": false,
            "description": "Max rows to return (clamped server-side to 1..=200)",
            "type": "integer",
            "default": 50,
            "enum": null
          }
        ],
        "requestExample": null,
        "responses": [
          {
            "code": "200",
            "description": "Approval tickets ordered by `created_at` descending"
          },
          {
            "code": "401",
            "description": "Missing or invalid Bearer token when `GATEWAY_API_TOKEN` is enabled"
          },
          {
            "code": "403",
            "description": "Rejected non-local `Host` header or missing `user_confirmed=true`"
          }
        ]
      },
      {
        "id": "resolveApproval",
        "method": "POST",
        "path": "/api/approvals/{id}/resolve",
        "tag": "Approvals & Leases",
        "summary": "Approve or deny a pending ticket",
        "description": "Resolves a `pending` ticket. When `decision=approved` and `lease_seconds > 0`, issues a JIT temporary lease for that caller so subsequent reads during the window succeed automatically.\nCalling on an already-resolved ticket idempotently returns its current state.",
        "authOptional": false,
        "parameters": [
          {
            "name": "id",
            "in": "path",
            "required": true,
            "description": "Approval ticket ID (e.g. `apr_0123456789abcdef`)",
            "type": "string",
            "default": null,
            "enum": null
          }
        ],
        "requestExample": {
          "decision": "approved",
          "lease_seconds": 600
        },
        "responses": [
          {
            "code": "200",
            "description": "Resolved approval ticket"
          },
          {
            "code": "400",
            "description": "Validation error"
          },
          {
            "code": "401",
            "description": "Missing or invalid Bearer token when `GATEWAY_API_TOKEN` is enabled"
          },
          {
            "code": "403",
            "description": "Rejected non-local `Host` header or missing `user_confirmed=true`"
          },
          {
            "code": "404",
            "description": "Resource not found"
          }
        ]
      },
      {
        "id": "collectApproval",
        "method": "GET",
        "path": "/api/approvals/{id}/collect",
        "tag": "Approvals & Leases",
        "summary": "Collect secret for an approved ticket",
        "description": "Returns `GetSecretOutcome` (HTTP `200`) based on ticket state:\n- `approved` → `status: \"granted\"` (includes plaintext, `decision: \"approved\"`)\n- `pending` → `status: \"pending_approval\"`\n- `denied` / `expired` → `status: \"denied\"`\n- missing → `status: \"not_found\"`",
        "authOptional": false,
        "parameters": [
          {
            "name": "id",
            "in": "path",
            "required": true,
            "description": "Approval ticket ID",
            "type": "string",
            "default": null,
            "enum": null
          }
        ],
        "requestExample": null,
        "responses": [
          {
            "code": "200",
            "description": "Collection outcome (branch on `status`)"
          },
          {
            "code": "401",
            "description": "Missing or invalid Bearer token when `GATEWAY_API_TOKEN` is enabled"
          },
          {
            "code": "403",
            "description": "Rejected non-local `Host` header or missing `user_confirmed=true`"
          }
        ]
      },
      {
        "id": "revokeAllLeases",
        "method": "POST",
        "path": "/api/leases/revoke-all",
        "tag": "Approvals & Leases",
        "summary": "Revoke all active JIT leases",
        "description": "Immediately deletes all active temporary leases so subsequent `ask` reads require fresh confirmation/approval.",
        "authOptional": false,
        "parameters": [

        ],
        "requestExample": null,
        "responses": [
          {
            "code": "200",
            "description": "Leases revoked"
          },
          {
            "code": "401",
            "description": "Missing or invalid Bearer token when `GATEWAY_API_TOKEN` is enabled"
          },
          {
            "code": "403",
            "description": "Rejected non-local `Host` header or missing `user_confirmed=true`"
          }
        ]
      },
      {
        "id": "listAudits",
        "method": "GET",
        "path": "/api/audits",
        "tag": "Audits",
        "summary": "List audit logs (zero plaintext)",
        "description": "Returns save, list, search, read, update, delete, sync, and approval events ordered by `timestamp` descending (**never contains plaintext**).",
        "authOptional": false,
        "parameters": [
          {
            "name": "limit",
            "in": "query",
            "required": false,
            "description": "Max rows to return (clamped server-side to 1..=500)",
            "type": "integer",
            "default": 50,
            "enum": null
          }
        ],
        "requestExample": null,
        "responses": [
          {
            "code": "200",
            "description": "Audit log entries"
          },
          {
            "code": "401",
            "description": "Missing or invalid Bearer token when `GATEWAY_API_TOKEN` is enabled"
          },
          {
            "code": "403",
            "description": "Rejected non-local `Host` header or missing `user_confirmed=true`"
          }
        ]
      },
      {
        "id": "getVaultwardenStatus",
        "method": "GET",
        "path": "/api/vw/status",
        "tag": "Vaultwarden Sync",
        "summary": "Check local Vaultwarden connectivity & auth",
        "description": "Probes `VW_URL/alive` and verifies whether `VW_EMAIL` / `VW_PASSWORD` are configured and able to authenticate.",
        "authOptional": false,
        "parameters": [

        ],
        "requestExample": null,
        "responses": [
          {
            "code": "200",
            "description": "Vaultwarden status report"
          },
          {
            "code": "401",
            "description": "Missing or invalid Bearer token when `GATEWAY_API_TOKEN` is enabled"
          },
          {
            "code": "403",
            "description": "Rejected non-local `Host` header or missing `user_confirmed=true`"
          }
        ]
      },
      {
        "id": "syncVaultwarden",
        "method": "POST",
        "path": "/api/vw/sync",
        "tag": "Vaultwarden Sync",
        "summary": "Bidirectional E2E encrypted sync with Vaultwarden",
        "description": "Performs pure-Rust Bitwarden E2E crypto sync (PBKDF2-SHA256 / Argon2id, HKDF-Expand, AES-256-CBC + HMAC-SHA256).\nPulls preserve existing local AI descriptions, tags, env, `ai_policy`, and file attachments; newly pulled items receive `VW_DEFAULT_POLICY` (default `ask`).",
        "authOptional": false,
        "parameters": [

        ],
        "requestExample": null,
        "responses": [
          {
            "code": "200",
            "description": "Sync summary report"
          },
          {
            "code": "401",
            "description": "Missing or invalid Bearer token when `GATEWAY_API_TOKEN` is enabled"
          },
          {
            "code": "403",
            "description": "Rejected non-local `Host` header or missing `user_confirmed=true`"
          },
          {
            "code": "502",
            "description": "Upstream Vaultwarden call failed"
          }
        ]
      },
      {
        "id": "pushSecretToVaultwarden",
        "method": "POST",
        "path": "/api/vw/push/{id}",
        "tag": "Vaultwarden Sync",
        "summary": "Push a single local secret to Vaultwarden",
        "description": "Encrypts and creates/updates the specified local record inside Vaultwarden as a Secure Note (`type=2`).",
        "authOptional": false,
        "parameters": [
          {
            "name": "id",
            "in": "path",
            "required": true,
            "description": "Secret ID (e.g. `sec_0123456789abcdef`)",
            "type": "string",
            "default": null,
            "enum": null
          }
        ],
        "requestExample": null,
        "responses": [
          {
            "code": "200",
            "description": "Secret pushed to Vaultwarden"
          },
          {
            "code": "401",
            "description": "Missing or invalid Bearer token when `GATEWAY_API_TOKEN` is enabled"
          },
          {
            "code": "403",
            "description": "Rejected non-local `Host` header or missing `user_confirmed=true`"
          },
          {
            "code": "404",
            "description": "Resource not found"
          },
          {
            "code": "502",
            "description": "Upstream Vaultwarden call failed"
          }
        ]
      },
      {
        "id": "handleMcp",
        "method": "POST",
        "path": "/mcp",
        "tag": "MCP",
        "summary": "Streamable HTTP MCP endpoint (JSON-RPC 2.0)",
        "description": "Model Context Protocol endpoint for AI agents (protocol version `2025-03-26`).\n\nSupported JSON-RPC methods:\n- `initialize`: Returns `capabilities`, `serverInfo`, and agent `instructions`\n- `ping`: Liveness check returning `{}`\n- `tools/list`: Lists all 10 tool definitions and JSON Schemas\n- `tools/call`: Invokes a tool (`params: { name, arguments }`)\n- `notifications/*`: One-way notification without `id`; returns `202 Accepted` with empty body\n\nBuilt-in 10 tools:\n| Tool | Purpose | Required args |\n| --- | --- | --- |\n| `vault_save` | Save freeform encrypted secret | `title`, `description` |\n| `vault_list` | List all metadata (zero plaintext) | None |\n| `vault_search` | CJK + EN natural-language search (`query`) | None |\n| `vault_get` | Gated plaintext retrieval | `secret_id`, `reason` |\n| `vault_update` | Update metadata, payload, or policy | `secret_id` |\n| `vault_delete` | Delete record (requires confirmation) | `secret_id`, `user_confirmed` |\n| `vault_list_expiring` | Expired / soon-expiring alert | None (`days=30`) |\n| `vault_audit` | Zero-plaintext audit log | None (`limit=30`) |\n| `vault_vw_status` | Vaultwarden status check | None |\n| `vault_vw_sync` | Bidirectional Vaultwarden sync | None |",
        "authOptional": false,
        "parameters": [

        ],
        "requestExample": {
          "jsonrpc": "2.0",
          "id": 1,
          "method": "initialize",
          "params": {
          }
        },
        "responses": [
          {
            "code": "200",
            "description": "JSON-RPC 2.0 response"
          },
          {
            "code": "202",
            "description": "Notification accepted (`notifications/*` without `id`), empty body"
          },
          {
            "code": "401",
            "description": "Missing or invalid Bearer token when `GATEWAY_API_TOKEN` is enabled"
          },
          {
            "code": "403",
            "description": "Rejected non-local `Host` header or missing `user_confirmed=true`"
          }
        ]
      }
    ]
  },
  "zh": {
    "title": "Secret Vault Gateway API",
    "version": "0.1.0",
    "server": "http://127.0.0.1:4789",
    "tags": [
      "系统与文档",
      "凭据存取",
      "审批与租约",
      "审计日志",
      "Vaultwarden 同步",
      "MCP"
    ],
    "operations": [
      {
        "id": "getHealth",
        "method": "GET",
        "path": "/health",
        "tag": "系统与文档",
        "summary": "健康检查",
        "description": "返回网关运行状态、当前密钥总数、审批模式、主密钥后端与 Vaultwarden 配置状态。\n**该接口不受 `Host` 白名单与 `GATEWAY_API_TOKEN` 校验限制**，适合做容器健康检查与探活。",
        "authOptional": true,
        "parameters": [

        ],
        "requestExample": null,
        "responses": [
          {
            "code": "200",
            "description": "服务正常"
          },
          {
            "code": "500",
            "description": "内部加解密、SQLite 或 IO 错误"
          }
        ]
      },
      {
        "id": "getOpenApiSpec",
        "method": "GET",
        "path": "/openapi.yaml",
        "tag": "系统与文档",
        "summary": "获取本 OpenAPI 3.1 文档",
        "description": "直接返回网关内置的 `openapi.yaml` 原文，可导入 Postman / Apifox / Insomnia / Swagger Editor。受 `security_guard` 保护（需合法本机 `Host`；若配置了 `GATEWAY_API_TOKEN` 需带 Bearer Token）。",
        "authOptional": false,
        "parameters": [

        ],
        "requestExample": null,
        "responses": [
          {
            "code": "200",
            "description": "OpenAPI YAML 文本"
          },
          {
            "code": "401",
            "description": "配置了 `GATEWAY_API_TOKEN` 但缺失或提供了错误的 Bearer Token"
          },
          {
            "code": "403",
            "description": "违反安全守卫（非本机 `Host` 头）或缺失 `user_confirmed=true`"
          }
        ]
      },
      {
        "id": "listSecrets",
        "method": "GET",
        "path": "/api/secrets",
        "tag": "凭据存取",
        "summary": "列出全部凭据（零明文）",
        "description": "列出密码库中的凭据元数据（**绝不包含明文 `content`、`fields` 值或文件内容**），按 `updated_at` 倒序返回。\n支持按 `q`、`env`、`tag`、`ai_policy` 过滤；默认隐藏 `ai_policy=deny` 条目。\n可用请求头 `X-Client-Name` 标记调用方名称（默认 `http-client`，记入审计日志）。",
        "authOptional": false,
        "parameters": [
          {
            "name": "X-Client-Name",
            "in": "header",
            "required": false,
            "description": "调用方标识，记入审计日志（未传时默认 `http-client`）",
            "type": "string",
            "default": "http-client",
            "enum": null
          },
          {
            "name": "q",
            "in": "query",
            "required": false,
            "description": "中英文自然语言模糊搜索关键词",
            "type": "string",
            "default": null,
            "enum": null
          },
          {
            "name": "env",
            "in": "query",
            "required": false,
            "description": "按环境精确筛选（忽略大小写），如 `local`/`dev`/`test`/`staging`/`prod`/`shared`",
            "type": "string",
            "default": null,
            "enum": null
          },
          {
            "name": "tag",
            "in": "query",
            "required": false,
            "description": "按标签精确筛选（忽略大小写）",
            "type": "string",
            "default": null,
            "enum": null
          },
          {
            "name": "ai_policy",
            "in": "query",
            "required": false,
            "description": "按 AI 权限策略筛选",
            "type": "string",
            "default": "ask",
            "enum": [
              "ask",
              "auto",
              "deny"
            ]
          },
          {
            "name": "include_denied",
            "in": "query",
            "required": false,
            "description": "是否包含 `ai_policy=deny` 的条目元数据（绝不包含明文）",
            "type": "boolean",
            "default": false,
            "enum": null
          },
          {
            "name": "limit",
            "in": "query",
            "required": false,
            "description": "返回条数上限（后端限制在 1..=200）",
            "type": "integer",
            "default": 50,
            "enum": null
          }
        ],
        "requestExample": null,
        "responses": [
          {
            "code": "200",
            "description": "凭据元数据列表"
          },
          {
            "code": "401",
            "description": "配置了 `GATEWAY_API_TOKEN` 但缺失或提供了错误的 Bearer Token"
          },
          {
            "code": "403",
            "description": "违反安全守卫（非本机 `Host` 头）或缺失 `user_confirmed=true`"
          }
        ]
      },
      {
        "id": "saveSecret",
        "method": "POST",
        "path": "/api/secrets",
        "tag": "凭据存取",
        "summary": "加密录入一条凭据",
        "description": "自由格式加密存入本地 SQLite（每条记录独立随机 DEK + AES-256-GCM 信封加密，AAD 绑定记录 ID）。\n- **必填约束**：`title` 非空，且 `content`（去空白后非空）、`fields`（至少一个非空值）、`files`（至少一个文件）三者至少提供其一。\n- **安全提示**：不要把明文密码/Token 写进 `title`、`description` 或 `tags`（这些字段会建 FTS5 明文索引供搜索）。\n- **附件限制**：单个文件解码后不超过 10 MB，`filename` 会自动截断为纯文件名。\n- **Vaultwarden 同步**：仅当网关已配置 `VW_EMAIL`、`VW_PASSWORD` 且 `sync_to_vaultwarden=true` 时推送。\n- **高敏感录入示例**：\n  ```bash\n  curl -s --noproxy '*' -X POST 'http://127.0.0.1:4789/api/secrets' \\\n    -H 'Content-Type: application/json' \\\n    -d '{\"title\":\"测试服务器 SSH\",\"description\":\"测试环境部署用\",\"content\":\"HOST=1.2.3.4\\nUSER=root\\nPASS=<YOUR_PASS>\",\"tags\":[\"server\",\"ssh\"],\"env\":\"test\",\"ai_policy\":\"ask\"}'\n  ```",
        "authOptional": false,
        "parameters": [

        ],
        "requestExample": {
          "title": "Cloudflare 主站 DNS Key",
          "description": "用于修改 example.com DNS 记录与清缓存，仅 Zone:Read + DNS:Edit 权限",
          "content": "Token: <YOUR_CF_TOKEN>\nZone: example.com",
          "tags": [
            "cloudflare",
            "dns"
          ],
          "env": "prod",
          "expires_at": "2027-01-01",
          "ai_policy": "ask",
          "sync_to_vaultwarden": false
        },
        "responses": [
          {
            "code": "201",
            "description": "录入成功（仅返回元数据，不回显明文）"
          },
          {
            "code": "400",
            "description": "请求参数校验失败"
          },
          {
            "code": "401",
            "description": "配置了 `GATEWAY_API_TOKEN` 但缺失或提供了错误的 Bearer Token"
          },
          {
            "code": "403",
            "description": "违反安全守卫（非本机 `Host` 头）或缺失 `user_confirmed=true`"
          },
          {
            "code": "502",
            "description": "调用本机 Vaultwarden 上游失败"
          }
        ]
      },
      {
        "id": "searchSecrets",
        "method": "GET",
        "path": "/api/secrets/search",
        "tag": "凭据存取",
        "summary": "中英文自然语言模糊搜索（零明文）",
        "description": "基于 SQLite FTS5 trigram 索引与元数据加权打分，返回候选列表（**零明文**）及后续操作提示 `workflow_hint`。\n传入非空 `q` 时按匹配分数 `score` 倒序（同分按 `updated_at` 倒序）排列；不传 `q` 时等同 `GET /api/secrets`。",
        "authOptional": false,
        "parameters": [
          {
            "name": "X-Client-Name",
            "in": "header",
            "required": false,
            "description": "调用方标识，记入审计日志（未传时默认 `http-client`）",
            "type": "string",
            "default": "http-client",
            "enum": null
          },
          {
            "name": "q",
            "in": "query",
            "required": false,
            "description": "中英文自然语言模糊搜索关键词",
            "type": "string",
            "default": null,
            "enum": null
          },
          {
            "name": "env",
            "in": "query",
            "required": false,
            "description": "按环境精确筛选（忽略大小写），如 `local`/`dev`/`test`/`staging`/`prod`/`shared`",
            "type": "string",
            "default": null,
            "enum": null
          },
          {
            "name": "tag",
            "in": "query",
            "required": false,
            "description": "按标签精确筛选（忽略大小写）",
            "type": "string",
            "default": null,
            "enum": null
          },
          {
            "name": "ai_policy",
            "in": "query",
            "required": false,
            "description": "按 AI 权限策略筛选",
            "type": "string",
            "default": "ask",
            "enum": [
              "ask",
              "auto",
              "deny"
            ]
          },
          {
            "name": "include_denied",
            "in": "query",
            "required": false,
            "description": "是否包含 `ai_policy=deny` 的条目元数据（绝不包含明文）",
            "type": "boolean",
            "default": false,
            "enum": null
          },
          {
            "name": "limit",
            "in": "query",
            "required": false,
            "description": "返回条数上限（后端限制在 1..=200）",
            "type": "integer",
            "default": 50,
            "enum": null
          }
        ],
        "requestExample": null,
        "responses": [
          {
            "code": "200",
            "description": "搜索候选结果（零明文）"
          },
          {
            "code": "401",
            "description": "配置了 `GATEWAY_API_TOKEN` 但缺失或提供了错误的 Bearer Token"
          },
          {
            "code": "403",
            "description": "违反安全守卫（非本机 `Host` 头）或缺失 `user_confirmed=true`"
          }
        ]
      },
      {
        "id": "listExpiringSecrets",
        "method": "GET",
        "path": "/api/secrets/expiring",
        "tag": "凭据存取",
        "summary": "查询已过期或即将过期的凭据（零明文）",
        "description": "返回 `expiration_status` 为 `expired` 或 `expiring_soon` 的凭据元数据，按 `expires_at` 升序排列。\n注意：该接口**不过滤 `ai_policy=deny` 条目**（仅返回非敏感元数据）。",
        "authOptional": false,
        "parameters": [
          {
            "name": "days",
            "in": "query",
            "required": false,
            "description": "预警天数范围（后端会限制在 1..=365 之间）",
            "type": "integer",
            "default": 30,
            "enum": null
          }
        ],
        "requestExample": null,
        "responses": [
          {
            "code": "200",
            "description": "过期/临期凭据列表"
          },
          {
            "code": "401",
            "description": "配置了 `GATEWAY_API_TOKEN` 但缺失或提供了错误的 Bearer Token"
          },
          {
            "code": "403",
            "description": "违反安全守卫（非本机 `Host` 头）或缺失 `user_confirmed=true`"
          }
        ]
      },
      {
        "id": "describeSecret",
        "method": "GET",
        "path": "/api/secrets/{id}",
        "tag": "凭据存取",
        "summary": "查看单条凭据介绍（零明文）",
        "description": "返回指定 ID 的元数据、过期状态与剩余天数（**不包含明文**）。",
        "authOptional": false,
        "parameters": [
          {
            "name": "id",
            "in": "path",
            "required": true,
            "description": "凭据 ID（如 `sec_0123456789abcdef`）",
            "type": "string",
            "default": null,
            "enum": null
          }
        ],
        "requestExample": null,
        "responses": [
          {
            "code": "200",
            "description": "凭据元数据与过期状态"
          },
          {
            "code": "401",
            "description": "配置了 `GATEWAY_API_TOKEN` 但缺失或提供了错误的 Bearer Token"
          },
          {
            "code": "403",
            "description": "违反安全守卫（非本机 `Host` 头）或缺失 `user_confirmed=true`"
          },
          {
            "code": "404",
            "description": "目标资源不存在"
          }
        ]
      },
      {
        "id": "updateSecret",
        "method": "PUT",
        "path": "/api/secrets/{id}",
        "tag": "凭据存取",
        "summary": "更新凭据元数据或内容",
        "description": "仅更新传入的字段，未传字段保持不变。特殊合并语义：\n- `content`: 传空字符串（或全空白）会**清空** `content`；不传则保留原值。\n- `fields`: **按 key 合并**；某 key 的值为空字符串（或全空白）会**删除**该 key。\n- `files`: 传入数组时会**整体替换**原有附件列表。\n- `expires_at`: 传 `\"\"`（空字符串）会**清除**过期日期。\n- **安全门禁**：将非 `auto` 条目的 `ai_policy` 改为 `auto` 时，必须传 `user_confirmed: true`，否则返回 `403 Forbidden` 并记录拒绝审计。",
        "authOptional": false,
        "parameters": [
          {
            "name": "id",
            "in": "path",
            "required": true,
            "description": "凭据 ID（如 `sec_0123456789abcdef`）",
            "type": "string",
            "default": null,
            "enum": null
          }
        ],
        "requestExample": {
          "description": "更新后的用途说明",
          "expires_at": "2028-01-01"
        },
        "responses": [
          {
            "code": "200",
            "description": "更新成功"
          },
          {
            "code": "400",
            "description": "请求参数校验失败"
          },
          {
            "code": "401",
            "description": "配置了 `GATEWAY_API_TOKEN` 但缺失或提供了错误的 Bearer Token"
          },
          {
            "code": "403",
            "description": "违反安全守卫（非本机 `Host` 头）或缺失 `user_confirmed=true`"
          },
          {
            "code": "404",
            "description": "目标资源不存在"
          },
          {
            "code": "502",
            "description": "调用本机 Vaultwarden 上游失败"
          }
        ]
      },
      {
        "id": "deleteSecret",
        "method": "DELETE",
        "path": "/api/secrets/{id}",
        "tag": "凭据存取",
        "summary": "删除凭据",
        "description": "永久删除指定凭据及其 FTS5 索引与相关临时租约。\n**必须传查询参数 `user_confirmed=true`**，否则返回 `403 Forbidden` 并记录拒绝审计。",
        "authOptional": false,
        "parameters": [
          {
            "name": "id",
            "in": "path",
            "required": true,
            "description": "凭据 ID（如 `sec_0123456789abcdef`）",
            "type": "string",
            "default": null,
            "enum": null
          },
          {
            "name": "X-Client-Name",
            "in": "header",
            "required": false,
            "description": "调用方标识，记入审计日志（未传时默认 `http-client`）",
            "type": "string",
            "default": "http-client",
            "enum": null
          },
          {
            "name": "user_confirmed",
            "in": "query",
            "required": true,
            "description": "必须为 `true` 才允许删除",
            "type": "boolean",
            "default": false,
            "enum": null
          },
          {
            "name": "client_name",
            "in": "query",
            "required": false,
            "description": "调用方名称（优先于 `X-Client-Name` 请求头）",
            "type": "string",
            "default": null,
            "enum": null
          }
        ],
        "requestExample": null,
        "responses": [
          {
            "code": "200",
            "description": "删除成功"
          },
          {
            "code": "401",
            "description": "配置了 `GATEWAY_API_TOKEN` 但缺失或提供了错误的 Bearer Token"
          },
          {
            "code": "403",
            "description": "违反安全守卫（非本机 `Host` 头）或缺失 `user_confirmed=true`"
          },
          {
            "code": "404",
            "description": "目标资源不存在"
          }
        ]
      },
      {
        "id": "getSecret",
        "method": "POST",
        "path": "/api/secrets/{id}/get",
        "tag": "凭据存取",
        "summary": "受控取出凭据明文",
        "description": "按目标条目的 `ai_policy` 与网关 `APPROVAL_MODE` 执行门禁判断并返回 `GetSecretOutcome`（以 `status` 字段区分结果）：\n- `granted`: 放行，返回明文 `content`、`fields`、`files`（`decision` 可能为 `auto` / `chat_confirmed` / `lease`）\n- `needs_user_confirmation`: `ai_policy=ask` 且未传 `user_confirmed=true`，返回候选元数据提示先向用户确认\n- `pending_approval`: `APPROVAL_MODE=approve` 下已生成审批单，需人工审批后再 `GET /api/approvals/{id}/collect`\n- `denied`: `ai_policy=deny` 禁止读取\n- `not_found`: 未找到该 ID\n\n注意：以上五种业务结果均返回 **HTTP `200 OK`**，调用方应根据响应体里的 `status` 字段分支处理。\n```bash\ncurl -s --noproxy '*' -X POST 'http://127.0.0.1:4789/api/secrets/<id>/get' \\\n  -H 'Content-Type: application/json' \\\n  -d '{\"reason\":\"手动查看\",\"user_confirmed\":true,\"client_name\":\"me\"}'\n```",
        "authOptional": false,
        "parameters": [
          {
            "name": "id",
            "in": "path",
            "required": true,
            "description": "凭据 ID（如 `sec_0123456789abcdef`）",
            "type": "string",
            "default": null,
            "enum": null
          }
        ],
        "requestExample": {
          "reason": "更新 DNS A 记录",
          "user_confirmed": true,
          "client_name": "ai-agent"
        },
        "responses": [
          {
            "code": "200",
            "description": "门禁裁决结果（通过 `status` 字段区分）"
          },
          {
            "code": "400",
            "description": "请求参数校验失败"
          },
          {
            "code": "401",
            "description": "配置了 `GATEWAY_API_TOKEN` 但缺失或提供了错误的 Bearer Token"
          },
          {
            "code": "403",
            "description": "违反安全守卫（非本机 `Host` 头）或缺失 `user_confirmed=true`"
          }
        ]
      },
      {
        "id": "listApprovals",
        "method": "GET",
        "path": "/api/approvals",
        "tag": "审批与租约",
        "summary": "列出审批单",
        "description": "仅在 `APPROVAL_MODE=approve` 时会产生审批单。查询前会自动将已过期的 `pending` 审批单置为 `expired`。",
        "authOptional": false,
        "parameters": [
          {
            "name": "limit",
            "in": "query",
            "required": false,
            "description": "返回条数上限（后端限制在 1..=200）",
            "type": "integer",
            "default": 50,
            "enum": null
          }
        ],
        "requestExample": null,
        "responses": [
          {
            "code": "200",
            "description": "审批单列表（按 `created_at` 倒序）"
          },
          {
            "code": "401",
            "description": "配置了 `GATEWAY_API_TOKEN` 但缺失或提供了错误的 Bearer Token"
          },
          {
            "code": "403",
            "description": "违反安全守卫（非本机 `Host` 头）或缺失 `user_confirmed=true`"
          }
        ]
      },
      {
        "id": "resolveApproval",
        "method": "POST",
        "path": "/api/approvals/{id}/resolve",
        "tag": "审批与租约",
        "summary": "人工审批放行或拒绝",
        "description": "对 `status=pending` 的审批单作出决定。若 `decision=approved` 且 `lease_seconds > 0`，会同时为该客户端签发一个 JIT 临时授权租约（租约期内再次请求可自动放行）。\n若审批单已不是 `pending`，则幂等返回其当前状态。",
        "authOptional": false,
        "parameters": [
          {
            "name": "id",
            "in": "path",
            "required": true,
            "description": "审批单 ID（如 `apr_xxx`）",
            "type": "string",
            "default": null,
            "enum": null
          }
        ],
        "requestExample": {
          "decision": "approved",
          "lease_seconds": 600
        },
        "responses": [
          {
            "code": "200",
            "description": "审批结果"
          },
          {
            "code": "400",
            "description": "请求参数校验失败"
          },
          {
            "code": "401",
            "description": "配置了 `GATEWAY_API_TOKEN` 但缺失或提供了错误的 Bearer Token"
          },
          {
            "code": "403",
            "description": "违反安全守卫（非本机 `Host` 头）或缺失 `user_confirmed=true`"
          },
          {
            "code": "404",
            "description": "目标资源不存在"
          }
        ]
      },
      {
        "id": "collectApproval",
        "method": "GET",
        "path": "/api/approvals/{id}/collect",
        "tag": "审批与租约",
        "summary": "领取已批准审批单对应的凭据",
        "description": "根据审批单状态返回 `GetSecretOutcome`（HTTP `200`）：\n- `approved` → `status: \"granted\"`（含明文，`decision: \"approved\"`）\n- `pending` → `status: \"pending_approval\"`\n- `denied` / `expired` → `status: \"denied\"`\n- 不存在 → `status: \"not_found\"`",
        "authOptional": false,
        "parameters": [
          {
            "name": "id",
            "in": "path",
            "required": true,
            "description": "审批单 ID",
            "type": "string",
            "default": null,
            "enum": null
          }
        ],
        "requestExample": null,
        "responses": [
          {
            "code": "200",
            "description": "领取结果（通过 `status` 字段区分）"
          },
          {
            "code": "401",
            "description": "配置了 `GATEWAY_API_TOKEN` 但缺失或提供了错误的 Bearer Token"
          },
          {
            "code": "403",
            "description": "违反安全守卫（非本机 `Host` 头）或缺失 `user_confirmed=true`"
          }
        ]
      },
      {
        "id": "revokeAllLeases",
        "method": "POST",
        "path": "/api/leases/revoke-all",
        "tag": "审批与租约",
        "summary": "撤销全部临时授权租约",
        "description": "立即清除所有尚在有效期内的 JIT 授权租约，此后 `ask` 条目需要重新走确认/审批流程。",
        "authOptional": false,
        "parameters": [

        ],
        "requestExample": null,
        "responses": [
          {
            "code": "200",
            "description": "撤销完成"
          },
          {
            "code": "401",
            "description": "配置了 `GATEWAY_API_TOKEN` 但缺失或提供了错误的 Bearer Token"
          },
          {
            "code": "403",
            "description": "违反安全守卫（非本机 `Host` 头）或缺失 `user_confirmed=true`"
          }
        ]
      },
      {
        "id": "listAudits",
        "method": "GET",
        "path": "/api/audits",
        "tag": "审计日志",
        "summary": "查询操作审计日志（零明文）",
        "description": "按 `timestamp` 倒序返回存入、列表、搜索、取用、修改、删除与审批等操作记录（**绝不包含任何密码明文**）。",
        "authOptional": false,
        "parameters": [
          {
            "name": "limit",
            "in": "query",
            "required": false,
            "description": "返回条数上限（后端限制在 1..=500）",
            "type": "integer",
            "default": 50,
            "enum": null
          }
        ],
        "requestExample": null,
        "responses": [
          {
            "code": "200",
            "description": "审计日志列表"
          },
          {
            "code": "401",
            "description": "配置了 `GATEWAY_API_TOKEN` 但缺失或提供了错误的 Bearer Token"
          },
          {
            "code": "403",
            "description": "违反安全守卫（非本机 `Host` 头）或缺失 `user_confirmed=true`"
          }
        ]
      },
      {
        "id": "getVaultwardenStatus",
        "method": "GET",
        "path": "/api/vw/status",
        "tag": "Vaultwarden 同步",
        "summary": "检查本机 Vaultwarden 连接与登录状态",
        "description": "探测同编排 `VW_URL` 可达性以及 `VW_EMAIL` / `VW_PASSWORD` 是否已配置并成功认证。",
        "authOptional": false,
        "parameters": [

        ],
        "requestExample": null,
        "responses": [
          {
            "code": "200",
            "description": "Vaultwarden 状态"
          },
          {
            "code": "401",
            "description": "配置了 `GATEWAY_API_TOKEN` 但缺失或提供了错误的 Bearer Token"
          },
          {
            "code": "403",
            "description": "违反安全守卫（非本机 `Host` 头）或缺失 `user_confirmed=true`"
          }
        ]
      },
      {
        "id": "syncVaultwarden",
        "method": "POST",
        "path": "/api/vw/sync",
        "tag": "Vaultwarden 同步",
        "summary": "与本机 Vaultwarden 执行双向加密同步",
        "description": "使用纯 Rust 实现的 Bitwarden 客户端 E2E 加密（支持 PBKDF2-SHA256 / Argon2id、HKDF-Expand、AES-256-CBC + HMAC-SHA256）双向同步。\n拉取时会保留本地已有的 AI 介绍与 `ai_policy`；新拉取条目默认采用 `VW_DEFAULT_POLICY`（默认 `ask`）。",
        "authOptional": false,
        "parameters": [

        ],
        "requestExample": null,
        "responses": [
          {
            "code": "200",
            "description": "同步报告"
          },
          {
            "code": "401",
            "description": "配置了 `GATEWAY_API_TOKEN` 但缺失或提供了错误的 Bearer Token"
          },
          {
            "code": "403",
            "description": "违反安全守卫（非本机 `Host` 头）或缺失 `user_confirmed=true`"
          },
          {
            "code": "502",
            "description": "调用本机 Vaultwarden 上游失败"
          }
        ]
      },
      {
        "id": "pushSecretToVaultwarden",
        "method": "POST",
        "path": "/api/vw/push/{id}",
        "tag": "Vaultwarden 同步",
        "summary": "将单条本地凭据推送到 Vaultwarden",
        "description": "把指定本地凭据端到端加密后推送（新建或更新）到本机 Vaultwarden。",
        "authOptional": false,
        "parameters": [
          {
            "name": "id",
            "in": "path",
            "required": true,
            "description": "凭据 ID（如 `sec_0123456789abcdef`）",
            "type": "string",
            "default": null,
            "enum": null
          }
        ],
        "requestExample": null,
        "responses": [
          {
            "code": "200",
            "description": "推送成功"
          },
          {
            "code": "401",
            "description": "配置了 `GATEWAY_API_TOKEN` 但缺失或提供了错误的 Bearer Token"
          },
          {
            "code": "403",
            "description": "违反安全守卫（非本机 `Host` 头）或缺失 `user_confirmed=true`"
          },
          {
            "code": "404",
            "description": "目标资源不存在"
          },
          {
            "code": "502",
            "description": "调用本机 Vaultwarden 上游失败"
          }
        ]
      },
      {
        "id": "handleMcp",
        "method": "POST",
        "path": "/mcp",
        "tag": "MCP",
        "summary": "Streamable HTTP MCP 端点（JSON-RPC 2.0）",
        "description": "面向 AI 客户端的 MCP 接口（协议版本 `2025-03-26`）。\n\n支持的 JSON-RPC 方法：\n- `initialize`：握手并返回 `capabilities`、`serverInfo`、`instructions`\n- `ping`：存活探测，返回 `{}`\n- `tools/list`：获取全部工具定义与 JSON Schema\n- `tools/call`：调用工具（`params: { name, arguments }`）\n- `notifications/*`：无 `id` 的通知消息，返回 `202 Accepted` 空响应体\n\n内置 10 个工具：\n| 工具名 | 说明 | 必填参数 |\n| --- | --- | --- |\n| `vault_save` | 自由格式加密存入 | `title`, `description` |\n| `vault_list` | 列出全部条目（零明文） | 无 |\n| `vault_search` | 中英文自然语言搜索（支持 `query` 参数） | 无 |\n| `vault_get` | 受控取用明文 | `secret_id`, `reason` |\n| `vault_update` | 更新条目或策略 | `secret_id` |\n| `vault_delete` | 删除条目（需确认） | `secret_id`, `user_confirmed` |\n| `vault_list_expiring` | 过期/临期预警 | 无（默认 `days=30`） |\n| `vault_audit` | 审计日志（零明文） | 无（默认 `limit=30`） |\n| `vault_vw_status` | Vaultwarden 状态 | 无 |\n| `vault_vw_sync` | Vaultwarden 双向同步 | 无 |\n\n注意：`tools/call` 中大多数业务/参数错误会以 HTTP `200` + `result.isError: true` 返回；未知方法返回 `-32601`，未知工具或缺少 `name` 返回 `-32602`。",
        "authOptional": false,
        "parameters": [

        ],
        "requestExample": {
          "jsonrpc": "2.0",
          "id": 1,
          "method": "initialize",
          "params": {
          }
        },
        "responses": [
          {
            "code": "200",
            "description": "JSON-RPC 2.0 响应"
          },
          {
            "code": "202",
            "description": "收到通知类消息（`notifications/*` 且无 `id`），无响应体"
          },
          {
            "code": "401",
            "description": "配置了 `GATEWAY_API_TOKEN` 但缺失或提供了错误的 Bearer Token"
          },
          {
            "code": "403",
            "description": "违反安全守卫（非本机 `Host` 头）或缺失 `user_confirmed=true`"
          }
        ]
      }
    ]
  }
};
