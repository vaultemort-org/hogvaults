#!/bin/bash
set -eu

NODE="$FLY_APP_NAME~$FLY_PROCESS_GROUP~$FLY_MACHINE_ID"

main() {
  while sleep 30; do
    check_disk root-disk / 90

    if mountpoint -q "$PERSISTENT_VOLUME_PATH"; then
      check_disk volume-disk "$PERSISTENT_VOLUME_PATH" 80
      check_disk volume-disk-critical "$PERSISTENT_VOLUME_PATH" 90
    fi
  done
}

#
# support
check_disk() {
  local tag=$1 path=$2 max_usage=$3 usage tagged
  usage=$(df -P "$path" | awk 'NR == 2 { print $5 + 0 }')
  tagged=$(serf members -name="$NODE" -tag "$tag=.+")

  if [ "$usage" -ge "$max_usage" ] && [ -z "$tagged" ]; then serf tags -set "$tag=$(date +%s)" > /dev/null; fi
  if [ "$usage" -lt "$max_usage" ] && [ -n "$tagged" ]; then serf tags -delete "$tag" > /dev/null; fi
}

main
