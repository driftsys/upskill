#!/bin/sh
# Print the hook output of one rule of this plugin. Written by `upskill pack`.
# Usage: rule.sh <claude|copilot> <session-start|subagent-start> <rule> <hash>
# The script prints the text in every case that it does not handle.

client=$1 event=$2 name=$3 hash=$4
root=$(CDPATH= cd -- "$(dirname -- "$0")/.." 2>/dev/null && pwd) || exit 0
file=$root/rules/$name.$event.json
[ -f "$file" ] || exit 0

emit() {
  text=$(cat "$file" 2>/dev/null)
  case $text in
    *@UPSKILL_RULE_DIR@*)
      path=$(printf '%s' "$root/rules" | LC_ALL=C tr -d '\001-\037' |
        LC_ALL=C sed 's/[\\"]/\\&/g')
      printf '%s%s%s\n' "${text%%@UPSKILL_RULE_DIR@*}" "$path" \
        "${text#*@UPSKILL_RULE_DIR@}"
      ;;
    *) printf '%s\n' "$text" ;;
  esac
  exit 0
}

input=$(cat 2>/dev/null)
field() {
  printf '%s' "$input" | LC_ALL=C tr '\n' ' ' |
    LC_ALL=C sed -n 's/.*"'"$1"'"[[:space:]]*:[[:space:]]*"\([^"]*\)".*/\1/p'
}
session=$(field session_id)
[ -n "$session" ] || session=$(field sessionId)
agent=$(field agent_id)
[ -n "$agent" ] || agent=$(field agentId)
source=$(field source)
cwd=$(field cwd)

# The client loads the rule from a file that `upskill add` wrote. With
# CLAUDE_CONFIG_DIR or COPILOT_HOME set, the client reads another directory
# than the one in the home directory, so the file there does not count.
case $client in
  claude)
    project=${CLAUDE_PROJECT_DIR:-${cwd:-.}}
    [ -f "$project/.claude/rules/$name.md" ] && exit 0
    [ -z "$CLAUDE_CONFIG_DIR" ] && [ -n "$HOME" ] &&
      [ -f "$HOME/.claude/rules/$name.md" ] && exit 0
    ;;
  copilot)
    if [ "$event" = session-start ]; then
      project=${COPILOT_PROJECT_DIR:-${cwd:-.}}
      [ -f "$project/.github/instructions/$name.instructions.md" ] && exit 0
      [ -z "$COPILOT_HOME" ] && [ -n "$HOME" ] &&
        [ -f "$HOME/.copilot/instructions/$name.instructions.md" ] && exit 0
    fi
    ;;
esac

# One delivery for each session event, also when two plugins hold the rule.
[ -n "$session" ] || emit
[ "$event" != subagent-start ] || [ -n "$agent" ] || emit
now=$(date +%s 2>/dev/null)
case $now in '' | *[!0-9]*) emit ;; esac
uid=$(id -u 2>/dev/null) || emit
markers=${TMPDIR:-/tmp}/upskill-rules-$uid
mkdir -m 700 "$markers" 2>/dev/null
# `-O` is not in POSIX; dash, bash, ksh, zsh and busybox accept it. In a shell
# without it, the test fails and the rule is printed.
{ [ -d "$markers" ] && [ ! -L "$markers" ] && [ -O "$markers" ] 2>/dev/null; } || emit
key=$(printf '%s' "$session-$event-$source-$agent-$name-$hash" |
  LC_ALL=C tr -c 'A-Za-z0-9._-' '_')
marker=$markers/$key
# `ln` creates the marker with the time in it; it fails if the marker exists or
# the file system has no hard links.
tmp=$markers/.$$.tmp
# A stopped process with the same PID can leave this as a link to a marker.
rm -f "$tmp" 2>/dev/null
{ printf '%s\n' "$now" >"$tmp"; } 2>/dev/null || emit
if ln "$tmp" "$marker" 2>/dev/null; then
  rm -f "$tmp" 2>/dev/null
  emit
fi
# The time that a file holds, or 0 when it holds no valid time.
stored() {
  value=$(cat "$1" 2>/dev/null)
  case $value in '' | *[!0-9]* | 0?*) value=0 ;; esac
  printf '%s' "$value"
}
# The age is from 0 to 10 seconds. `date` runs after the time was read, so a time
# that another process wrote during this run does not give a negative age.
recent() {
  age=$(($(date +%s 2>/dev/null) - $1))
  [ "$age" -ge 0 ] && [ "$age" -le 10 ]
}
before=$(stored "$marker")
if recent "$before"; then
  rm -f "$tmp" 2>/dev/null
  exit 0
fi
# The claim name holds the old time, so only one process can create it.
claim=$marker.$before
if ln "$tmp" "$claim" 2>/dev/null; then
  mv -f "$tmp" "$marker" 2>/dev/null
  emit
fi
if [ -e "$claim" ]; then
  if recent "$(stored "$claim")"; then
    rm -f "$tmp" 2>/dev/null
    exit 0
  fi
  # An old claim: its maker stopped, or this process was delayed over 10 seconds.
  mv -f "$tmp" "$marker" 2>/dev/null
fi
rm -f "$tmp" 2>/dev/null
emit
