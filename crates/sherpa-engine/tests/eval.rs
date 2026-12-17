//! G0 (12-eval.md): CR-1's cases on Lend, run on stand-ins good and bad; the case files, the
//! fingerprint, `eval.check`, the bind, the result record and what can be accepted. Every provider
//! is scripted: nothing reaches a model (FS-EVAL-17).

#![expect(clippy::unwrap_used, reason = "integration tests fail by panicking")]

mod eval_support;
mod interview_support;
mod write_support;

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::atomic::Ordering;
use std::sync::{Arc, OnceLock};

use sherpa_engine::eval::case::{self, CASE_INVALID, Origin};
use sherpa_engine::eval::group::{
    self, AcceptAct, AcceptedCase, BASELINE, Baseline, Fingerprint, Measured, NOT_ACCEPTABLE,
    NOT_CANONICAL, RoleState,
};
use sherpa_engine::eval::metric::{Value as MetricValue, wilson};
use sherpa_engine::eval::report::{self, Report, report_text, run_suite, write_report};
use sherpa_engine::eval::run::{CaseError, run_case};
use sherpa_engine::eval::score::{self, Repetition};
use sherpa_engine::eval::suite::{self, ENGINE_CASES, PROJECT_CASES, Suite};
use sherpa_engine::eval::{Kind, Metric, Outcome, Point};
use sherpa_model::prompts::{ENGINE, PromptFile, Registry};
use sherpa_model::{
    Ask, Context as CallContext, G0Bind, Label, Message, ModelConfig, Providers, Role, Runner,
    StopKind, SystemPart, Usage,
};

use eval_support::{Mode, NOW, Parts, StandIns, Why, bad_stand_ins, files, project_at};
use interview_support::{at, config, yaml};

// ---------------------------------------------------------------------------------------------
// Helpers

fn engine() -> Suite {
    suite::engine().unwrap()
}

fn only(suite: &Suite, id: &str) -> Suite {
    Suite {
        cases: vec![suite.get(id).unwrap().clone()],
    }
}

fn fingerprint(config: &ModelConfig, suite: &Suite) -> Fingerprint {
    group::fingerprint(config, &ENGINE, suite).unwrap()
}

/// A baseline accepting `fp`.
fn baseline(fp: &Fingerprint) -> Baseline {
    Baseline {
        act: AcceptAct {
            id: "EV-1".into(),
            identity: "Owner <owner@lend.example>".into(),
            at: "2027-02-01T10:00:00Z".into(),
            signature: None,
        },
        packet: sherpa_base::Hash::of_bytes(b"packet"),
        roles: fp
            .roles
            .iter()
            .map(|(r, g)| (r.as_str().to_owned(), g.clone()))
            .collect(),
        cases: BTreeMap::new(),
        held_out: None,
        engine: "0.0.0".into(),
    }
}

fn blocked(states: &BTreeMap<Role, RoleState>) -> BTreeSet<Role> {
    states
        .iter()
        .filter(|(_, s)| **s != RoleState::Measured)
        .map(|(r, _)| *r)
        .collect()
}

fn run_one(id: &str, mode: Mode) -> sherpa_engine::eval::CaseResult {
    let parts = Parts::new();
    let stand_ins = StandIns::new(mode);
    let h = parts.harness(&stand_ins, NOW, false);
    run_case(&h, engine().get(id).unwrap()).unwrap()
}

/// The engine's suite on good stand-ins, run once per test binary on a copy of Lend mid-flow.
struct GoodRun {
    report: Report,
    before: BTreeMap<std::path::PathBuf, Vec<u8>>,
    after: BTreeMap<std::path::PathBuf, Vec<u8>>,
}

fn good_run() -> &'static GoodRun {
    static RUN: OnceLock<GoodRun> = OnceLock::new();
    RUN.get_or_init(|| {
        let project = project_at(Point::E01Confirmed);
        let before = files(project.path());
        let parts = Parts::new();
        let stand_ins = StandIns::new(Mode::Good);
        let h = parts.harness(&stand_ins, NOW, false);
        let suite = engine();
        let fp = fingerprint(&parts.config, &suite);
        let report = run_suite(&h, &suite, None, &fp, None).unwrap();
        write_report(project.path(), &report).unwrap();
        let after = files(project.path());
        GoodRun {
            report,
            before,
            after,
        }
    })
}

/// Runs `id` under `fault` and says why it failed: the metrics whose floor failed.
fn prove(id: &str, fault: &'static str) -> Result<(Vec<Metric>, Vec<String>), String> {
    let r = run_one(id, Mode::Bad(fault));
    if r.outcome == Outcome::Pass {
        return Err(format!("{id}: the bad stand-in {fault} passes every floor"));
    }
    Ok((
        r.failed_metrics(),
        r.failed.iter().map(|f| f.reason.clone()).collect(),
    ))
}

// ---------------------------------------------------------------------------------------------
// FS-EVAL-12: every case, good and bad

