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
sherpa() { echo; echo "\$ sherpa $*"; node "$REPO/node_modules/tsx/dist/cli.mjs" "$REPO/src/cli/main.ts" "$@" --root "$WORK"; }

sherpa interview notes --fixture "$WORK/fixtures/interview.yaml"
sherpa gate run G1 notes || [ $? -eq 3 ]
sherpa approve G1 notes --by "sample developer"
sherpa ir write notes
for ir in notes.domain notes.note-store notes.feature notes.app; do
  sherpa gate run G2 $ir || [ $? -eq 3 ]
  sherpa approve G2 $ir --by "sample developer"
  sherpa ir freeze $ir
done
sherpa ir check
sherpa status
echo; echo "The result is in $WORK"
