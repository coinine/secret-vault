# Security Policy

Secret Vault Gateway is designed as a **local-only, loopback-bound** secrets gateway for personal developer workflows and AI agent collaboration.

## Security Model

| Layer | Control | Notes |
| --- | --- | --- |
| Network exposure | Loopback binding `127.0.0.1:4789` (gateway) and `127.0.0.1:8222` (Vaultwarden) | Do not bind to `0.0.0.0` on host or expose directly to a LAN/public network. |
| DNS rebinding protection | `Host` header allowlist (`127.0.0.1`, `localhost`, `[::1]`, `::1`, `vault-gateway`) | Applied to every route except `GET /health`. Non-local hosts return `403 Forbidden`. |
| Optional API authentication | `GATEWAY_API_TOKEN` (`Authorization: Bearer <token>`) | Strongly recommended when sharing a host or running automated scripts. Leave empty only on single-user loopback machines. |
| Encryption at rest | Per-record random 256-bit DEK + AES-256-GCM envelope encryption | `dek:{id}` and `data:{id}` AAD bindings prevent ciphertext swapping across records. |
| Master key (KEK) storage | `MASTER_KEY_HEX` env var or `./data/.master.key` (`0600`) | Back up `.master.key` separately from `vault.sqlite`; losing it makes encrypted payloads unrecoverable. |
| AI access gating | `ai_policy`: `deny`, `ask` (default), `auto` | `list` and `search` never return plaintext; `deny` items are hidden by default; promoting to `auto` or deleting requires `user_confirmed=true`. |
| Optional approval tickets | `APPROVAL_MODE=approve` + JIT temporary leases | Requires explicit `POST /api/approvals/{id}/resolve` before collecting plaintext. |
| Vaultwarden sync | Pure-Rust Bitwarden E2E crypto (PBKDF2-SHA256 / Argon2id, HKDF-Expand, AES-256-CBC + HMAC-SHA256) | Sync happens inside the Compose network (`http://vaultwarden:80`). |
| Audit logging | SQLite `audit_logs` table | Records client, secret ID/title, action, decision, and reason — never secret plaintext. |

## Important Operational Warnings

1. **Metadata is indexed in plaintext for search.** `title`, `description`, `tags`, `env`, `field_keys`, and `files[].filename` are stored unencrypted and indexed via SQLite FTS5 trigram search. **Never place raw passwords, API keys, or tokens inside those fields.**
2. **Avoid pasting high-sensitivity credentials into AI chats.** For production root keys or banking credentials, insert directly via local `curl` (`POST /api/secrets`) so the plaintext never enters a chat transcript.
3. **Never commit `./data/` or `.env`.** Both are listed in `.gitignore` and `.dockerignore`. Verify `git status` before pushing forks or derivatives.
4. **Disable Vaultwarden signups after setup.** Set `VW_SIGNUPS_ALLOWED=false` in `.env` and recreate the `vaultwarden` container once your local account exists.
5. **Known limitation.** The gateway currently has no built-in TLS termination and uses plain token equality for `GATEWAY_API_TOKEN` over loopback. If you must expose it beyond localhost, place it behind an authenticated mTLS/VPN/reverse proxy (and avoid exposing it publicly).

## Reporting a Vulnerability

Please report security issues privately through **GitHub Security Advisories** (`Security` → `Report a vulnerability`) on [open-onion/secret-vault](https://github.com/open-onion/secret-vault/security/advisories/new) instead of opening a public issue.

Include:
- Affected commit/version and deployment configuration (redacted — never share real secrets or `.master.key`)
- Reproduction steps
- Expected vs. actual behavior and potential impact
