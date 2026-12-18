//! E01 through its flow (08): Verify, the judge's question, the policy at staging, the staged
//! green-light packet, the one green light, the apply and `done`; with the failures after the
//! green light (E08) and the failpoints of the new steps. Tool runs come from a stand-in for
//! recordings, model answers from the authored answers; nothing reaches a model, Xcode or Gradle.

#![expect(clippy::unwrap_used, reason = "integration tests fail by panicking")]

mod flow_support;
mod g2_support;
mod interview_support;
mod write_support;

use std::collections::BTreeSet;

use sherpa_base::Hash;
use sherpa_engine::flow::{self, Outcome, Source, State};
use sherpa_engine::gate::{Gate, records};
use sherpa_engine::interview::status::Phase;
use sherpa_engine::interview::{Act, InterviewError, Next, Ran, exit_of};
use sherpa_ir::project::Snapshot;

use flow_support::{Flow, TARGETS, project_files};
use interview_support::AUTHOR;

/// The eight files of Lend, in freeze order: kind order, providers first (the loans feature
/// requires the reminders feature).
const FREEZE_ORDER: [&str; 8] = [
    "lend.domain",
    "lend.clock",
    "lend.contacts",
    "lend.loan-store",
    "lend.reminders",
    "lend.friends",
    "lend.loans",
    "lend.app",
];

/// The act the frozen copy of `ir` names.
fn frozen_act(f: &Flow, ir: &str) -> String {
    let snapshot = Snapshot::read(f.root()).unwrap();
    let (_, entry) = snapshot.frozen[ir].last_key_value().unwrap();
    entry.ir.header().frozen.as_ref().unwrap().act.clone()
}

fn approvals(f: &Flow) -> Vec<flow::green::Approval> {
    flow::green::all(f.root())
}

/// E01 run to `done`, with its packet's hash.
fn done() -> (Flow, Hash) {
    let f = Flow::e01();
    let packet = f.to_packet();
    f.green_light(&packet);
    let st = f.run();
    assert_eq!(st.phase, Phase::Done, "{st:?}");
    (f, packet)
}

// spec: FS-FLOW-71, FS-FLOW-37, FS-FLOW-10
#[test]
fn fs_flow_71_e01_end_to_end() {
    let (f, _) = done();
    let record = f.record();
    assert_eq!(record.state, State::Done);
    assert_eq!(record.attempts.len(), 1);
    assert_eq!(record.attempts[0].outcome, Some(Outcome::Applied));
    // The phases passed, from the record's steps (FS-FLOW-10).
    let mut phases: Vec<Phase> = Vec::new();
    for s in &record.steps {
        if phases.last() != Some(&s.phase) {
            phases.push(s.phase);
        }
    }
    assert_eq!(
        phases,
        [
            Phase::Interview,
            Phase::Ir,
            Phase::G2,
            Phase::GreenLight,
            Phase::Apply
        ],
    );
    // The eight files frozen at 0.1.0, both generated trees, one approval, one G3 verdict per
    // file and target.
    let snapshot = Snapshot::read(f.root()).unwrap();
    for ir in FREEZE_ORDER {
        let versions = snapshot.frozen.get(ir).unwrap();
        assert_eq!(
            versions.keys().map(ToString::to_string).collect::<Vec<_>>(),
            ["0.1.0"],
            "{ir}"
        );
    }
    for t in TARGETS {
        assert!(
            f.root().join(format!(".sherpa/locks/{t}.json")).exists(),
            "{t}"
        );
        assert!(f.root().join(format!("generated/{t}")).is_dir(), "{t}");
    }
    assert_eq!(approvals(&f).len(), 1);
    // Each frozen file is the reference Lend's, judge exchange included (FS-APP-32).
    for ir in FREEZE_ORDER {
        let (_, entry) = snapshot.frozen[ir].last_key_value().unwrap();
        let mut got = entry.data.clone();
        let mut want = write_support::fixture_data(ir);
        for d in [&mut got, &mut want] {
            let o = d.as_object_mut().unwrap();
            o.remove("status");
            o.remove("frozen");
        }
        assert_eq!(got, want, "{ir}");
    }
    // A done flow takes no step and no act (FS-FLOW-37).
    let (ran, st) = f.next().unwrap();
    assert_eq!(ran, Ran::Waits);
    assert!(st.next.is_none() && st.waiting.is_none());
    // No staging copy is left.
    assert!(!f.root().join(flow::stage::copy_dir(&f.id())).exists());
}

// spec: FS-FLOW-31, FS-FLOW-77
#[test]
fn fs_flow_31_one_record_per_attempt() {
    let f = Flow::e01();
    let packet = f.to_packet();
    let before = std::fs::read_dir(f.root().join(".sherpa/approvals")).map_or(0, Iterator::count);
    f.green_light(&packet);
    let all = approvals(&f);
    assert_eq!(all.len(), before + 1);
    let a = &all[0];
    assert_eq!(a.flow, f.id());
    assert_eq!(a.packet, packet);
    assert_eq!(
        a.irs.iter().map(|n| n.ir.as_str()).collect::<Vec<_>>(),
        FREEZE_ORDER
    );
    assert!(a.irs.iter().all(|n| n.version == "0.1.0"));
    assert_eq!(a.code.len(), 16, "{:?}", a.code.keys());
    assert_eq!(a.targets, TARGETS);
    // The act is the person's, on the packet's hash.
    assert_eq!(a.act.hash, packet);
    // The record names the green light; giving it again changes nothing.
    assert_eq!(f.record().attempts[0].green_light, Some(a.id));
    f.green_light(&packet);
    assert_eq!(approvals(&f).len(), 1);
}