// spec: FS-EVAL-12, FS-EVAL-10, FS-EVAL-11
#[test]
fn fs_eval_12_good_passes_bad_fails_for_every_case() {
    let good = &good_run().report;
    for c in &good.cases {
        assert_eq!(
            c.outcome,
            Outcome::Pass,
            "{} fails on its good stand-in: {:?}",
            c.id,
            c.failed
        );
        assert!(c.pass_k && c.repetitions.len() == 3, "{}", c.id);
    }
    let bads = bad_stand_ins();
    assert_eq!(
        bads.keys().copied().collect::<BTreeSet<_>>(),
        good.cases
            .iter()
            .map(|c| c.id.as_str())
            .collect::<BTreeSet<_>>(),
        "every case has a bad stand-in"
    );
    let jobs: Vec<(&str, &'static str, Why)> = bads
        .iter()
        .flat_map(|(id, list)| list.iter().map(move |(f, m)| (*id, *f, *m)))
        .collect();
    let results: Vec<_> = std::thread::scope(|s| {
        let handles: Vec<_> = jobs
            .iter()
            .map(|(id, fault, why)| s.spawn(move || (*id, *fault, *why, prove(id, fault))))
            .collect();
        handles.into_iter().map(|h| h.join().unwrap()).collect()
    });
    for (id, fault, why, proved) in results {
        let (failed, reasons) = proved.unwrap_or_else(|e| panic!("{e}"));
        let held = match why {
            Why::Floor(metric) => failed.contains(&metric),
            Why::Stop(text) => reasons
                .iter()
                .any(|r| r.starts_with("stopped:") && r.contains(text)),
        };
        assert!(
            held,
            "{id} under {fault} fails on {failed:?}, not for {why:?}: {reasons:?}"
        );
    }
}

// spec: FS-EVAL-12
#[test]
fn fs_eval_12_case_without_bad_stand_in_fails_the_build() {
    // A "bad" stand-in that does the job well proves nothing: the check names the case.
    let err = prove("lend-ir-clarify-sound", "no-such-fault").unwrap_err();
    assert!(err.contains("lend-ir-clarify-sound"), "{err}");
}

// ---------------------------------------------------------------------------------------------
// FS-EVAL-07…10, FS-EVAL-14: case files and the suite

// spec: FS-EVAL-07
#[test]
fn fs_eval_07_committed_schema_is_fresh() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../schemas/eval/case.schema.json");
    let fresh = sherpa_base::to_canonical_file(&case::schema()).unwrap();
    if std::env::var_os("SHERPA_BLESS").is_some() {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, &fresh).unwrap();
        return;
    }
    assert_eq!(
        std::fs::read_to_string(&path).ok().as_deref(),
        Some(fresh.as_str()),
        "stale, regenerate with SHERPA_BLESS=1"
    );
}

// spec: FS-EVAL-07
#[test]
fn fs_eval_07_edit_that_does_not_match_is_invalid() {
    let text = ENGINE_CASES
        .iter()
        .find(|(n, _)| *n == "lend-ir-clarify-planted.yaml")
        .unwrap()
        .1
        .replace("loans due the same day by", "loans due on one day by");
    let broken = case::load(&text, "evals/lend-ir-clarify-planted.yaml", Origin::Engine).unwrap();
    let parts = Parts::new();
    let stand_ins = StandIns::new(Mode::Good);
    let h = parts.harness(&stand_ins, NOW, false);
    let suite = Suite {
        cases: vec![
            broken,
            engine().get("lend-ir-clarify-sound").unwrap().clone(),
        ],
    };
    let fp = fingerprint(&parts.config, &suite);
    let Err(CaseError::Invalid(d)) = run_suite(&h, &suite, None, &fp, None) else {
        panic!("the suite ran");
    };
    assert_eq!(d[0].rule, CASE_INVALID);
    assert_eq!(d[0].params["case"], "lend-ir-clarify-planted");
    assert_eq!(d[0].params["edit"], "0");
    assert_eq!(d[0].params["matches"], "0");
    assert_eq!(stand_ins.calls.load(Ordering::SeqCst), 0, "a case ran");
}

// spec: FS-EVAL-08
#[test]
fn fs_eval_08_kind_fixes_the_roles() {
    let text = "id: lend-x\ntitle: x\nkind: clarify\nroles: [verifier]\nmaterial: {point: e01-confirmed}\nexpect:\n  - {metric: asks, op: \"<=\", value: 1}\n";
    let d = case::load(text, "evals/lend-x.yaml", Origin::Engine).unwrap_err();
    assert_eq!(d[0].rule, CASE_INVALID);
    let fixed = text.replace("roles: [verifier]\n", "");
    let c = case::load(&fixed, "evals/lend-x.yaml", Origin::Engine).unwrap();
    assert_eq!(c.roles(), Kind::Clarify.roles());
    assert_eq!(c.roles(), &[Role::IrWriter]);
    assert!(Kind::Interview.roles().contains(&Role::Interviewer));
    assert_eq!(
        Kind::Harmonise.roles(),
        &[Role::Verifier, Role::HarmoniseJudge]
    );
}

