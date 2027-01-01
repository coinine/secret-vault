---
title: 日常运维、审批单与排障
description: 涵盖审批单与 JIT 临时租约、一致性备份恢复、升级回滚以及常见错误排查。
lang: zh
slugId: operations
order: 7
section: 进阶配置
---

## 1. 审批单与 JIT 临时租约（`APPROVAL_MODE=approve`）

当 `.env` 中设置 `APPROVAL_MODE=approve` 时，即使 AI 传入 `user_confirmed=true`，`ask` 条目也会生成一张 5 分钟有效期的待审批单（`apr_xxx`）：

```bash
# 查看待审单
curl -fsS --noproxy '*' 'http://127.0.0.1:4789/api/approvals'

# 批准并签发 10 分钟（600 秒）临时租约
curl -fsS --noproxy '*' -X POST 'http://127.0.0.1:4789/api/approvals/<apr_id>/resolve' \
  -H 'Content-Type: application/json' \
  -d '{"decision":"approved","lease_seconds":600}'

# 领取已放行凭据
curl -fsS --noproxy '*' 'http://127.0.0.1:4789/api/approvals/<apr_id>/collect'

# 紧急一键撤销全部临时租约（Kill Switch）
curl -fsS --noproxy '*' -X POST 'http://127.0.0.1:4789/api/leases/revoke-all'
```

## 2. 一致性备份与恢复

备份前短暂停止容器以确保 SQLite WAL 完整落盘：

```bash
mkdir -p ./backups
STAMP=$(date -u +%Y%m%dT%H%M%SZ)

docker compose stop vault-gateway vaultwarden
tar -czf "./backups/secret-vault-${STAMP}.tar.gz" ./data/
docker compose start vaultwarden vault-gateway
chmod 600 "./backups/secret-vault-${STAMP}.tar.gz"
```

> 强烈建议把 `./data/.master.key` 单独离线备份（例如放进硬件加密盘或独立密码管理器）。

恢复备份：

```bash
docker compose down
rm -rf ./data
tar -xzf "./backups/secret-vault-<TIMESTAMP>.tar.gz"
docker compose up -d
curl -fsS --noproxy '*' http://127.0.0.1:4789/health
```

## 3. 升级与回滚

```bash
# 拉取最新预构建镜像并平滑重建
docker compose pull vault-gateway
docker compose up -d
curl -fsS --noproxy '*' http://127.0.0.1:4789/health
```

## 4. 常见问题排查

| 现象 | 常见原因 | 解决方案 |
| :--- | :--- | :--- |
| `403 forbidden: non-local Host header rejected` | 请求头 `Host` 不在回环白名单内 | 改用 `http://127.0.0.1:4789` 或 `http://localhost:4789` |
| `401 unauthorized: invalid Bearer token` | `.env` 启用了 `GATEWAY_API_TOKEN` | 请求头携带 `Authorization: Bearer <token>` |
| 访问 `127.0.0.1` 超时或报代理错误 | 终端设置了 `HTTP_PROXY` / `HTTPS_PROXY` | 加上 `--noproxy '*'` 或配置 `NO_PROXY=127.0.0.1,localhost` |
| 重启后 `health: starting` 持续 1 分钟 | 容器首次 `HEALTHCHECK` 尚未触发 | 直接请求 `/health` 与 Vaultwarden `/alive` 验证 |
| `aes-gcm authentication failed` | `.master.key` 与数据库不匹配 | 恢复加密该库时对应的原始 `.master.key` 或 `MASTER_KEY_HEX` |
| 删除或提权 `auto` 返回 `403` | 缺少 `user_confirmed=true` | 经用户确认后再传 `user_confirmed=true` |
