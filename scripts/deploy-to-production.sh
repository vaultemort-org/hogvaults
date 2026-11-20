#!/bin/bash

# stop on error
set -eo pipefail

process_group="${1:-app}"
deployment_strategy="${2:-bluegreen}"

case "$process_group/$deployment_strategy" in
  app/bluegreen|app/immediate|state/bluegreen) ;;
  *)
    echo "Usage: $0 [app|state] [bluegreen|immediate] (strategy is app-only)" >&2
    exit 1
    ;;
esac

case "$process_group" in
  app)
    if [ -n "${FLY_ACCESS_TOKEN:-}" ]; then
      DOCKER_BUILDKIT=false \
      fly deploy \
        --no-cache \
        --access-token "$FLY_ACCESS_TOKEN" \
        --config fly.production.toml \
        --process-groups app \
        --strategy "$deployment_strategy" \
        --ha=false
    else
      DOCKER_BUILDKIT=false \
      fly deploy \
        --no-cache \
        --config fly.production.toml \
        --process-groups app \
        --strategy "$deployment_strategy" \
        --ha=false
    fi
    ;;
  state)
    if [ -n "${FLY_ACCESS_TOKEN:-}" ]; then
      DOCKER_BUILDKIT=false \
      fly deploy \
        --no-cache \
        --access-token "$FLY_ACCESS_TOKEN" \
        --config fly.production.toml \
        --process-groups state \
        --strategy rolling \
        --ha=false
    else
      DOCKER_BUILDKIT=false \
      fly deploy \
        --no-cache \
        --config fly.production.toml \
        --process-groups state \
        --strategy rolling \
        --ha=false
    fi

    app_machine_ids="$(fly machine list --config fly.production.toml --json \
      | jq -r '.[] | select(.config.metadata.fly_process_group == "app") | .id')"

    for machine_id in $app_machine_ids; do
      fly machine restart "$machine_id" --config fly.production.toml
    done

    printf '\nState deployed. Unseal Vault through the private operator connection.\n'
    ;;
  *)
    echo "Usage: $0 [app|state]" >&2
    exit 1
    ;;
esac
