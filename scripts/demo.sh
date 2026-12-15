#!/bin/sh
# The spec side of sherpa on the notes sample, as flow A runs it: from the recorded interview to the flow's green light.
#
#   scripts/demo.sh [--keep <folder>]
#
# It works on a copy of examples/notes in a temporary folder; the sample in the repository is not touched. No model is
# called: the answers come from examples/notes/fixtures/recording.yaml, the answers of a stand-in for the models. The person's
# acts are the demo's: it answers the interviewer from fixtures/interview.yaml and confirms the brief. It stops where the flow
# asks for its packet of the green light, whose code side (generate, G3 on both targets) needs the models or the platform
# tools (decision 0183: the green light is the flow's one approval, and after it only programs run).
set -e
WORK=""
while [ $# -gt 0 ]; do
  case "$1" in
    --keep) WORK="$2"; shift 2 ;;
    *) echo "usage: scripts/demo.sh [--keep <folder>]" >&2; exit 2 ;;
  esac
done
REPO=$(cd "$(dirname "$0")/.." && pwd)
[ -n "$WORK" ] && mkdir -p "$WORK" || WORK=$(mktemp -d)
cp -R "$REPO/examples/notes/." "$WORK"
# Back to the beginning: no brief, no IR file, no approval, no verdict, no flow, no generated code.
for made in ir views briefs approvals verdicts findings tests reports runs cache changes; do rm -rf "$WORK/.sherpa/$made"; done
rm -rf "$WORK/generated"
export SHERPA_RECORDING=fixtures/recording.yaml
# A settings folder of this run, never yours.
export SHERPA_HOME="$(mktemp -d)/home"
SHERPA="${SHERPA:-node $REPO/node_modules/tsx/dist/cli.mjs $REPO/src/cli/main.ts}"
sherpa() { echo; echo "\$ sherpa $*"; $SHERPA "$@" --root "$WORK"; }
# A field of the flow's status, read as JSON.
field() { $SHERPA flow status "$1" --root "$WORK" --json 2>/dev/null | node -e "let s='';process.stdin.on('data',(d)=>(s+=d)).on('end',()=>{const j=JSON.parse(s);const v=($2);console.log(v===undefined||v===null?'':v)})"; }
answer() { node -e "const y=require('$REPO/node_modules/yaml');const f=y.parse(require('fs').readFileSync('$WORK/fixtures/interview.yaml','utf8'));console.log(($1)<f.answers.length?f.answers[$1]:'')"; }

REQUEST=$(node -e "const y=require('$REPO/node_modules/yaml');console.log(y.parse(require('fs').readFileSync('$WORK/fixtures/interview.yaml','utf8')).request)")
sherpa flow create notes --request "$REQUEST"
ID=CH-1
N=0
while :; do
  NEXT=$(field $ID 'j.next')
  WHAT=$(field $ID 'j.waiting&&j.waiting.what')
  ACT=$(field $ID 'j.waiting&&j.waiting.act')
  if [ "$ACT" = "question.close" ]; then
    # A question of the brief still open closes before the green light (S2-04): the demo takes its default.
    SUBJECT=$(field $ID 'j.waiting.subject')
    for Q in $(field $ID "j.waiting.questions.map((q)=>q.id).join(' ')"); do sherpa question close "$SUBJECT" "$Q"; done
  elif [ "$WHAT" = "answer" ]; then
    sherpa flow answer $ID "$(answer $N)"; N=$((N + 1))
  elif [ "$WHAT" = "confirm" ]; then
    sherpa flow confirm $ID "$(field $ID 'j.waiting.packet')"
  elif [ "$NEXT" = "green-light-packet" ] || [ -z "$NEXT" ]; then
    break
  else
    sherpa flow next $ID || [ $? -eq 3 ]
  fi
done
sherpa ir check
sherpa flow status $ID || [ $? -eq 3 ]
echo; echo "The flow waits for its green light's packet. The result is in $WORK"
