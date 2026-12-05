# syntax=docker/dockerfile:1

FROM rust:1.98-bookworm AS builder

WORKDIR /app

COPY Cargo.toml Cargo.lock ./
COPY crates ./crates
COPY apps/server ./apps/server

RUN cargo build --release --locked -p knowledgebase-server

FROM debian:bookworm-slim AS runtime

RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates curl \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --system --uid 10001 --create-home app \
    && mkdir -p /data/media \
    && chown -R app:app /data

WORKDIR /app

COPY --from=builder --chown=app:app /app/target/release/knowledgebase-server ./knowledgebase-server

ENV APP_HOST=0.0.0.0 \
    APP_PORT=8080 \
    APP_RUN_MIGRATIONS=true \
    APP_MEDIA_DIR=/data/media \
    RUST_LOG=info

USER app

EXPOSE 8080
VOLUME ["/data/media"]

HEALTHCHECK --interval=30s --timeout=3s --start-period=15s --retries=3 \
  CMD curl -fsS http://127.0.0.1:8080/healthz || exit 1

ENTRYPOINT ["./knowledgebase-server"]
