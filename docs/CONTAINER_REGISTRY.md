# Container Registry & Automated Docker Builds

**English** | [简体中文](./CONTAINER_REGISTRY.zh-CN.md)

Secret Vault Gateway ships with an automated multi-architecture Docker build workflow ([`.github/workflows/docker.yml`](../.github/workflows/docker.yml)) that compiles `linux/amd64` and `linux/arm64` images on every push to `main` and every semantic version tag (`v*.*.*`).

---

## 1. Default Registry: GitHub Container Registry (GHCR)

Out of the box, the workflow publishes to **GHCR** using the built-in `GITHUB_TOKEN` — no extra secrets required:

```text
ghcr.io/coinine/secret-vault:latest
ghcr.io/coinine/secret-vault:main
ghcr.io/coinine/secret-vault:sha-<short-sha>
ghcr.io/coinine/secret-vault:v1.0.0   # when tagging v1.0.0
```

### Enable Package Permissions (One-Time Repo Setup)

1. Open your repository on GitHub → **Settings** → **Actions** → **General** → **Workflow permissions**.
2. Ensure **Read and write permissions** is enabled (the workflow also declares `packages: write`).
3. After the first successful run of **Docker Build & Publish**, open the package under `https://github.com/orgs/coinine/packages` → **Package settings** → **Change visibility** → **Public** (if you want unauthenticated `docker pull`).

### Pull & Run from GHCR

```bash
docker pull ghcr.io/coinine/secret-vault:latest
docker compose up -d
```

`docker-compose.yml` defaults to `VAULT_IMAGE=ghcr.io/coinine/secret-vault:latest`. If you want to build locally instead of pulling, run `docker compose up -d --build`.

---

## 2. Mirroring to a Custom Registry (Docker Hub, Aliyun ACR, Tencent TCR, Harbor)

The workflow automatically mirrors the same multi-arch image to any OCI-compliant registry when you configure **2 Repository Variables** and **2 Repository Secrets** under **Settings → Secrets and variables → Actions**.

### Required Variables & Secrets

| Type | Name | Description | Example |
| :--- | :--- | :--- | :--- |
| **Variable** | `CONTAINER_REGISTRY` | Registry hostname (no `https://`, no trailing slash) | `docker.io` / `registry.cn-hangzhou.aliyuncs.com` / `harbor.example.com` |
| **Variable** | `CONTAINER_IMAGE` | Namespace + repository path | `myuser/secret-vault` / `my-ns/secret-vault` |
| **Secret** | `REGISTRY_USERNAME` | Registry login username | `myuser` / Aliyun RAM account |
| **Secret** | `REGISTRY_PASSWORD` | Registry password or Personal Access Token (PAT) | `dckr_pat_xxx` / ACR fixed password |

> If `CONTAINER_REGISTRY` or `CONTAINER_IMAGE` is left unset, the workflow skips the custom registry login and publishes to GHCR only.

### Provider-Specific Examples

#### Docker Hub
- `CONTAINER_REGISTRY`: `docker.io`
- `CONTAINER_IMAGE`: `<dockerhub-username>/secret-vault`
- `REGISTRY_USERNAME`: `<dockerhub-username>`
- `REGISTRY_PASSWORD`: Docker Hub Access Token (with **Read & Write** scope)

#### Aliyun Container Registry (ACR)
- `CONTAINER_REGISTRY`: `registry.cn-hangzhou.aliyuncs.com` *(match your region)*
- `CONTAINER_IMAGE`: `<acr-namespace>/secret-vault`
- `REGISTRY_USERNAME`: Aliyun account or RAM user (`user@<uid>.onaliyun.com`)
- `REGISTRY_PASSWORD`: ACR Registry Credential password

#### Tencent Cloud TCR / Harbor / Private Registry
- `CONTAINER_REGISTRY`: `ccr.ccs.tencentyun.com` (or `harbor.internal.example.com`)
- `CONTAINER_IMAGE`: `<namespace>/secret-vault`
- `REGISTRY_USERNAME`: Robot account / registry user
- `REGISTRY_PASSWORD`: Robot token / password

---

## 3. Using Your Custom Image in `docker-compose.yml`

Set `VAULT_IMAGE` in `.env` (never commit `.env`):

```dotenv
VAULT_IMAGE=registry.cn-hangzhou.aliyuncs.com/my-ns/secret-vault:latest
```

Then pull and restart:

```bash
docker compose pull vault-gateway
docker compose up -d
```

For private registries, log in once on the host before pulling:

```bash
docker login registry.cn-hangzhou.aliyuncs.com
```

---

## 4. Tagging & Release Strategy

| Git Event | Generated Image Tags | Platforms |
| :--- | :--- | :--- |
| Push to `main` | `:main`, `:latest`, `:sha-<commit>` | `linux/amd64`, `linux/arm64` |
| Push tag `v1.2.3` | `:1.2.3`, `:1.2`, `:sha-<commit>` | `linux/amd64`, `linux/arm64` |
| Pull Request to `main` | *(dry-run build only, not pushed)* | `linux/amd64` |
| Manual `workflow_dispatch` | Same as branch + optional custom push toggle | `linux/amd64`, `linux/arm64` |
