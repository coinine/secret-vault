---
title: Vaultwarden E2E Sync
description: Pure-Rust Bitwarden client cryptography for secure bidirectional sync inside the local Compose network.
lang: en
slugId: vaultwarden
order: 6
section: Advanced
---

`docker-compose.yml` co-locates a loopback-only **Vaultwarden** container (`127.0.0.1:8222`). The Rust gateway implements Bitwarden client end-to-end encryption natively (no `bw` CLI required):

- **PBKDF2-SHA256** (`kdf=0`) and **Argon2id** (`kdf=1`) key derivation
- **HKDF-Expand** encryption and MAC key derivation
- **AES-256-CBC + HMAC-SHA256** EncString encryption and verification

## Setup Steps

> **Localhost HTTPS:** Bitwarden Web Vault `2026.6+` requires `https://` for every request (`Insecure URL not allowed. All URLs must use HTTPS.`). On first boot, `docker-compose.yml` automatically generates `./data/tls/{cert.pem,key.pem}` and enables `ROCKET_TLS`. For zero browser warnings, run `mkcert -cert-file ./data/tls/cert.pem -key-file ./data/tls/key.pem 127.0.0.1 localhost ::1 vaultwarden` and restart `vaultwarden`.

1. Start the stack:
   ```bash
   docker compose up -d
   ```
2. Open `https://127.0.0.1:8222` in your browser and register your local Vaultwarden account.
3. Update `.env`:
   ```dotenv
   VW_URL=https://vaultwarden:80
   VW_EMAIL=you@example.local
   VW_PASSWORD=<YOUR_LOCAL_VAULTWARDEN_MASTER_PASSWORD>
   VW_DEFAULT_POLICY=ask
   VW_TLS_INSECURE=true
   VW_CLIENT_VERSION=2026.11.5
   VW_SIGNUPS_ALLOWED=false
   ```
4. Recreate the containers so signups are disabled and credentials load:
   ```bash
   docker compose up -d
   ```
5. Verify authentication and run your first sync:
   ```bash
   curl -fsS --noproxy '*' http://127.0.0.1:4789/api/vw/status
   curl -fsS --noproxy '*' -X POST http://127.0.0.1:4789/api/vw/sync
   ```

## Metadata Preservation

- **Pull (Vaultwarden → SQLite):** Syncs logins (`type=1`) and secure notes (`type=2`). New items inherit `VW_DEFAULT_POLICY`.
- **Preserves local AI metadata:** Subsequent pulls update encrypted payloads while preserving your curated `description`, `tags`, `env`, `ai_policy`, and local `files`.
- **Push (SQLite → Vaultwarden):** Set `sync_to_vaultwarden: true` when saving or call `POST /api/vw/push/{id}` to push as an encrypted secure note (`type=2`).