// spec: FS-FLOW-32, FS-GATE-40
#[test]
fn fs_flow_32_apply_makes_no_model_call() {
    let f = Flow::e01();
    let packet = f.to_packet();
    f.green_light(&packet);
    let calls = f.w.calls().len();
    let st = f.status();
    assert_eq!(st.next, Some(Next::Apply));
    assert_eq!(st.phase, Phase::Apply);
    let (ran, st) = f.next().unwrap();
    assert_eq!(ran, Ran::Step(Next::Apply));
    assert_eq!(exit_of(&st), 0);
    assert_eq!(st.phase, Phase::Done);
    // The judges are replayed at the apply with zero calls (FS-GATE-40).
    assert_eq!(f.w.calls().len(), calls, "a model call at the apply");
    let gl = approvals(&f)[0].id;
    for ir in FREEZE_ORDER {
        assert_eq!(frozen_act(&f, ir), gl.to_string(), "{ir}");
    }
}

// spec: FS-FLOW-32, FS-GATE-43
#[test]
fn fs_flow_32_verdicts_name_the_green_light() {
    let (f, packet) = done();
    let gl = approvals(&f)[0].id;
    let mut n = 0;
    for t in TARGETS {
        for ir in FREEZE_ORDER {
            let subject = sherpa_engine::gate::g3::subject(ir, t);
            let verdicts = records::verdicts(f.root(), Gate::G3, &subject);
            assert_eq!(verdicts.len(), 1, "{subject}");
            let code = verdicts[0].code.as_ref().unwrap();
            assert_eq!(code.green_light, Some(gl), "{subject}");
            assert_eq!(code.packet, Some(packet), "{subject}");
            n += 1;
        }
    }
    assert_eq!(n, 16);
}

// spec: FS-GATE-43
#[test]
fn fs_gate_43_e01_writes_a_program_verdict_per_ir_and_target() {
    let (f, _) = done();
    let gl = approvals(&f)[0].id;
    let voided = BTreeSet::new();
    for t in TARGETS {
        let lock = sherpa_engine::generate::lock::read(f.root(), t)
            .unwrap()
            .unwrap();
        let snapshot = Snapshot::read(f.root()).unwrap();
        let view = sherpa_engine::generate::view::frozen_view(&snapshot);
        for ir in view.ids_for(t) {
            let pack = &f.packs[t];
            let code = sherpa_engine::generate::write::code_hash(
                f.root(),
                &view.snapshot,
                pack,
                &lock,
                &ir,
            )
            .unwrap();
            let v = sherpa_engine::gate::g3::counting(f.root(), &ir, t, code, &voided)
                .unwrap_or_else(|| panic!("no counting verdict for {ir}@{t}"));
            assert_eq!(v.code.unwrap().green_light, Some(gl));
        }
    }
}

// spec: FS-FLOW-28
#[test]
fn fs_flow_28_staging_leaves_the_project_unchanged() {
    let f = Flow::e01();
    // Up to the staging step, its policy questions answered.
    loop {
        let st = f.run();
        let w = st.waiting.clone();
        if st.next == Some(Next::Stage) {
            break;
        }
        let w = w.unwrap();
        assert!(
            !w.acts.contains(&Act::GreenLight),
            "staged before the test looked"
        );
        let open = sherpa_engine::gate::evaluator::open(f.root(), &f.id()).unwrap();
        if open.iter().any(|e| Some(e.id) == w.finding) {
            f.decide(sherpa_engine::gate::evaluator::YES, Some("It is intended."));
        } else {
            f.decide("change", Some(&g2_support::keyed_judge_answer()));
        }
        let st = f.status();
        if st.next == Some(Next::Stage) && f.record().attempts.is_empty() {
            // The policy runs at staging first: one step to ask it.
            let before = project_files(f.root());
            let (ran, _) = f.next().unwrap();
            assert_eq!(ran, Ran::Step(Next::Stage));
            if f.record().attempts.is_empty() {
                assert!(project_files(f.root()).len() >= before.len());
                continue;
            }
            break;
        }
    }
    if f.record().attempts.first().and_then(|a| a.packet).is_none() {
        let before = project_files(f.root());
        let (ran, _) = f.next().unwrap();
        assert_eq!(ran, Ran::Step(Next::Stage));
        assert_eq!(project_files(f.root()), before, "the project changed");
    }
    let record = f.record();
    let packet = record.attempts[0].packet.unwrap();
    assert!(
        f.root()
            .join(format!(
                ".sherpa/changes/{}/packets/{}.md",
                f.id(),
                packet.short(64)
            ))
            .exists()
    );
    // The copy holds frozen copies of the eight files and both generated trees.
    let copy = f.root().join(flow::stage::copy_dir(&f.id()));
    let in_copy = Snapshot::read(&copy).unwrap();
    for ir in FREEZE_ORDER {
        assert!(in_copy.frozen.contains_key(ir), "{ir}");
    }
    for t in TARGETS {
        assert!(copy.join(format!("generated/{t}")).is_dir(), "{t}");
    }
    // Nothing of it is in the project.
    let snapshot = Snapshot::read(f.root()).unwrap();
    assert!(snapshot.frozen.is_empty());
    assert!(!f.root().join("generated").exists());
}