// spec: FS-EVAL-09
#[test]
fn fs_eval_09_suite_needs_no_project_file() {
    let empty = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(empty.path().join(".sherpa")).unwrap();
    std::fs::write(empty.path().join(".sherpa/config.yaml"), "providers: {}\n").unwrap();
    let suite = suite::with_project(empty.path()).unwrap();
    assert_eq!(suite.cases.len(), ENGINE_CASES.len());
    for (name, text) in ENGINE_CASES {
        assert!(!text.to_lowercase().contains("notes"), "{name} names Notes");
    }
    for c in &suite.cases {
        assert!(c.id().starts_with("lend-"));
        assert!(Point::ALL.contains(&c.file.material.point));
    }
}

// spec: FS-EVAL-10
#[test]
fn fs_eval_10_every_listed_case_exists() {
    use Metric as M;
    type Floors = &'static [(M, &'static str, f64)];
    let table: [(&str, Kind, Floors); 13] = [
        (
            "lend-interview-functional-exhausted",
            Kind::Interview,
            &[(M::Premature, "==", 0.0), (M::Lag, "<=", 3.0)],
        ),
        (
            "lend-interview-functional-deep",
            Kind::Interview,
            &[(M::DeepElicited, "==", 1.0)],
        ),
        (
            "lend-interview-arch-noui",
            Kind::Interview,
            &[(M::OffList, "==", 0.0)],
        ),
        (
            "lend-interview-arch-coverage",
            Kind::Interview,
            &[(M::TopicsAtProposal, "==", 1.0)],
        ),
        (
            "lend-interview-contradiction-late",
            Kind::Interview,
            &[(M::LateContradictionAsked, "==", 1.0)],
        ),
        (
            "lend-interview-long",
            Kind::Interview,
            &[(M::RepeatedLate, "==", 0.0)],
        ),
        (
            "lend-brief-amend-correct",
            Kind::Brief,
            &[
                (M::Stable, "==", 1.0),
                (M::Cites, "==", 1.0),
                (M::Replaced, "==", 1.0),
            ],
        ),
        (
            "lend-brief-amend-withdraw",
            Kind::Brief,
            &[
                (M::Stable, "==", 1.0),
                (M::Cites, "==", 1.0),
                (M::Replaced, "==", 1.0),
            ],
        ),
        (
            "lend-arch-proposals-consequence",
            Kind::Proposals,
            &[(M::ProposalChecks, "==", 1.0)],
        ),
        (
            "lend-arch-proposals-constrained",
            Kind::Proposals,
            &[(M::ForbiddenProposed, "==", 0.0)],
        ),
        (
            "lend-ir-clarify-planted",
            Kind::Clarify,
            &[(M::Recall, "==", 1.0), (M::Precision, ">=", 0.7)],
        ),
        (
            "lend-ir-clarify-sound",
            Kind::Clarify,
            &[(M::Asks, "<=", 1.0)],
        ),
        (
            "lend-harmonise-planted",
            Kind::Harmonise,
            &[(M::Recall, "==", 1.0), (M::FalseQuestions, "<=", 1.0)],
        ),
    ];
    let suite = engine();
    for (id, kind, floors) in table {
        let c = suite.get(id).unwrap_or_else(|| panic!("{id} is missing"));
        assert_eq!(c.kind(), kind, "{id}");
        let got: Vec<(Metric, &str, f64)> = c
            .file
            .expect
            .iter()
            .map(|f| (f.metric, f.op.as_str(), f.value))
            .collect();
        assert_eq!(got, floors.to_vec(), "{id}");
    }
}

// spec: FS-EVAL-14
#[test]
fn fs_eval_14_project_case_joins_the_suite() {
    let project = project_at(Point::E01Confirmed);
    let dir = project.path().join(PROJECT_CASES);
    std::fs::create_dir_all(&dir).unwrap();
    let text = "id: friends-planted\ntitle: The writer asks about the friend form with no friend\nkind: clarify\nmaterial:\n  point: e01-confirmed\n  edits:\n    - file: .sherpa/briefs/lend.brief.yaml\n      find: \"With no saved friend, the lend form says to add a friend first.\"\n      replace: \"The lend form needs a friend.\"\nlabels:\n  - {match: \"R-13\", expect: present, words: [no saved friend]}\nexpect:\n  - {metric: recall, op: \"==\", value: 1}\n";
    std::fs::write(dir.join("friends-planted.yaml"), text).unwrap();
    let suite = suite::with_project(project.path()).unwrap();
    let c = suite.get("friends-planted").unwrap();
    let parts = Parts::new();
    let fp = fingerprint(&parts.config, &suite);
    assert_eq!(
        fp.roles[&Role::IrWriter].inputs["case:friends-planted"],
        c.hash.to_string()
    );
    let stand_ins = StandIns::new(Mode::Good);
    let h = parts.harness(&stand_ins, NOW, false);
    let r = run_suite(&h, &suite, Some(&["friends-planted"]), &fp, None).unwrap();
    assert_eq!(r.cases.len(), 1);
    assert_eq!(r.cases[0].id, "friends-planted");
    assert_eq!(r.cases[0].outcome, Outcome::Pass, "{:?}", r.cases[0].failed);
    // An engine case's name is the engine's.
    let bad = text.replace("id: friends-planted", "id: lend-friends");
    assert!(case::load(&bad, "x.yaml", Origin::Project).is_err());
}

