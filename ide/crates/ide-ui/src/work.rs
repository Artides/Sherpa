//! I3 in the window: the flow panel (plan 7.3), the inbox (7.4), the packet drawer, the start dialogs and the Ask input.
//! Every button calls one act of `ide_core::acts`; what to offer comes from `ide_core::flow` and `ide_core::inbox`, never
//! from here.

use std::collections::HashMap;
use std::sync::Arc;

use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::text::TextView;
use gpui_kit::prelude::*;
use gpui_kit::*;
use ide_core::acts::{ActError, Acts, Observed, ShownPacket};
use ide_core::code::{self, Fate};
use ide_core::flow::{self, Approve, History, Numbers, PhaseState, Primary};
use ide_core::inbox::{self, Card, Drafts, QuestionAct, QuestionCard, RESOLVE_ANSWERS};
use ide_core::model::FlowStatus;
use ide_core::theme::{Token, size};
use ide_core::{Connection, SigningState};
use serde_json::{Value, json};

use crate::colors::Colors;
use crate::shell::{Center, Pressable, Shell, button, disabled_button};

/// The ways to start a flow A (7.3); the IR edit and code flows arrive with I4 and I5.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum StartMode {
    Interview,
    Drafts,
    Feature,
    Intent,
}

impl StartMode {
    const ALL: [StartMode; 4] = [StartMode::Interview, StartMode::Drafts, StartMode::Feature, StartMode::Intent];

    fn word(self) -> &'static str {
        match self {
            StartMode::Interview => "New app from an interview",
            StartMode::Drafts => "New app from drafts",
            StartMode::Feature => "New feature (incremental interview)",
            StartMode::Intent => "Intent on a frozen feature",
        }
    }
}

pub(crate) struct StartForm {
    mode: StartMode,
    brief: Entity<InputState>,
    text: Entity<InputState>,
    ir: Entity<InputState>,
}

/// What an act said when it did not go through, shown in the panel until the next act.
#[derive(Clone)]
pub(crate) struct Notice {
    tone: Token,
    text: String,
}

pub(crate) struct Work {
    acts: Option<(usize, Arc<Acts>)>,
    histories: HashMap<String, History>,
    pub(crate) numbers: HashMap<String, Numbers>,
    shows: HashMap<String, Value>,
    show_open: bool,
    /// The Result packet a `flow.next` prepared, by flow: shown without staging it again.
    prepared: HashMap<String, Value>,
    /// The packet in the drawer, and the status it was shown for.
    pub(crate) shown: Option<(ShownPacket, FlowStatus)>,
    drawer_scroll: ScrollHandle,
    pub(crate) drafts: Drafts,
    answers: HashMap<String, Entity<InputState>>,
    conventions: HashMap<String, Entity<InputState>>,
    /// The act under way, by its words; one at a time.
    busy: Option<String>,
    /// Flows B whose intent the person marked as meaning no change of behaviour.
    neutral: std::collections::HashSet<String>,
    notices: HashMap<String, Notice>,
    start: StartForm,
    pub(crate) ask: Entity<InputState>,
    subscriptions: Vec<Subscription>,
}

fn text_input(window: &mut Window, cx: &mut App, placeholder: &str) -> Entity<InputState> {
    let placeholder = placeholder.to_string();
    cx.new(|cx| InputState::new(window, cx).placeholder(placeholder))
}

impl Work {
    pub(crate) fn new(window: &mut Window, cx: &mut App) -> Self {
        Self {
            acts: None,
            histories: HashMap::new(),
            numbers: HashMap::new(),
            shows: HashMap::new(),
            show_open: false,
            prepared: HashMap::new(),
            shown: None,
            drawer_scroll: ScrollHandle::new(),
            drafts: Drafts::default(),
            answers: HashMap::new(),
            conventions: HashMap::new(),
            busy: None,
            neutral: Default::default(),
            notices: HashMap::new(),
            start: StartForm {
                mode: StartMode::Interview,
                brief: text_input(window, cx, "The brief's ID, e.g. notes"),
                text: text_input(window, cx, "What you ask for, in your words"),
                ir: text_input(window, cx, "The IR, e.g. notes.feature (or IR IDs separated by spaces for drafts)"),
            },
            ask: text_input(window, cx, "Ask sherpa… a new app, a feature, an intent"),
            subscriptions: Vec::new(),
        }
    }
}

fn value(e: &Entity<InputState>, cx: &App) -> String {
    e.read(cx).value().trim().to_string()
}

impl Shell {
    /// The acts of the current connection; made again when the engine restarted.
    fn acts(&mut self) -> Option<Arc<Acts>> {
        let client = self.session.as_ref().and_then(|s| s.client())?;
        let id = Arc::as_ptr(&client) as usize;
        if let Some((have, acts)) = &self.work.acts
            && *have == id
        {
            return Some(acts.clone());
        }
        let acts = Arc::new(Acts::new(client, &self.launch.root, self.settings.signing_key.clone()));
        self.work.acts = Some((id, acts.clone()));
        Some(acts)
    }

    pub(crate) fn work_acts(&mut self) -> Option<Arc<Acts>> {
        self.acts()
    }

    pub(crate) fn signing_state(&self) -> SigningState {
        match &self.snapshot.connection {
            Connection::Connected(c) => self.snapshot.project.signing(c.signing, self.settings.signing_key.as_deref()),
            _ => SigningState::Disabled { reason: "the engine is not connected".into() },
        }
    }

    pub(crate) fn open_flow(&mut self, id: String, cx: &mut Context<Self>) {
        self.center = Center::Flow(id.clone());
        self.refresh_flow(&id, cx);
        cx.notify();
    }

