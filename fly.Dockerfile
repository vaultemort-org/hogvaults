# test build locally:
# docker build --progress plain -t hogvaults:local -f fly.Dockerfile .

#
# Throw-away WASM build stage
FROM rust:1-bookworm AS builder-wasm
WORKDIR /usr/app

RUN apt-get update \
 && apt-get install -y --no-install-recommends clang curl \
 && rm -rf /var/lib/apt/lists/* \
 && rustup target add wasm32-unknown-unknown \
 && curl https://rustwasm.github.io/wasm-pack/installer/init.sh -sSf | sh

COPY vendor/vaultemort ./vendor/vaultemort
COPY src/wasm ./src/wasm

RUN cd src/wasm && wasm-pack build --target web --out-dir ../frontend/src/wasm

#
# Throw-away frontend build stage
FROM node:22-bookworm-slim AS builder-frontend
WORKDIR /usr/app
RUN npm install -g pnpm@10

COPY src/frontend/package.json src/frontend/pnpm-lock.yaml src/frontend/pnpm-workspace.yaml ./
RUN pnpm install --frozen-lockfile

COPY src/frontend ./
COPY --from=builder-wasm /usr/app/src/frontend/src/wasm ./src/wasm
RUN NODE_OPTIONS=--max-old-space-size=6144 pnpm run build

#
# Throw-away backend build stage
FROM rust:1-bookworm AS builder-backend
WORKDIR /usr/app

COPY Cargo.toml Cargo.lock ./
COPY vendor/vaultemort ./vendor/vaultemort
COPY src/backend ./src/backend

RUN cargo build --release --locked \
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
