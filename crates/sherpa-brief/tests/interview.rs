//! The interview's programs: questions and answers as text (FS-BRIEF-12…14), the topic map
//! (FS-BRIEF-19), the shallow-question rule (FS-BRIEF-20, FS-BRIEF-21) and the meter (FS-BRIEF-22).

#![expect(
    clippy::unwrap_used,
    reason = "integration-test helpers fail the test by panicking"
)]

mod common;

use std::collections::BTreeMap;

use common::{lend, rules};
use regex::Regex;
use sherpa_brief::interview::{DEFAULT_WINDOW, TopicState, Why, banners, meter, topic_map};
use sherpa_brief::model::{Answer, By, Flag, Link, LinkKind, Question};
use sherpa_brief::question::{
    AnswerError, AskKind, InterviewerAnswer, PlatformWords, answer_turn, render, vet,
};
use sherpa_brief::{LinkId, Phase, Settled, Topic, Turn, TurnBody};
use sherpa_model::meter::PhaseMeter;

const AUTHOR: &str = "Lend Developer <developer@lend.example>";

fn at(minute: u32) -> sherpa_base::Timestamp {
    format!("2027-01-06T10:{minute:02}:00Z").parse().unwrap()
}

fn ask(topic: Topic, settled: &[(Topic, Settled)]) -> InterviewerAnswer {
    InterviewerAnswer {
        kind: AskKind::Question,
        question: format!("A question about {}?", topic.name()),
        options: Vec::new(),
        proposed: String::new(),
        topic,
        settled: settled.iter().copied().collect(),
        flag: None,
        points: Vec::new(),
    }
}

/// A link built from a script: each item is an interviewer question, answered by the person.
struct Script {
    link: Link,
}

impl Script {
    fn new(kind: LinkKind) -> Self {
        let link = Link {
            sherpa: sherpa_brief::model::Format::V1,
            record: sherpa_brief::model::LinkRecord::Marker,
            id: LinkId::new("lend", 1),
            brief: "lend".into(),
            kind,
            flow: "CH-0193a4f2-7c1e-7d3a-9b2f-4e6c8a1d2b3f".parse().unwrap(),
            from: 1,
            turns: Vec::new(),
        };
        Self { link }
    }

    fn question(&mut self, q: &InterviewerAnswer) -> u32 {
        let n = self.link.last() + 1;
        self.link.turns.push(q.to_turn(n));
        n
    }

    fn answer(&mut self, text: &str) {
        let n = self.link.last();
        let turn = answer_turn(&self.link, text, AUTHOR, at(n % 60)).unwrap();
        self.link.turns.push(turn);
    }
}

// spec: FS-BRIEF-12
#[test]
fn fs_brief_12_proposed_outside_options_is_dropped() {
    let mut q = ask(Topic::Limits, &[]);
    q.options = vec!["two weeks".into(), "one week".into()];
    q.proposed = "ten days".into();
    let turn = q.to_turn(4);
    let TurnBody::Question(written) = &turn.body else {
        panic!("not a question");
    };
    assert_eq!(written.options, ["two weeks", "one week"]);
    assert_eq!(written.proposed, None);
    assert_eq!(turn.by, By::Interviewer);
}

// spec: FS-BRIEF-12
#[test]
fn fs_brief_12_options_are_numbered_and_the_proposed_one_marked() {
    let options = ["two weeks".to_owned(), "one week".to_owned()];
    assert_eq!(
        render(
            "How long is a loan by default?",
            &options,
            Some("two weeks")
        ),
        "How long is a loan by default?\n\n1. two weeks (proposed)\n2. one week\n\nAnswer in your own words, by an option's number, or with \"proposed\" to take the proposed option."
    );
    assert_eq!(render("Anything else?", &[], None), "Anything else?");
    // The fixture's question with options was written this way.
    let (_, links) = lend();
    let with_options = links[0]
        .turns
        .iter()
        .find_map(|t| t.as_question().filter(|q| !q.options.is_empty()))
        .unwrap();
    assert_eq!(
        with_options.text,
        render(
            "How far ahead can the due date be?",
            &with_options.options,
            with_options.proposed.as_deref()
        )
    );
}

// spec: FS-BRIEF-13
#[test]
fn fs_brief_13_off_list_topic_is_refused_by_program() {
    let found = vet(
        &ask(Topic::Steps, &[]),
        Phase::Architecture,
        &PlatformWords::default(),
    );
    assert_eq!(rules(&found), ["interview/off-topic"]);
    assert_eq!(
        rules(&vet(
            &ask(Topic::Data, &[]),
            Phase::Architecture,
            &PlatformWords::default()
        )),
        Vec::<&str>::new()
    );
}