    pub(crate) fn open_inbox(&mut self, cx: &mut Context<Self>) {
        self.center = Center::Inbox;
        cx.notify();
    }

    pub(crate) fn open_start(&mut self, mode: StartMode, text: Option<String>, window: &mut Window, cx: &mut Context<Self>) {
        self.work.start.mode = mode;
        if let Some(t) = text {
            self.work.start.text.update(cx, |s, cx| s.set_value(t, window, cx));
        }
        self.center = Center::Start;
        cx.notify();
    }

    /// The start of a flow on an IR with its text prefilled: Propose change…, Propose this rename… (plan 0.4 point 9).
    pub(crate) fn open_start_on(&mut self, mode: StartMode, ir: String, text: String, window: &mut Window, cx: &mut Context<Self>) {
        self.work.start.ir.update(cx, |s, cx| s.set_value(ir, window, cx));
        self.open_start(mode, Some(text), window, cx);
    }

    /// Reads the three numbers and the record's history for the panel. Reads only.
    fn refresh_flow(&mut self, id: &str, cx: &mut Context<Self>) {
        let Some(acts) = self.acts() else { return };
        let id = id.to_string();
        let task = self.runtime.spawn({
            let id = id.clone();
            async move {
                let cost = acts.cost(&id).await;
                let count = acts.count(&id).await;
                let show = acts.show(&id).await;
                (cost, count, show)
            }
        });
        cx.spawn(async move |this, cx| {
            let Ok((cost, count, show)) = task.await else { return };
            let _ = this.update(cx, |this, cx| {
                if let Ok(cost) = cost {
                    this.work.numbers.insert(id.clone(), Numbers::of(&cost, count.as_ref().ok()));
                }
                if let Ok(show) = show {
                    this.work.shows.insert(id.clone(), show);
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Runs one act on a flow: reads the status again, refuses when it is not the one the person was shown, then acts.
    fn act<F, Fut>(&mut self, id: String, words: &str, cx: &mut Context<Self>, act: F)
    where
        F: FnOnce(Arc<Acts>, Observed) -> Fut + Send + 'static,
        Fut: std::future::Future<Output = Result<Value, ActError>> + Send + 'static,
    {
        if self.work.busy.is_some() {
            return;
        }
        let Some(acts) = self.acts() else {
            self.work.notices.insert(id, Notice { tone: Token::Bad, text: "The engine is not connected.".into() });
            cx.notify();
            return;
        };
        let shown_status = self.snapshot.project.flows.get(&id).cloned();
        self.work.busy = Some(words.to_string());
        self.work.notices.remove(&id);
        let task = self.runtime.spawn({
            let id = id.clone();
            async move {
                let observed = acts.observe(&id).await?;
                if let Some(shown) = &shown_status
                    && (shown.phase != observed.status.phase
                        || shown.waiting != observed.status.waiting
                        || shown.next != observed.status.next)
                {
                    return Err(ActError::Moved("the flow changed since it was shown: read it again".into()));
                }
                act(acts, observed).await
            }
        });
        cx.spawn(async move |this, cx| {
            let answer = task.await.unwrap_or_else(|e| Err(ActError::Connection(e.to_string())));
            let _ = this.update(cx, |this, cx| this.after_act(&id, answer, cx));
        })
        .detach();
        cx.notify();
    }

    fn after_act(&mut self, id: &str, answer: Result<Value, ActError>, cx: &mut Context<Self>) {
        self.work.busy = None;
        let history = self.work.histories.entry(id.to_string()).or_default();
        match answer {
            Ok(value) => {
                history.clear();
                if value["ran"] == "result-packet" {
                    self.work.prepared.insert(id.to_string(), value["result"].clone());
                }
            }
            Err(ActError::Failed(f)) => {
                let mut text =
                    format!("{} — {}{}", f.headline(), f.message, f.rule.as_deref().map(|r| format!(" ({r})")).unwrap_or_default());
                if let Some(words) = code::explain(&f) {
                    text = format!("{words} The engine says: {text}");
                }
                self.work.notices.insert(id.to_string(), Notice { tone: f.tone(), text });
                history.push(f);
            }
            Err(e @ (ActError::Conflict(_) | ActError::Moved(_))) => {
                self.work.notices.insert(
                    id.to_string(),
                    Notice { tone: Token::Human, text: format!("{e}. Read again; what you typed is kept, not sent.") },
                );
            }
            Err(e) => {
                self.work.notices.insert(id.to_string(), Notice { tone: Token::Bad, text: e.to_string() });
            }
        }
        if let Some(session) = &self.session {
            session.reload();
        }
        self.refresh_flow(id, cx);
        cx.notify();
    }

    pub(crate) fn cancel_running(&mut self, cx: &mut Context<Self>) {
        let Some(acts) = self.acts() else { return };
        self.runtime.spawn(async move {
            let _ = acts.cancel().await;
        });
        cx.notify();
    }

    fn run_next(&mut self, id: String, cx: &mut Context<Self>) {
        self.act(id, "Running the next step", cx, |acts, o| async move { acts.next(&o, None, None).await });
    }

    /// Prepares a neutral flow B's Result packet with the fate the person chose (plan 7.3).
    fn run_next_with_fate(&mut self, id: String, fate: Fate, cx: &mut Context<Self>) {
        self.act(id, "Preparing the Result", cx, move |acts, o| async move {
            let (f, r) = fate.params();
            acts.next(&o, Some(f), r).await
        });
    }

    fn answer_input(&mut self, key: &str, window: &mut Window, cx: &mut Context<Self>) -> Entity<InputState> {
        if let Some(e) = self.work.answers.get(key) {
            return e.clone();
        }
        // Made once per card and kept: a reload of the model never drops what the person typed.
        let e = text_input(window, cx, "Your answer, in your words");
        let draft = self.work.drafts.get(key).to_string();
        if !draft.is_empty() {
            e.update(cx, |s, cx| s.set_value(draft, window, cx));
        }
        self.work.answers.insert(key.to_string(), e.clone());
        e
    }

    fn convention_input(&mut self, key: &str, window: &mut Window, cx: &mut Context<Self>) -> Entity<InputState> {
        if let Some(e) = self.work.conventions.get(key) {
            return e.clone();
        }
        let e = text_input(window, cx, "Also record as a team convention (optional): the convention's text");
        self.work.conventions.insert(key.to_string(), e.clone());
        e
    }

    /// Sends a question card's answer: the typed text, or the option the person clicked.
    fn send_answer(&mut self, card: QuestionCard, picked: Option<String>, cx: &mut Context<Self>) {
        let key = card.key();
        let typed = self.work.answers.get(&key).map(|e| value(e, cx)).unwrap_or_default();
        let text = picked.unwrap_or(typed);
        self.work.drafts.set(&key, text.clone());
        let convention = self.work.conventions.get(&key).map(|e| value(e, cx)).filter(|c| !c.is_empty());
        match (&card.act, &card.flow) {
            (QuestionAct::Answer, Some(id)) => {
                let q = card.id.clone();
                self.act(id.clone(), "Sending your answer", cx, move |acts, o| async move { acts.answer(&o, &q, &text).await });
            }
            (QuestionAct::Resolve, Some(id)) => {
                let q = card.id.clone();
                self.act(id.clone(), "Sending your answer", cx, move |acts, o| async move { acts.resolve(&o, &q, &text).await });
            }
            (QuestionAct::Close { brief }, flow) => {
                let brief = brief.clone();
                let version = self.snapshot.project.state.briefs.iter().find(|b| b.id == brief).and_then(|b| b.file_version.clone());
                let q = card.id.clone();
                let answer = (!text.is_empty()).then_some(text);
                let id = flow.clone().unwrap_or_else(|| format!("brief:{brief}"));
                self.act_plain(id, "Closing the question", cx, move |acts| async move {
                    acts.close_question(&brief, version.as_deref(), &q, answer.as_deref(), convention.as_deref()).await
                });
            }
            _ => {}
        }
    }

    /// An act that is not on one flow's status (a brief's question): no status to compare.
    fn act_plain<F, Fut>(&mut self, id: String, words: &str, cx: &mut Context<Self>, act: F)
    where
        F: FnOnce(Arc<Acts>) -> Fut + Send + 'static,
        Fut: std::future::Future<Output = Result<Value, ActError>> + Send + 'static,
    {
        if self.work.busy.is_some() {
            return;
        }
        let Some(acts) = self.acts() else { return };
        self.work.busy = Some(words.to_string());
        let task = self.runtime.spawn(async move { act(acts).await });
        cx.spawn(async move |this, cx| {
            let answer = task.await.unwrap_or_else(|e| Err(ActError::Connection(e.to_string())));
            let _ = this.update(cx, |this, cx| this.after_act(&id, answer, cx));
        })
        .detach();
        cx.notify();
    }

    /// Opens the drawer on the packet the flow waits for (the brief's is staged by a long call).
    pub(crate) fn show_packet(&mut self, id: String, cx: &mut Context<Self>) {
        let Some(acts) = self.acts() else { return };
        let prepared = self.work.prepared.get(&id).cloned();
        self.work.busy = Some("Getting the packet".into());
        let task = self.runtime.spawn({
            let id = id.clone();
            async move {
                let o = acts.observe(&id).await?;
                let shown = acts.packet(&o, prepared.as_ref()).await?;
                Ok::<_, ActError>((shown, o.status))
            }
        });
        cx.spawn(async move |this, cx| {
            let answer = task.await.unwrap_or_else(|e| Err(ActError::Connection(e.to_string())));
            let _ = this.update(cx, |this, cx| {
                this.work.busy = None;
                match answer {
                    Ok(shown) => {
                        this.work.drawer_scroll.set_offset(point(px(0.), px(0.)));
                        this.work.shown = Some(shown);
                    }
                    Err(e) => {
                        this.work.notices.insert(id.clone(), Notice { tone: Token::Bad, text: e.to_string() });
                    }
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    fn sign_shown(&mut self, cx: &mut Context<Self>) {
        let Some((shown, _)) = self.work.shown.clone() else { return };
        let id = shown.flow.clone();
        self.work.shown = None;
        self.work.prepared.remove(&id);
        self.act(id, "Signing", cx, move |acts, o| async move { acts.approve(&o, &shown).await });
    }

    fn start_flow(&mut self, cx: &mut Context<Self>) {
        let f = &self.work.start;
        let (brief, text, ir) = (value(&f.brief, cx), value(&f.text, cx), value(&f.ir, cx));
        let params = match f.mode {
            StartMode::Interview => json!({"mode": "create", "brief": brief, "request": text}),
            StartMode::Feature => json!({"mode": "spec", "brief": brief, "request": text}),
            StartMode::Drafts => json!({"mode": "create", "irs": ir.split_whitespace().collect::<Vec<_>>()}),
            StartMode::Intent => json!({"mode": "spec", "ir": ir, "intent": text}),
        };
        let missing = match f.mode {
            StartMode::Interview | StartMode::Feature => brief.is_empty() || text.is_empty(),
            StartMode::Drafts => ir.is_empty(),
            StartMode::Intent => ir.is_empty() || text.is_empty(),
        };
        if missing {
            self.work.notices.insert("start".into(), Notice { tone: Token::Bad, text: "Fill in every field this start needs.".into() });
            cx.notify();
            return;
        }
        self.act_plain("start".into(), "Starting the flow", cx, move |acts| async move { acts.start(params).await });
    }

    pub(crate) fn submit_ask(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = value(&self.work.ask, cx);
        if text.is_empty() {
            return;
        }
        self.work.ask.update(cx, |s, cx| s.set_value("", window, cx));
        // The person says which of the three it is on the start page; nothing starts from the text alone.
        self.open_start(StartMode::Interview, Some(text), window, cx);
    }

    pub(crate) fn wire_ask(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let ask = self.work.ask.clone();
        let sub = cx.subscribe_in(&ask, window, |this, _, event: &InputEvent, window, cx| {
            if let InputEvent::PressEnter { .. } = event {
                this.submit_ask(window, cx);
            }
        });
        self.work.subscriptions.push(sub);
    }

    // ---- drawing ----

    pub(crate) fn render_flow(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let c = self.colors();
        let Some(status) = self.snapshot.project.flows.get(id).cloned() else {
            return div()
                .p(px(16.))
                .text_color(c.get(Token::Ink3))
                .child(format!("{id} is not open (closed, parked, or not read yet)."))
                .into_any_element();
        };
        let history = self.work.histories.get(id);
        let view = flow::view(&status, history, self.work.numbers.get(id).cloned());
        let busy = self.work.busy.clone();
        let spine = div().flex().flex_wrap().gap(px(4.)).children(view.spine.iter().map(|p| {
            let (tone, glyph) = match p.state {
                PhaseState::Past => (Token::Ok, "✓"),
                PhaseState::Current => (Token::Accent, "◐"),
                PhaseState::Future => (Token::Ink3, "○"),
            };
            div()
                .flex()
                .gap(px(4.))
                .px(px(6.))
                .py(px(2.))
                .rounded(px(5.))
                .border_1()
                .border_color(c.get(if p.state == PhaseState::Current { Token::Accent } else { Token::Line }))
                .when(p.inside_result, |d| d.border_dashed())
                .text_size(px(size::SMALL_TEXT))
                .child(div().text_color(c.get(tone)).child(glyph))
                .child(div().text_color(c.get(Token::Ink2)).child(p.label))
        }));
        let id_owned = id.to_string();
        let primary: AnyElement = match (&view.primary, &busy) {
            (_, Some(words)) => div()
                .flex()
                .gap(px(8.))
                .items_center()
                .child(div().text_color(c.get(Token::Accent)).child(format!("◐ {words}…")))
                .child(button("cancel", "Cancel", false, c).on_click(cx.listener(|this, _, _, cx| this.cancel_running(cx))))
                .into_any_element(),
            (Primary::RunNext { .. }, None) if code::asks_fate(&status) => {
                let mut col = div().flex().flex_col().gap(px(6.)).child(
                    div()
                        .text_color(c.get(Token::Human))
                        .child("● This edit changes no behaviour. What becomes of it? Asked before the Result is prepared."),
                );
                for fate in Fate::ALL {
                    let id = id_owned.clone();
                    let name = SharedString::from(format!("fate-{:?}", fate));
                    col = col.child(
                        button(name, fate.words(), fate == Fate::PlatformOnlyNeutral, c)
                            .on_click(cx.listener(move |this, _, _, cx| this.run_next_with_fate(id.clone(), fate, cx))),
                    );
                }
                col.child(div().text_size(px(size::SMALL_TEXT)).text_color(c.get(Token::Ink3)).child(code::FATE_FINAL)).into_any_element()
            }
            (Primary::RunNext { label, .. }, None) => {
                let again = view.failure.as_ref().is_some_and(|f| f.offers_run_again());
                let refused = view.failure.as_ref().is_some_and(|f| f.refused());
                if refused {
                    disabled_button(label.clone(), "refused: change what the engine names before trying again", c).into_any_element()
                } else {
                    let words = if again { format!("Run again: {label}") } else { format!("Run next step: {label}") };
                    let id = id_owned.clone();
                    button("primary", words, true, c)
                        .on_click(cx.listener(move |this, _, _, cx| this.run_next(id.clone(), cx)))
                        .into_any_element()
                }
            }
            (Primary::Approve { what, .. }, None) => {
                let id = id_owned.clone();
                button("primary", format!("Review and sign {}", what.word()), true, c)
                    .on_click(cx.listener(move |this, _, _, cx| this.show_packet(id.clone(), cx)))
                    .into_any_element()
            }
            (Primary::Answer { .. } | Primary::Resolve { .. } | Primary::CloseQuestions { .. }, None) => {
                div().text_color(c.get(Token::Human)).child("● Answer below, or in the inbox.").into_any_element()
            }
            (Primary::Intent, None) => div().text_color(c.get(Token::Human)).child("● Say the intent below.").into_any_element(),
            (Primary::Decide, None) => {
                // The exception packet in the engine's words, then the three choices with what each does today (5.3).
                let mut col = div().flex().flex_col().gap(px(8.));
                match self.work.shows.get(id).and_then(code::exception_packet) {
                    Some(packet) => {
                        col = col.child(
                            div()
                                .p(px(10.))
                                .rounded(px(6.))
                                .border_1()
                                .border_color(c.get(Token::Line))
                                .child(TextView::markdown("exception-packet", packet.text.clone()).selectable(true)),
                        );
                    }
                    None => col = col.child(div().text_color(c.get(Token::Ink3)).child("Reading the exception packet…")),
                }
                for (choice, words) in code::DECISIONS {
                    let id = id_owned.clone();
                    col = col.child(
                        div()
                            .flex()
                            .gap(px(8.))
                            .items_center()
                            .child(button(SharedString::from(format!("decide-{choice}")), choice, false, c).on_click(cx.listener(
                                move |this, _, _, cx| {
                                    this.act(id.clone(), "Deciding", cx, move |acts, o| async move { acts.decide(&o, choice).await })
                                },
                            )))
                            .child(div().text_size(px(size::SMALL_TEXT)).text_color(c.get(Token::Ink2)).child(words)),
                    );
                }
                col.into_any_element()
            }
            (Primary::Rebase { .. }, None) => {
                let id = id_owned.clone();
                button("primary", "Rebase", true, c)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.act(id.clone(), "Rebasing", cx, |acts, o| async move { acts.rebase(&o).await })
                    }))
                    .into_any_element()
            }
            (Primary::Unblock { try_again: true, .. }, None) => {
                let id = id_owned.clone();
                button("primary", "Try again", true, c)
                    .on_click(cx.listener(move |this, _, _, cx| this.run_next(id.clone(), cx)))
                    .into_any_element()
            }
            (Primary::Unblock { try_again: false, .. }, None) => {
                div().text_color(c.get(Token::Blocked)).child("॥ Remove the cause the engine names, then read again.").into_any_element()
            }
            (Primary::Done, None) => div().text_color(c.get(Token::Ok)).child("✓ Done").into_any_element(),
        };
        let mut body = div()
            .id("flow-panel")
            .size_full()
            .overflow_y_scroll()
            .p(px(16.))
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(div().text_size(px(16.)).font_weight(FontWeight::SEMIBOLD).child(view.title.clone()))
            .child(spine)
            .child(div().text_color(c.get(Token::Ink2)).child(view.step.clone()))
            .child(div().text_color(c.get(Token::Ink)).child(view.sentence.clone()))
            .child(div().flex().child(primary));
        if let Some(why) = &view.stalled {
            body = body.child(banner(
                c,
                Token::Bad,
                format!("Stalled: the same step failed twice with nobody to act. The engine says: {why}"),
            ));
        }
        if let Some(behind) = &view.behind {
            body = body.child(banner(c, Token::Human, format!("Behind: {behind}. Only Rebase is offered.")));
        }
        if let Primary::Unblock { why, .. } = &view.primary {
            body = body.child(banner(c, Token::Blocked, format!("Blocked: {why}")));
        }
        if let Some(n) = self.work.notices.get(id) {
            body = body.child(banner(c, n.tone, n.text.clone()));
        }
        // The person's acts that are answered here: questions, the intent.
        match view.primary.clone() {
            Primary::Answer { .. } | Primary::Resolve { .. } | Primary::CloseQuestions { .. } => {
                let groups = inbox::groups(&self.snapshot.project, &self.snapshot.project.inbox);
                let cards: Vec<QuestionCard> = groups
                    .into_iter()
                    .flat_map(|g| g.cards)
                    .filter_map(|c| match c {
                        Card::Question(q) if q.flow.as_deref() == Some(id) => Some(q),
                        _ => None,
                    })
                    .collect();
                for card in cards {
                    let el = self.render_question(card, window, cx);
                    body = body.child(el);
                }
            }
            Primary::Intent => {
                let key = format!("{id}/intent");
                let input = self.answer_input(&key, window, cx);
                let id = id_owned.clone();
                let neutral = self.work.neutral.contains(id_owned.as_str());
                body = body.child(div().flex().gap(px(6.)).child(div().flex_1().child(Input::new(&input))).child(
                    button("send-intent", "Send the intent", true, c).on_click(cx.listener(move |this, _, _, cx| {
                        let text = this.work.answers.get(&key).map(|e| value(e, cx)).unwrap_or_default();
                        let neutral = this.work.neutral.contains(&id);
                        this.act(id.clone(), "Sending the intent", cx, move |acts, o| async move { acts.intent(&o, &text, neutral).await })
                    })),
                ));
                if status.is_b() {
                    let id = id_owned.clone();
                    body = body.child(
                        div()
                            .id("neutral")
                            .aria_label("Neutral intent")
                            .cursor_pointer()
                            .pressable(c)
                            .text_color(c.get(Token::Ink2))
                            .child(if neutral {
                                "☑ I do not mean to change behaviour (neutral)"
                            } else {
                                "☐ I do not mean to change behaviour (neutral)"
                            })
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if !this.work.neutral.remove(&id) {
                                    this.work.neutral.insert(id.clone());
                                }
                                cx.notify();
                            })),
                    );
                }
                body = body.child(div().text_size(px(size::SMALL_TEXT)).text_color(c.get(Token::Ink3)).child(
                    "In your own words: the engine refuses an intent that repeats eight words in a row from the reader's questions.",
                ));
            }
            _ => {}
        }
        if let Some(n) = &view.numbers {
            let [dollars, machine, people] = n.words();
            body = body.child(
                div()
                    .flex()
                    .gap(px(16.))
                    .text_size(px(size::SMALL_TEXT))
                    .text_color(c.get(Token::Ink2))
                    .child(dollars)
                    .child(machine)
                    .child(people),
            );
        }
        if let Some(show) = self.work.shows.get(id) {
            let open = self.work.show_open;
            body = body.child(
                div()
                    .id("history")
                    .aria_label(if open { "Hide the history" } else { "Show the history" })
                    .cursor_pointer()
                    .pressable(c)
                    .text_color(c.get(Token::Ink2))
                    .child(if open { "▾ History" } else { "▸ History" })
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.work.show_open = !this.work.show_open;
                        cx.notify();
                    })),
            );
            if open {
                body = body.child(history_view(show, c));
            }
        }
        body.into_any_element()
    }

    fn render_question(&mut self, card: QuestionCard, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let c = self.colors();
        let key = card.key();
        let input = self.answer_input(&key, window, cx);
        let busy = self.work.busy.is_some();
        let mut options = div().flex().flex_wrap().gap(px(6.));
        let choices: Vec<(String, String)> = match card.act {
            QuestionAct::Resolve => RESOLVE_ANSWERS.iter().map(|(v, w)| (v.to_string(), w.to_string())).collect(),
            _ => card.options.iter().map(|o| (o.clone(), o.clone())).collect(),
        };
        for (i, (sent, words)) in choices.into_iter().enumerate() {
            let is_default = card.default.as_deref() == Some(sent.as_str());
            let label = if is_default { format!("{words} · default") } else { words };
            let card2 = card.clone();
            options = options.child(
                button(SharedString::from(format!("opt-{key}-{i}")), label, false, c)
                    .when(is_default, |d| d.border_color(c.get(Token::Accent)))
                    .on_click(cx.listener(move |this, _, _, cx| this.send_answer(card2.clone(), Some(sent.clone()), cx))),
            );
        }
        let mut el = div()
            .p(px(10.))
            .rounded(px(6.))
            .border_1()
            .border_color(c.get(Token::Line))
            .bg(c.get(Token::Raised))
            .flex()
            .flex_col()
            .gap(px(6.))
            .child(
                div()
                    .flex()
                    .gap(px(8.))
                    .text_size(px(size::SMALL_TEXT))
                    .text_color(c.get(Token::Ink3))
                    .child(format!("{} · {}", card.id, card.by))
                    .when_some(card.due.clone(), |d, due| d.child(format!("due {due}")))
                    .when(card.delegated, |d| d.child("delegated")),
            )
            .child(div().text_color(c.get(Token::Ink)).child(card.text.clone()))
            .when(!card.about.is_empty(), |d| {
                d.child(
                    div()
                        .text_size(px(size::SMALL_TEXT))
                        .text_color(c.get(Token::Accent))
                        .child(format!("About: {}", card.about.join(", "))),
                )
            })
            .when(card.default.is_some() && card.options.is_empty() && card.act != QuestionAct::Resolve, |d| {
                d.child(
                    div()
                        .text_size(px(size::SMALL_TEXT))
                        .text_color(c.get(Token::Ink2))
                        .child(format!("Default (sent only if you choose it): {}", card.default.clone().unwrap_or_default())),
                )
            })
            .child(options);
        if card.act != QuestionAct::Resolve && card.act != QuestionAct::Elsewhere {
            let card2 = card.clone();
            el = el.child(div().flex().gap(px(6.)).child(div().flex_1().child(Input::new(&input))).child(if busy {
                disabled_button("Send", "a call is running", c).into_any_element()
            } else {
                button(SharedString::from(format!("send-{key}")), "Send", true, c)
                    .on_click(cx.listener(move |this, _, _, cx| this.send_answer(card2.clone(), None, cx)))
                    .into_any_element()
            }));
        }
        if card.offers_convention() {
            let conv = self.convention_input(&key, window, cx);
            el = el.child(Input::new(&conv));
            if let Some(d) = card.default.clone() {
                let card2 = card.clone();
                el = el.child(
                    button(SharedString::from(format!("default-{key}")), format!("Close with the default: {d}"), false, c)
                        .on_click(cx.listener(move |this, _, _, cx| this.send_answer(card2.clone(), Some(String::new()), cx))),
                );
            }
        }
        if card.act == QuestionAct::Elsewhere {
            el = el.child(div().text_size(px(size::SMALL_TEXT)).text_color(c.get(Token::Ink3)).child("Answered in the flow that asks it."));
        }
        el.into_any_element()
    }

    pub(crate) fn render_inbox(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let c = self.colors();
        let groups = inbox::groups(&self.snapshot.project, &self.snapshot.project.inbox);
        // Keep the drafts in step with the inputs, then say which were left without their question.
        let keys: Vec<String> = self.work.answers.keys().cloned().collect();
        for k in keys {
            let text = value(&self.work.answers[&k], cx);
            self.work.drafts.set(&k, text);
        }
        let orphans = self.work.drafts.orphans(&groups);
        let mut body = div()
            .id("inbox")
            .size_full()
            .overflow_y_scroll()
            .p(px(16.))
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .child(div().text_size(px(size::PAGE_HEADING)).font_weight(FontWeight::SEMIBOLD).child("Inbox"))
                    .when(self.snapshot.project.needs_you() > 0, |d| {
                        d.child(crate::chrome::chip(
                            crate::chrome::ChipState::Human,
                            format!("{} need you", self.snapshot.project.needs_you()),
                            size::CHIP,
                            c,
                        ))
                    }),
            )
            .child(
                div().text_color(c.get(Token::Ink3)).child("Questions and approvals, grouped by who answers. Later keeps an item here."),
            );
        if groups.is_empty() {
            body = body.child(div().text_color(c.get(Token::Ink3)).child("Nobody is waited on."));
        }
        for g in groups {
            body = body.child(div().pt(px(6.)).child(crate::chrome::section(g.who.to_uppercase(), c)));
            for card in g.cards {
                match card {
                    Card::Question(q) => {
                        let el = self.render_question(q, window, cx);
                        body = body.child(el);
                    }
                    Card::Packet(p) => {
                        let id = p.flow.clone();
                        body = body.child(
                            div()
                                .p(px(10.))
                                .rounded(px(8.))
                                .border_1()
                                .border_color(c.get(Token::Line))
                                .border_l_4()
                                .bg(c.get(Token::Raised))
                                .flex()
                                .items_center()
                                .gap(px(10.))
                                .child(crate::chrome::chip(crate::chrome::ChipState::Human, "Your review", size::TREE_CHIP + 3.0, c))
                                .child(div().flex_1().child(format!("Approve the {} packet", p.what.word())))
                                .child(
                                    div()
                                        .font_family(crate::chrome::MONO_FONT)
                                        .text_size(px(size::MONO_SMALL))
                                        .text_color(c.get(Token::Ink3))
                                        .child(p.flow.clone()),
                                )
                                .child(crate::chrome::hash_chip(SharedString::from(format!("hash-{}", p.flow)), &p.hash, c))
                                .child(crate::shell::copy_cli(
                                    SharedString::from(format!("cli-{}", p.flow)),
                                    format!("sherpa flow packet {}", p.flow),
                                    c,
                                ))
                                .child(
                                    button(SharedString::from(format!("review-{}", p.flow)), format!("Review {}", p.flow), true, c)
                                        .on_click(cx.listener(move |this, _, _, cx| this.show_packet(id.clone(), cx))),
                                ),
                        );
                    }
                }
            }
        }
        if !orphans.is_empty() {
            body = body.child(banner(
                c,
                Token::Human,
                format!(
                    "Not sent, their question is no longer asked: {}",
                    orphans.iter().map(|(k, v)| format!("{k}: “{v}”")).collect::<Vec<_>>().join("; ")
                ),
            ));
        }
        body.into_any_element()
    }

    pub(crate) fn render_start(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let c = self.colors();
        let mode = self.work.start.mode;
        let mut modes = div().flex().flex_wrap().gap(px(6.));
        for (i, m) in StartMode::ALL.into_iter().enumerate() {
            modes = modes.child(crate::shell::tab_button_dyn(("start-mode", i), m.word().into(), m == mode, c).on_click(cx.listener(
                move |this, _, _, cx| {
                    this.work.start.mode = m;
                    cx.notify();
                },
            )));
        }
        let field = |label: &str, input: &Entity<InputState>| {
            div()
                .flex()
                .flex_col()
                .gap(px(4.))
                .child(div().text_size(px(size::SMALL_TEXT)).text_color(c.get(Token::Ink3)).child(label.to_string()))
                .child(Input::new(input))
        };
        let f = &self.work.start;
        let mut body = div()
            .size_full()
            .p(px(16.))
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(div().text_size(px(16.)).font_weight(FontWeight::SEMIBOLD).child("Start a flow"))
            .child(modes);
        body = match mode {
            StartMode::Interview | StartMode::Feature => body.child(field("Brief", &f.brief)).child(field("What you ask for", &f.text)),
            StartMode::Drafts => body.child(field("The drafts' IR IDs", &f.ir)),
            StartMode::Intent => body
                .child(field("The frozen feature", &f.ir))
                .child(field("Your intent (signed with your key when the flow starts)", &f.text)),
        };
        let signing = self.signing_state();
        body = body.child(match (&signing, self.work.busy.is_some()) {
            (_, true) => disabled_button("Start", "a call is running", c).into_any_element(),
            (SigningState::Disabled { reason }, _) => div()
                .flex()
                .gap(px(8.))
                .child(disabled_button("Start", "flow.start is a signing act", c))
                .child(div().text_size(px(size::SMALL_TEXT)).text_color(c.get(Token::Blocked)).child(reason.clone()))
                .into_any_element(),
            _ => button("start", "Start", true, c).on_click(cx.listener(|this, _, _, cx| this.start_flow(cx))).into_any_element(),
        });
        body = body.child(
            div()
                .flex()
                .gap(px(6.))
                .text_size(px(size::SMALL_TEXT))
                .text_color(c.get(Token::Ink3))
                .child("A flow from an IR edit starts in the IR view: edit a draft, then Start a flow from this edit. A code flow arrives with the editor (I5)."),
        );
        if let Some(n) = self.work.notices.get("start") {
            body = body.child(banner(c, n.tone, n.text.clone()));
        }
        body.into_any_element()
    }

    /// The packet drawer (7.4): 336 px on the right, nothing dimmed. Sign is enabled only once the text was scrolled to its
    /// end, the hash is the one the flow waits for, and the key's role suffices.
    pub(crate) fn render_drawer(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        let c = self.colors();
        let (shown, status) = self.work.shown.clone()?;
        // Read to the end: the scroll reached its bottom (or the text fits).
        let max = self.work.drawer_scroll.max_offset().y;
        let at = -self.work.drawer_scroll.offset().y;
        if !shown.read_to_end {
            if at >= max - px(2.) && self.work.drawer_scroll.bounds().size.height > px(0.) {
                if let Some((s, _)) = &mut self.work.shown {
                    s.read_to_end = true;
                }
                cx.notify();
            } else {
                // Laid out after this frame, or scrolled by the person: look again on the next one until the end is seen.
                window.request_animation_frame();
            }
        }
        let live = self.snapshot.project.flows.get(&shown.flow).and_then(|s| s.waiting.as_ref()).and_then(|w| w.packet.clone());
        let waiting = status.waiting.clone().unwrap_or_default();
        let signing = self.signing_state();
        let signer = self.settings.signing_key.as_deref().and_then(|k| inbox::signer(&self.snapshot.project.approvers, k));
        let role_ok = signer.as_ref().map(|s| inbox::role_suffices(s, &waiting.who));
        let why_not: Option<String> = match &signing {
            SigningState::Disabled { reason } => Some(reason.clone()),
            SigningState::Enabled { .. } => shown.cannot_sign(live.as_deref()).or_else(|| match role_ok {
                Some(false) => Some(format!("your key's approver does not hold the role {}", waiting.who)),
                _ => None,
            }),
        };
        let key_line = match (&signing, &signer) {
            (SigningState::Enabled { key }, Some(s)) => format!("Signs as {} ({}) with {}", s.id, s.roles.join(", "), key.display()),
            (SigningState::Enabled { key }, None) => format!("Signs with {} (no approver lists its public key)", key.display()),
            (SigningState::Disabled { reason }, _) => format!("Cannot sign: {reason}"),
        };
        let what = match shown.what {
            Approve::Brief => "Brief (G1)",
            Approve::Behavior => "Behavior",
            Approve::Result => "Result",
        };
        let sign: AnyElement = match why_not {
            Some(why) => div()
                .flex()
                .flex_col()
                .gap(px(4.))
                .child(
                    div()
                        .px(px(10.))
                        .py(px(3.))
                        .rounded(px(5.))
                        .border_1()
                        .border_color(c.get(Token::Line))
                        .text_color(c.get(Token::Disabled))
                        .child("Sign"),
                )
                .child(div().text_size(px(size::SMALL_TEXT)).text_color(c.get(Token::Ink3)).child(why))
                .into_any_element(),
            None => button("sign", "Sign", true, c).on_click(cx.listener(|this, _, _, cx| this.sign_shown(cx))).into_any_element(),
        };
        Some(
            div()
                // The non-modal drawer (brief 1.6): an island beside the editor, which narrows; no scrim.
                .w(px(size::DRAWER))
                .flex_shrink_0()
                .h_full()
                .overflow_hidden()
                .rounded(px(size::ISLAND_RADIUS))
                .flex()
                .flex_col()
                .bg(c.get(Token::Raised))
                .border_1()
                .border_color(c.get(Token::LineStrong))
                .shadow_md()
                .child(
                    div()
                        .p(px(12.))
                        .flex()
                        .flex_col()
                        .gap(px(4.))
                        .border_b_1()
                        .border_color(c.get(Token::Line))
                        .child(div().font_weight(FontWeight::SEMIBOLD).child(format!("{what} · {}", shown.flow)))
                        .child(
                            div()
                                .text_size(px(size::SMALL_TEXT))
                                .text_color(c.get(Token::Ink3))
                                .child(format!("Packet {}", shown.short_hash())),
                        )
                        .child(div().text_size(px(size::SMALL_TEXT)).text_color(c.get(Token::Ink2)).child(shown.effect()))
                        .child(div().text_size(px(size::SMALL_TEXT)).text_color(c.get(Token::Ink2)).child(key_line))
                        .when(!shown.problems.is_empty(), |d| {
                            d.child(
                                div()
                                    .text_size(px(size::SMALL_TEXT))
                                    .text_color(c.get(Token::Bad))
                                    .child(format!("Not wholly in words: {}", shown.problems.join("; "))),
                            )
                        }),
                )
                .child(
                    div()
                        .id("packet-text")
                        .flex_1()
                        .min_h_0()
                        .overflow_y_scroll()
                        .track_scroll(&self.work.drawer_scroll)
                        .p(px(12.))
                        .child(TextView::markdown("packet-markdown", shown.text.clone()).selectable(true)),
                )
                .child(div().p(px(12.)).flex().gap(px(8.)).items_start().border_t_1().border_color(c.get(Token::Line)).child(sign).child(
                    button("later", "Later", false, c).on_click(cx.listener(|this, _, _, cx| {
                        this.work.shown = None;
                        cx.notify();
                    })),
                ))
                .into_any_element(),
        )
    }

    pub(crate) fn busy_words(&self) -> Option<String> {
        self.work.busy.clone()
    }
}

fn banner(c: Colors, tone: Token, text: String) -> Div {
    div().p(px(8.)).rounded(px(5.)).border_1().border_color(c.get(tone)).text_color(c.get(tone)).child(text)
}

/// The record's history from `flow.show`: steps, rounds, questions, outcome.
fn history_view(show: &Value, c: Colors) -> Div {
    let record = show.as_array().and_then(|a| a.first()).unwrap_or(show);
    let line = |label: &str, text: String| {
        div()
            .flex()
            .gap(px(8.))
            .text_size(px(size::SMALL_TEXT))
            .child(div().w(px(90.)).text_color(c.get(Token::Ink3)).child(label.to_string()))
            .child(div().flex_1().text_color(c.get(Token::Ink2)).child(text))
    };
    let steps = record["steps"].as_array().map(|a| a.iter().filter_map(Value::as_str).collect::<Vec<_>>().join(" → ")).unwrap_or_default();
    let rounds = record["rounds"].as_array().map(|a| a.len()).unwrap_or(0);
    let questions = record["questions"].as_array().map(|a| a.len()).unwrap_or(0);
    div()
        .flex()
        .flex_col()
        .gap(px(4.))
        .child(line("Steps", steps))
        .child(line("Rounds", rounds.to_string()))
        .child(line("Questions", questions.to_string()))
        .child(line("Outcome", record["outcome"].as_str().unwrap_or("—").to_string()))
}
