#!/bin/bash

set -euo pipefail

until vault status -address=http://127.0.0.1:8200 >/dev/null; do
  status=$?
  if [[ "$status" != 2 ]]; then
    exit "$status"
  fi

  vault operator unseal -address=http://127.0.0.1:8200
done
