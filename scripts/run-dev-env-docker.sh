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

  *)
    echo "Usage: $0 shell [command...]" >&2
    exit 1
    ;;
esac
