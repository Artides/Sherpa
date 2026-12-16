# Writes diff/cases/c1/sample.cases.yaml: corpus C1 of the differential harness (S7-H), every read on the sample, as text and as
# JSON, and the usage errors. Run again when a read command is added: python3 diff/gen-c1.py
import json

irs = ["notes.domain", "notes.note-store", "notes.feature", "notes.app"]
reads = [("status", ["status"]), ("workspace", ["workspace"]), ("ir-check", ["ir", "check"]), ("ir-graph", ["ir", "graph"]), ("drift", ["drift"]), ("drift-ios", ["drift", "--target", "ios"]),
         ("ir-replay", ["ir", "replay"]), ("replay", ["replay"]), ("inbox", ["inbox", "list"]), ("approvers", ["approvers", "list"]), ("hand", ["hand", "list"]),
         ("release-show", ["release", "show"]), ("release-propose", ["release", "propose"]), ("delivery", ["delivery", "show"]), ("metrics", ["metrics"]),
         ("eval-check", ["eval", "--check"]), ("eval-blocked", ["eval", "--blocked"]), ("flow-show", ["flow", "show"])]
for t in ["ios", "android"]:
    reads += [(f"plan-{t}", ["generate", "--target", t, "--plan"]), (f"target-show-{t}", ["target", "show", t]), (f"target-check-{t}", ["target", "check", t]),
              (f"app-facts-{t}", ["app", "facts", "notes.app", "--target", t]), (f"library-surface-{t}", ["library", "surface", "notes.app", "--target", t]),
              (f"policy-g3-{t}", ["policy", "show", "notes.feature", "--gate", "G3", "--target", t])]
for ir in irs:
    s = ir.split(".")[1]
    reads += [(f"graph-{s}", ["ir", "graph", ir]), (f"read-{s}", ["ir", "read", ir]), (f"read-md-{s}", ["ir", "read", ir, "--view", "markdown"]),
              (f"replay-{s}", ["ir", "replay", ir]), (f"policy-{s}", ["policy", "show", ir]), (f"findings-g2-{s}", ["finding", "list", "G2", ir])]
reads += [("vectors-feature", ["ir", "vectors", "notes.feature"]), ("vectors-store", ["ir", "vectors", "notes.note-store"]), ("views-feature", ["ir", "views", "notes.feature"]),
          ("refs-note", ["ir", "refs", "notes.domain", "Note"]), ("refs-status", ["ir", "refs", "notes.domain", "NoteStatus"]), ("refs-savenew", ["ir", "refs", "notes.feature", "saveNew"]),
          ("refs-noteedit", ["ir", "refs", "notes.feature", "NoteEdit"]), ("refs-list", ["ir", "refs", "notes.note-store", "list"]), ("refs-missing", ["ir", "refs", "notes.feature", "NoSuchThing"]),
          ("file-read-config", ["file", "read", ".sherpa/config.yaml"]), ("file-read-ir", ["file", "read", ".sherpa/ir/notes.feature.yaml"]),
          ("file-read-missing", ["file", "read", "no/such.file"]), ("file-read-outside", ["file", "read", "../outside"]),
          ("flow-preview-rename", ["flow", "preview", "--ir", "notes.feature", "--rename", "NotEditable=ReadOnly"])]
cases = []
for name, words in reads:
    cases.append({"id": f"c1/{name}", "about": "a read on the sample", "steps": [{"cli": words}]})
    cases.append({"id": f"c1/{name}-json", "about": "a read on the sample, as JSON", "steps": [{"cli": words + ["--json"]}]})
for name, words in [("help", ["--help"]), ("no-command", []), ("unknown-command", ["frobnicate"]), ("missing-argument", ["ir", "refs"]), ("unknown-ir", ["ir", "read", "notes.nothing"]),
                    ("bad-target", ["generate", "--target", "windows", "--plan"]), ("now-refused-without-recording", ["status", "--now", "2026-12-10"])]:
    cases.append({"id": f"c1/{name}", "about": "what a person reads when the command is not right", "steps": [{"cli": words}]})
with open("diff/cases/c1/sample.cases.yaml", "w") as f:
    f.write("# Corpus C1 (S7-H): every read on the sample. Written by diff/gen-c1.py; do not edit by hand.\n")
    for c in cases:
        f.write(f"- {json.dumps(c)}\n")
print(len(cases), "cases")

# The same reads over JSON-RPC (sherpa serve on stdio): each method alone, then all on one connection.
rpc = [("status", {}), ("workspace.state", {}), ("ir.check", {}), ("ir.graph", {}), ("ir.replay", {}), ("drift.check", {}), ("replay.run", {}),
       ("inbox.list", {}), ("approvers.list", {}), ("hand.list", {}), ("release.show", {}), ("release.propose", {}), ("delivery.show", {}), ("metrics", {}),
       ("eval.check", {}), ("eval.blocked", {}), ("flow.show", {}), ("target.show", {}), ("rpc.methods", {}), ("rpc.describe", {}),
       ("generate.plan", {"target": "ios"}), ("generate.plan", {"target": "android"}), ("app.facts", {"app": "notes.app", "target": "ios"}),
       ("library.surface", {"app": "notes.app", "target": "android"}), ("ir.read", {"id": "notes.feature"}), ("ir.refs", {"id": "notes.domain", "element": "Note"}),
       ("ir.vectors", {"id": "notes.feature"}), ("ir.views", {"id": "notes.feature"}), ("policy.show", {"ir": "notes.feature"}),
       ("policy.showG3", {"ir": "notes.feature", "target": "ios"}), ("finding.list", {"gate": "G2", "artifact": "notes.feature"}),
       ("file.read", {"path": ".sherpa/config.yaml"}), ("file.read", {"path": "../outside"}), ("flow.preview", {"ir": "notes.feature", "refactor": {"kind": "rename", "element": "NotEditable", "to": "ReadOnly"}}),
       ("flow.status", {"id": "CH-404"}), ("no.such.method", {})]
extra = []
for i, (method, params) in enumerate(rpc):
    extra.append({"id": f"c1/rpc-{i:02d}-{method}", "about": "a read over JSON-RPC", "steps": [{"rpc": [{"method": method, "params": params}]}]})
extra.append({"id": "c1/rpc-all-on-one-connection", "about": "every read over one connection, in order", "steps": [{"rpc": [{"method": m, "params": p} for m, p in rpc]}]})
with open("diff/cases/c1/sample.cases.yaml", "a") as f:
    for c in extra:
        f.write(f"- {json.dumps(c)}\n")
print(len(extra), "RPC cases")
