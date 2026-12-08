#!/bin/bash

# Hook-based activity detection for Knot
# Called by Claude hooks to report agent status changes
# Usage: activity.sh <HookName> <running|idle|input>

source "$(dirname "$0")/log.sh"
source "$(dirname "$0")/post.sh"

hook="$1"
status="$2"
input=$(cat)

knot_hook_log "Activity" "hook=$hook status=$status agent_id=$KNOT_AGENT_ID"

if [ -z "$hook" ] || [ -z "$status" ] || [ -z "$KNOT_AGENT_ID" ]; then
  exit 0
fi

# Fire and forget — don't block the agent
# Forward raw hook payload for server-side metadata extraction
knot_post /api/v1/agent/status \
  "{\"agent_id\":$(knot_json_string "$KNOT_AGENT_ID"),\"agent\":\"claude\",\"hook\":$(knot_json_string "$hook"),\"status\":$(knot_json_string "$status"),\"payload\":${input:-\{\}}}" \
  >/dev/null &

exit 0