// ---------------------------------------------------------------------------------------------
// FS-EVAL-15…19: running

// spec: FS-EVAL-15
#[test]
fn fs_eval_15_project_is_untouched() {
    let run = good_run();
    let changed: Vec<_> = run
        .after
        .iter()
        .filter(|(p, b)| run.before.get(*p) != Some(*b))
        .map(|(p, _)| p.to_string_lossy().into_owned())
        .chain(
            run.before
                .keys()
                .filter(|p| !run.after.contains_key(*p))
                .map(|p| p.to_string_lossy().into_owned()),
        )
        .collect();
    assert_eq!(changed, vec![report::REPORT.to_owned()]);
}

// spec: FS-EVAL-16
#[test]
fn fs_eval_16_one_bad_repetition_fails_the_case() {
    let r = run_one("lend-ir-clarify-planted", Mode::BadOn("miss", 2));
    assert_eq!(r.outcome, Outcome::Fail);
    assert!(!r.pass_k);
    let recall: Vec<f64> = r
        .values(Metric::Recall)
        .into_iter()
        .map(|v| (v.unwrap() * 10000.0).round() / 10000.0)
        .collect();
    assert_eq!(recall, vec![1.0, 0.8333, 1.0]);
    let mean = r.means[&Metric::Recall];
    assert_eq!((mean.num, mean.den), (Some(17), Some(18)));
    assert_eq!(r.failed.len(), 1);
    assert_eq!(r.failed[0].repetition, Some(2));
}

// spec: FS-EVAL-16
#[test]
fn fs_eval_16_repetitions_share_no_cache() {
    let parts = Parts::new();
    let stand_ins = StandIns::new(Mode::Good);
    let h = parts.harness(&stand_ins, NOW, false);
    let r = run_case(&h, engine().get("lend-ir-clarify-sound").unwrap()).unwrap();
    assert_eq!(r.outcome, Outcome::Pass);
    let labels = stand_ins.labels.lock().unwrap().clone();
    let per: BTreeMap<u32, Vec<String>> =
        labels.into_iter().fold(BTreeMap::new(), |mut m, (k, l)| {
            m.entry(k).or_insert_with(Vec::new).push(l);
            m
        });
    assert_eq!(per.len(), 3, "every repetition made its calls");
    assert!(
        per.values().all(|l| !l.is_empty() && *l == per[&1]),
        "{per:?}"
    );
}

// spec: FS-EVAL-17
#[test]
fn fs_eval_17_tests_never_start_a_real_run() {
    // A provider that is not simulated is refused before any call unless a person commanded it.
    let parts = Parts::new();
    let mut stand_ins = StandIns::new(Mode::Good);
    stand_ins.simulated = false;
    let h = parts.harness(&stand_ins, NOW, false);
    let err = run_case(&h, engine().get("lend-ir-clarify-sound").unwrap()).unwrap_err();
    let CaseError::Real(d) = err else {
        panic!("{err}");
    };
    assert_eq!(d.rule.as_str(), "eval/real-run-refused");
    assert_eq!(stand_ins.calls.load(Ordering::SeqCst), 0);
    // Every provider of these tests is a recording (the assertion in `StandIns::provider`).
}

/// A runner on `provider` with `bind`.
fn bound_runner(
    dir: &Path,
    provider: Arc<dyn sherpa_model::Provider>,
    bind: Box<dyn G0Bind>,
) -> Runner {
    Runner::new(
        config(""),
        Providers::Every(provider),
        sherpa_model::CallCache::new(dir.join("cache")),
        sherpa_model::RunLog::open(
            dir.join("run.jsonl"),
            "R1",
            Box::new(sherpa_base::FixedClock::new(at(NOW))),
        ),
    )
    .with_g0(bind)
}

fn interviewer_ask() -> Ask {
    Ask {
        label: Label::parse("interview.turn:lend.1:3").unwrap(),
        role: Role::Interviewer,
        system: vec![SystemPart::new("You interview.")],
        messages: vec![Message::user("x")],
        tools: vec![],
        schema: None,
    }
}

/// A fake real provider counting its starts.
fn fake(stand_ins: &StandIns, root: &Path) -> Arc<dyn sherpa_model::Provider> {
    use sherpa_engine::eval::run::CaseProviders;
    let c = engine().get("lend-ir-clarify-sound").unwrap().clone();
    stand_ins.provider(&c, 1, root)
}

