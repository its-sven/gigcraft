# syntax=docker/dockerfile:1

# GigCraft Server image. Build from the repo root:
#   docker build -f apps/server/Dockerfile -t gigcraft-server .
# or use apps/server/docker-compose.yml. See docs/server.md.

# --- Build -----------------------------------------------------------------
FROM rust:1-bookworm AS builder
WORKDIR /src

# Install the toolchain pinned in rust-toolchain.toml in its own layer, so a
# source change does not download it again.
COPY rust-toolchain.toml ./
RUN rustup toolchain install || rustup show

COPY . .
# Compiler jobs; on a machine with little memory: --build-arg CARGO_BUILD_JOBS=2
ARG CARGO_BUILD_JOBS=default
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/usr/local/cargo/git \
    --mount=type=cache,target=/src/target \
    cargo build --release -p gigcraft-server --locked \
 && install -m 0755 target/release/gigcraft-server /usr/local/bin/gigcraft-server

# --- Run -------------------------------------------------------------------
FROM debian:bookworm-slim

RUN apt-get update \
 && apt-get install -y --no-install-recommends ca-certificates \
 && rm -rf /var/lib/apt/lists/* \
 && groupadd --system --gid 10001 gigcraft \
 && useradd --system --uid 10001 --gid gigcraft --no-create-home \
      --home-dir /data --shell /usr/sbin/nologin gigcraft \
 && mkdir -p /library /data \
 && chown 10001:10001 /library /data

COPY --from=builder /usr/local/bin/gigcraft-server /usr/local/bin/gigcraft-server

USER 10001:10001
VOLUME ["/library", "/data"]
EXPOSE 8080

# No curl in the slim image: check that the port accepts connections.
HEALTHCHECK --interval=30s --timeout=5s --start-period=15s --retries=3 \
  CMD ["bash", "-c", "exec 3<>/dev/tcp/127.0.0.1/8080"]

ENTRYPOINT ["gigcraft-server"]
# Add --public-url https://<your domain>, and --trust-proxy only when nothing
# but your reverse proxy can reach port 8080 (docker-compose.yml does both).
CMD ["serve", "--library", "/library", "--data", "/data", "--listen", "0.0.0.0:8080"]