// spec: FS-FLOW-29, FS-GATE-50
#[test]
fn fs_flow_29_packet_names_versions_and_code_hashes() {
    let f = Flow::e01();
    let hash = f.to_packet();
    let p = flow::packet::read(f.root(), &f.id(), &hash).unwrap();
    assert_eq!(
        p.freezes.iter().map(|x| x.ir.as_str()).collect::<Vec<_>>(),
        FREEZE_ORDER
    );
    assert!(
        p.freezes
            .iter()
            .all(|x| x.version == "0.1.0" && x.level.is_none())
    );
    let snapshot = Snapshot::read(f.root()).unwrap();
    for x in &p.freezes {
        let data = &snapshot.working[&x.ir].data;
        assert_eq!(x.hash, sherpa_ir::hash::content_hash(data).unwrap());
    }
    assert_eq!(p.code.len(), 16);
    let judge = p
        .clarified
        .iter()
        .find(|c| c.source == "judge")
        .unwrap_or_else(|| panic!("{:?}", p.clarified));
    assert_eq!(judge.answer, g2_support::keyed_judge_answer());
    assert!(judge.provenance.contains(AUTHOR));
    assert!(p.clarified.iter().any(|c| c.source == "irWriter"));
    assert!(p.clarified.iter().any(|c| c.source == "harmonise"));
    // What no judge read: the composition (FS-GATE-50).
    assert!(p.unread.get("lend.app").is_some_and(|u| u.composition));
    // The text is in words before its references (07 FS-GATE-50).
    let text = p.text();
    let rule = sherpa_engine::gate::language::LanguageRule::new();
    assert!(rule.check_text(&text).is_empty(), "{text}");
    let body = sherpa_engine::gate::language::body(&text);
    assert!(!body.contains("lend.loans"), "{body}");
}

// spec: FS-FLOW-29
#[test]
fn fs_flow_29_packet_is_deterministic() {
    let a = Flow::e01();
    let b = Flow::e01();
    let ha = a.to_packet();
    let hb = b.to_packet();
    assert_eq!(ha, hb);
    let dir = |f: &Flow| f.root().join(format!(".sherpa/changes/{}/packets", f.id()));
    for ext in ["json", "md"] {
        let name = format!("{}.{ext}", ha.short(64));
        assert_eq!(
            std::fs::read(dir(&a).join(&name)).unwrap(),
            std::fs::read(dir(&b).join(&name)).unwrap()
        );
    }
}

// spec: FS-FLOW-26, FS-FLOW-12
#[test]
fn fs_flow_26_not_proposed_with_an_open_judge_question() {
    let f = Flow::e01();
    let st = f.run();
    let w = st.waiting.unwrap();
    assert_eq!(w.acts, [Act::Decide]);
    assert!(!w.acts.contains(&Act::GreenLight));
    assert!(w.list.iter().any(|q| q.by == "judge"), "{:?}", w.list);
    assert_eq!(f.record().staged.len(), 0);
    assert!(
        !f.root()
            .join(format!(".sherpa/changes/{}/packets", f.id()))
            .exists()
            || std::fs::read_dir(f.root().join(format!(".sherpa/changes/{}/packets", f.id())))
                .unwrap()
                .all(|e| !e.unwrap().file_name().to_string_lossy().contains("green"))
    );
    assert_eq!(st.phase, Phase::G2);
}

// spec: FS-FLOW-26
#[test]
fn fs_flow_26_readiness_from_committed_records() {
    let f = Flow::e01();
    let packet = f.to_packet();
    let _ = std::fs::remove_dir_all(f.root().join(".sherpa/cache"));
    let st = f.status();
    assert_eq!(st.waiting.unwrap().packet, Some(packet));
}

// spec: FS-FLOW-11, FS-FLOW-07, FS-FLOW-09
#[test]
fn fs_flow_11_act_outside_its_wait_is_refused() {
    let f = Flow::e01();
    let st = f.run();
    assert!(st.waiting.is_some());
    let before = project_files(f.root());
    let record = f.record();
    let id = f.id();
    let err = f
        .with_env(|env| flow::green::give(env, &id, &Hash::of_bytes(b"any"), AUTHOR))
        .unwrap_err();
    assert_eq!(err.exit(), 5);
    assert_eq!(err.rule().as_deref(), Some("flow/not-waiting"));
    assert_eq!(project_files(f.root()), before);
    assert_eq!(f.record(), record);
}

// spec: FS-FLOW-09, FS-FLOW-07
#[test]
fn fs_flow_09_next_on_a_wait_runs_nothing() {
    let f = Flow::e01();
    let st = f.run();
    assert_eq!(exit_of(&st), 3);
    let before = project_files(f.root());
    let record = f.record();
    let calls = f.w.calls().len();
    let (ran, st) = f.next().unwrap();
    assert_eq!(ran, Ran::Waits);
    assert_eq!(exit_of(&st), 3);
    assert_eq!(project_files(f.root()), before);
    assert_eq!(f.record(), record);
    assert_eq!(f.w.calls().len(), calls);
}

// spec: FS-FLOW-08, FS-FLOW-07, FS-FLOW-09
#[test]
fn fs_flow_08_never_both() {
    let f = Flow::e01();
    let mut steps = 0;
    loop {
        let before = project_files(f.root());
        let st = f.status();
        // A status read writes nothing (FS-FLOW-07).
        assert_eq!(project_files(f.root()), before);
        if st.phase == Phase::Done {
            break;
        }
        assert!(
            st.next.is_some() != st.waiting.is_some(),
            "both or neither: {st:?}"
        );
        if let Some(w) = st.waiting {
            if w.acts.contains(&Act::GreenLight) {
                f.green_light(&w.packet.unwrap());
            } else {
                let open = sherpa_engine::gate::evaluator::open(f.root(), &f.id()).unwrap();
                if open.iter().any(|e| Some(e.id) == w.finding) {
                    f.decide(sherpa_engine::gate::evaluator::YES, Some("It is intended."));
                } else {
                    f.decide("change", Some(&g2_support::keyed_judge_answer()));
                }
            }
            continue;
        }
        // One step: the record lists exactly one more (FS-FLOW-09).
        let n = f.record().steps.len();
        f.next().unwrap();
        assert_eq!(f.record().steps.len(), n + 1);
        steps += 1;
        assert!(steps < 100);
    }
}