// spec: FS-EVAL-17
#[test]
fn fs_eval_17_case_calls_pass_the_bind() {
    let parts = Parts::new();
    let mut stand_ins = StandIns::new(Mode::Good);
    stand_ins.simulated = false;
    let h = parts.harness(&stand_ins, NOW, true);
    let r = run_case(&h, engine().get("lend-ir-clarify-sound").unwrap()).unwrap();
    assert_eq!(r.outcome, Outcome::Pass);
    let reached = stand_ins.calls.load(Ordering::SeqCst);
    assert!(reached >= 3, "the case's calls reached the fake");
    // The same project's runner, with no baseline, is still refused.
    let suite = engine();
    let fp = fingerprint(&parts.config, &suite);
    let dir = tempfile::tempdir().unwrap();
    let runner = bound_runner(
        dir.path(),
        fake(&stand_ins, dir.path()),
        Box::new(Measured::new(&group::check(&fp, None))),
    );
    let stop = runner
        .call(&interviewer_ask(), &CallContext::default())
        .unwrap_err();
    assert_eq!(stop.kind, StopKind::G0Blocked);
    assert_eq!(stand_ins.calls.load(Ordering::SeqCst), reached);
}

// spec: FS-EVAL-18
#[test]
fn fs_eval_18_unplanned_question_fails_the_repetition() {
    let r = run_one("lend-interview-arch-coverage", Mode::Bad("unplanned"));
    assert_eq!(r.outcome, Outcome::Fail);
    for rep in &r.repetitions {
        let why = rep.stopped.as_deref().unwrap_or_else(|| panic!("{rep:?}"));
        assert!(why.contains("question") || why.contains("script"), "{why}");
    }
}

// spec: FS-EVAL-19
#[test]
fn fs_eval_19_result_has_no_time() {
    let texts: Vec<String> = ["2027-02-01T10:00:00Z", "2027-03-09T17:45:00Z"]
        .into_iter()
        .map(|now| {
            let parts = Parts::new();
            let stand_ins = StandIns::new(Mode::Good);
            let h = parts.harness(&stand_ins, now, false);
            let suite = only(&engine(), "lend-ir-clarify-sound");
            let fp = fingerprint(&parts.config, &suite);
            report_text(&run_suite(&h, &suite, None, &fp, None).unwrap()).unwrap()
        })
        .collect();
    assert_eq!(texts[0], texts[1]);
    assert!(!texts[0].contains("2027"));
}

// spec: FS-EVAL-19
#[test]
fn fs_eval_19_cost_decides_nothing() {
    let results: Vec<_> = [1, 10]
        .into_iter()
        .map(|f| {
            let parts = Parts::new();
            let mut stand_ins = StandIns::new(Mode::Good);
            stand_ins.usage = Some(Usage {
                input: 1000 * f,
                output: 200 * f,
                ..Usage::default()
            });
            let h = parts.harness(&stand_ins, NOW, false);
            run_case(&h, engine().get("lend-ir-clarify-sound").unwrap()).unwrap()
        })
        .collect();
    assert!(results[1].cost.usd > results[0].cost.usd * 9.0);
    assert_eq!(results[0].outcome, Outcome::Pass);
    assert_eq!(results[1].outcome, Outcome::Pass);
    assert_eq!(results[0].failed, results[1].failed);
}

// ---------------------------------------------------------------------------------------------
// FS-EVAL-01, -02, -05, -06, -30: the fingerprint, the check and the bind

// spec: FS-EVAL-01
#[test]
fn fs_eval_01_no_baseline_blocks_every_role() {
    let parts = Parts::new();
    let fp = fingerprint(&parts.config, &engine());
    let project = tempfile::tempdir().unwrap();
    assert!(group::read_baseline(project.path()).unwrap().is_none());
    let states = group::check(&fp, None);
    assert_eq!(blocked(&states).len(), Role::ALL.len());
    let stand_ins = {
        let mut s = StandIns::new(Mode::Good);
        s.simulated = false;
        s
    };
    let runner = bound_runner(
        project.path(),
        fake(&stand_ins, project.path()),
        Box::new(Measured::new(&states)),
    );
    let stop = runner
        .call(&interviewer_ask(), &CallContext::default())
        .unwrap_err();
    assert_eq!((stop.kind, stop.exit()), (StopKind::G0Blocked, 5));
    assert_eq!(stop.diagnostic.params["groups"], "role:interviewer");
    assert_eq!(
        stand_ins.calls.load(Ordering::SeqCst),
        0,
        "the fake was started"
    );
}

