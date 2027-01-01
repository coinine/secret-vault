# Deployment Guide

**English** | [简体中文](./DEPLOYMENT.zh-CN.md)

This guide covers deploying **Secret Vault Gateway** together with a co-located **Vaultwarden** instance using Docker Compose, or running the gateway binary directly from source with Cargo.

---

## Prerequisites

- **Docker + Compose v2** (`docker compose`), supported on Linux, macOS (Docker Desktop, OrbStack, Colima, or Kiri), and Windows WSL2.
- Available loopback ports on localhost:
  - `127.0.0.1:4789` — `secret-vault-gateway` (REST + Streamable HTTP MCP)
  - `127.0.0.1:8222` — `secret-vault-vaultwarden` (local Vaultwarden web UI)
- *(Optional, source build only)* Rust toolchain `1.80+` with `gcc` / C linker (for `rusqlite` bundled SQLite).

---

## Option 1: Docker Compose (Recommended)

```bash
git clone https://github.com/coinine/secret-vault.git
cd secret-vault
cp -n .env.example .env
```

Review `.env` before starting, then launch both services:

```bash
docker compose up -d --build
```

Verify the gateway responds:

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

### Alternative Compose Plugin Path (Kiri on macOS)

If your container runtime does not register `docker compose` as a subcommand (for example Kiri Docker), invoke the bundled Compose plugin directly:

```bash
/Applications/Kiri.app/Contents/Resources/bin/cli-plugins/docker-compose up -d --build
```

---

## Option 2: Build & Run from Source (Standalone, Without Vaultwarden)

```bash
cargo build --release --locked
DATA_DIR=./data BIND_ADDR=127.0.0.1:4789 ./target/release/secret-vault-gateway
```

Note that when running outside Docker, set `BIND_ADDR=127.0.0.1:4789` explicitly so the process never listens on `0.0.0.0` of the host network. (Inside Docker Compose, `BIND_ADDR` is `0.0.0.0:4789` inside the container namespace, while the published host port stays strictly bound to `127.0.0.1:4789`.)

---

## Environment Variable Reference

| Variable | Default | Description |
| :--- | :--- | :--- |
| `BIND_ADDR` | `0.0.0.0:4789` | Socket address the Axum server binds to inside its network namespace. Use `127.0.0.1:4789` when running directly on a host. |
| `DATA_DIR` | `./data` (container: `/data`) | Directory holding `vault.sqlite` and `.master.key`. |
| `APPROVAL_MODE` | `chat` | `chat` grants `ask` items after `user_confirmed=true`; `approve` additionally creates pending approval tickets requiring `POST /api/approvals/{id}/resolve`. |
| `GATEWAY_API_TOKEN` | *(empty)* | Optional Bearer token required on every route except `GET /health`. Strongly recommended on shared hosts. |
| `MASTER_KEY_HEX` | *(empty)* | Optional 64-hex-char (32-byte) master key (KEK). When empty, `./data/.master.key` (`0600`) is auto-generated on first start. |
| `VW_URL` | `https://vaultwarden:80` | Vaultwarden base URL reachable from the gateway. |
| `VW_EMAIL` | *(empty)* | Vaultwarden account email for E2E sync. |
| `VW_PASSWORD` | *(empty)* | Vaultwarden master password for E2E sync. |
| `VW_DEFAULT_POLICY` | `ask` | Default `ai_policy` (`ask` / `auto` / `deny`) assigned to newly pulled Vaultwarden ciphers. |
| `VW_TLS_INSECURE` | `true` | Accept local self-signed / `mkcert` TLS certificates when talking to `VW_URL`. Set to `false` for public CA-signed servers. |
| `VW_CLIENT_VERSION` | `2026.11.5` | `Bitwarden-Client-Version` header sent to Vaultwarden `1.38+`. |
| `VW_SIGNUPS_ALLOWED` | `true` | Compose variable forwarded to Vaultwarden `SIGNUPS_ALLOWED`. Set to `false` right after creating your account. |
| `RUST_LOG` | `secret_vault_gateway=info` | Tracing filter expression (e.g. `secret_vault_gateway=debug`). |

Generate strong values for `GATEWAY_API_TOKEN` or `MASTER_KEY_HEX`:

```bash
# 32-byte hex master key (64 chars)
openssl rand -hex 32

# Bearer API token
openssl rand -base64 32
```

