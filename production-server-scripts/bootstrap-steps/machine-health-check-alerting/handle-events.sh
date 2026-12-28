#!/bin/bash
set -euo pipefail

MACHINE_FAILURE_MAX_ALERTS=${MACHINE_FAILURE_MAX_ALERTS:-3}
MACHINE_FAILURE_MUTE_SECONDS=${MACHINE_FAILURE_MUTE_SECONDS:-600}

SENT_ALERTS=/dev/shm/serf-sent-alerts
MACHINE_FAILURE_ALERTS=/dev/shm/serf-machine-failure-alerts

mkdir -p "$SENT_ALERTS" "$MACHINE_FAILURE_ALERTS"

main() {
  if [[ $SERF_EVENT == member-failed ]]; then handle_member_failed_event; fi
  if [[ $SERF_EVENT == member-join ]]; then handle_member_join_event; fi
  if [[ $SERF_EVENT == member-leave ]]; then handle_member_leave_event; fi
  if [[ $SERF_EVENT == member-update ]]; then handle_member_update_event; fi
  if [[ $SERF_EVENT == user && $SERF_USER_EVENT == machine-alert-sent ]]; then handle_alert_sent_event; fi
  if [[ $SERF_EVENT == user && $SERF_USER_EVENT == machine-alert-muted ]]; then handle_alert_muted_event; fi
}

#
# event handlers
handle_member_failed_event() {
  local node _address _tags

  while IFS=$'\t' read -r node _address _tags; do
    echo "node failed: $node"
    alert_machine_failure "$node" &
  done
}

handle_member_join_event() {
  local node _address _tags

  while IFS=$'\t' read -r node _address _tags; do
    echo "node joined: $node"
    rm -f "$SENT_ALERTS/$node"
  done
}

handle_member_leave_event() {
  local node _address _tags

  while IFS=$'\t' read -r node _address _tags; do
    echo "node left: $node"
  done
}

# Every tag change resends all of a node's tags, so only tags set in the last 5 minutes are alerted.
handle_member_update_event() {
  local node _address tags tag tag_name tag_timestamp timestamp tag_age

  while IFS=$'\t' read -r node _address tags; do
    for tag in ${tags//,/ }; do
      case $tag in
        oom=* | memory=* | memory-critical=* | root-disk=* | volume-disk=* | volume-disk-critical=*) ;;
        *) continue ;;
      esac

      tag_name=${tag%%=*}
      tag_timestamp=${tag#*=}
      timestamp=$EPOCHSECONDS
      tag_age=$((timestamp - tag_timestamp))

      if [[ $tag_age -lt 300 ]]; then
        alert_tag "$node.$tag" "$node" "$tag_name" &
      fi
    done
  done
}

handle_alert_sent_event() {
  local alert timestamp is_muted

  read -r alert
  timestamp=$EPOCHSECONDS

  echo "alert marked as sent: $alert"
  touch "$SENT_ALERTS/$alert"

  is_muted=$(is_machine_failure_muted "$alert")
  # Tag alerts are $node.$tag=ts; machine failure alerts are just $node.
  if [[ $alert != *=* && $is_muted == false ]]; then
    echo "$timestamp" >> "$MACHINE_FAILURE_ALERTS/$alert"
  fi
}

handle_alert_muted_event() {
  local payload node muted_until

  read -r payload
  IFS='=' read -r node muted_until <<< "$payload"

  echo "machine failure alerts muted until $muted_until: $node"
  echo "$muted_until" > "$MACHINE_FAILURE_ALERTS/$node.muted"
  rm -f "$MACHINE_FAILURE_ALERTS/$node"
}

