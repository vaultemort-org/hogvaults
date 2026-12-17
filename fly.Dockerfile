# test build locally:
# docker build --progress plain -t hogvaults:local -f fly.Dockerfile .

#
# Throw-away frontend build stage (WASM + Vite)
FROM node:22-bookworm AS builder-frontend
WORKDIR /usr/app/src/frontend

COPY --from=rust:1-bookworm /usr/local/cargo /usr/local/cargo
COPY --from=rust:1-bookworm /usr/local/rustup /usr/local/rustup
ENV CARGO_HOME=/usr/local/cargo \
    RUSTUP_HOME=/usr/local/rustup \
    PATH="/usr/local/cargo/bin:$PATH"

RUN apt-get update \
 && apt-get install -y --no-install-recommends clang \
 && rm -rf /var/lib/apt/lists/* \
 && rustup target add wasm32-unknown-unknown \
 && cargo install wasm-pack --locked --version 0.15.1

RUN npm install -g pnpm@10

COPY src/frontend/package.json src/frontend/pnpm-lock.yaml src/frontend/pnpm-workspace.yaml ./
RUN pnpm install --frozen-lockfile

COPY vendor/vaultemort /usr/app/vendor/vaultemort
COPY src/wasm-vaultemort-adapter /usr/app/src/wasm-vaultemort-adapter
COPY src/frontend ./
RUN pnpm run build \
 && cp -r dist /usr/app/dist

#
# Throw-away backend build stage
FROM rust:1-bookworm AS builder-backend
WORKDIR /usr/app

COPY Cargo.toml Cargo.lock ./
COPY vendor/vaultemort ./vendor/vaultemort
COPY src/backend ./src/backend

RUN cargo test --release --locked \
 && cargo build --release --locked \
 && mkdir -p dist \
 && cp target/release/hogvaults dist/


#
# Actual production image
FROM debian:bookworm-slim
WORKDIR /usr/app
ENV FRONTEND_DIRECTORY=/usr/app/public

RUN apt-get update \
 && apt-get install -y --no-install-recommends bash bind9-dnsutils ca-certificates curl runit serf \
 && rm -rf /var/lib/apt/lists/*

COPY --from=builder-backend /usr/app/dist/hogvaults /usr/local/bin/hogvaults
COPY --from=builder-frontend /usr/app/dist ./public
COPY production-server-scripts ./production-server-scripts
RUN chmod +x ./production-server-scripts/*.sh

# Fly startup commands are defined in [processes] in fly.production.toml.
