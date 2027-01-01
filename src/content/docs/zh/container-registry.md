---
title: 镜像仓库配置与自动化构建
description: 配置 GitHub Actions 自动编译多架构 Docker 镜像，默认推送 GHCR 并支持同步推送至 Docker Hub、阿里云 ACR、腾讯云 TCR 与自建 Harbor。
lang: zh
slugId: container-registry
order: 2
section: 入门指南
---

仓库在 `main` 分支内置了 [`.github/workflows/docker.yml`](https://github.com/coinine/secret-vault/blob/main/.github/workflows/docker.yml) 工作流，每次推送 `main` 分支或发布语义化版本标签（如 `v1.0.0`）时，自动通过 Docker Buildx + QEMU 编译 **`linux/amd64`** 与 **`linux/arm64`** 双架构镜像并推送至镜像仓库。

## 一、默认镜像仓库：GHCR（零配置开箱即用）

工作流默认使用 GitHub 内置的 `GITHUB_TOKEN` 将镜像推送至 **GitHub Container Registry (GHCR)**：

```text
ghcr.io/coinine/secret-vault:latest
ghcr.io/coinine/secret-vault:main
ghcr.io/coinine/secret-vault:sha-<短提交哈希>
ghcr.io/coinine/secret-vault:v1.0.0
```

### 首次公开镜像的一次性步骤

1. 在仓库进入 **Settings → Actions → General → Workflow permissions**，确认允许工作流写入（workflow 中已声明 `packages: write`）。
2. 首次运行 **Docker Build & Publish** 成功后，打开组织包页面 `https://github.com/orgs/coinine/packages`。
3. 点击 `secret-vault` → **Package settings** → **Change visibility** 设为 **Public**，即可免登录直接 `docker pull`。

```bash
docker pull ghcr.io/coinine/secret-vault:latest
```

## 二、配置自定义镜像仓库（同步双推）

如果你希望镜像同步推送到国内高速仓库或私有仓库（**Docker Hub / 阿里云 ACR / 腾讯云 TCR / 自建 Harbor**），只需在 GitHub 仓库的 **Settings → Secrets and variables → Actions** 中添加以下 **2 个 Variables** 与 **2 个 Secrets**：

| 配置位置 | 名称 | 说明 | 示例 |
| :--- | :--- | :--- | :--- |
| **Variables** | `CONTAINER_REGISTRY` | 仓库域名（不带 `https://` 与末尾 `/`） | `docker.io` / `registry.cn-hangzhou.aliyuncs.com` / `harbor.example.com` |
| **Variables** | `CONTAINER_IMAGE` | 命名空间与镜像名 | `myuser/secret-vault` / `coinine/secret-vault` |
| **Secrets** | `REGISTRY_USERNAME` | 镜像仓库登录用户名 | `myuser` / 阿里云账号或 RAM 子账号 |
| **Secrets** | `REGISTRY_PASSWORD` | 密码或访问令牌（PAT / 固定密码） | `dckr_pat_xxx` / ACR 固定密码 |

> 未配置 `CONTAINER_REGISTRY` 或 `CONTAINER_IMAGE` 时，工作流会自动跳过自定义仓库登录，仅推送至 GHCR，不会报错。

## 三、常见镜像仓库参数速查

### 1. Docker Hub

- `CONTAINER_REGISTRY`：`docker.io`
- `CONTAINER_IMAGE`：`<你的用户名>/secret-vault`
- `REGISTRY_USERNAME`：`<你的用户名>`
- `REGISTRY_PASSWORD`：Docker Hub 后台创建的 Access Token（勾选 **Read & Write**）

### 2. 阿里云容器镜像服务（ACR）

- `CONTAINER_REGISTRY`：`registry.cn-hangzhou.aliyuncs.com`（按实际地域填写）
- `CONTAINER_IMAGE`：`<命名空间>/secret-vault`
- `REGISTRY_USERNAME`：阿里云账号或 RAM 子账号（如 `ci@<uid>.onaliyun.com`）
- `REGISTRY_PASSWORD`：ACR 控制台「访问凭证」里设置的固定密码

### 3. 腾讯云 TCR / 自建 Harbor

- `CONTAINER_REGISTRY`：`ccr.ccs.tencentyun.com` 或 `harbor.example.com`
- `CONTAINER_IMAGE`：`<命名空间>/secret-vault`
- `REGISTRY_USERNAME`：机器人账号 / 仓库用户名
- `REGISTRY_PASSWORD`：机器人令牌 / 仓库密码

## 四、在 `docker-compose.yml` 中使用自定义镜像

在本地 `.env` 中设置 `VAULT_IMAGE`（`.env` 已被 `.gitignore` 忽略，不会被提交）：

```dotenv
VAULT_IMAGE=registry.cn-hangzhou.aliyuncs.com/my-ns/secret-vault:latest
```

如为私有仓库，首次拉取前先执行登录：

```bash
docker login registry.cn-hangzhou.aliyuncs.com
docker compose pull vault-gateway
docker compose up -d
```

## 五、工作流触发策略与标签规则

| 触发事件 | 生成标签 | 目标架构 | 是否推送 |
| :--- | :--- | :--- | :--- |
| 推送到 `main` | `:main`、`:latest`、`:sha-<commit>` | `linux/amd64`, `linux/arm64` | 是 |
| 推送标签 `v1.2.3` | `:1.2.3`、`:1.2`、`:sha-<commit>` | `linux/amd64`, `linux/arm64` | 是 |
| Pull Request | — | `linux/amd64` | 否（仅校验构建） |
| 手动触发 `workflow_dispatch` | 同当前分支，支持开关自定义仓库推送 | `linux/amd64`, `linux/arm64` | 是 |

## 六、站点自动部署 Action（`website` 分支）

官网与文档代码独立存放在 **`website` 分支**，由 `.github/workflows/deploy-website.yml` 负责自动编译 Astro 静态页面并发布至 GitHub Pages（`https://coinine.github.io/secret-vault/`），与 `main` 分支的 Rust 源码完全解耦。
