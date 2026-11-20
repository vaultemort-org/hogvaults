# test build locally:
# docker build --progress plain -t vaultemort:local -f fly.Dockerfile .

#
# Throw-away frontend build stage
FROM node:22-bookworm-slim AS builder-frontend
WORKDIR /usr/app
RUN npm install -g pnpm@10

COPY src/frontend/package.json src/frontend/pnpm-lock.yaml src/frontend/pnpm-workspace.yaml ./
RUN pnpm install --frozen-lockfile

COPY src/frontend ./
RUN pnpm run build

#
# Throw-away backend build stage
FROM rust:1-bookworm AS builder-backend
WORKDIR /usr/app

COPY Cargo.toml Cargo.lock ./
COPY src/backend ./src/backend
COPY src/backend-audits ./src/backend-audits
COPY src/demo ./src/demo

RUN cargo test --locked \
 && cargo build --release --locked \
 && mkdir -p dist \
 && cp target/release/vaultemort target/release/backend-audits target/release/vaultemort-demo dist/


#
# Actual production image
FROM debian:bookworm-slim
WORKDIR /usr/app
ENV FRONTEND_DIRECTORY=/usr/app/public

RUN apt-get update \
 && apt-get install -y --no-install-recommends awscli bash ca-certificates curl jq runit \
 && rm -rf /var/lib/apt/lists/*

RUN useradd --system --user-group --no-create-home --shell /usr/sbin/nologin caddy

COPY --from=hashicorp/vault:1.21.4 /bin/vault /usr/local/bin/vault
COPY --from=caddy:2.11-alpine /usr/bin/caddy /usr/local/bin/caddy
COPY --from=builder-backend /usr/app/dist/vaultemort /usr/local/bin/vaultemort
COPY --from=builder-backend /usr/app/dist/backend-audits /usr/local/bin/backend-audits
COPY --from=builder-backend /usr/app/dist/vaultemort-demo /usr/local/bin/vaultemort-demo
COPY --from=builder-frontend /usr/app/dist ./public
COPY production-server-scripts ./production-server-scripts
RUN chmod +x ./production-server-scripts/*.sh

# Fly startup commands are defined in [processes] in fly.production.toml.
