#!/usr/bin/env bash
set -euo pipefail

# Reads JSON from stdin:
# { "incident": {...}, "config": { "bot_token_env": "...", "chat_id_env": "..." } }

input="$(cat)"

bot_token_env="$(printf '%s' "$input" | jq -r '.config.bot_token_env // "TELEGRAM_BOT_TOKEN"')"
chat_id_env="$(printf '%s' "$input" | jq -r '.config.chat_id_env // "TELEGRAM_CHAT_ID"')"

bot_token="${!bot_token_env:-}"
chat_id="${!chat_id_env:-}"

if [[ -z "$bot_token" || -z "$chat_id" ]]; then
  echo "telegram notifier: set ${bot_token_env} and ${chat_id_env}" 1>&2
  exit 1
fi

severity="$(printf '%s' "$input" | jq -r '.incident.severity')"
kind="$(printf '%s' "$input" | jq -r '.incident.kind')"
check_id="$(printf '%s' "$input" | jq -r '.incident.check_id')"
summary="$(printf '%s' "$input" | jq -r '.incident.summary')"
observer_id="$(printf '%s' "$input" | jq -r '.incident.details.observer_id // ""')"

emoji="ℹ️"
if [[ "$severity" == "warning" ]]; then emoji="⚠️"; fi
if [[ "$severity" == "critical" ]]; then emoji="🚨"; fi

text="${emoji} [${severity}] ${check_id}
${summary}
kind: ${kind}"
if [[ -n "$observer_id" ]]; then
  text="${text}
observer: ${observer_id}"
fi

payload="$(jq -n --arg chat_id "$chat_id" --arg text "$text" '{chat_id:$chat_id,text:$text,disable_web_page_preview:true}')"

curl -sS -X POST "https://api.telegram.org/bot${bot_token}/sendMessage" \
  -H "Content-Type: application/json" \
  -d "$payload" >/dev/null

exit 0
