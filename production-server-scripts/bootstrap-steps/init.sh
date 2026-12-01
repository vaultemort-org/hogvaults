##########################################################
# Supporting functions
##########################################################
start_service() {
  local exec_prefix='exec '
  if [[ "$1" == --custom-exec ]]; then
    exec_prefix=''
    shift
  fi

  if [[ "$1" == --vip ]]; then
    exec_prefix='exec choom -n -1000 -- '
    shift
  fi

  local directory="$SERVICES_PATH/$1"
  mkdir -p "$directory"
  printf '#!/bin/sh\nset -eu\ncd /usr/app\n%s%s\n' "$exec_prefix" "$2" > "$directory/run"
  chmod +x "$directory/run"
  runsv "$directory" &
}

setup_storage() {
  storage="${PERSISTENT_VOLUME_PATH}"

  mkdir -p "$storage/raft" "$storage/audit"
  # Caddy must be able to stat public-ready, but not list the volume.
  chmod 711 "$storage"
  chmod 700 "$storage/raft" "$storage/audit"

  if [[ -f "$storage/audit/vault.json" ]]; then
    chmod 600 "$storage/audit/vault.json"
  fi
}

stop_services() {
  sv -w 20 force-stop "$SERVICES_PATH"/* || true
}

setup_supervision() {
  SERVICES_PATH=/run/app-services
  mkdir -p "$SERVICES_PATH"
  trap stop_services EXIT
  trap 'exit 0' INT TERM
}

##########################################################
# Main
##########################################################
main() {
  setup_supervision
}

##########################################################
# go!
##########################################################
main
