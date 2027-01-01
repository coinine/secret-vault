---
title: Quick Start & Docker Deployment
description: Launch the loopback-only Rust Axum secret gateway and Vaultwarden in 30 seconds with Docker Compose.
lang: en
slugId: getting-started
order: 1
section: Getting Started
---

Secret Vault Gateway is a **loopback-only (`127.0.0.1`)** secrets and credential gateway written in **Rust + Axum + SQLite (AES-256-GCM)**, engineered specifically for safe AI agent collaboration without exposing a public gateway UI.

## Prerequisites

- **Docker & Compose v2** (Docker Desktop, OrbStack, Colima, Kiri, or Linux Docker).
- Available host loopback ports:
  - `127.0.0.1:4789` — `secret-vault-gateway` (Streamable HTTP MCP + REST API)
  - `127.0.0.1:8222` — `secret-vault-vaultwarden` (Local Vaultwarden UI)

## Option 1: Pre-Built Multi-Arch Image (Recommended)

GitHub Actions automatically builds `linux/amd64` and `linux/arm64` images and publishes them to GHCR:

```bash
git clone https://github.com/coinine/secret-vault.git
cd secret-vault
cp -n .env.example .env

# Pull the pre-built image and start both containers
docker compose up -d
```

To compile locally from source instead of pulling:

```bash
docker compose up -d --build
```

### Using Kiri Docker

If you use Kiri without the `docker compose` CLI plugin mounted globally:

```bash
/Applications/Kiri.app/Contents/Resources/bin/cli-plugins/docker-compose up -d
```

Both containers use `restart: unless-stopped`, so starting Kiri (`kiri start`) automatically brings the stack back online.

## Verify Health

```bash
curl -fsS --noproxy '*' http://127.0.0.1:4789/health
```

Expected response:

```json
{
  "status": "ok",
  "service": "secret-vault-gateway",
  "secrets_count": 0,
  "approval_mode": "chat",
  "key_backend": "file",
  "vaultwarden_configured": false,
  "data_dir": "/data"
}
```

> **Local proxy tip:** If your shell exports `HTTP_PROXY` or `HTTPS_PROXY`, always pass `--noproxy '*'` when calling `127.0.0.1` or add `127.0.0.1,localhost` to `NO_PROXY`.

> **Healthcheck timing:** Both containers answer HTTP requests in **under 1 second**. Seeing `health: starting` for 15–60 seconds right after boot simply means Docker is waiting for the first scheduled `HEALTHCHECK` probe.

## Persistent Host Data

All state lives strictly in `./data/` (excluded via `.gitignore` and `.dockerignore`):

| Path | Purpose | Backup Guidance |
| :--- | :--- | :--- |
| `./data/vault.sqlite` | Encrypted secret envelopes, FTS5 metadata index, approvals, audit logs | Regular cold backups |
| `./data/.master.key` | Auto-generated `0600` 256-bit master key (KEK) | **Back up separately offline** |
| `./data/vaultwarden/` | Co-located Vaultwarden state | Back up with `./data/` |

## Environment Variables (`.env`)

| Variable | Default | Purpose |
| :--- | :--- | :--- |
| `VAULT_IMAGE` | `ghcr.io/coinine/secret-vault:latest` | Gateway image reference; override for custom registries |
| `APPROVAL_MODE` | `chat` | `chat` (confirm in chat) or `approve` (pending approval tickets + JIT leases) |
| `GATEWAY_API_TOKEN` | *(empty)* | Optional Bearer token required on all routes except `/health` |
| `MASTER_KEY_HEX` | *(empty)* | Optional 64-hex-char KEK; otherwise auto-generated in `./data/.master.key` |
| `VW_EMAIL` / `VW_PASSWORD` | *(empty)* | Local Vaultwarden credentials for E2E sync |
| `VW_SIGNUPS_ALLOWED` | `true` | Flip to `false` right after registering your local Vaultwarden account |
