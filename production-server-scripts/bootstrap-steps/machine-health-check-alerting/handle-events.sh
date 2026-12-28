#!/bin/bash
set -euo pipefail

SENT_ALERTS=/dev/shm/serf-sent-alerts
mkdir -p "$SENT_ALERTS"

main() {
  if [[ $SERF_EVENT == member-failed ]]; then handle_member_failed_event; fi
  if [[ $SERF_EVENT == member-join ]]; then handle_member_join_event; fi
  if [[ $SERF_EVENT == member-leave ]]; then handle_member_leave_event; fi
  if [[ $SERF_EVENT == member-update ]]; then handle_member_update_event; fi
  if [[ $SERF_EVENT == user ]]; then handle_alert_sent_event; fi
}

#
# event handlers
handle_member_failed_event() {
  local node _address _tags
  while IFS=$'\t' read -r node _address _tags; do
    echo "node failed: $node"
    alert_unless_sent "$node" "$node" machine-failure &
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
  local node _address tags tag
  while IFS=$'\t' read -r node _address tags; do
    for tag in ${tags//,/ }; do
      case $tag in
        oom=* | memory=* | memory-critical=* | root-disk=* | volume-disk=* | volume-disk-critical=*) ;;
        *) continue ;;
      esac

      if (( $(date +%s) - ${tag#*=} < 300 )); then alert_unless_sent "$node.$tag" "$node" "${tag%%=*}" & fi
    done
  done
}

handle_alert_sent_event() {
  local alert
  read -r alert
  echo "alert marked as sent: $alert"
  touch "$SENT_ALERTS/$alert"
}

#
# support
alert_unless_sent() {
  local alert=$1 node=$2 kind=$3 delay
  delay=$((15 * $(position_in_alive_nodes)))
  # Wait past one Serf push/pull sync (30s default) so a delayed graceful leave can arrive.
  if [[ $kind == machine-failure ]]; then delay=$((delay + 35)); fi
  echo "alerting in ${delay}s: $alert"
  sleep "$delay"

  if [[ -f $SENT_ALERTS/$alert ]]; then
    echo "alert skipped, already sent: $alert"
    return
  fi

  if [[ $kind == machine-failure && -z $(serf members -status=failed -name="$node") ]]; then
    echo "alert skipped, node no longer failed: $alert"
    return
  fi

  send_slack_alert "$node" "$kind"
  touch "$SENT_ALERTS/$alert"
  echo "alert sent to Slack: $alert"
  serf event -coalesce=false machine-alert-sent "$alert" > /dev/null
}

position_in_alive_nodes() {
  serf members -status=alive | sort | awk -v self="$SERF_SELF_NAME" '$1 == self { print NR - 1 }'
}

send_slack_alert() {
  local app service machine_id title text
  IFS='~' read -r app service machine_id <<< "$1"

  case $2 in
    machine-failure)
      title="Machine failure detected"
      text="The machine was reported unreachable."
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
