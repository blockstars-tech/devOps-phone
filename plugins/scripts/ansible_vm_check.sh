#!/usr/bin/env bash
set -euo pipefail

# stdin: { check_id, observer_id, ts_unix_ms, config: { inventory_file, host, playbook, ... } }

input="$(cat)"

check_id="$(printf '%s' "$input" | jq -r '.check_id')"
observer_id="$(printf '%s' "$input" | jq -r '.observer_id')"
ts_unix_ms="$(printf '%s' "$input" | jq -r '.ts_unix_ms')"

inventory_file="$(printf '%s' "$input" | jq -r '.config.inventory_file')"
host="$(printf '%s' "$input" | jq -r '.config.host')"
playbook="$(printf '%s' "$input" | jq -r '.config.playbook')"
private_key_env="$(printf '%s' "$input" | jq -r '.config.private_key_env // "DEVOPSPHONE_SSH_KEY"')"
disk_warn_percent="$(printf '%s' "$input" | jq -r '.config.disk_warn_percent // 90')"
down_summary="$(printf '%s' "$input" | jq -r '.config.down_summary // "VM health check failed"')"

private_key="${!private_key_env:-}"

if [[ -z "$private_key" ]]; then
  jq -n \
    --arg check_id "$check_id" \
    --arg observer_id "$observer_id" \
    --arg summary "missing SSH key env ${private_key_env}" \
    --argjson ts_unix_ms "$ts_unix_ms" \
    '{check_id:$check_id,observer_id:$observer_id,ok:false,summary:$summary,ts_unix_ms:$ts_unix_ms,labels:{}}'
  exit 0
fi

set +e
ansible-playbook -i "$inventory_file" "$playbook" \
  --limit "$host" \
  --private-key "$private_key" \
  -e "disk_warn_percent=${disk_warn_percent}" \
  >/tmp/devopsphone_ansible_out.$$ 2>/tmp/devopsphone_ansible_err.$$
rc=$?
set -e

ok=true
summary="VM health OK"

if [[ $rc -ne 0 ]]; then
  ok=false
  err_tail="$(tail -n 3 /tmp/devopsphone_ansible_err.$$ 2>/dev/null | tr '\n' ' ')"
  summary="${down_summary} (ansible rc=${rc}) ${err_tail}"
fi

rm -f /tmp/devopsphone_ansible_out.$$ /tmp/devopsphone_ansible_err.$$ || true

if [[ "$ok" == "true" ]]; then ok_json=true; else ok_json=false; fi

jq -n \
  --arg check_id "$check_id" \
  --arg observer_id "$observer_id" \
  --arg summary "$summary" \
  --argjson ok "$ok_json" \
  --argjson ts_unix_ms "$ts_unix_ms" \
  '{check_id:$check_id,observer_id:$observer_id,ok:$ok,summary:$summary,ts_unix_ms:$ts_unix_ms,labels:{}}'