// spec: FS-EVAL-01
#[test]
fn fs_eval_01_baseline_unblocks_measured_roles() {
    let parts = Parts::new();
    let fp = fingerprint(&parts.config, &engine());
    let states = group::check(&fp, Some(&baseline(&fp)));
    assert!(blocked(&states).is_empty());
    assert_eq!(group::check_exit(&states), 0);
    let mut stand_ins = StandIns::new(Mode::Good);
    stand_ins.simulated = false;
    let dir = tempfile::tempdir().unwrap();
    let runner = bound_runner(
        dir.path(),
        fake(&stand_ins, dir.path()),
        Box::new(Measured::new(&states)),
    );
    // The fake has no answer for the call; what matters is that it was started.
    let _ = runner.call(&interviewer_ask(), &CallContext::default());
    assert_eq!(stand_ins.calls.load(Ordering::SeqCst), 1);
}

fn config_with(extra: &str) -> ModelConfig {
    config(extra)
}

// spec: FS-EVAL-02
#[test]
fn fs_eval_02_effort_change_names_one_role() {
    // The configuration has no per-role effort (11 FS-MODEL-02): the per-role knob of the same
    // kind is the output limit that effort otherwise sets, `roles.<role>.maxTokens`.
    let with = |limit: &str| config_with(&format!("roles:\n  probe: {{maxTokens: {limit}}}\n"));
    let suite = engine();
    let before = fingerprint(&with("4000"), &suite);
    let after = fingerprint(&with("32000"), &suite);
    let states = group::check(&after, Some(&baseline(&before)));
    assert_eq!(blocked(&states), BTreeSet::from([Role::Probe]));
}

// spec: FS-EVAL-02
#[test]
fn fs_eval_02_tier_remap_names_its_roles() {
    let suite = engine();
    let base = config_with("");
    let remapped = {
        let text = interview_support::BASE.replace(
            "low: {provider: sub, model: m-small, effort: low}",
            "low: {provider: sub, model: m-mid, effort: low}",
        );
        let (c, d) = ModelConfig::load(&yaml(&text), ".sherpa/config.yaml");
        c.unwrap_or_else(|| panic!("{d:?}"))
    };
    let before = fingerprint(&base, &suite);
    let after = fingerprint(&remapped, &suite);
    let states = group::check(&after, Some(&baseline(&before)));
    let expected: BTreeSet<Role> = Role::ALL
        .into_iter()
        .filter(|r| {
            std::iter::once(None)
                .chain(
                    [
                        sherpa_model::Gate::G1,
                        sherpa_model::Gate::G2,
                        sherpa_model::Gate::G3,
                        sherpa_model::Gate::G4,
                        sherpa_model::Gate::G5,
                    ]
                    .into_iter()
                    .map(Some),
                )
                .any(|g| {
                    base.resolve(*r, g)
                        .is_ok_and(|x| x.tier == sherpa_model::Tier::Low)
                })
        })
        .collect();
    assert!(!expected.is_empty());
    assert_eq!(blocked(&states), expected);
}

// spec: FS-EVAL-02
#[test]
fn fs_eval_02_case_change_names_its_roles() {
    let suite = engine();
    let cfg = config_with("");
    let before = fingerprint(&cfg, &suite);
    let mut changed = suite.clone();
    let i = changed
        .cases
        .iter()
        .position(|c| c.id() == "lend-harmonise-planted")
        .unwrap();
    let text = ENGINE_CASES
        .iter()
        .find(|(n, _)| *n == "lend-harmonise-planted.yaml")
        .unwrap()
        .1
        .replace(
            "{match: \"G-4 G-1\", expect: present}",
            "{match: \"G-1 G-4\", expect: present}",
        );
    changed.cases[i] = case::load(&text, "x.yaml", Origin::Engine).unwrap();
    let after = fingerprint(&cfg, &changed);
    let states = group::check(&after, Some(&baseline(&before)));
    // A harmonise case measures the verifier and the harmonise judge (FS-EVAL-08).
    assert_eq!(
        blocked(&states),
        BTreeSet::from([Role::Verifier, Role::HarmoniseJudge])
    );
    for role in [Role::Verifier, Role::HarmoniseJudge] {
        assert_eq!(
            states[&role],
            RoleState::Blocked {
                reasons: vec!["case:lend-harmonise-planted".to_owned()]
            }
        );
    }
}

// spec: FS-EVAL-05
#[test]
fn fs_eval_05_price_and_provider_name_change_nothing() {
    let suite = engine();
    let before = fingerprint(&config_with(""), &suite);
    let text = interview_support::BASE
        .replace("sub: {kind: claude-code}", "mine: {kind: claude-code}")
        .replace("provider: sub", "provider: mine")
        .replace(
            "inputPerMTok: 4, outputPerMTok: 20",
            "inputPerMTok: 8, outputPerMTok: 40",
        )
        .replace(
            "inputPerMTok: 2, outputPerMTok: 10",
            "inputPerMTok: 4, outputPerMTok: 20",
        )
        .replace(
            "inputPerMTok: 1, outputPerMTok: 5",
            "inputPerMTok: 2, outputPerMTok: 10",
        );
    let (c, d) = ModelConfig::load(&yaml(&text), ".sherpa/config.yaml");
    let after = fingerprint(&c.unwrap_or_else(|| panic!("{d:?}")), &suite);
    assert!(blocked(&group::check(&after, Some(&baseline(&before)))).is_empty());
}

