FROM public.ecr.aws/docker/library/rust:1-slim-bookworm AS builder
WORKDIR /app

# rusqlite bundled builds SQLite C amalgamation; ensure C toolchain is available
RUN apt-get update \
    && apt-get install -y --no-install-recommends gcc libc6-dev \
    && rm -rf /var/lib/apt/lists/*

# Cache dependency compilation layer
COPY Cargo.toml Cargo.lock* ./
RUN mkdir -p src && echo 'fn main() {}' > src/main.rs \
    && cargo build --release \
    && rm -rf src

# Compile actual gateway binary (openapi.yaml is embedded via include_str!)
COPY openapi.yaml ./openapi.yaml
COPY src ./src
RUN touch src/main.rs && cargo build --release

FROM public.ecr.aws/docker/library/debian:bookworm-slim AS runtime
WORKDIR /app

RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates curl \
    && rm -rf /var/lib/apt/lists/*

COPY --from=builder /app/target/release/secret-vault-gateway /usr/local/bin/secret-vault-gateway

ENV BIND_ADDR=0.0.0.0:4789
ENV DATA_DIR=/data
ENV RUST_LOG=secret_vault_gateway=info,tower_http=info

VOLUME ["/data"]
EXPOSE 4789

HEALTHCHECK --interval=15s --timeout=3s --start-period=5s --retries=3 \
  CMD curl -fsS http://127.0.0.1:4789/health || exit 1

ENTRYPOINT ["/usr/local/bin/secret-vault-gateway"]
