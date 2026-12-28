#!/bin/bash
set -eu

SERF_PID_FILE=/run/app-services/machine-health-check/supervise/pid

SERF_PID=""
ROOT_DISK_TAGGED=0
VOLUME_DISK_TAGGED=0
VOLUME_DISK_CRITICAL_TAGGED=0

main() {
  serf tags -delete root-disk -delete volume-disk -delete volume-disk-critical > /dev/null 2>&1 || true

  while sleep 30; do
    reset_tags_if_serf_restarted
    check_root_disk

    if mountpoint -q "$PERSISTENT_VOLUME_PATH"; then
      check_volume_disk
      check_volume_disk_critical
    fi
  done
}

#
# support
check_root_disk() {
  local usage timestamp

  usage=$(disk_usage_percent /)
  timestamp=$EPOCHSECONDS

  if [[ $usage -ge 90 && $ROOT_DISK_TAGGED -eq 0 ]]; then
    serf tags -set "root-disk=$timestamp" > /dev/null
    ROOT_DISK_TAGGED=1
  fi

  if [[ $usage -lt 90 && $ROOT_DISK_TAGGED -eq 1 ]]; then
    serf tags -delete root-disk > /dev/null
    ROOT_DISK_TAGGED=0
  fi
}

check_volume_disk() {
  local usage timestamp

  usage=$(disk_usage_percent "$PERSISTENT_VOLUME_PATH")
  timestamp=$EPOCHSECONDS

  if [[ $usage -ge 80 && $VOLUME_DISK_TAGGED -eq 0 ]]; then
    serf tags -set "volume-disk=$timestamp" > /dev/null
    VOLUME_DISK_TAGGED=1
  fi

  if [[ $usage -lt 80 && $VOLUME_DISK_TAGGED -eq 1 ]]; then
    serf tags -delete volume-disk > /dev/null
    VOLUME_DISK_TAGGED=0
  fi
}

check_volume_disk_critical() {
  local usage timestamp

  usage=$(disk_usage_percent "$PERSISTENT_VOLUME_PATH")
  timestamp=$EPOCHSECONDS

  if [[ $usage -ge 90 && $VOLUME_DISK_CRITICAL_TAGGED -eq 0 ]]; then
    serf tags -set "volume-disk-critical=$timestamp" > /dev/null
    VOLUME_DISK_CRITICAL_TAGGED=1
  fi

  if [[ $usage -lt 90 && $VOLUME_DISK_CRITICAL_TAGGED -eq 1 ]]; then
    serf tags -delete volume-disk-critical > /dev/null
    VOLUME_DISK_CRITICAL_TAGGED=0
  fi
}

reset_tags_if_serf_restarted() {
  local current_serf_pid

  if [[ ! -f $SERF_PID_FILE ]]; then return; fi

  current_serf_pid=$(<"$SERF_PID_FILE")
  if [[ -z $current_serf_pid ]]; then return; fi

  if [[ $current_serf_pid != "$SERF_PID" ]]; then
    ROOT_DISK_TAGGED=0
    VOLUME_DISK_TAGGED=0
    VOLUME_DISK_CRITICAL_TAGGED=0
    SERF_PID=$current_serf_pid
  fi
}

disk_usage_percent() {
  df -P "$1" | awk 'NR == 2 { print $5 + 0 }'
}

main