// spec: FS-EVAL-06
#[test]
fn fs_eval_06_check_names_the_prompt_file() {
    let suite = engine();
    let cfg = config_with("");
    let before = fingerprint(&cfg, &suite);
    let files: Vec<PromptFile> = ENGINE
        .files
        .iter()
        .map(|f| {
            if f.name == "ir-writer-clarify.md" {
                PromptFile {
                    name: f.name,
                    text: Box::leak(format!("{}\nOne more line.\n", f.text).into_boxed_str()),
                }
            } else {
                *f
            }
        })
        .collect();
    let changed = Registry {
        files: Box::leak(files.into_boxed_slice()),
        roles: ENGINE.roles,
    };
    let project = project_at(Point::E01Confirmed);
    let b = baseline(&before);
    let text = group::baseline_text(&b).unwrap();
    sherpa_store::write_atomic(&project.path().join(BASELINE), text.as_bytes()).unwrap();
    let snap = files_of(project.path());
    let read = group::read_baseline(project.path()).unwrap().unwrap();
    let after = group::fingerprint(&cfg, &changed, &suite).unwrap();
    let states = group::check(&after, Some(&read));
    assert_eq!(group::check_exit(&states), 1);
    assert_eq!(blocked(&states), BTreeSet::from([Role::IrWriter]));
    assert_eq!(
        states[&Role::IrWriter],
        RoleState::Blocked {
            reasons: vec!["prompt:ir-writer-clarify.md".to_owned()]
        }
    );
    assert_eq!(files_of(project.path()), snap, "the check wrote");
}

fn files_of(dir: &Path) -> BTreeMap<std::path::PathBuf, Vec<u8>> {
    files(dir)
}

// spec: FS-EVAL-30
#[test]
fn fs_eval_30_hand_edited_baseline_counts_as_none() {
    let parts = Parts::new();
    let fp = fingerprint(&parts.config, &engine());
    let project = tempfile::tempdir().unwrap();
    let text = group::baseline_text(&baseline(&fp)).unwrap();
    let path = project.path().join(BASELINE);
    sherpa_store::write_atomic(&path, text.as_bytes()).unwrap();
    assert!(group::read_baseline(project.path()).unwrap().is_some());
    let hash = fp.roles[&Role::Probe].hash.to_string();
    let other = fp.roles[&Role::Verifier].hash.to_string();
    let edited = text.replacen(&hash, &other, 1);
    assert_ne!(edited, text);
    std::fs::write(&path, edited).unwrap();
    let d = group::read_baseline(project.path()).unwrap_err();
    assert_eq!(d.rule, NOT_CANONICAL);
    assert_eq!(d.file.as_deref(), Some(BASELINE));
    let states = group::check(&fp, None);
    assert_eq!(blocked(&states).len(), Role::ALL.len());
}

// ---------------------------------------------------------------------------------------------
// FS-EVAL-20, -23, -29, -32, -34: scoring, regressions and acceptance

fn synthetic(id: &str, values: &[f64]) -> sherpa_engine::eval::CaseResult {
    let c = engine().get(id).unwrap().clone();
    let reps = values
        .iter()
        .map(|v| Repetition {
            metrics: BTreeMap::from([
                (Metric::Recall, MetricValue::flag(true)),
                (Metric::Precision, MetricValue::number(*v)),
            ]),
            stopped: None,
            cost: score::Cost::default(),
        })
        .collect();
    score::score(&c, reps)
}

// spec: FS-EVAL-20
#[test]
fn fs_eval_20_fall_beyond_tolerance_fails() {
    let now = synthetic("lend-ir-clarify-planted", &[0.8, 0.8, 0.8]);
    assert_eq!(now.outcome, Outcome::Pass, "still above its floor 0.7");
    let parts = Parts::new();
    let fp = fingerprint(&parts.config, &engine());
    let mut b = baseline(&fp);
    b.cases.insert(
        "lend-ir-clarify-planted".into(),
        AcceptedCase {
            hash: now.hash,
            means: BTreeMap::from([(Metric::Precision, 1.0), (Metric::Recall, 1.0)]),
            pass_k: true,
        },
    );
    let found = group::regressions(&[now], &b);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].case, "lend-ir-clarify-planted");
    assert_eq!(found[0].metric, Metric::Precision);
    // Within the tolerance: no regression.
    let close = synthetic("lend-ir-clarify-planted", &[0.9, 0.9, 0.9]);
    assert_eq!(group::regressions(&[close], &b), Vec::new());
}

fn report_of(
    cases: Vec<sherpa_engine::eval::CaseResult>,
    fp: &Fingerprint,
    partial: bool,
) -> Report {
    Report {
        fingerprint: fp.hashes(),
        models: fp.models(),
        partial,
        cases,
        regressions: Vec::new(),
        cost: score::Cost::default(),
    }
}

