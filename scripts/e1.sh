#!/bin/sh
# E1 of M8 (plan 4.2): changes made by hand to the notes sample's generated code, backported into the IR, on a copy.
#
#   scripts/e1.sh prepare <folder> [--budget <usd>]     the copy: the sample with its four frozen files and its generated code,
#                                                       a git repository at that base, a simulated signer
#   scripts/e1.sh <folder> change <patch> [--target ios] [--intent <one line>] [--blind]
#                                                       applies the expert's patch to the copy's code and opens a change with its diff
#   scripts/e1.sh <folder> <step> <args...>             one step of scripts/e1.ts (read, answer, intent, scenarios, packet,
#                                                       behavior, revise, check, resolve, decide, show, transcribe, expect, table)
#   scripts/e1.sh <folder> sherpa <command...>          any sherpa command in the copy (gate, ir freeze, generate --cold, ...)
#   scripts/e1.sh <folder> reset                        the code back to the base commit, for the next change
#
# Every step is timed and noted in <folder>/e1-steps.log; the model calls of a change run under its ID, so its cost is the run
# log of that ID (scripts/e1.sh <folder> table). The expectations held aside are never put in the copy before the change's IR
# is frozen. The models are the copy's, called through its provider: real calls, counted at API prices. The repository's
# sample is not touched.
set -eu
REPO=$(cd "$(dirname "$0")/.." && pwd)
TSX="node $REPO/node_modules/tsx/dist/cli.mjs"
SHERPA="${SHERPA:-$TSX $REPO/src/cli/main.ts}"
usage() { echo "usage: scripts/e1.sh prepare <folder> [--budget <usd>] | scripts/e1.sh <folder> change <patch> [...] | scripts/e1.sh <folder> <step> ..." >&2; exit 2; }
[ $# -ge 2 ] || usage

if [ "$1" = "prepare" ]; then
  WORK="$2"; shift 2
  BUDGET=10
  while [ $# -gt 0 ]; do
    case "$1" in
      --budget) BUDGET="$2"; shift 2 ;;
      *) usage ;;
    esac
  done
  [ -e "$WORK" ] && { echo "$WORK exists; E1 starts from a new folder" >&2; exit 2; }
  mkdir -p "$WORK"
  cp -R "$REPO/examples/notes/." "$WORK"
  rm -rf "$WORK/.sherpa/cache" "$WORK/.sherpa/runs"
  # The signer of M6b: it signs only what a person said to approve, and every record it signs says by: simulated-owner.
  KEY=$($SHERPA approvers simulate --root "$WORK" | sed -n 's/^simulated-owner signs here with \(.*\) (.*/\1/p')
  echo "$KEY" > "$WORK/.e1-key"
  # Q-1 of the sample's brief parks every IR from 2026-12-24 unless answered (S0-15, 0174): the owner's answer of 14 December (T3).
  $SHERPA question close notes Q-1 --answer "No, archived notes are not shown anywhere." --key "$KEY" --root "$WORK" >/dev/null
  # The caps of a change (6.2): soft asks, hard stops. The run cap is raised with them.
  sed -i.bak "s/^budgets: .*/budgets: {run: $BUDGET, ir: $BUDGET, gate: $BUDGET, change: {soft: 3.8, hard: 6.8, softHighRisk: 5.3, hardHighRisk: 8.3}}/" "$WORK/.sherpa/config.yaml" && rm "$WORK/.sherpa/config.yaml.bak"
  ( cd "$WORK" && git init -q && git add -A && git -c user.name=e1 -c user.email=e1@localhost commit -qm "E1 base: the sample frozen" )
  echo "E1 copy ready in $WORK (signer key in $WORK/.e1-key)"
  exit 0
fi

WORK="$1"; shift
STEP="$1"; shift
[ -f "$WORK/.e1-key" ] && export SHERPA_E1_KEY="$(cat "$WORK/.e1-key")"
START=$(date +%s)
set +e
case "$STEP" in
  change)
    PATCH="$1"; shift
    TARGET=ios
    REST=""
    while [ $# -gt 0 ]; do
      case "$1" in
        --target) TARGET="$2"; shift 2 ;;
        --intent) REST="$REST --intent"; INTENT="$2"; shift 2 ;;
        --blind) REST="$REST --blind"; shift ;;
        *) usage ;;
      esac
    done
    ( cd "$WORK" && git apply "$PATCH" ) || { echo "the patch does not apply to the copy's base" >&2; exit 1; }
    DIFF="$WORK/.e1-diff.patch"
    ( cd "$WORK/generated/$TARGET" && git diff --relative HEAD -- . ) > "$DIFF"
    if [ -n "${INTENT:-}" ]; then
      $TSX "$REPO/scripts/e1.ts" "$WORK" open "$TARGET" "$DIFF" --intent "$INTENT" $(echo "$REST" | sed 's/--intent//')
    else
      $TSX "$REPO/scripts/e1.ts" "$WORK" open "$TARGET" "$DIFF" $REST
    fi
    ;;
  reset)
    ( cd "$WORK" && git checkout -q HEAD -- generated )
    ;;
  sherpa)
    $SHERPA "$@" --root "$WORK"
    ;;
  *)
    $TSX "$REPO/scripts/e1.ts" "$WORK" "$STEP" "$@"
    ;;
esac
CODE=$?
set -e
echo "$(date -u +%Y-%m-%dT%H:%M:%SZ) $(( $(date +%s) - START ))s exit $CODE: $STEP $*" >> "$WORK/e1-steps.log"
exit $CODE
