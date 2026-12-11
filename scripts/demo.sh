#!/bin/sh
# The whole of sherpa on the notes sample: from the recorded interview to G4 complete on iOS and Android.
#
#   scripts/demo.sh --by "<your name>" [--keep <folder>]
#
# It works on a copy of examples/notes in a temporary folder; the sample in the repository is not touched.
# No model is called. The spec side replays examples/notes/fixtures/recording.yaml, the answers of a stand-in
# for the models, which also passes the reviews of the code at G3. The code side takes the files models wrote from the generated trees of the repository, by the
# hash of their inputs, and everything else is written by programs. The build and the tests are real: Xcode with
# an iOS simulator, a JDK and Gradle, as examples/notes/.sherpa/config.yaml names them under adapters.
# The approvals are recorded in the copy under the name you give: running this script is you approving there.
set -e
BY=""; WORK=""
while [ $# -gt 0 ]; do
  case "$1" in
    --by) BY="$2"; shift 2 ;;
    --keep) WORK="$2"; shift 2 ;;
    *) echo "usage: scripts/demo.sh --by \"<your name>\" [--keep <folder>]" >&2; exit 2 ;;
  esac
done
[ -n "$BY" ] || { echo "usage: scripts/demo.sh --by \"<your name>\" [--keep <folder>]" >&2; exit 2; }
REPO=$(cd "$(dirname "$0")/.." && pwd)
[ -n "$WORK" ] && mkdir -p "$WORK" || WORK=$(mktemp -d)
cp -R "$REPO/examples/notes/." "$WORK"
# Back to the beginning: no brief, no IR file, no approval, no generated code.
for made in ir views briefs approvals findings tests reports runs cache; do rm -rf "$WORK/.sherpa/$made"; done
rm -rf "$WORK/generated"
SHERPA="${SHERPA:-node $REPO/node_modules/tsx/dist/cli.mjs $REPO/src/cli/main.ts}"
sherpa() { echo; echo "\$ sherpa $*"; $SHERPA "$@" --root "$WORK"; }
IRS="notes.domain notes.note-store notes.feature notes.app"

# Spec side: interview, brief, G1, IR files, G2 and freeze.
export SHERPA_RECORDING=fixtures/recording.yaml
sherpa interview notes --fixture "$WORK/fixtures/interview.yaml"
sherpa gate run G1 notes || [ $? -eq 3 ]
sherpa approve G1 notes --by "$BY"
sherpa ir write notes
for ir in $IRS; do
  sherpa gate run G2 $ir || [ $? -eq 3 ]
  sherpa approve G2 $ir --by "$BY"
  sherpa ir freeze $ir
done

# Code side: generate, G3 for each IR on each target, then G4 on the composition.
for target in ios android; do
  sherpa generate --target $target --reuse "$REPO/examples/notes/generated/$target"
  for ir in $IRS; do
    sherpa gate run G3 $ir --target $target || [ $? -eq 3 ]
    sherpa approve G3 $ir --target $target --by "$BY"
  done
done
sherpa gate run G4 notes.app
sherpa status
echo; echo "G4 is complete on both targets. The result is in $WORK"