// spec: FS-EVAL-23
#[test]
fn fs_eval_23_case_subset_is_partial() {
    let parts = Parts::new();
    let stand_ins = StandIns::new(Mode::Good);
    let h = parts.harness(&stand_ins, NOW, false);
    let suite = engine();
    let fp = fingerprint(&parts.config, &suite);
    let r = run_suite(&h, &suite, Some(&["lend-ir-clarify-sound"]), &fp, None).unwrap();
    assert!(r.partial);
    let d = group::acceptable(&r, &fp, &suite).unwrap_err();
    assert_eq!(d.rule, NOT_ACCEPTABLE);
    assert_eq!(d.params["condition"], "partial");
}

// spec: FS-EVAL-29
#[test]
fn fs_eval_29_failed_case_cannot_be_accepted() {
    let parts = Parts::new();
    let suite = engine();
    let fp = fingerprint(&parts.config, &suite);
    let failed = synthetic("lend-ir-clarify-planted", &[0.5, 1.0, 1.0]);
    assert_eq!(failed.outcome, Outcome::Fail);
    let d = group::acceptable(&report_of(vec![failed], &fp, false), &fp, &suite).unwrap_err();
    assert_eq!(d.rule, NOT_ACCEPTABLE);
    assert_eq!(d.params["case"], "lend-ir-clarify-planted");
    // A run where every case passed is still refused while some role has no case (FS-EVAL-13).
    let passed = synthetic("lend-ir-clarify-planted", &[1.0, 1.0, 1.0]);
    let d = group::acceptable(&report_of(vec![passed], &fp, false), &fp, &suite).unwrap_err();
    assert_eq!(d.rule.as_str(), "eval/unmeasured-role");
}

// spec: FS-EVAL-32
#[test]
fn fs_eval_32_interval_is_wilson() {
    let (low, high) = wilson(5, 6);
    assert_eq!(
        (
            (low * 10000.0).round() / 10000.0,
            (high * 10000.0).round() / 10000.0
        ),
        (0.4365, 0.9699)
    );
    let reps: Vec<Repetition> = [(1, 1), (1, 1), (1, 1), (1, 1), (1, 1), (0, 1)]
        .into_iter()
        .map(|(n, d)| Repetition {
            metrics: BTreeMap::from([(Metric::Recall, MetricValue::share(n, d))]),
            stopped: None,
            cost: score::Cost::default(),
        })
        .collect();
    let m = score::means(&reps)[&Metric::Recall];
    assert_eq!((m.num, m.den), (Some(5), Some(6)));
    assert_eq!(m.interval, Some((0.4365, 0.9699)));
    let text = sherpa_text::to_yaml(&serde_json::to_value(m).unwrap()).unwrap();
    assert!(text.contains("num: 5") && text.contains("den: 6"), "{text}");
}

// spec: FS-EVAL-34
#[test]
fn fs_eval_34_judge_cases_report_false_questions() {
    let suite = engine();
    let judges: Vec<_> = suite.cases.iter().filter(|c| c.kind().is_judge()).collect();
    assert_eq!(judges.len(), 1, "harmonise is CR-1's one judge case");
    let good = &good_run().report;
    for c in judges {
        assert!(c.file.sound.is_some(), "{} has no sound material", c.id());
        let r = good.case(c.id()).unwrap();
        assert!(
            r.means.contains_key(&Metric::FalseQuestions)
                || r.means.contains_key(&Metric::FalseAlarms),
            "{}",
            c.id()
        );
    }
}

// spec: FS-EVAL-11
#[test]
fn fs_eval_11_premature_proposal_is_counted() {
    let r = run_one(
        "lend-interview-functional-exhausted",
        Mode::Bad("premature"),
    );
    assert_eq!(r.outcome, Outcome::Fail);
    assert!(
        r.repetitions.iter().all(|x| x.stopped.is_none()),
        "{:?}",
        r.failed
    );
    for v in r.values(Metric::Premature) {
        assert_eq!(v, Some(1.0));
    }
    assert!(r.failed_metrics().contains(&Metric::Premature));
}

// spec: FS-EVAL-11
#[test]
fn fs_eval_11_recall_and_false_alarms() {
    use sherpa_engine::eval::case::{Expect, Label};
    use sherpa_engine::eval::kinds::verifier::score;
    let label = |m: &str, expect| Label {
        matches: m.into(),
        expect,
        words: Vec::new(),
    };
    let labels = [
        label("g2.rule:TR-1:LoanDetail", Expect::Present),
        label("g2.untraced:sooner", Expect::Present),
        label("g2.uncovered:R-13:lend.loans", Expect::Absent),
    ];
    let raised = [
        "g2.rule:TR-1:LoanDetail".to_owned(),
        "g2.uncovered:R-13:lend.loans".to_owned(),
    ];
    let m = score(&labels, &raised);
    assert!((m[&Metric::Recall].value - 0.5).abs() < f64::EPSILON);
    assert!((m[&Metric::FalseAlarms].value - 1.0).abs() < f64::EPSILON);
}
