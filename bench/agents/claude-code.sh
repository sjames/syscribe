#!/bin/bash
# Benchmark agent for bench/run.py: Claude Code in print mode.
#
#   run.py --results /tmp/bench --run sonnet --agent-cmd 'bench/agents/claude-code.sh claude-sonnet-5-5'
#
# The prompt arrives on stdin; the model is written into $PWD. The agent must not see the
# reference models, so: syscribe is copied to a neutral directory (its path would otherwise
# point at this repository), reads of the repository are denied, no MCP server is loaded, and
# every tool call is logged as stream-json so run.py can flag a task whose log mentions the
# task folders (`contaminated`).
set -euo pipefail
model="${1:?usage: claude-code.sh <model-id>}"
repo="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
bin="${SYSCRIBE:-}"
if [ -z "$bin" ]; then
  for c in "$repo/target/release/syscribe" "$repo/target/debug/syscribe"; do
    if [ -x "$c" ] && { [ -z "$bin" ] || [ "$c" -nt "$bin" ]; }; then bin="$c"; fi
  done
fi
[ -x "$bin" ] || { echo "claude-code.sh: no syscribe binary" >&2; exit 2; }
tooldir="$(mktemp -d)"
trap 'rm -rf "$tooldir"' EXIT
cp "$bin" "$tooldir/syscribe"
export PATH="$tooldir:$PATH"
claude -p --model "$model" --strict-mcp-config --permission-mode acceptEdits \
  --output-format stream-json --verbose \
  --allowedTools "Read" "Write" "Edit" "Glob" "Grep" "Bash(syscribe:*)" "Bash(ls:*)" "Bash(mkdir:*)" \
  --disallowedTools "Read(/$repo/**)" "Grep(/$repo/**)" "Glob(/$repo/**)" "Edit(/$repo/**)" "Write(/$repo/**)"
