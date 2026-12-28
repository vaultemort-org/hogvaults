if [ -z "${MACHINE_ALERT_SLACK_WEBHOOK:-}" ]; then
  return
fi

main() {
  serf_retry_join_flags > /tmp/serf-retry-join-flags
  echo '{"leave_on_terminate": true}' > /tmp/serf.json

  # Serf logs handler output only at debug level, so the handler writes to Serf's own stdout ($$ after exec)
  start_service --vip machine-health-check 'serf agent $(cat /tmp/serf-retry-join-flags) \
    -config-file=/tmp/serf.json \
    -node="$FLY_APP_NAME~$FLY_PROCESS_GROUP~$FLY_MACHINE_ID" \
    -bind="[$FLY_PRIVATE_IP]:7946" \
    -rpc-addr=127.0.0.1:7373 \
    -log-level=warn \
    -tag="region=$FLY_REGION" \
    -tag="service=$FLY_PROCESS_GROUP" \
    -event-handler="member-failed,member-join,member-leave,member-update,user:machine-alert-sent,user:machine-alert-muted=bash ./production-server-scripts/bootstrap-steps/machine-health-check-alerting/handle-events.sh >> /proc/$$/fd/1 2>&1"'
  start_service --vip machine-disk-check 'bash ./production-server-scripts/bootstrap-steps/machine-health-check-alerting/check-disk.sh'
  start_service --vip machine-memory-check 'bash ./production-server-scripts/bootstrap-steps/machine-health-check-alerting/check-memory.sh'
}

#
# support
serf_retry_join_flags() {
  find_other_serf_nodes | sed "s/.*/-retry-join=[&]:7946/"
}

find_other_serf_nodes() {
  # 1. list org apps (_apps.internal TXT)
  # 2. resolve each app's machine IPs
  # 3. drop dig error lines
  # 4. drop own IP, so Serf can't join only itself
  local APPS
  APPS=$(dig +short +time=2 +tries=1 _apps.internal TXT | tr -s '", ' ' ') # 1.

  for APP in $APPS; do
    dig +short +time=2 +tries=1 AAAA "$APP.internal" | # 2.
      grep -x '[0-9a-f:]\+' |                          # 3.
      grep -vxF "$FLY_PRIVATE_IP" || true              # 4.
  done
}

main