// spec: FS-FLOW-30
#[test]
fn fs_flow_30_open_question_refuses_the_green_light() {
    let f = Flow::e01();
    let packet = f.to_packet();
    // The brief gains an open question due before the release (an amendment in another flow).
    let path = f.root().join(".sherpa/briefs/lend.brief.yaml");
    let text = std::fs::read_to_string(&path).unwrap();
    let mut brief = interview_support::yaml(&text);
    let mut q = brief["openQuestions"][0].clone();
    q["id"] = "Q-2".into();
    q["closesAt"] = "G4".into();
    q["question"] = "Are loans kept after the phone is reset?".into();
    brief["openQuestions"].as_array_mut().unwrap().push(q);
    std::fs::write(&path, sherpa_brief::write::to_text(&brief).unwrap()).unwrap();
    let asked = flow::drive::brief_questions(f.root(), &f.record()).unwrap();
    assert!(
        asked.iter().any(|q| q.id == "Q-2" && q.by == "brief"),
        "{asked:?}"
    );
    assert!(!f.status().allows(Act::GreenLight));
    let id = f.id();
    let err = f
        .with_env(|env| flow::green::give(env, &id, &packet, AUTHOR))
        .unwrap_err();
    assert_eq!(err.exit(), 5);
    assert_eq!(err.rule().as_deref(), Some("packet/open-question"));
    assert_eq!(approvals(&f).len(), 0);
}

// spec: FS-FLOW-34, FS-FLOW-77
#[test]
fn fs_flow_34_failure_after_green_light_is_a_question() {
    let f = Flow::e01();
    let packet = f.to_packet();
    f.green_light(&packet);
    // E08: the Android test of the friends feature passes at staging and fails at the apply.
    f.lab
        .test_fails
        .lock()
        .unwrap()
        .insert("lend.friends@android".to_owned(), u32::MAX);
    let before = project_files(f.root());
    let (ran, st) = f.next().unwrap();
    assert_eq!(ran, Ran::Step(Next::Apply));
    assert_eq!(project_files(f.root()), before, "the project changed");
    let w = st.waiting.unwrap();
    let q = f.record().questions.last().cloned().unwrap();
    assert_eq!(q.by, Source::Failure);
    assert_eq!(w.flow_question, Some(q.id));
    assert!(q.about.iter().any(|a| a == "lend.friends@android"), "{q:?}");
    assert_eq!(
        q.options
            .iter()
            .map(|o| o.text.as_str())
            .collect::<Vec<_>>(),
        ["spec", "hand", "pack"]
    );
    assert!(q.proposed.is_some());
    let record = f.record();
    assert_eq!(record.attempts[0].outcome, Some(Outcome::Failed));
    // The approval of attempt 1 authorizes nothing more: no apply waits.
    assert_ne!(f.status().next, Some(Next::Apply));
}

// spec: FS-FLOW-34, FS-FLOW-33
#[test]
fn fs_flow_34_second_attempt_needs_a_second_green_light() {
    let f = Flow::e01();
    let first = f.to_packet();
    f.green_light(&first);
    f.lab
        .test_fails
        .lock()
        .unwrap()
        .insert("lend.friends@android".to_owned(), u32::MAX);
    f.next().unwrap();
    // The person's fix: the recording's next test run passes.
    f.lab.test_fails.lock().unwrap().clear();
    let id = f.id();
    f.with_env(|env| {
        flow::acts::answer(
            env,
            &id,
            &flow::acts::Answer {
                question: None,
                text: "hand".to_owned(),
                author: AUTHOR.to_owned(),
            },
        )
    })
    .unwrap();
    let st = f.run();
    let w = st.waiting.unwrap();
    assert_eq!(w.acts, [Act::GreenLight]);
    let second = w.packet.unwrap();
    assert_ne!(second, first);
    // The first packet is no longer the one waiting.
    let err = f
        .with_env(|env| flow::green::give(env, &id, &first, AUTHOR))
        .unwrap_err();
    assert_eq!(err.exit(), 5);
    f.green_light(&second);
    let st = f.run();
    assert_eq!(st.phase, Phase::Done);
    let mine: Vec<_> = approvals(&f).into_iter().filter(|a| a.flow == id).collect();
    assert_eq!(mine.len(), 2);
    assert_eq!(
        mine.iter().map(|a| a.attempt).collect::<BTreeSet<_>>(),
        BTreeSet::from([1, 2])
    );
}

// spec: FS-FLOW-33
#[test]
fn fs_flow_33_code_hash_mismatch_applies_nothing() {
    let f = Flow::e01();
    let packet = f.to_packet();
    f.green_light(&packet);
    // At the apply, a unit of Android has other bytes than at staging.
    let copy = f.root().join(flow::stage::copy_dir(&f.id()));
    let lock = sherpa_engine::generate::lock::read(&copy, "android")
        .unwrap()
        .unwrap();
    let (path, _) = lock
        .files
        .iter()
        .find(|(_, e)| e.ir.as_deref() == Some("lend.loans") && e.unit.contains("/useCase/"))
        .unwrap();
    let file = copy.join("generated/android").join(path);
    let mut bytes = std::fs::read(&file).unwrap();
    bytes.extend_from_slice(b"\n// formatted\n");
    std::fs::write(&file, bytes).unwrap();
    let before = project_files(f.root());
    f.next().unwrap();
    assert_eq!(project_files(f.root()), before);
    let q = f.record().questions.last().cloned().unwrap();
    assert_eq!(q.by, Source::Failure);
    assert!(q.about.iter().any(|a| a == "approval/mismatch"), "{q:?}");
}