// spec: FS-BRIEF-13
#[test]
fn fs_brief_13_platform_word_in_an_option_is_refused() {
    let words = PlatformWords {
        words: vec!["Room".into(), "Jetpack Compose".into()],
        names: vec![Regex::new(r"\bandroidx\.[a-z.]+").unwrap()],
    };
    let mut q = ask(Topic::Data, &[]);
    q.options = vec!["On this device only".into(), "In a Room database".into()];
    let found = vet(&q, Phase::Architecture, &words);
    assert_eq!(rules(&found), ["interview/platform-word"]);
    assert_eq!(found[0].pointer.as_deref(), Some("/options/1"));
    q.options = vec![
        "Kept with androidx.datastore".into(),
        "Kept on a server".into(),
    ];
    assert_eq!(found_word(&q, &words), Some("androidx.datastore".into()));
    q.options = vec!["A spare room for loans".into(), "None".into()];
    assert_eq!(
        found_word(&q, &words),
        Some("Room".into()),
        "words match whole, ignoring case"
    );
    q.options = vec!["Storeroom".into(), "None".into()];
    assert_eq!(
        rules(&vet(&q, Phase::Architecture, &words)),
        Vec::<&str>::new()
    );
}

fn found_word(q: &InterviewerAnswer, words: &PlatformWords) -> Option<String> {
    vet(q, Phase::Architecture, words)
        .first()
        .map(|d| d.params["word"].clone())
}

// spec: FS-BRIEF-14
#[test]
fn fs_brief_14_number_picks_the_option() {
    let mut script = Script::new(LinkKind::Architecture);
    let mut q = ask(Topic::Dependency, &[]);
    q.options = vec!["No third-party library".into(), "A storage library".into()];
    q.proposed = "No third-party library".into();
    script.question(&q);
    let by_number = answer_turn(&script.link, "1", AUTHOR, at(1)).unwrap();
    let chose = |t: &Turn| match &t.body {
        TurnBody::Answer(Answer { chose, .. }) => chose.clone(),
        _ => None,
    };
    assert_eq!(chose(&by_number).as_deref(), Some("No third-party library"));
    assert_eq!(by_number.text(), "1");
    let by_name = answer_turn(&script.link, "proposed", AUTHOR, at(1)).unwrap();
    assert_eq!(chose(&by_name).as_deref(), Some("No third-party library"));
    for words in ["3", "0", "1 please", "A library, I think"] {
        assert_eq!(
            chose(&answer_turn(&script.link, words, AUTHOR, at(1)).unwrap()),
            None,
            "{words}"
        );
    }
    assert_eq!(
        answer_turn(&script.link, "  ", AUTHOR, at(1)),
        Err(AnswerError::Empty)
    );
    assert_eq!(AnswerError::Empty.exit(), 2);
}

// spec: FS-BRIEF-14
#[test]
fn fs_brief_14_answer_without_question_is_refused() {
    let (_, links) = lend();
    let last = links[1].turns.last().unwrap();
    assert!(last.is_person());
    let refused = answer_turn(&links[1], "One more thing.", AUTHOR, at(0)).unwrap_err();
    assert_eq!((refused, refused.exit()), (AnswerError::NoQuestion, 5));
}

// spec: FS-BRIEF-19
#[test]
fn fs_brief_19_unknown_offline_is_open_after_i_dont_know() {
    use Settled::{New, Unknown};
    let mut script = Script::new(LinkKind::Architecture);
    script.question(&ask(Topic::Data, &[]));
    script.answer("Only on my phone. If I lose the phone I lose the list; that's fine.");
    script.question(&ask(Topic::Offline, &[(Topic::Data, New)]));
    script.answer("I don't know.");
    script.question(&ask(Topic::Auth, &[(Topic::Offline, Unknown)]));
    let map: BTreeMap<Topic, TopicState> = topic_map(&script.link, Phase::Architecture)
        .into_iter()
        .collect();
    assert_eq!(map[&Topic::Offline], TopicState::Open);
    assert_eq!(map[&Topic::Data], TopicState::Settled);
    assert_eq!(map[&Topic::TeamRule], TopicState::Untouched);
    assert_eq!(map.len(), 10);
}

fn all_but(missing: Topic) -> Vec<(Topic, Settled)> {
    Phase::Functional
        .topics()
        .iter()
        .filter(|t| **t != missing)
        .map(|t| (*t, Settled::New))
        .collect()
}

// spec: FS-BRIEF-20
#[test]
fn fs_brief_20_flag_without_coverage_shows_no_banner() {
    let mut script = Script::new(LinkKind::Functional);
    let mut labels: Vec<(Topic, Settled)> = Vec::new();
    for topic in Phase::Functional
        .topics()
        .iter()
        .filter(|t| **t != Topic::NonFunctional)
    {
        let mut q = ask(*topic, &labels);
        q.flag = Some(Flag {
            propose: true,
            why: "covered".into(),
        });
        script.question(&q);
        script.answer("Something new.");
        labels = vec![(*topic, Settled::New)];
    }
    for _ in 0..4 {
        let mut q = ask(Topic::Steps, &[(Topic::Steps, Settled::Restated)]);
        q.flag = Some(Flag {
            propose: true,
            why: "covered".into(),
        });
        script.question(&q);
        script.answer("As I said.");
    }
    assert!(banners(&script.link, Phase::Functional, DEFAULT_WINDOW).is_empty());
}

