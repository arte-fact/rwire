# syntax=docker/dockerfile:1
# One image for the four rwire sites (website, docs, design system, examples):
# they share almost all of their compile time, and one tag rolls all four back
# together. Each compose service picks its binary with `command`.

FROM rust:1.100-bookworm AS builder
WORKDIR /app
COPY . .
# BuildKit cache mounts keep the registry and target/ on the build host between
# builds; the infra team's scheduled BuildKit prune bounds them.
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/usr/local/cargo/git \
    --mount=type=cache,target=/app/target \
    cargo build --release --locked \
        -p rwire-website -p rwire-docs -p rwire-design-system -p rwire-examples \
    && mkdir -p /out \
    && cp target/release/rwire-website target/release/rwire-docs \
          target/release/rwire-design-system target/release/rwire-examples /out/

FROM debian:bookworm-slim
# Lets deploy.sh prune this image's dangling predecessors, and nothing else.
LABEL rwire.sites=1
# curl: the container health check (/health) and the deploy gate (/ready).
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates curl \
    && rm -rf /var/lib/apt/lists/*
COPY --from=builder /out/ /usr/local/bin/
# Read at runtime through DOCS_DIR: rwire-docs serves apps/rwire-docs/docs,
# rwire-design-system the component docs.
COPY apps/rwire-docs/docs/ /app/docs/
COPY libs/rwire-components/docs/ /app/components-docs/
