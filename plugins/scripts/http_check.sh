#!/usr/bin/env bash
set -euo pipefail

# Reads JSON from stdin:
# { "check_id": "...", "observer_id": "...", "ts_unix_ms": 0, "config": { ... } }
#
# Writes Observation JSON to stdout:
# { "check_id": "...", "observer_id": "...", "ok": true, "summary": "...", "ts_unix_ms": 0, ... }

input="$(cat)"

check_id="$(printf '%s' "$input" | jq -r '.check_id')"
observer_id="$(printf '%s' "$input" | jq -r '.observer_id')"
ts_unix_ms="$(printf '%s' "$input" | jq -r '.ts_unix_ms')"

url="$(printf '%s' "$input" | jq -r '.config.url')"
expected_status="$(printf '%s' "$input" | jq -r '.config.expected_status')"
expected_body_contains="$(printf '%s' "$input" | jq -r '.config.expected_body_contains // ""')"
down_summary="$(printf '%s' "$input" | jq -r '.config.down_summary // "check failed"')"

http_code="$(curl -sS -m 10 -o /tmp/devopsphone_body.$$ -w '%{http_code}' "$url" || true)"

ok=true
summary="OK"

if [[ "$http_code" != "$expected_status" ]]; then
  ok=false
  summary="$down_summary (expected $expected_status got $http_code)"
fi

if [[ "$ok" == "true" && -n "$expected_body_contains" ]]; then
  if ! grep -q -- "$expected_body_contains" "/tmp/devopsphone_body.$$"; then
    ok=false
    summary="$down_summary (body missing '$expected_body_contains')"
  fi
fi

rm -f "/tmp/devopsphone_body.$$" || true

jq -n \
  --arg check_id "$check_id" \
  --arg observer_id "$observer_id" \
  --arg summary "$summary" \
  --argjson ok "$ok" \
  --argjson ts_unix_ms "$ts_unix_ms" \
  '{check_id:$check_id,observer_id:$observer_id,ok:$ok,summary:$summary,ts_unix_ms:$ts_unix_ms,labels:{}}'