// spec: FS-FLOW-35
#[test]
fn fs_flow_35_cancel_during_staging_asks_nothing() {
    let mut f = Flow::e01();
    // A person stops the staging while it generates (the first tool call of a check).
    *f.lab.cancel_at.lock().unwrap() = Some(("build".to_owned(), f.cancel.clone()));
    let mut questions = 0;
    let mut cancelled = None;
    for _ in 0..100 {
        let st = f.status();
        if let Some(w) = st.waiting {
            let open = sherpa_engine::gate::evaluator::open(f.root(), &f.id()).unwrap();
            if open.iter().any(|e| Some(e.id) == w.finding) {
                f.decide(sherpa_engine::gate::evaluator::YES, Some("It is intended."));
            } else {
                f.decide("change", Some(&g2_support::keyed_judge_answer()));
            }
            continue;
        }
        questions = f.record().questions.len();
        if let Err(e) = f.next() {
            cancelled = Some(e);
            break;
        }
    }
    let err = cancelled.unwrap();
    assert!(matches!(err, InterviewError::Cancelled), "{err:?}");
    assert_eq!(err.exit(), 4);
    assert_eq!(f.record().questions.len(), questions);
    assert!(f.record().attempts.iter().all(|a| a.packet.is_none()));
    // The next step stages again.
    *f.lab.cancel_at.lock().unwrap() = None;
    f.cancel = sherpa_base::Cancel::new();
    let st = f.run();
    assert_eq!(st.waiting.unwrap().acts, [Act::GreenLight]);
}

// spec: FS-GATE-36
#[test]
fn fs_gate_36_freeze_needs_named_hash() {
    let f = Flow::e01();
    let packet = f.to_packet();
    f.green_light(&packet);
    // A draft other than the named one: nothing is frozen, `packet/stale`.
    let path = f.root().join(".sherpa/ir/lend.loans.yaml");
    let original = std::fs::read_to_string(&path).unwrap();
    let mut data = interview_support::yaml(&original);
    data["description"] = "Changed after the green light.".into();
    std::fs::write(&path, sherpa_brief::write::to_text(&data).unwrap()).unwrap();
    let err = f.next().unwrap_err();
    assert_eq!(err.exit(), 5);
    assert_eq!(err.rule().as_deref(), Some("packet/stale"));
    assert!(Snapshot::read(f.root()).unwrap().frozen.is_empty());
    // The named hash: the frozen version names the green light.
    std::fs::write(&path, original).unwrap();
    let st = f.run();
    assert_eq!(st.phase, Phase::Done);
    let gl = approvals(&f)[0].id;
    assert_eq!(frozen_act(&f, "lend.loans"), gl.to_string());
}

// spec: FS-FLOW-66
#[test]
fn fs_flow_66_green_light_cut_after_its_record() {
    let f = Flow::e01();
    let packet = f.to_packet();
    f.w.kill.every_site();
    let id = f.id();
    let err = f
        .with_env(|env| flow::green::give(env, &id, &packet, AUTHOR))
        .unwrap_err();
    assert!(
        matches!(err, InterviewError::Killed("green.approval")),
        "{err:?}"
    );
    assert_eq!(approvals(&f).len(), 1);
    assert!(f.record().attempts[0].green_light.is_none());
    f.green_light(&packet);
    f.w.kill.off();
    assert_eq!(approvals(&f).len(), 1);
    assert_eq!(f.status().next, Some(Next::Apply));
}

// spec: FS-FLOW-65, FS-FLOW-64
#[test]
fn fs_flow_65_kill_at_every_failpoint_creation() {
    // The reference end: E01 from Verify to `done` with no failpoint.
    let (reference, _) = done();
    let reference_files = project_files(reference.root());
    let reference_calls: BTreeSet<String> = reference.w.calls().into_iter().collect();
    // The same run, stopped once at every site of every step and act from Verify on.
    let f = Flow::e01();
    f.w.kill.every_site();
    for _ in 0..2000 {
        let st = f.status();
        if st.phase == Phase::Done {
            break;
        }
        let r: Result<(), InterviewError> = match st.waiting {
            Some(w) if w.acts.contains(&Act::GreenLight) => {
                let id = f.id();
                f.with_env(|env| flow::green::give(env, &id, &w.packet.unwrap(), AUTHOR))
                    .map(|_| ())
            }
            Some(w) => {
                let open = sherpa_engine::gate::evaluator::open(f.root(), &f.id()).unwrap();
                let (chose, reason) = if open.iter().any(|e| Some(e.id) == w.finding) {
                    (
                        sherpa_engine::gate::evaluator::YES,
                        "It is intended.".to_owned(),
                    )
                } else {
                    ("change", g2_support::keyed_judge_answer())
                };
                f.decide(chose, Some(&reason));
                Ok(())
            }
            None => f.next().map(|_| ()),
        };
        match r {
            Ok(()) | Err(InterviewError::Killed(_)) => {}
            Err(e) => panic!("{e:?}"),
        }
    }
    assert_eq!(f.status().phase, Phase::Done);
    let stopped: BTreeSet<String> = f.w.kill.stopped().into_iter().map(|(p, _)| p).collect();
    for point in [
        "step.running",
        "stage.frozen",
        "stage.generated",
        "stage.g3",
        "stage.packet",
        "green.approval",
        "apply.copy",
        "apply.checked",
        "apply.journal",
    ] {
        assert!(
            stopped.contains(point),
            "{point} never reached: {stopped:?}"
        );
    }
    // Every end equals the reference end, apart from the IDs a resumed act draws again: the
    // same files (the approval under its own ID) and the same generated bytes.
    let files = project_files(f.root());
    let named = |m: &std::collections::BTreeMap<String, Vec<u8>>| {
        m.keys()
            .filter(|p| !p.starts_with(".sherpa/approvals/"))
            .cloned()
            .collect::<BTreeSet<_>>()
    };
    let (got, want) = (named(&files), named(&reference_files));
    assert_eq!(
        got.symmetric_difference(&want).collect::<Vec<_>>(),
        Vec::<&String>::new()
    );
    assert_eq!(approvals(&f).len(), 1);
    for t in TARGETS {
        let dir = format!("generated/{t}/");
        for (p, bytes) in files.iter().filter(|(p, _)| p.starts_with(&dir)) {
            assert_eq!(Some(bytes), reference_files.get(p), "{p}");
        }
    }
    // No model call twice: the set of calls is the reference's.
    let calls: Vec<String> = f.w.calls();
    let unique: BTreeSet<String> = calls.iter().cloned().collect();
    assert_eq!(unique, reference_calls);
}