#
# support
alert_machine_failure() {
  local node=$1
  local delay failed_member is_muted recent_failures kind timestamp muted_until

  # Wait past one Serf push/pull sync (30s default) so a delayed graceful leave can arrive.
  delay=$((15 * $(position_in_alive_nodes) + 35))
  echo "alerting in ${delay}s: $node"
  sleep "$delay"

  if [[ -f $SENT_ALERTS/$node ]]; then
    echo "alert skipped, already sent: $node"
    return
  fi

  failed_member=$(serf members -status=failed -name="$node")
  if [[ -z $failed_member ]]; then
    echo "alert skipped, node no longer failed: $node"
    return
  fi

  is_muted=$(is_machine_failure_muted "$node")
  if [[ $is_muted == true ]]; then
    echo "alert skipped, machine failure alerts muted: $node"
    mark_alert_sent "$node"
    return
  fi

  kind=machine-failure
  recent_failures=$(recent_machine_failure_alerts "$node")
  if [[ $recent_failures -ge $MACHINE_FAILURE_MAX_ALERTS ]]; then
    kind=machine-failure-muted
  fi

  send_slack_alert "$node" "$kind"
  echo "alert sent to Slack: $node"

  if [[ $kind == machine-failure-muted ]]; then
    timestamp=$EPOCHSECONDS
    muted_until=$((timestamp + MACHINE_FAILURE_MUTE_SECONDS))
    serf event -coalesce=false machine-alert-muted "$node=$muted_until" > /dev/null
  fi

  mark_alert_sent "$node"
}

alert_tag() {
  local alert=$1 node=$2 kind=$3 delay

  delay=$((15 * $(position_in_alive_nodes)))
  echo "alerting in ${delay}s: $alert"
  sleep "$delay"

  if [[ -f $SENT_ALERTS/$alert ]]; then
    echo "alert skipped, already sent: $alert"
    return
  fi

  send_slack_alert "$node" "$kind"
  echo "alert sent to Slack: $alert"
  mark_alert_sent "$alert"
}

mark_alert_sent() {
  local alert=$1

  touch "$SENT_ALERTS/$alert"
  serf event -coalesce=false machine-alert-sent "$alert" > /dev/null
}

is_machine_failure_muted() {
  local node=$1 mute_file muted_until timestamp is_muted

  mute_file="$MACHINE_FAILURE_ALERTS/$node.muted"
  if [[ ! -f $mute_file ]]; then
    echo false
    return
  fi

  read -r muted_until < "$mute_file"
  timestamp=$EPOCHSECONDS

  is_muted=false
  if [[ $timestamp -lt $muted_until ]]; then
    is_muted=true
  fi

  echo "$is_muted"
}

recent_machine_failure_alerts() {
  local node=$1 history_file timestamp cutoff count

  history_file="$MACHINE_FAILURE_ALERTS/$node"
  if [[ ! -f $history_file ]]; then
    echo 0
    return
  fi

  timestamp=$EPOCHSECONDS
  cutoff=$((timestamp - MACHINE_FAILURE_MUTE_SECONDS))
  count=$(awk -v cutoff="$cutoff" '$1 >= cutoff { count++ } END { print count + 0 }' "$history_file")

  echo "$count"
}

position_in_alive_nodes() {
  local position

  position=$(serf members -status=alive | sort | awk -v self="$SERF_SELF_NAME" '$1 == self { print NR - 1 }')

  echo "$position"
}

send_slack_alert() {
  local app service machine_id title text
  IFS='~' read -r app service machine_id <<< "$1"

  case $2 in
    machine-failure)
      title="Machine failure detected"
      text="The machine was reported unreachable."
      ;;
    machine-failure-muted)
      title="Too many machine failure alerts"
      text="The machine failed more than $MACHINE_FAILURE_MAX_ALERTS times in the last ${MACHINE_FAILURE_MUTE_SECONDS}s. Pausing failure alerts for ${MACHINE_FAILURE_MUTE_SECONDS}s."
      ;;
    oom)
      title="Out-of-memory event detected"
      text="The machine ran out of memory."
      ;;
    memory)
      title="Machine memory usage high"
      text="The machine's memory usage stayed at least 85%."
      ;;
    memory-critical)
      title="Machine memory usage critically high"
      text="The machine's memory usage spiked to at least 92%."
      ;;
    root-disk)
      title="Machine disk space low"
      text="The machine's disk is at least 90% full."
      ;;
    volume-disk)
      title="Volume disk space low"
      text="The persistent volume is at least 80% full."
      ;;
    volume-disk-critical)
      title="Volume disk space critically low"
      text="The persistent volume is at least 90% full."
      ;;
  esac

  curl -fsS -o /dev/null --max-time 5 -H 'Content-Type: application/json' --data-binary @- "$MACHINE_ALERT_SLACK_WEBHOOK" <<EOF
{
  "attachments": [{
    "color": "#ce0729",
    "title": "$title",
    "text": "$text\n\`\`\`app: $app\nmachine id: $machine_id\nservice: $service\`\`\`"
  }]
}
EOF
}

main
