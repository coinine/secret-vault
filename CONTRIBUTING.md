# Contributing

Thank you for helping improve Secret Vault Gateway!

## Local Verification

```bash
# Run unit & integration tests (uses in-memory SQLite, zero external services needed)
cargo test

# Build release binary
cargo build --release
```

## Guidelines

1. **Never commit secrets or local data.** `./data/`, `.env`, `*.sqlite*`, and `*.key` are gitignored; keep all tests and examples strictly synthetic (use RFC 5737 IPs like `192.0.2.x` and placeholder IDs like `sec_0123456789abcdef`).
2. **Keep OpenAPI and code in sync.** If you add or change an HTTP endpoint or MCP tool in `src/api.rs`, `src/domain.rs`, or `src/mcp.rs`, update both `openapi.yaml` and `openapi.zh-CN.yaml` and regenerate the docs site data via `python3 scripts/build_site_data.py`.
3. **Preserve loopback-only defaults.** Do not weaken `Host` allowlisting, `ai_policy` gates, or zero-plaintext guarantees for `list`/`search`/`audit`.
4. **Update bilingual docs when behavior changes.** Keep English (default) and Simplified Chinese docs aligned (`README.md` / `README.zh-CN.md`, `docs/*.md`, `site/`).
