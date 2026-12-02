# syntax=docker/dockerfile:1

# dekki-server container image. The builder uses the toolchain pinned in
# rust-toolchain.toml so the image builds with the same compiler as CI.
FROM rust:1.100.0-bookworm AS builder
WORKDIR /work

COPY Cargo.toml Cargo.lock rust-toolchain.toml ./
COPY crates ./crates
COPY api ./api

RUN cargo build --release -p dekki-service --bin dekki-server \
    && cp target/release/dekki-server /usr/local/bin/dekki-server

FROM debian:bookworm-slim
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/*
COPY --from=builder /usr/local/bin/dekki-server /usr/local/bin/dekki-server

# The service binds 0.0.0.0:${PORT:-8080} by default; override with
# DEKKI_INTEROP_ADDR. Cloud Run injects PORT, so no env vars are
# needed for the bind address (see #290).
EXPOSE 8080
ENTRYPOINT ["dekki-server"]
