#!/bin/bash

COMMAND=${1:-}
if [ "$#" -gt 0 ]; then
  shift
fi


case "$COMMAND" in
  shell)
    PORTS=()
    if [ -z "$NO_PORT" ]; then
      PORTS=(-p 127.0.0.1:1337:8000 -p 127.0.0.1:3000:3000)
    fi
    if [ "$#" -eq 0 ]; then
      COMPOSE_MENU=0 docker compose -f ./scripts/support/dev-env-docker-compose.yml run --build "${PORTS[@]}" --remove-orphans shell bash
    else
      COMPOSE_MENU=0 docker compose -f ./scripts/support/dev-env-docker-compose.yml run --build "${PORTS[@]}" --remove-orphans shell "$@"
    fi
    ;;

  fly-shell)
    if [ "$#" -eq 0 ]; then
      COMPOSE_MENU=0 docker compose -f ./scripts/support/dev-env-docker-compose.yml run --remove-orphans shell fly ssh console --config fly.production.toml --process-group state
    else
      COMPOSE_MENU=0 docker compose -f ./scripts/support/dev-env-docker-compose.yml run --remove-orphans shell fly ssh console --config fly.production.toml --process-group state --pty -C "/usr/app/${1#./}"
    fi
    ;;

  *)
    COMPOSE_MENU=0 docker compose -f ./scripts/support/dev-env-docker-compose.yml up --build
    COMPOSE_MENU=0 docker compose -f ./scripts/support/dev-env-docker-compose.yml down
    ;;
esac
