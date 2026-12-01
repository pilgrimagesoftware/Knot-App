#!/bin/bash
# Debug logger for Knot's hook scripts.
#
# Off unless KNOT_HOOK_DEBUG is set to something other than empty or 0.
# Logs to ${TMPDIR:-/tmp}/knot-hooks/<agent id>.log, a folder only the user
# can read. Only a hook's name and what it decided are logged, never a
# payload: prompts, commands and replies pass through these hooks.
# Clean up: rm -rf "${TMPDIR:-/tmp}/knot-hooks"

knot_hook_log() {
  case "${KNOT_HOOK_DEBUG:-}" in
    '' | 0) return 0 ;;
  esac
  local hook_name="$1"
  shift
  local base="${TMPDIR:-/tmp}"
  local log_dir="${base%/}/knot-hooks"
  local agent="${KNOT_AGENT_ID:-unknown}"
  # An agent id is a UUID; anything else must not become part of a path.
  case "$agent" in
    *[!A-Za-z0-9_-]*) agent="unknown" ;;
  esac
  (
    umask 077
    # Refuse a folder someone else made or pointed elsewhere: writing
    # through it would append to whatever file they chose.
    [ -L "$log_dir" ] && exit 0
    # The temporary folder exists; only the log folder is made, private.
    [ -d "$log_dir" ] || mkdir -m 700 "$log_dir" 2>/dev/null || exit 0
    [ -d "$log_dir" ] && [ ! -L "$log_dir" ] && [ -O "$log_dir" ] || exit 0
    local log_file="$log_dir/$agent.log"
    [ -L "$log_file" ] && exit 0
    echo "[$(date '+%H:%M:%S')] $hook_name: $*" >>"$log_file"
  ) 2>/dev/null
  return 0
}