fn answer(
    f: &Flow,
    question: Option<&str>,
    text: &str,
    author: &str,
) -> Result<(), InterviewError> {
    let id = f.id();
    f.with_env(|env| {
        flow::acts::answer(
            env,
            &id,
            &flow::acts::Answer {
                question: question.map(str::to_owned),
                text: text.to_owned(),
                author: author.to_owned(),
            },
        )
    })
    .map(|_| ())
}

// spec: FS-REL-15
#[test]
fn fs_rel_15_unsigned_by_default() {
    let (f, _) = done();
    for a in approvals(&f) {
        assert_eq!(a.act.author, AUTHOR);
        assert!(a.act.signature.is_none());
    }
}

// spec: FS-REL-16
#[test]
fn fs_rel_16_no_git_identity_is_refused() {
    let f = Flow::e01();
    f.run();
    let before = project_files(f.root());
    let record = f.record();
    let err = answer(&f, None, "hand", "").unwrap_err();
    assert_eq!(err.exit(), 5);
    assert_eq!(err.rule().as_deref(), Some("act/no-author"));
    assert_eq!(project_files(f.root()), before);
    assert_eq!(f.record(), record);
}

// spec: FS-REL-14
#[test]
fn fs_rel_14_record_with_a_secret_is_refused() {
    let f = Flow::e01();
    f.run();
    sherpa_store::secrets::register("k3ystore-pa55word-for-fs-rel-14");
    let record = f.record();
    let err = answer(
        &f,
        None,
        "spec: use k3ystore-pa55word-for-fs-rel-14",
        AUTHOR,
    )
    .unwrap_err();
    assert_eq!(err.exit(), 5);
    assert_eq!(err.rule().as_deref(), Some("secret/in-record"));
    assert_eq!(f.record(), record);
}

// spec: FS-BRIEF-44, FS-BRIEF-07
#[test]
fn fs_brief_44_closing_q1_appends_a_decision() {
    let f = Flow::e01();
    f.run();
    let path = f.root().join(".sherpa/decisions/lend.yaml");
    let before = std::fs::read_to_string(&path).unwrap_or_default();
    let read = |text: &str| {
        sherpa_brief::load::read_decisions(text, ".sherpa/decisions/lend.yaml")
            .value
            .map_or_else(Vec::new, |l| l.entries)
    };
    let earlier = read(&before);
    answer(
        &f,
        Some("Q-1"),
        "Kept on the phone for a year, not shown.",
        AUTHOR,
    )
    .unwrap();
    let after = read(&std::fs::read_to_string(&path).unwrap());
    assert_eq!(after.len(), earlier.len() + 1);
    assert_eq!(after[..earlier.len()], earlier[..]);
    let d = after.last().unwrap();
    assert_eq!(d.closes.as_deref(), Some("Q-1"));
    assert_eq!(d.decision, "Kept on the phone for a year, not shown.");
    assert_eq!(d.author, AUTHOR);
    assert_eq!(d.flow, Some(f.id()));
    // Given again, it changes nothing.
    answer(
        &f,
        Some("Q-1"),
        "Kept on the phone for a year, not shown.",
        AUTHOR,
    )
    .unwrap();
    assert_eq!(
        read(&std::fs::read_to_string(&path).unwrap()).len(),
        after.len()
    );
}

/// A checklist question of G3's verifier on every model-written iOS file of `lend.loans`: its
/// quote is not in the file, so it does not block and is asked (07 FS-GATE-42).
fn g3_question() -> g2_support::Over {
    g2_support::by_prefix(vec![(
        "g3.skill:lend.loans:ios:",
        serde_json::json!({"findings": [{
            "quote": "a line the file does not hold",
            "why": "The screen may keep a text of its own."
        }]}),
    )])
}

/// E01 at Verify with a checklist in the iOS pack and [`g3_question`]'s answers.
fn g3_flow() -> Flow {
    let mut f = Flow::new(g3_question());
    f.packs
        .insert("ios".to_owned(), flow_support::test_pack_checklist("ios"));
    f
}

