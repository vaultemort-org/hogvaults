#!/bin/bash

# stop on error
set -eo pipefail

main() {
  DOCKER_BUILDKIT=false \
  fly_cmd deploy \
    --no-cache \
    --strategy rolling \
    --ha=false
}

##########################################################
# Supporting functions
##########################################################
fly_cmd() {
  if [ -n "${FLY_ACCESS_TOKEN:-}" ]; then
    fly "$@" --config fly.production.toml --access-token "$FLY_ACCESS_TOKEN"
  else
    fly "$@" --config fly.production.toml
  fi
}

##########################################################
##########################################################
main "$@"
