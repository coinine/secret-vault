---
title: Architecture & Security Model
description: Per-record AES-256-GCM envelope encryption, AAD bindings, zero-plaintext FTS5 search, and loopback isolation.
lang: en
slugId: architecture
order: 4
section: Internals
---

Secret Vault Gateway keeps cryptographic boundaries strictly inside a minimal Rust binary while letting AI agents handle organization and natural-language discovery.

## 1. Per-Record Envelope Encryption

Every secret undergoes two-layer authenticated encryption before touching SQLite:

1. **Master Key (KEK):** Loaded from `MASTER_KEY_HEX` or auto-generated as 32 random bytes stored at `./data/.master.key` (mode `0600`).
2. **Data Encryption Key (DEK):** Each record gets a unique random 256-bit DEK encrypted under the KEK with **AES-256-GCM** and AAD bound to `dek:{secret_id}`.
3. **Encrypted Payload:** Serialized `content`, `fields`, and `files` are encrypted under that record's DEK using **AES-256-GCM** with AAD bound to `data:{secret_id}`.

This guarantees:
- Copying `vault.sqlite` without `.master.key` yields zero recoverable secrets.
- AAD bindings prevent cross-record ciphertext swapping.

## 2. Zero-Plaintext Metadata & FTS5 Search

Non-sensitive discovery metadata is separated from encrypted payloads:

- **Indexed metadata columns** (SQLite FTS5 `trigram` + CJK/English weighted scoring): `title`, `description`, `tags`, `env`, `field_keys`, `files[].filename`, `expires_at`, `ai_policy`.
- **Encrypted payload columns:** `content`, `fields` values, `files[].content`.

> **Operational rule:** Never place raw passwords, API tokens, or private keys inside `title`, `description`, or `tags`.

## 3. Defense-in-Depth Controls

| Layer | Mechanism | Protection |
| :--- | :--- | :--- |
| Network isolation | Host bindings locked to `127.0.0.1:4789` and `127.0.0.1:8222` | Blocks LAN and public internet access |
| Host header guard | Allowlist: `127.0.0.1`, `localhost`, `[::1]`, `::1`, `vault-gateway` | Blocks browser DNS rebinding attacks (`403 Forbidden`) |
| Optional Bearer auth | `GATEWAY_API_TOKEN` | Prevents unauthorized local processes from calling the API |
| Two-phase AI gate | `deny` / `ask` / `auto` + `user_confirmed=true` | Prevents silent reads, privilege escalation, or accidental deletion |
| Approvals & leases | `APPROVAL_MODE=approve` | Manual ticket approval + time-bounded JIT leases + global Kill Switch |
| Zero-plaintext audit | `audit_logs` table | Tracks client, secret ID, action, reason, and decision — never plaintext |

## 4. High-Sensitivity Credentials

For production root keys, primary billing databases, or banking credentials, insert directly via local `curl` (`POST /api/secrets`) with `ai_policy: "deny"` so plaintext never enters an AI chat transcript.