---

## Setting Up Co-located Vaultwarden (Optional)

> **Why HTTPS on localhost?** Bitwarden Web Vault `2026.6+` (bundled in `vaultwarden/server:latest`) requires `https://` for every request (`Insecure URL not allowed. All URLs must use HTTPS.`). On first boot, `docker-compose.yml` automatically generates an ECDSA SAN certificate under `./data/tls/{cert.pem,key.pem}` and enables `ROCKET_TLS`.
>
> **Optional zero-warning browser certificate (`mkcert`):**
> ```bash
> mkcert -install
> mkdir -p ./data/tls
> mkcert -cert-file ./data/tls/cert.pem -key-file ./data/tls/key.pem 127.0.0.1 localhost ::1 vaultwarden
> docker compose restart vaultwarden
> ```

1. Start the stack (`docker compose up -d --build`).
2. Open `https://127.0.0.1:8222` in your browser and register your local Vaultwarden account.
3. Update `.env`:
   ```dotenv
   VW_EMAIL=you@example.local
   VW_PASSWORD=<your-local-vaultwarden-password>
   VW_DEFAULT_POLICY=ask
   VW_SIGNUPS_ALLOWED=false
   ```
4. Recreate containers so the new settings apply:
   ```bash
   docker compose up -d
   ```
5. Verify authentication and run your first sync:
   ```bash
   curl -fsS --noproxy '*' http://127.0.0.1:4789/api/vw/status
   curl -fsS --noproxy '*' -X POST http://127.0.0.1:4789/api/vw/sync
   ```

> **Note:** Both `PBKDF2-SHA256` (`kdf=0`) and `Argon2id` (`kdf=1`) Vaultwarden accounts are supported natively in Rust.

---

## Hardening & Security Modes

### Enable Bearer Token Authentication

Set `GATEWAY_API_TOKEN` in `.env` and restart (`docker compose up -d vault-gateway`). Then pass:

```bash
curl -fsS --noproxy '*' \
  -H "Authorization: Bearer $GATEWAY_API_TOKEN" \
  http://127.0.0.1:4789/api/secrets
```

`GET /health` remains unauthenticated so container healthchecks continue working.

### Switch to Ticketed Approval (`APPROVAL_MODE=approve`)

For higher assurance, set `APPROVAL_MODE=approve` in `.env` and recreate `vault-gateway`. Even if an agent passes `user_confirmed=true`, `ask` secrets remain locked behind a pending approval ticket (`apr_xxx`) expiring in 5 minutes until you explicitly approve it (optionally issuing a temporary JIT lease).

---

## Health Check Timing

Both containers usually become HTTP-ready in **under 1 second**:

- `secret-vault-gateway` runs its `HEALTHCHECK` with `--interval=15s --timeout=3s --start-period=5s --retries=3`.
- The upstream `vaultwarden/server:latest` image checks `/alive` on its own default Docker interval (often **60 seconds** before the first check fires).

Seeing `health: starting` in `docker ps` or a container UI for up to 60 seconds after a restart is **normal** — test actual readiness directly:

```bash
curl -fsS --noproxy '*' http://127.0.0.1:4789/health
curl -fkS --noproxy '*' https://127.0.0.1:8222/alive
```

---

## Local Proxy Note (`--noproxy '*'`)

If your shell exports `HTTP_PROXY`, `HTTPS_PROXY`, or `ALL_PROXY`, `curl` may route `127.0.0.1` traffic through the proxy and fail. Always pass `--noproxy '*'` or add `127.0.0.1,localhost` to `NO_PROXY`.

---

## Connecting MCP Clients

```json
{
  "mcpServers": {
    "secret-vault": {
      "url": "http://127.0.0.1:4789/mcp"
    }
  }
}
```

With Bearer authentication enabled:

```json
{
  "mcpServers": {
    "secret-vault": {
      "url": "http://127.0.0.1:4789/mcp",
      "headers": {
        "Authorization": "Bearer <YOUR_GATEWAY_API_TOKEN>"
      }
    }
  }
}
```

Smoke-test the MCP endpoint:

```bash
curl -fsS --noproxy '*' -X POST http://127.0.0.1:4789/mcp \
  -H 'Content-Type: application/json' \
  -d '{"jsonrpc":"2.0","id":1,"method":"tools/list","params":{}}'
```
