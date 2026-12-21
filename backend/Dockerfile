# ---- Builder Stage ----
FROM rust:1-bookworm AS builder

WORKDIR /app

# Copy manifests first for better dependency caching
COPY Cargo.toml Cargo.lock* ./
RUN mkdir src && echo "fn main() {}" > src/main.rs && echo "" > src/lib.rs
RUN cargo build --release || true
RUN rm -rf src

# Copy actual source and migrations
COPY migrations ./migrations
COPY src ./src

# Rebuild cleanly with real source
RUN touch src/main.rs src/lib.rs && cargo build --release --bin stocksense-backend

# ---- Runtime Stage ----
FROM debian:bookworm-slim AS runtime

RUN apt-get update && apt-get install -y --no-install-recommends \
    ca-certificates \
    curl \
    && rm -rf /var/lib/apt/lists/*

RUN useradd -m -u 10001 stocksense

WORKDIR /app
COPY --from=builder /app/target/release/stocksense-backend /usr/local/bin/stocksense-backend
COPY --from=builder /app/migrations /app/migrations

USER stocksense

EXPOSE 8080

HEALTHCHECK --interval=15s --timeout=5s --start-period=15s --retries=3 \
    CMD curl -fsS http://127.0.0.1:8080/api/health || exit 1

CMD ["stocksense-backend"]
