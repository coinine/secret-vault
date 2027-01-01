---
title: Container Registry & Automated Docker Builds
description: Configure GitHub Actions multi-arch Docker builds for GHCR and custom registries (Docker Hub, Aliyun ACR, Tencent TCR, Harbor).
lang: en
slugId: container-registry
order: 2
section: Getting Started
---

The `main` branch ships with [`.github/workflows/docker.yml`](https://github.com/coinine/secret-vault/blob/main/.github/workflows/docker.yml), which builds **`linux/amd64`** and **`linux/arm64`** images via Docker Buildx + QEMU on every push to `main` and every semantic version tag (`v*.*.*`).

## 1. Default Registry: GitHub Container Registry (GHCR)

With zero extra configuration, the workflow publishes to **GHCR** using the built-in `GITHUB_TOKEN`:

```text
ghcr.io/coinine/secret-vault:latest
ghcr.io/coinine/secret-vault:main
ghcr.io/coinine/secret-vault:sha-<short-sha>
ghcr.io/coinine/secret-vault:v1.0.0
```

### One-Time Visibility Setup

1. Open **Settings → Actions → General → Workflow permissions** and confirm write permissions are allowed (the workflow also declares `packages: write`).
2. After the first successful run of **Docker Build & Publish**, open `https://github.com/orgs/coinine/packages`.
3. Select `secret-vault` → **Package settings** → **Change visibility** → **Public** to allow unauthenticated `docker pull`.

```bash
docker pull ghcr.io/coinine/secret-vault:latest
```

## 2. Mirroring to a Custom Registry

To mirror every build to **Docker Hub, Aliyun ACR, Tencent TCR, or Harbor**, configure **2 Repository Variables** and **2 Repository Secrets** under **Settings → Secrets and variables → Actions**:

| Location | Name | Description | Example |
| :--- | :--- | :--- | :--- |
| **Variables** | `CONTAINER_REGISTRY` | Registry hostname (no `https://`, no trailing `/`) | `docker.io` / `registry.cn-hangzhou.aliyuncs.com` / `harbor.example.com` |
| **Variables** | `CONTAINER_IMAGE` | Namespace + repository path | `myuser/secret-vault` / `coinine/secret-vault` |
| **Secrets** | `REGISTRY_USERNAME` | Registry login username | `myuser` / Aliyun RAM account |
| **Secrets** | `REGISTRY_PASSWORD` | Registry password or Personal Access Token (PAT) | `dckr_pat_xxx` / ACR credential password |

> When `CONTAINER_REGISTRY` or `CONTAINER_IMAGE` is empty, the workflow skips custom registry login and publishes to GHCR only.

## 3. Provider Examples

### Docker Hub
- `CONTAINER_REGISTRY`: `docker.io`
- `CONTAINER_IMAGE`: `<username>/secret-vault`
- `REGISTRY_USERNAME`: `<username>`
- `REGISTRY_PASSWORD`: Docker Hub Access Token (**Read & Write**)

### Aliyun Container Registry (ACR)
- `CONTAINER_REGISTRY`: `registry.cn-hangzhou.aliyuncs.com` *(match your region)*
- `CONTAINER_IMAGE`: `<namespace>/secret-vault`
- `REGISTRY_USERNAME`: Aliyun account or RAM user (`ci@<uid>.onaliyun.com`)
- `REGISTRY_PASSWORD`: ACR fixed registry password

### Tencent Cloud TCR / Harbor
- `CONTAINER_REGISTRY`: `ccr.ccs.tencentyun.com` or `harbor.example.com`
- `CONTAINER_IMAGE`: `<namespace>/secret-vault`
- `REGISTRY_USERNAME`: Robot account or registry user
- `REGISTRY_PASSWORD`: Robot token or password

## 4. Switching Images in `docker-compose.yml`

Set `VAULT_IMAGE` in your local `.env` (never commit `.env`):

```dotenv
VAULT_IMAGE=registry.cn-hangzhou.aliyuncs.com/my-ns/secret-vault:latest
```

Pull and restart:

```bash
docker login registry.cn-hangzhou.aliyuncs.com   # only needed for private registries
docker compose pull vault-gateway
docker compose up -d
```

## 5. Trigger & Tagging Matrix

| Git Event | Generated Tags | Platforms | Push |
| :--- | :--- | :--- | :--- |
| Push to `main` | `:main`, `:latest`, `:sha-<commit>` | `linux/amd64`, `linux/arm64` | Yes |
| Push tag `v1.2.3` | `:1.2.3`, `:1.2`, `:sha-<commit>` | `linux/amd64`, `linux/arm64` | Yes |
| Pull Request | — | `linux/amd64` | No (dry-run validation) |
| Manual `workflow_dispatch` | Same as branch + optional custom push toggle | `linux/amd64`, `linux/arm64` | Yes |

## 6. Automated Website Deployment (`website` Branch)

This documentation site lives independently on the orphan **`website` branch**, built and deployed automatically to GitHub Pages via `.github/workflows/deploy-website.yml` whenever `website` is updated.
