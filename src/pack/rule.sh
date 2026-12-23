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
      path=$(printf '%s' "$root/rules/$name" | LC_ALL=C tr -d '\001-\037' |
        sed 's/[\\"]/\\&/g')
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

# The client loads the rule from a file that `upskill add` wrote.
case $client in
  claude)
    project=${CLAUDE_PROJECT_DIR:-${cwd:-.}}
    [ -f "$project/.claude/rules/$name.md" ] && exit 0
    [ -n "$HOME" ] && [ -f "$HOME/.claude/rules/$name.md" ] && exit 0
    ;;
  copilot)
    if [ "$event" = session-start ]; then
      project=${COPILOT_PROJECT_DIR:-${cwd:-.}}
      [ -f "$project/.github/instructions/$name.instructions.md" ] && exit 0
      [ -n "$HOME" ] &&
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
{ [ -d "$markers" ] && [ ! -L "$markers" ] && [ -O "$markers" ]; } || emit
key=$(printf '%s' "$session-$event-$source-$agent-$name-$hash" |
  LC_ALL=C tr -c 'A-Za-z0-9._-' '_')
marker=$markers/$key
# `ln` creates the marker in one step with the time in it, or fails if it exists.
tmp=$markers/.$$.tmp
{ printf '%s\n' "$now" >"$tmp"; } 2>/dev/null || emit
if ln "$tmp" "$marker" 2>/dev/null; then
  rm -f "$tmp" 2>/dev/null
  emit
fi
before=$(cat "$marker" 2>/dev/null)
case $before in '' | *[!0-9]*) before=0 ;; esac
if [ $((now - before)) -le 10 ]; then
  rm -f "$tmp" 2>/dev/null
  exit 0
fi
# The claim name holds the old time, so only one process can create it.
claim=$marker.$before
if ln "$tmp" "$claim" 2>/dev/null; then
  mv -f "$tmp" "$marker" 2>/dev/null
  emit
fi
rm -f "$tmp" 2>/dev/null
# An old claim is from a process that stopped before it replaced the marker.
claimed=$(cat "$claim" 2>/dev/null)
case $claimed in '' | *[!0-9]*) emit ;; esac
[ $((now - claimed)) -le 10 ] && exit 0
emit
