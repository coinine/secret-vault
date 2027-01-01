# 镜像仓库配置与自动化构建指南

[English](./CONTAINER_REGISTRY.md) | **简体中文**

Secret Vault Gateway 内置了全自动多架构 Docker 构建工作流（[`.github/workflows/docker.yml`](../.github/workflows/docker.yml)），在每次推送 `main` 分支或发布语义化版本标签（`v*.*.*`）时，自动编译 `linux/amd64` 与 `linux/arm64` 双架构镜像并推送至镜像仓库。

---

## 一、默认镜像仓库：GitHub Container Registry（GHCR）

无需额外配置任何密钥，工作流默认使用 GitHub 内置的 `GITHUB_TOKEN` 自动推送到 **GHCR**：

```text
ghcr.io/coinine/secret-vault:latest
ghcr.io/coinine/secret-vault:main
ghcr.io/coinine/secret-vault:sha-<短提交哈希>
ghcr.io/coinine/secret-vault:v1.0.0   # 推送 v1.0.0 标签时生成
```

### 一次性仓库权限检查

1. 打开仓库的 **Settings → Actions → General → Workflow permissions**，确认允许工作流写入（workflow 内也已显式声明 `packages: write`）。
2. 首次运行 **Docker Build & Publish** 成功后，进入组织包列表 `https://github.com/orgs/coinine/packages` → 找到 `secret-vault` → **Package settings** → **Change visibility** 设为 **Public**，即可免登录直接 `docker pull`。

### 直接拉取运行

```bash
docker pull ghcr.io/coinine/secret-vault:latest
docker compose up -d
```

`docker-compose.yml` 默认使用 `VAULT_IMAGE=ghcr.io/coinine/secret-vault:latest`。若希望在本地从源码编译镜像，只需执行 `docker compose up -d --build`。

---

## 二、配置自定义镜像仓库（Docker Hub / 阿里云 ACR / 腾讯云 TCR / Harbor）

工作流支持**同步双推**到任意兼容 OCI 的镜像仓库。只需在 GitHub 仓库的 **Settings → Secrets and variables → Actions** 中配置 **2 个 Variables** 和 **2 个 Secrets**：

| 类型 | 名称 | 说明 | 示例 |
| :--- | :--- | :--- | :--- |
| **Variable** | `CONTAINER_REGISTRY` | 镜像仓库域名（不带 `https://` 与末尾 `/`） | `docker.io` / `registry.cn-hangzhou.aliyuncs.com` / `harbor.example.com` |
| **Variable** | `CONTAINER_IMAGE` | 命名空间 + 镜像名 | `myuser/secret-vault` / `my-ns/secret-vault` |
| **Secret** | `REGISTRY_USERNAME` | 仓库登录用户名 | `myuser` / 阿里云主账号或 RAM 子账号 |
| **Secret** | `REGISTRY_PASSWORD` | 仓库密码或访问令牌（PAT） | `dckr_pat_xxx` / ACR 访问凭证密码 |

> 未配置 `CONTAINER_REGISTRY` / `CONTAINER_IMAGE` 时，工作流会自动跳过自定义仓库登录，仅推送至 GHCR。

### 常见镜像仓库配置示例

#### 1. Docker Hub
- `CONTAINER_REGISTRY`：`docker.io`
- `CONTAINER_IMAGE`：`<你的用户名>/secret-vault`
- `REGISTRY_USERNAME`：`<你的用户名>`
- `REGISTRY_PASSWORD`：Docker Hub Access Token（需勾选 **Read & Write** 权限）

#### 2. 阿里云容器镜像服务（ACR）
- `CONTAINER_REGISTRY`：`registry.cn-hangzhou.aliyuncs.com`（按实际地域填写）
- `CONTAINER_IMAGE`：`<命名空间>/secret-vault`
- `REGISTRY_USERNAME`：阿里云账号或 RAM 用户（如 `user@<uid>.onaliyun.com`）
- `REGISTRY_PASSWORD`：ACR 控制台设置的「固定密码」

#### 3. 腾讯云 TCR / 自建 Harbor
- `CONTAINER_REGISTRY`：`ccr.ccs.tencentyun.com`（或自建 Harbor 域名 `harbor.example.com`）
- `CONTAINER_IMAGE`：`<命名空间>/secret-vault`
- `REGISTRY_USERNAME`：机器人账号或仓库用户名
- `REGISTRY_PASSWORD`：对应访问令牌或密码

---

## 三、在 `docker-compose.yml` 中切换为你的镜像

在本地 `.env` 文件中设置 `VAULT_IMAGE`（注意 `.env` 已被 `.gitignore` 排除，切勿提交到仓库）：

```dotenv
VAULT_IMAGE=registry.cn-hangzhou.aliyuncs.com/my-ns/secret-vault:latest
```

拉取最新镜像并重建容器：

```bash
docker compose pull vault-gateway
docker compose up -d
```

如果是私有仓库，首次拉取前先在本机登录：

```bash
docker login registry.cn-hangzhou.aliyuncs.com
```

---

## 四、触发时机与标签策略

| 触发事件 | 生成的镜像标签 | 构建架构 |
| :--- | :--- | :--- |
| 推送到 `main` 分支 | `:main`、`:latest`、`:sha-<commit>` | `linux/amd64`、`linux/arm64` |
| 推送版本标签 `v1.2.3` | `:1.2.3`、`:1.2`、`:sha-<commit>` | `linux/amd64`、`linux/arm64` |
| 提交 Pull Request | *仅校验编译，不推送镜像* | `linux/amd64` |
| 手动触发 `workflow_dispatch` | 与分支一致，并可勾选是否同步推自定义仓库 | `linux/amd64`、`linux/arm64` |
