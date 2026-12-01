#!/bin/bash
set -eu

NODE="$FLY_APP_NAME~$FLY_PROCESS_GROUP~$FLY_MACHINE_ID"

main() {
  local previous current tagged
  previous=$(oom_kill_count)

  while sleep 35; do
    current=$(oom_kill_count)
    tagged=$(serf members -name="$NODE" -tag "oom=.+")

    if [ "$current" -gt "$previous" ]; then serf tags -set "oom=$(date +%s)" > /dev/null; fi
    if [ "$current" -eq "$previous" ] && [ -n "$tagged" ]; then serf tags -delete oom > /dev/null; fi

    previous=$current
  done
}

#
# support
oom_kill_count() {
  awk '$1 == "oom_kill" { print $2 }' /proc/vmstat
}

main
