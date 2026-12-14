#!/bin/sh
# The spec side of sherpa on the notes sample, from the interview fixture to four frozen IR files.
# It works on a copy of examples/notes in a temporary folder and calls no model: the answers come from
# the recording in examples/notes/fixtures/recording.yaml, which a stand-in for the models produced.
# The sample in the repository is frozen and has generated code; the copy starts again from the interview.
set -e
REPO=$(cd "$(dirname "$0")/.." && pwd)
WORK=$(mktemp -d)
cp -R "$REPO/examples/notes/." "$WORK"
for made in ir views briefs approvals findings tests reports runs cache; do rm -rf "$WORK/.sherpa/$made"; done
rm -rf "$WORK/generated"
export SHERPA_RECORDING=fixtures/recording.yaml
SHERPA="node $REPO/node_modules/tsx/dist/cli.mjs $REPO/src/cli/main.ts"
sherpa() { echo; echo "\$ sherpa $*"; $SHERPA "$@" --root "$WORK"; }
PERSON="sample developer"
# Approvals are signed with SSH keys (decision 0046). The demo makes a throwaway key for this run, lists it as the owner and
# platform expert of both targets in the copy's approvers file, trusts that file in a settings folder of this run (never
# yours), and ratifies the G0 baseline the sample holds from before M6a. Your own keys and settings are not touched.
KEYS=$(mktemp -d)
export SHERPA_HOME="$KEYS/home"
KEY="$KEYS/demo"
ssh-keygen -q -t ed25519 -N "" -C "sherpa demo" -f "$KEY"
printf -- '- id: demo\n  name: "%s"\n  key: "%s"\n  roles: [owner, "platform-expert:ios", "platform-expert:android"]\n' "$PERSON" "$(cat "$KEY.pub")" > "$KEYS/people.yaml"
sherpa approvers sign "$KEYS/people.yaml" --key "$KEY"
sherpa approvers trust
sherpa approvals ratify --key "$KEY"
# Approving is two steps: read the packet the gate shows, then approve that packet by its hash.
approve() {
  H=$($SHERPA gate packet "$@" --root "$WORK" --json | node -e 'let s="";process.stdin.on("data",(d)=>(s+=d)).on("end",()=>console.log(JSON.parse(s).packetHash))') || true
  sherpa gate approve "$@" --packet "$H" --key "$KEY"
}

sherpa interview notes --fixture "$WORK/fixtures/interview.yaml"
sherpa gate run G1 notes || [ $? -eq 3 ]
approve G1 notes
sherpa ir write notes
sherpa scenario propose notes.feature
for ir in notes.domain notes.note-store notes.feature notes.app; do
  sherpa gate run G2 $ir || [ $? -eq 3 ]
  approve G2 $ir
  sherpa ir freeze $ir
done
sherpa ir check
sherpa status
echo; echo "The result is in $WORK"