// spec: FS-GATE-40, FS-FLOW-12, FS-FLOW-26
#[test]
fn fs_gate_40_g3_questions_come_before_the_green_light() {
    let f = g3_flow();
    let st = f.to_wait();
    let w = st.waiting.clone().unwrap();
    let asked = sherpa_engine::gate::g3::open_of_flow(f.root(), &f.id()).unwrap();
    assert!(!asked.is_empty(), "{st:?}");
    assert!(
        asked.iter().all(|(s, _)| s == "lend.loans@ios"),
        "{asked:?}"
    );
    assert_eq!(w.acts, [Act::Decide]);
    assert_eq!(w.finding, Some(asked[0].1.id));
    assert_eq!(st.phase, Phase::GreenLight);
    // Every question is listed, by the judge, with its options and proposed answer.
    let judged: Vec<_> = w
        .list
        .iter()
        .filter(|q| q.subject == "lend.loans@ios")
        .collect();
    assert_eq!(judged.len(), asked.len(), "{:?}", w.list);
    assert!(
        judged
            .iter()
            .all(|q| q.by == "judge" && q.proposed.is_some())
    );
    // No packet is staged and no green light can be given.
    let record = f.record();
    assert_eq!(record.staged.len(), 0);
    assert!(record.attempts.iter().all(|a| a.packet.is_none()));
    assert!(
        record.open_questions().next().is_none(),
        "no failure question"
    );
    let e = f
        .with_env(|env| flow::green::give(env, &f.id(), &Hash::of_bytes(b"any"), AUTHOR))
        .unwrap_err();
    assert_eq!(e.exit(), 5);
    // Answered `keep`, the next staging passes G3 on the same code and stages the packet.
    for (_, e) in &asked {
        sherpa_engine::write::verify::decide(
            &f.w.env(),
            &f.id(),
            &sherpa_engine::gate::decide::Decision {
                finding: e.id.to_string(),
                chose: "keep".to_owned(),
                reason: Some("The team rule allows it.".to_owned()),
                author: AUTHOR.to_owned(),
            },
        )
        .unwrap();
    }
    let st = f.to_wait();
    let w = st.waiting.unwrap();
    assert!(w.acts.contains(&Act::GreenLight), "{w:?}");
    assert_eq!(
        sherpa_engine::gate::g3::open_of_flow(f.root(), &f.id())
            .unwrap()
            .len(),
        0
    );
}

// spec: FS-GATE-40, FS-GATE-14
#[test]
fn fs_gate_40_g3_change_goes_to_the_reviser() {
    let f = g3_flow();
    let _ = f.to_wait();
    let asked = sherpa_engine::gate::g3::open_of_flow(f.root(), &f.id()).unwrap();
    let (_, first) = asked.first().unwrap();
    sherpa_engine::write::verify::decide(
        &f.w.env(),
        &f.id(),
        &sherpa_engine::gate::decide::Decision {
            finding: first.id.to_string(),
            chose: "change".to_owned(),
            reason: Some("Take every text from the strings catalogue.".to_owned()),
            author: AUTHOR.to_owned(),
        },
    )
    .unwrap();
    // The change is the specification's: the reviser makes it on the loans draft first.
    let st = f.status();
    assert_eq!(
        st.next,
        Some(Next::Revise {
            ir: "lend.loans".to_owned()
        }),
        "{st:?}"
    );
    let g2 = records::read_findings(f.root(), Gate::G2, "lend.loans")
        .unwrap()
        .unwrap();
    assert!(
        g2.findings
            .iter()
            .any(|e| e.answers.last().and_then(|a| a.reason.as_deref())
                == Some("Take every text from the strings catalogue."))
    );
}

/// A release build recipe, which G4's project layer runs on an app (07 FS-GATE-44).
const RELEASE: &str = r"  release:
    role: app.build
    steps:
      - run: {program: tool, args: [release, TARGET]}
";

// spec: FS-FLOW-37, FS-FLOW-28
#[test]
fn fs_flow_37_g4_failure_applies_nothing() {
    let mut f = Flow::e01();
    f.packs.insert(
        "ios".to_owned(),
        flow_support::test_pack_with("ios", RELEASE),
    );
    // The iOS release build of the app fails: G4's project layer fails while the packet is
    // staged.
    f.lab
        .fail_stages
        .lock()
        .unwrap()
        .insert("release".to_owned());
    let st = f.to_wait();
    let w = st.waiting.unwrap();
    let q = f.record().questions.last().cloned().unwrap();
    assert_eq!(q.by, Source::Failure);
    assert_eq!(w.flow_question, Some(q.id));
    assert!(q.question.contains("project"), "{q:?}");
    assert!(q.about.iter().any(|a| a == "lend.app"), "{q:?}");
    assert!(q.about.iter().any(|a| a.starts_with("g4/project")), "{q:?}");
    assert!(f.lab.calls().iter().any(|c| c == "release ios"));
    // Nothing reached the project: no generated folder, no packet, no approval.
    for t in TARGETS {
        assert!(!f.root().join("generated").join(t).exists(), "{t}");
    }
    assert_eq!(f.record().staged.len(), 0);
    assert_eq!(approvals(&f).len(), 0);
    // A failure while staging ends no attempt (no green light was given).
    assert!(f.record().attempts.iter().all(|a| a.outcome.is_none()));
}

// spec: FS-FLOW-58, FS-FLOW-35, FS-FLOW-64
#[test]
fn fs_flow_58_cancelled_apply_applies_nothing() {
    let mut f = Flow::e01();
    let packet = f.to_packet();
    f.green_light(&packet);
    // A person stops the apply after G3 ran the iOS checks again: when G4 runs the app's iOS
    // test (the second such run of the apply).
    *f.lab.cancel_on.lock().unwrap() = Some(("test lend.app ios".to_owned(), 2, f.cancel.clone()));
    let before = project_files(f.root());
    let calls = f.w.calls().len();
    let questions = f.record().questions.len();
    let err = f.next().unwrap_err();
    assert!(matches!(err, InterviewError::Cancelled), "{err:?}");
    assert_eq!(err.exit(), 4);
    // Nothing applied: the project is byte-identical to before.
    assert_eq!(project_files(f.root()), before, "the project changed");
    let record = f.record();
    assert_eq!(
        record.running.as_ref().map(|r| r.step.as_str()),
        Some("apply")
    );
    assert_eq!(record.questions.len(), questions, "a cancel asks nothing");
    assert_eq!(record.state, State::Open);
    assert!(record.attempts[0].outcome.is_none());
    // The next `flow.next` applies, with no model call.
    *f.lab.cancel_on.lock().unwrap() = None;
    f.cancel = sherpa_base::Cancel::new();
    let (ran, st) = f.next().unwrap();
    assert_eq!(ran, Ran::Step(Next::Apply));
    assert_eq!(st.phase, Phase::Done);
    assert_eq!(f.w.calls().len(), calls, "a model call at the apply");
    assert_eq!(
        f.record()
            .steps
            .iter()
            .filter(|s| s.step == "apply")
            .count(),
        1
    );
}

