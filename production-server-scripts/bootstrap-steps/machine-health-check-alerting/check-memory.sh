#!/bin/bash
set -eu

MEMORY_HOLD_SECONDS=300
OOM_HOLD_SECONDS=60
SERF_PID_FILE=/run/app-services/machine-health-check/supervise/pid

SERF_PID=""
CRITICAL_TAGGED_AT=0
WARNING_TAGGED_AT=0
WARNING_HIGH_SINCE=0
OOM_TAGGED_AT=0
PREVIOUS_OOM_KILLS=0

main() {
  serf tags -delete memory -delete memory-critical -delete oom > /dev/null 2>&1 || true
  PREVIOUS_OOM_KILLS=$(oom_kill_count)

  while sleep 2; do
    reset_tags_if_serf_restarted
    check_memory_critical
    check_memory_warning
    check_oom
  done
}

#
# support
check_memory_critical() {
  local usage timestamp tag_age

  usage=$(memory_usage_percent)
  timestamp=$EPOCHSECONDS

  if [[ $usage -ge 92 && $CRITICAL_TAGGED_AT -eq 0 ]]; then
    serf tags -set "memory-critical=$timestamp" > /dev/null
    CRITICAL_TAGGED_AT=$timestamp
  fi

  tag_age=$((timestamp - CRITICAL_TAGGED_AT))
  if [[ $usage -lt 85 && $CRITICAL_TAGGED_AT -gt 0 && $tag_age -ge $MEMORY_HOLD_SECONDS ]]; then
    serf tags -delete memory-critical > /dev/null
    CRITICAL_TAGGED_AT=0
  fi
}

check_memory_warning() {
  local usage timestamp high_duration tag_age

  if [[ $CRITICAL_TAGGED_AT -gt 0 ]]; then return; fi

  usage=$(memory_usage_percent)
  timestamp=$EPOCHSECONDS

  if [[ $usage -lt 85 ]]; then
    WARNING_HIGH_SINCE=0
  fi

  if [[ $usage -ge 85 && $WARNING_HIGH_SINCE -eq 0 ]]; then
    WARNING_HIGH_SINCE=$timestamp
  fi

  high_duration=$((timestamp - WARNING_HIGH_SINCE))
  if [[ $WARNING_HIGH_SINCE -gt 0 && $WARNING_TAGGED_AT -eq 0 && $high_duration -ge 30 ]]; then
    serf tags -set "memory=$timestamp" > /dev/null
    WARNING_TAGGED_AT=$timestamp
  fi

  tag_age=$((timestamp - WARNING_TAGGED_AT))
  if [[ $usage -lt 80 && $WARNING_TAGGED_AT -gt 0 && $tag_age -ge $MEMORY_HOLD_SECONDS ]]; then
    serf tags -delete memory > /dev/null
    WARNING_TAGGED_AT=0
  fi
}

check_oom() {
  local oom_kills timestamp tag_age

  oom_kills=$(oom_kill_count)
  timestamp=$EPOCHSECONDS

  if [[ $oom_kills -gt $PREVIOUS_OOM_KILLS && $OOM_TAGGED_AT -eq 0 ]]; then
    serf tags -set "oom=$timestamp" > /dev/null
    OOM_TAGGED_AT=$timestamp
    PREVIOUS_OOM_KILLS=$oom_kills
  fi

  tag_age=$((timestamp - OOM_TAGGED_AT))
  if [[ $OOM_TAGGED_AT -gt 0 && $tag_age -ge $OOM_HOLD_SECONDS ]]; then
    serf tags -delete oom > /dev/null
    OOM_TAGGED_AT=0
  fi
}

reset_tags_if_serf_restarted() {
  local current_serf_pid

  if [[ ! -f $SERF_PID_FILE ]]; then return; fi

  current_serf_pid=$(<"$SERF_PID_FILE")
  if [[ -z $current_serf_pid ]]; then return; fi

  if [[ $current_serf_pid != "$SERF_PID" ]]; then
    CRITICAL_TAGGED_AT=0
    WARNING_TAGGED_AT=0
    OOM_TAGGED_AT=0
    SERF_PID=$current_serf_pid
  fi
}

memory_usage_percent() {
  awk '
    $1 == "MemTotal:" { total = $2 }
    $1 == "MemAvailable:" { available = $2 }
    END { printf "%d\n", (total - available) * 100 / total }
  ' /proc/meminfo
}

oom_kill_count() {
  awk '$1 == "oom_kill" { print $2 }' /proc/vmstat
}

main
