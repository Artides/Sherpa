#!/bin/sh
# The whole of sherpa on the notes sample: from the recorded interview to G4 complete on iOS and Android.
#
#   scripts/demo.sh --by "<your name>" [--keep <folder>]
#
# It works on a copy of examples/notes in a temporary folder; the sample in the repository is not touched.
# No model is called. The spec side replays examples/notes/fixtures/recording.yaml, the answers of a stand-in
# for the models, which also passes the reviews of the code at G3. The code side takes the files models wrote from the generated trees of the repository, by the
# hash of their inputs, and everything else is written by programs. The build and the tests are real: Xcode with
# an iOS simulator, a JDK and Gradle. The simulator is a value of your machine: SHERPA_IOS_DESTINATION, e.g.
# "platform=iOS Simulator,name=iPhone 18 Pro"; the copy's config gets it, never the repository's.
# The approvals are signed in the copy with a key made for this run, listed under the name you give.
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
[ -n "${SHERPA_IOS_DESTINATION:-}" ] || { echo "set SHERPA_IOS_DESTINATION to the simulator to build on, e.g. \"platform=iOS Simulator,name=iPhone 18 Pro\"" >&2; exit 2; }
REPO=$(cd "$(dirname "$0")/.." && pwd)
[ -n "$WORK" ] && mkdir -p "$WORK" || WORK=$(mktemp -d)
cp -R "$REPO/examples/notes/." "$WORK"
# Back to the beginning: no brief, no IR file, no approval, no generated code.
for made in ir views briefs approvals findings tests reports runs cache; do rm -rf "$WORK/.sherpa/$made"; done
rm -rf "$WORK/generated"
node -e 'const f=process.argv[1],d=process.argv[2],fs=require("fs");fs.writeFileSync(f,fs.readFileSync(f,"utf8").replace(/^adapters:\n/m,`adapters:\n  ios:\n    destination: ${JSON.stringify(d)}\n`))' "$WORK/.sherpa/config.yaml" "$SHERPA_IOS_DESTINATION"
SHERPA="${SHERPA:-node $REPO/node_modules/tsx/dist/cli.mjs $REPO/src/cli/main.ts}"
sherpa() { echo; echo "\$ sherpa $*"; $SHERPA "$@" --root "$WORK"; }
IRS="notes.domain notes.note-store notes.feature notes.app"
PERSON="$BY"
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

# Spec side: interview, brief, G1, IR files, G2 and freeze.
export SHERPA_RECORDING=fixtures/recording.yaml
sherpa interview notes --fixture "$WORK/fixtures/interview.yaml"
sherpa gate run G1 notes || [ $? -eq 3 ]
approve G1 notes
sherpa ir write notes
sherpa scenario propose notes.feature
for ir in $IRS; do
  sherpa gate run G2 $ir || [ $? -eq 3 ]
  approve G2 $ir
  sherpa ir freeze $ir
done

# Code side: generate, G3 for each IR on each target, then G4 on the composition.
for target in ios android; do
  sherpa generate --target $target --reuse "$REPO/examples/notes/generated/$target"
  for ir in $IRS; do
    sherpa gate run G3 $ir --target $target || [ $? -eq 3 ]
    approve G3 $ir --target $target
  done
done
sherpa gate run G4 notes.app
sherpa status
echo; echo "G4 is complete on both targets. The result is in $WORK"
