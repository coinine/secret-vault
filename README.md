# Secret Vault Gateway

**English** | [简体中文](./README.zh-CN.md) · [Documentation Site](https://coinine.github.io/secret-vault/) · [OpenAPI 3.1](./openapi.yaml) · [AI Prompt](./AI_PROMPT.md)

A **local-only** secret and credential gateway built with **Rust + Axum + SQLite (AES-256-GCM) + Vaultwarden E2E sync + Streamable HTTP MCP**, designed specifically for safe collaboration with AI agents.

No web UI for the gateway itself — it runs as a lightweight, loopback-bound container pair alongside Vaultwarden, persisting all state in `./data/`.

---

## Why Secret Vault Gateway?

- **Freeform secret storage for AI agents** — Stop squeezing mixed notes, `.env` snippets, API keys, SSH private keys, database DSNs, and certificates into rigid forms. Drop raw content into `content`, structured pairs into `fields`, and binary/text attachments (up to 10 MB each) into `files`. Your AI summarizes a clear, searchable `description` while the payload itself is encrypted.
- **Per-record envelope encryption** — Every record gets its own random 256-bit DEK encrypted with AES-256-GCM under the local master key (KEK), with `dek:{id}` and `data:{id}` AAD bindings to prevent cross-record ciphertext swapping.
- **Zero-plaintext discovery (CJK + English)** — SQLite FTS5 `trigram` indexing paired with weighted metadata scoring enables natural-language search across English and Chinese prompts without ever returning secret values in `list`, `search`, `describe`, `expiring`, or `audit`.
- **Two-phase AI access gate** — Every secret carries an `ai_policy`:
  - `ask` *(default)*: AI must search metadata and obtain explicit user confirmation before reading (`user_confirmed=true`). In `APPROVAL_MODE=approve`, it additionally creates a pending approval ticket with optional JIT temporary leases.
  - `auto`: High-privilege items that trusted agents may read directly (audited on every access; promoting an item to `auto` requires `user_confirmed=true`).
  - `deny`: Hidden from list/search by default and permanently blocked from AI reads.
- **Co-located Vaultwarden E2E sync** — Pure-Rust Bitwarden client cryptography (PBKDF2-SHA256 / Argon2id, HKDF-Expand, AES-256-CBC + HMAC-SHA256) syncs securely with a loopback-bound Vaultwarden container inside the Compose network while preserving local AI descriptions and `ai_policy`.
- **Native MCP + REST + embedded OpenAPI 3.1** — Exposes both Streamable HTTP MCP (`POST /mcp`, 10 tools) and REST JSON API (`/api/*`), plus serves its own spec at `GET /openapi.yaml`.

---

## Quick Start (Docker Compose)

```bash
git clone https://github.com/coinine/secret-vault.git
cd secret-vault
cp -n .env.example .env   # Optional: configure approval mode, Bearer token, custom VAULT_IMAGE, or Vaultwarden

# Pull pre-built multi-arch image from GHCR (or add --build to compile locally)
docker compose up -d
```

Verify the gateway is healthy:

```bash
curl -fsS --noproxy '*' http://127.0.0.1:4789/health
```

> **Startup note:** `secret-vault-gateway` and `secret-vault-vaultwarden` are usually ready to answer HTTP requests in **under 1 second**. If Docker shows `health: starting` for ~15–60 seconds right after startup, it is simply waiting for the container's first scheduled `HEALTHCHECK` probe — see [Deployment Guide](./docs/DEPLOYMENT.md#health-check-timing).

Persistent host data lives strictly inside `./data/` (excluded via `.gitignore` and `.dockerignore`):

- `./data/vault.sqlite` — Encrypted secret envelopes, FTS5 metadata index, approval tickets, leases, and audit logs
- `./data/.master.key` — Auto-generated `0600` local master key (optional override via `MASTER_KEY_HEX`)
- `./data/vaultwarden/` — Local Vaultwarden database and state (`https://127.0.0.1:8222`)
- `./data/tls/` — Auto-generated local TLS certificate & key for Vaultwarden HTTPS (or custom `mkcert` certificates)

> **Important:** Back up `./data/.master.key` separately from `./data/vault.sqlite`. Losing the master key makes encrypted payloads unrecoverable.

---

## Connect Your AI Agent

### 1. Streamable HTTP MCP

```json
{
  "mcpServers": {
    "secret-vault": {
      "url": "http://127.0.0.1:4789/mcp"
    }
  }
}
```

If you set `GATEWAY_API_TOKEN`, pass `Authorization: Bearer <token>` using your MCP client's headers configuration.

Available MCP tools: `vault_save`, `vault_list`, `vault_search`, `vault_get`, `vault_update`, `vault_delete`, `vault_list_expiring`, `vault_audit`, `vault_vw_status`, `vault_vw_sync`.

### 2. Paste the Operating Prompt

Copy [AI_PROMPT.md](./AI_PROMPT.md) (or [AI_PROMPT.zh-CN.md](./AI_PROMPT.zh-CN.md)) into your agent's system prompt, rules file, or chat opener. It works for both MCP-enabled clients and CLI agents that only have `curl`.

---

## API & MCP Reference

- Full interactive docs & deployment portal: **[https://coinine.github.io/secret-vault/](https://coinine.github.io/secret-vault/)**
- Raw OpenAPI 3.1.0 specs: [openapi.yaml](./openapi.yaml) (English) · [openapi.zh-CN.yaml](./openapi.zh-CN.yaml) (中文)
- Live runtime spec: `GET http://127.0.0.1:4789/openapi.yaml`

| Capability | REST Endpoint | MCP Tool |
| :--- | :--- | :--- |
| Health check | `GET /health` | — |
| OpenAPI 3.1 spec | `GET /openapi.yaml` | — |
| Save (freeform) | `POST /api/secrets` | `vault_save` |
| List all (zero plaintext) | `GET /api/secrets` | `vault_list` |
| Fuzzy search (zero plaintext) | `GET /api/secrets/search?q=...` | `vault_search` |
| Describe single item (zero plaintext) | `GET /api/secrets/{id}` | — |
| Controlled read | `POST /api/secrets/{id}/get` | `vault_get` |
| Update item or policy | `PUT /api/secrets/{id}` | `vault_update` |
| Delete (requires confirmation) | `DELETE /api/secrets/{id}?user_confirmed=true` | `vault_delete` |
| Expiration alerts | `GET /api/secrets/expiring?days=30` | `vault_list_expiring` |
| Approvals & leases (`approve` mode) | `GET /api/approvals`, `POST /api/approvals/{id}/resolve`, `GET /api/approvals/{id}/collect`, `POST /api/leases/revoke-all` | — |
| Audit logs (zero plaintext) | `GET /api/audits?limit=50` | `vault_audit` |
| Vaultwarden sync | `GET /api/vw/status`, `POST /api/vw/sync`, `POST /api/vw/push/{id}` | `vault_vw_status`, `vault_vw_sync` |

---

## Documentation

| Guide | English (Default) | 简体中文 |
| :--- | :--- | :--- |
| Deployment & Setup | [docs/DEPLOYMENT.md](./docs/DEPLOYMENT.md) | [docs/DEPLOYMENT.zh-CN.md](./docs/DEPLOYMENT.zh-CN.md) |
| Container Registry & CI/CD | [docs/CONTAINER_REGISTRY.md](./docs/CONTAINER_REGISTRY.md) | [docs/CONTAINER_REGISTRY.zh-CN.md](./docs/CONTAINER_REGISTRY.zh-CN.md) |
| Operations & Maintenance | [docs/OPERATIONS.md](./docs/OPERATIONS.md) | [docs/OPERATIONS.zh-CN.md](./docs/OPERATIONS.zh-CN.md) |
| AI Agent Prompt | [AI_PROMPT.md](./AI_PROMPT.md) | [AI_PROMPT.zh-CN.md](./AI_PROMPT.zh-CN.md) |
| OpenAPI 3.1 Specification | [openapi.yaml](./openapi.yaml) | [openapi.zh-CN.yaml](./openapi.zh-CN.yaml) |
| Security Policy | [SECURITY.md](./SECURITY.md) | — |
| Contributing | [CONTRIBUTING.md](./CONTRIBUTING.md) | — |

---

## Project Layout

```text
secret-vault/
├── Cargo.toml
├── Dockerfile              # Multi-stage build (Rust builder -> debian:bookworm-slim)
├── docker-compose.yml      # vault-gateway (127.0.0.1:4789) + vaultwarden (127.0.0.1:8222)
├── .env.example
├── openapi.yaml            # English OpenAPI 3.1 spec (embedded via include_str!)
├── openapi.zh-CN.yaml      # Chinese OpenAPI 3.1 spec
├── AI_PROMPT.md            # Agent usage rules (English)
├── AI_PROMPT.zh-CN.md      # Agent usage rules (Chinese)
├── docs/                   # Deployment, Container Registry & Operations guides (EN + ZH)
├── scripts/                # OpenAPI spec validator (website lives on the `website` branch)
└── src/
    ├── main.rs             # Composition root & integration tests
    ├── config.rs           # Environment variable configuration
    ├── domain.rs           # Domain models, policy enum & expiration rules
    ├── crypto.rs           # Master key store + per-record DEK AES-256-GCM envelope
    ├── storage.rs          # SQLite WAL + FTS5 trigram + weighted search + audit/approvals
    ├── vaultwarden.rs      # Pure-Rust Bitwarden E2E crypto & bidirectional sync
    ├── service.rs          # Core business orchestration & two-phase AI gate
    ├── api.rs              # Axum REST routes, loopback Host guard & Bearer auth
    └── mcp.rs              # Streamable HTTP MCP (JSON-RPC 2.0) handler
```

## Development & Tests

```bash
cargo test --locked
python3 scripts/validate_specs.py
```

## Security Reminder

- Loopback-only by default (`127.0.0.1`). Do **not** bind directly to a public interface.
- Never place raw passwords or tokens inside `title`, `description`, or `tags` (indexed in plaintext by FTS5).
- For highly sensitive credentials, insert directly via local `curl` instead of pasting them into AI chat transcripts.
- See [SECURITY.md](./SECURITY.md) for full threat model and vulnerability reporting.

## License

[MIT](./LICENSE) © 2026-2027 coinine contributors