// spec: FS-FLOW-63, FS-REC-16
#[test]
fn fs_flow_63_act_during_a_step_is_locked() {
    let f = Flow::e01();
    // E01 up to the staging step that generates: the first one asks the policy's questions.
    let mut staged = false;
    for _ in 0..200 {
        let st = f.status();
        if st.next == Some(Next::Stage) {
            if staged {
                break;
            }
            staged = true;
            f.next().unwrap();
            assert!(f.record().attempts.is_empty(), "the policy asked nothing");
            continue;
        }
        if let Some(w) = st.waiting {
            let open = sherpa_engine::gate::evaluator::open(f.root(), &f.id()).unwrap();
            if open.iter().any(|e| Some(e.id) == w.finding) {
                f.decide(sherpa_engine::gate::evaluator::YES, Some("It is intended."));
            } else {
                f.decide("change", Some(&g2_support::keyed_judge_answer()));
            }
            continue;
        }
        f.next().unwrap();
    }
    let st = f.status();
    assert_eq!(st.next, Some(Next::Stage), "{st:?}");
    let (reached_tx, reached) = std::sync::mpsc::channel();
    let (go, go_rx) = std::sync::mpsc::channel();
    *f.lab.pause_at.lock().unwrap() = Some(("build".to_owned(), reached_tx, go_rx));
    let wait = std::time::Duration::from_secs(120);
    let (refused, running, stepped) = std::thread::scope(|s| {
        // The staging step runs in one writer…
        let step = s.spawn(|| f.next());
        let at = reached.recv_timeout(wait);
        // …and an act given meanwhile by another is refused.
        let refused = f.with_env(|env| {
            flow::acts::answer(
                env,
                &f.id(),
                &flow::acts::Answer {
                    question: None,
                    text: "yes".to_owned(),
                    author: AUTHOR.to_owned(),
                },
            )
        });
        // A read answers at once, with the step running.
        let running = flow::read(f.root(), &f.id()).map(|r| r.running);
        let _ = go.send(());
        at.unwrap();
        (refused, running, step.join())
    });
    stepped.unwrap().unwrap();
    let e = refused.unwrap_err();
    assert_eq!(e.exit(), 4);
    assert_eq!(e.rule().as_deref(), Some("write/locked"));
    let InterviewError::Locked(d) = &e else {
        panic!("{e:?}")
    };
    assert_eq!(d.params["doing"], format!("flow.next {}", f.id()));
    assert_eq!(running.unwrap().map(|r| r.step), Some("stage".to_owned()));
    // Once the step is done, the lock is free again.
    let st = f.run();
    assert!(st.waiting.unwrap().acts.contains(&Act::GreenLight));
}

/// A notify command that records each run's environment.
struct Notifier(std::sync::Mutex<Vec<std::collections::BTreeMap<String, String>>>);

impl sherpa_tools::ToolRunner for Notifier {
    fn run(
        &self,
        call: &sherpa_tools::ToolCall,
        _cancel: &sherpa_base::Cancel,
    ) -> Result<sherpa_tools::ToolOutcome, sherpa_tools::ToolError> {
        assert_eq!(call.program, "notify-me");
        self.0.lock().unwrap().push(call.env.clone());
        Ok(sherpa_tools::ToolOutcome {
            exit: sherpa_tools::Exit::Code(0),
            stdout: String::new(),
            stderr: String::new(),
            files: std::collections::BTreeMap::new(),
        })
    }
}

// spec: FS-FLOW-69
#[test]
fn fs_flow_69_notifies_once_past_the_days() {
    // E08: a failure question asked at the apply, the flow's own.
    let f = Flow::e01();
    let packet = f.to_packet();
    f.green_light(&packet);
    f.lab
        .test_fails
        .lock()
        .unwrap()
        .insert("lend.friends@android".to_owned(), u32::MAX);
    f.next().unwrap();
    let q = f.record().questions.last().cloned().unwrap();
    let asked = q.asked.unwrap().to_string();
    assert!(asked.starts_with("2027-01-04T"), "{asked}");
    // Four days later.
    let now: sherpa_base::Timestamp = asked
        .replacen("2027-01-04", "2027-01-08", 1)
        .parse()
        .unwrap();
    let home = tempfile::tempdir().unwrap();
    std::fs::write(
        home.path().join("settings.yaml"),
        "notify:\n  command: [notify-me]\n",
    )
    .unwrap();
    let home = sherpa_engine::release::home::Home::at(home.path());
    let before = project_files(f.root());
    let notifier = Notifier(std::sync::Mutex::new(Vec::new()));
    for _ in 0..2 {
        flow::inbox::notify(f.root(), &f.w.settings, &home, &notifier, now).unwrap();
    }
    let runs = notifier.0.lock().unwrap().clone();
    assert_eq!(runs.len(), 1, "{runs:?}");
    assert_eq!(runs[0]["SHERPA_EVENT"], "waiting");
    assert_eq!(runs[0]["SHERPA_QUESTION"], q.id.to_string());
    assert!(runs[0]["SHERPA_TEXT"].contains("What should change?"));
    // The project is unchanged: what was notified is kept in the settings folder.
    assert_eq!(project_files(f.root()), before);
    // With no command set, nothing runs.
    let bare = tempfile::tempdir().unwrap();
    let none = flow::inbox::notify(
        f.root(),
        &f.w.settings,
        &sherpa_engine::release::home::Home::at(bare.path()),
        &notifier,
        now,
    )
    .unwrap();
    assert_eq!(none.events.len(), 0);
}
