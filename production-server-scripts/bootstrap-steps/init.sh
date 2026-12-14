# Single command:
# start_service redis 'redis-server --port 6379'
#
# With env vars:
# start_service app 'env PORT=8000 NODE_ENV=production node ./dist/index.js'
#
# With setup commands:
# start_service --custom-exec app 'cd ./dist && printf "Starting app\n" && exec node ./index.js'
#
# Never killed by the kernel when out of memory (children inherit it):
# start_service --vip serf 'serf agent'

SERVICES_PATH=/run/app-services
mkdir -p "$SERVICES_PATH"
trap 'sv -w 30 force-stop "$SERVICES_PATH"/* || true; sv exit "$SERVICES_PATH"/* || true' EXIT
trap 'exit 0' INT TERM

start_service() {
  exec_prefix="exec "
  if [ "$1" = "--custom-exec" ]; then
    exec_prefix=""
    shift
  fi

  if [ "$1" = "--vip" ]; then
    exec_prefix="exec choom -n -1000 -- "
    shift
  fi

  mkdir -p "$SERVICES_PATH/$1"
  printf '#!/bin/sh\nset -eu\ncd /usr/app\n%s%s\n' "$exec_prefix" "$2" > "$SERVICES_PATH/$1/run"
  chmod +x "$SERVICES_PATH/$1/run"

  runsv "$SERVICES_PATH/$1" 2>&1 | sed -u "s/^/[$1] /" &
  until [ -p "$SERVICES_PATH/$1/supervise/ok" ]; do sleep 0.01; done
}
