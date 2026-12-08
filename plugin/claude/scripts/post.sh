#!/bin/bash
# Posts a hook event to Knot's MCP server.
#
# Reads the server's base URL from KNOT_MCP_URL and the agent's hook
# credential from KNOT_MCP_TOKEN, both set by Knot in the agent's
# environment. The credential goes to curl on standard input (`-K -`), so it
# never appears on a command line another process could list.
#
# Usage: knot_post <path> <json-body>   (prints the response body)
#        knot_json_string <text>       (prints <text> as a JSON string)

# How long a hook waits for Knot, in seconds. A hook that hangs holds up the
# agent it runs in; Knot answers in milliseconds when it answers at all.
KNOT_CURL_MAX_TIME="${KNOT_CURL_MAX_TIME:-5}"

# Prints its argument as a quoted JSON string: `"` and `\` escaped, and
# every control character written as an escape, so a value from an agent - a
# name, a session id - cannot end the string or change the document.
knot_json_string() {
  local text="$1" out="" char i
  for ((i = 0; i < ${#text}; i++)); do
    char="${text:i:1}"
    case "$char" in
      '"') out+='\"' ;;
      '\') out+='\\' ;;
      $'\n') out+='\n' ;;
      $'\r') out+='\r' ;;
      $'\t') out+='\t' ;;
      *)
        if [[ "$char" == [[:cntrl:]] ]]; then
          out+=$(printf '\\u%04x' "'$char")
        else
          out+="$char"
        fi
        ;;
    esac
  done
  printf '"%s"' "$out"
}

knot_post() {
  local path="$1"
  local body="$2"
  if [ -z "$KNOT_MCP_URL" ] || [ -z "$KNOT_MCP_TOKEN" ]; then
    return 1
  fi
  printf 'header = "Authorization: Bearer %s"\n' "$KNOT_MCP_TOKEN" |
    curl -s --max-time "$KNOT_CURL_MAX_TIME" -K - -X POST \
      -H "Content-Type: application/json" \
      -d "$body" \
      "${KNOT_MCP_URL}${path}" 2>/dev/null
}