/// Coverage arrives with the question that labels the third low-novelty answer.
fn low_novelty() -> (Script, u32) {
    use Settled::{Empty, None as Nothing, Restated};
    let mut script = Script::new(LinkKind::Functional);
    script.question(&ask(Topic::Terms, &[]));
    script.answer("A loan is one thing lent to one friend.");
    script.question(&ask(Topic::Steps, &all_but(Topic::NonFunctional)));
    script.answer("I open the app and see the loans.");
    script.question(&ask(Topic::Steps, &[(Topic::Steps, Restated)]));
    script.answer("Then I tap a loan.");
    script.question(&ask(Topic::Steps, &[(Topic::Steps, Nothing)]));
    script.answer("Nothing about speed.");
    let n = script.question(&ask(
        Topic::NonFunctional,
        &[(Topic::Steps, Restated), (Topic::NonFunctional, Empty)],
    ));
    (script, n)
}

// spec: FS-BRIEF-20
#[test]
fn fs_brief_20_banner_on_low_novelty() {
    let (script, n) = low_novelty();
    let shown = banners(&script.link, Phase::Functional, DEFAULT_WINDOW);
    assert_eq!(shown.keys().copied().collect::<Vec<_>>(), [n]);
    assert_eq!(shown[&n].phase, Phase::Functional);
    assert!(shown[&n].why.contains(&Why::LowNovelty), "{:?}", shown[&n]);
}

// spec: FS-BRIEF-21
#[test]
fn fs_brief_21_declined_banner_cools_down_until_new_then_a_window() {
    use Settled::{New, None as Nothing, Restated};
    let (mut script, first) = low_novelty();
    script.answer("Also, loans can have a colour.");
    let quiet = [
        script.question(&ask(
            Topic::NonFunctional,
            &[(Topic::NonFunctional, Restated)],
        )),
        {
            script.answer("As I said.");
            script.question(&ask(
                Topic::NonFunctional,
                &[(Topic::NonFunctional, Restated)],
            ))
        },
    ];
    script.answer("Yes, a second.");
    let after_new = script.question(&ask(Topic::NonFunctional, &[(Topic::NonFunctional, New)]));
    script.answer("Same as before.");
    let w1 = script.question(&ask(
        Topic::NonFunctional,
        &[(Topic::NonFunctional, Restated)],
    ));
    script.answer("Nothing more.");
    let w2 = script.question(&ask(
        Topic::NonFunctional,
        &[(Topic::NonFunctional, Nothing)],
    ));
    script.answer("Same.");
    let again = script.question(&ask(
        Topic::NonFunctional,
        &[(Topic::NonFunctional, Restated)],
    ));
    let shown = banners(&script.link, Phase::Functional, DEFAULT_WINDOW);
    assert!(shown.contains_key(&first));
    for n in quiet.into_iter().chain([after_new, w1, w2]) {
        assert!(!shown.contains_key(&n), "banner at {n}: {shown:?}");
    }
    assert!(shown.contains_key(&again), "{shown:?}");
}

// spec: FS-BRIEF-22
#[test]
fn fs_brief_22_meter_counts_the_link() {
    let (_, links) = lend();
    let calls = PhaseMeter {
        last_input: 1200,
        input: 30_000,
        output: 4_000,
        cost_usd: 0.42,
        notional: true,
    };
    let m = meter(&links[0], &calls, None);
    assert_eq!(
        (m.questions, m.answers, m.read_backs, m.turns),
        (26, 25, 0, 54)
    );
    assert_eq!(m.minutes, 54);
    assert_eq!(
        (m.input_tokens_last, m.input_tokens, m.output_tokens),
        (1200, 30_000, 4_000)
    );
    assert!(m.notional);
    // While the phase is open, minutes run to now: ten more minutes on the clock, ten more shown.
    let later: sherpa_base::Timestamp = "2027-01-04T10:03:00Z".parse().unwrap();
    assert_eq!(meter(&links[0], &calls, Some(later)).minutes, 63);
}

#[test]
fn question_for_the_ir_holds_about() {
    let turn = Turn {
        n: 1,
        by: By::IrWriter,
        body: TurnBody::Question(Question {
            text: "Is a loan due on its due date?".into(),
            topic: None,
            about: vec!["R-3".into(), "lend.loans".into()],
            affects: Vec::new(),
            options: Vec::new(),
            proposed: None,
            settled: BTreeMap::new(),
            flag: None,
        }),
    };
    assert_eq!(turn.about_entries(), ["R-3".parse().unwrap()]);
}
