#!/bin/sh
# E0 of M7: the spec side of the notes sample with real models, on a copy, from its approved brief to four frozen IR files.
#
#   scripts/e0.sh prepare <folder> [--budget <usd>]   the copy: the approved brief, no IR, no approval after G1, a simulated signer
#   scripts/e0.sh <folder> <sherpa command...>        runs one sherpa command in the copy, timed, and notes it in e0-steps.log
#
# The models are the copy's (.sherpa/config.yaml), called through its provider: real calls, counted at API prices.
# `--budget` is the run's cap (budgets.run, default 25 dollars); the caps per IR and per gate are raised with it,
# so that the run cap is the one that stops. The signer is the simulated one of M6b: it signs only what a person said
# to approve, and every record it signs says by: simulated-owner. The repository's sample is not touched.
set -eu
REPO=$(cd "$(dirname "$0")/.." && pwd)
SHERPA="${SHERPA:-node $REPO/node_modules/tsx/dist/cli.mjs $REPO/src/cli/main.ts}"
usage() { echo "usage: scripts/e0.sh prepare <folder> [--budget <usd>] | scripts/e0.sh <folder> <sherpa command...>" >&2; exit 2; }
[ $# -ge 2 ] || usage

if [ "$1" = "prepare" ]; then
  WORK="$2"; shift 2
  BUDGET=25
  while [ $# -gt 0 ]; do
    case "$1" in
      --budget) BUDGET="$2"; shift 2 ;;
      *) usage ;;
    esac
  done
  [ -e "$WORK" ] && { echo "$WORK exists; E0 starts from a new folder" >&2; exit 2; }
  mkdir -p "$WORK"
  cp -R "$REPO/examples/notes/." "$WORK"
  rm -rf "$WORK/.sherpa/cache" "$WORK/generated"
  # The signer first, while the port is there to give its role; it ratifies the approvals made before M6a, the brief's among them.
  KEY=$($SHERPA approvers simulate --root "$WORK" | tee /dev/stderr | sed -n 's/^simulated-owner signs here with \(.*\) (.*/\1/p')
  # Q-1 of the sample's brief parks every IR from 2026-12-24 unless answered (S0-15, 0174): the owner's answer of 14 December (T3).
  $SHERPA question close notes Q-1 --answer "No, archived notes are not shown anywhere." --key "$KEY" --root "$WORK" >/dev/null
  # Back to the approved brief: no IR file and nothing made from one.
  for made in ir views findings tests reports runs policy questions strings; do rm -rf "$WORK/.sherpa/$made"; done
  find "$WORK/.sherpa/approvals" -name '*.yaml' ! -name 'G1-*' -delete
  IR=$(awk "BEGIN { print $BUDGET / 2 }"); GATE=$(awk "BEGIN { print $BUDGET / 4 }")
  sed -i.bak "s/^budgets: .*/budgets: {run: $BUDGET, ir: $IR, gate: $GATE}/" "$WORK/.sherpa/config.yaml" && rm "$WORK/.sherpa/config.yaml.bak"
  grep '^budgets' "$WORK/.sherpa/config.yaml"
  $SHERPA gate run G1 notes --root "$WORK"
  echo "E0 copy ready in $WORK"
  exit 0
fi

WORK="$1"; shift
START=$(date +%s)
set +e
$SHERPA "$@" --root "$WORK"
CODE=$?
set -e
echo "$(date -u +%Y-%m-%dT%H:%M:%SZ) $(( $(date +%s) - START ))s exit $CODE: sherpa $*" >> "$WORK/e0-steps.log"
exit $CODE
