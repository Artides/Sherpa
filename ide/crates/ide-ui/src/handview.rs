//! I6 in the window: hand code and drift (plan 7.8). A table per target from `drift.check` and `hand.list`: file, unit,
//! state, rung, reason, owner, and each IR's count against the cap. The acts open the drawer: Adopt (rung, reason, owner),
//! Decide on an escalation (the three words of 5.1.10, the proposal's diff beside the person's code), Accept more than the
//! cap; Declare is one click; Restore goes through I5's Discard, which names every file first. Every rule is in
//! `ide_core::hand`; the engine judges every act and its refusals are said in words with where the change goes.

use std::sync::Arc;

use gpui_kit::component::input::{Editor, EditorState, Input, InputState};
use gpui_kit::prelude::*;
use gpui_kit::*;
use ide_core::acts::{ActError, Acts};
use ide_core::hand::{self, HandAct, HandRecord, HandRow, HandTable};
use ide_core::theme::{Token, size};
use serde_json::Value;

use crate::colors::Colors;
use crate::shell::{Center, Pressable, Shell, button, disabled_button};

pub(crate) enum HandDrawer {
    Adopt { row: Box<HandRow>, rung: &'static str, reason: Option<&'static str>, owner: Entity<InputState>, error: Option<String> },
    Decide { record: Box<HandRecord>, path: String, diff: Option<Entity<EditorState>>, error: Option<String> },
    Cap { target: String, ir: String, words: String, error: Option<String> },
}

#[derive(Default)]
pub(crate) struct HandUi {
    pub(crate) tables: Vec<HandTable>,
    pub(crate) loading: bool,
    pub(crate) drawer: Option<HandDrawer>,
    notice: Option<(Token, String)>,
    busy: bool,
    /// A deep link's file whose Adopt drawer opens once the tables are read.
    pub(crate) link: Option<String>,
}

fn small(c: Colors, tone: Token, text: impl Into<SharedString>) -> Div {
    div().text_size(px(size::SMALL_TEXT)).text_color(c.get(tone)).child(text.into())
}

fn failure_words(e: &ActError) -> String {
    let text = e.to_string();
    match e.failure().and_then(hand::explain) {
        Some(words) => format!("{words} {text}"),
        None => text,
    }
}

impl Shell {
    fn hand_acts(&mut self) -> Option<Arc<Acts>> {
        self.work_acts()
    }

    /// Opens the hand-code view and reads its tables.
    pub(crate) fn open_hand(&mut self, cx: &mut Context<Self>) {
        self.center = Center::Hand;
        self.hand_reload(cx);
    }

    fn hand_reload(&mut self, cx: &mut Context<Self>) {
        let Some(acts) = self.hand_acts() else {
            self.hand.notice = Some((Token::Bad, "The engine is not connected.".into()));
            cx.notify();
            return;
        };
        self.hand.loading = true;
        let roots = self.code_roots();
        let task = self.runtime.spawn(async move {
            let drift = acts.drift(None).await?;
            let list = acts.hand_list().await?;
            Ok::<_, ActError>(hand::tables(&drift, &list, &roots, hand::DEFAULT_CAP))
        });
        cx.spawn(async move |this, cx| {
            let answer = task.await.unwrap_or_else(|e| Err(ActError::Connection(e.to_string())));
            let _ = this.update(cx, |this, cx| {
                this.hand.loading = false;
                match answer {
                    Ok(mut tables) => {
                        // A cap accepted in this session stays accepted (F-22).
                        for t in tables.iter_mut() {
                            for c in t.caps.iter_mut() {
                                if let Some(old) =
                                    this.hand.tables.iter().flat_map(|o| &o.caps).find(|o| o.target == c.target && o.ir == c.ir)
                                    && old.units >= c.units
                                {
                                    c.accepted = old.accepted.clone();
                                }
                            }
                        }
                        this.hand.tables = tables;
                    }
                    Err(e) => this.hand.notice = Some((Token::Bad, e.to_string())),
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    fn hand_open(&mut self, row: &HandRow, act: HandAct, window: &mut Window, cx: &mut Context<Self>) {
        self.hand.notice = None;
        match act {
            HandAct::Adopt => {
                let owner = cx.new(|cx| InputState::new(window, cx).placeholder("Owner (a person of the approvers file; you by default)"));
                self.hand.drawer = Some(HandDrawer::Adopt { row: Box::new(row.clone()), rung: "unit", reason: None, owner, error: None });
            }
            HandAct::Decide => {
                let Some(record) = row.record.clone() else { return };
                self.hand.drawer =
                    Some(HandDrawer::Decide { record: Box::new(record.clone()), path: row.path.clone(), diff: None, error: None });
                let Some(acts) = self.hand_acts() else { return };
                let path = row.path.clone();
                let task = self.runtime.spawn(async move { acts.proposal_diff(&path, &record).await });
                cx.spawn_in(window, async move |this, cx| {
                    let Ok(Ok(Some(text))) = task.await else { return };
                    let _ = this.update_in(cx, |this, window, cx| {
                        let editor = cx.new(|cx| EditorState::new(window, cx).language("diff").default_value(text));
                        if let Some(HandDrawer::Decide { diff, .. }) = this.hand.drawer.as_mut() {
                            *diff = Some(editor);
                        }
                        cx.notify();
                    });
                })
                .detach();
            }
            HandAct::Declare => {
                let Some(acts) = self.hand_acts() else { return };
                let (target, local) = (row.target.clone(), self.target_local(&row.target, &row.path));
                let task = self.runtime.spawn(async move { acts.declare(&target, &local, None).await });
                self.hand_after(task, "Declared in progress: G3 and G4 refuse it until it is adopted or withdrawn.", cx);
            }
            HandAct::Restore => {
                // Discard names every edited file of the target, and how each comes back, before anything is written.
                self.open_diff(row.target.clone(), cx);
                self.code_open_discard(row.target.clone(), cx);
            }
        }
        cx.notify();
    }

    fn target_local(&self, target: &str, path: &str) -> String {
        let root = self.code_roots().get(target).cloned().unwrap_or_else(|| format!("generated/{target}"));
        path.strip_prefix(&format!("{root}/")).unwrap_or(path).to_string()
    }

    fn hand_after(&mut self, task: tokio::task::JoinHandle<Result<Value, ActError>>, done: &'static str, cx: &mut Context<Self>) {
        self.hand.busy = true;
        cx.spawn(async move |this, cx| {
            let answer = task.await.unwrap_or_else(|e| Err(ActError::Connection(e.to_string())));
            let _ = this.update(cx, |this, cx| {
                this.hand.busy = false;
                match answer {
                    Ok(v) => {
                        if let Some(HandDrawer::Cap { target, .. }) = &this.hand.drawer {
                            let target = target.clone();
                            for t in this.hand.tables.iter_mut().filter(|t| t.target == target) {
                                t.accept(&v);
                            }
                        }
                        this.hand.drawer = None;
                        this.hand.notice = Some((Token::Ok, done.into()));
                        if let Some(session) = &this.session {
                            session.reload();
                        }
                        this.hand_reload(cx);
                    }
                    Err(e) => {
                        let words = failure_words(&e);
                        match this.hand.drawer.as_mut() {
                            Some(HandDrawer::Adopt { error, .. } | HandDrawer::Decide { error, .. } | HandDrawer::Cap { error, .. }) => {
                                *error = Some(format!("Nothing was kept. {words}"))
                            }
                            None => this.hand.notice = Some((Token::Bad, words)),
                        }
                    }
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    fn hand_adopt(&mut self, cx: &mut Context<Self>) {
        let Some(HandDrawer::Adopt { row, rung, reason, owner, .. }) = &self.hand.drawer else { return };
        let (target, local, rung, reason) = (row.target.clone(), self.target_local(&row.target, &row.path), *rung, *reason);
        let owner = owner.read(cx).value().trim().to_string();
        let Some(acts) = self.hand_acts() else { return };
        let task = self
            .runtime
            .spawn(async move { acts.hand_adopt(&target, &local, rung, reason, (!owner.is_empty()).then_some(owner.as_str())).await });
        self.hand_after(task, "Adopted: the engine keeps this code and tells its owner of every event.", cx);
    }

    fn hand_decide(&mut self, choice: &'static str, cx: &mut Context<Self>) {
        let Some(HandDrawer::Decide { record, .. }) = &self.hand.drawer else { return };
        let record = record.clone();
        let Some(acts) = self.hand_acts() else { return };
        let task = self.runtime.spawn(async move { acts.hand_decide(&record, choice).await });
        self.hand_after(task, "Decided: the engine did what the choice says.", cx);
    }

    fn hand_cap(&mut self, cx: &mut Context<Self>) {
        let Some(HandDrawer::Cap { target, ir, .. }) = &self.hand.drawer else { return };
        let (target, ir) = (target.clone(), ir.clone());
        let Some(acts) = self.hand_acts() else { return };
        let task = self.runtime.spawn(async move { acts.hand_cap(&target, &ir).await });
        self.hand_after(task, "Accepted: the count is signed, and G4 no longer waits on the cap.", cx);
    }

    // ---- drawing ----

    pub(crate) fn render_hand(&mut self, c: Colors, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        if !self.hand.loading
            && let Some(path) = self.hand.link.take()
            && let Some(row) = self.hand.tables.iter().flat_map(|t| &t.rows).find(|r| r.path == path).cloned()
        {
            self.hand_open(&row, HandAct::Adopt, window, cx);
        }
        let mut col = div().id("hand-view").size_full().flex().flex_col().overflow_y_scroll().bg(c.get(Token::Canvas)).child(
            div()
                .h(px(30.))
                .px(px(12.))
                .flex()
                .items_center()
                .gap(px(10.))
                .border_b_1()
                .border_color(c.get(Token::Line))
                .text_size(px(size::SMALL_TEXT))
                .text_color(c.get(Token::Ink2))
                .child("Hand code and drift: every file a person touched, by target")
                .child(button("hand-reload", "Refresh", false, c).on_click(cx.listener(|this, _, _, cx| this.hand_reload(cx)))),
        );
        if let Some((tone, text)) = &self.hand.notice {
            col = col.child(div().px(px(12.)).py(px(5.)).text_color(c.get(*tone)).child(text.clone()));
        }
        if self.hand.loading && self.hand.tables.is_empty() {
            return col.child(div().p(px(16.)).text_color(c.get(Token::Ink3)).child("Reading drift and hand code…")).into_any_element();
        }
        let tables = self.hand.tables.clone();
        for t in tables {
            col = col.child(
                div()
                    .px(px(12.))
                    .pt(px(12.))
                    .pb(px(4.))
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(div().w(px(8.)).h(px(8.)).rounded_full().bg(c.get(ide_core::tree::tone_of_target(&t.target))))
                    .child(div().font_weight(FontWeight::SEMIBOLD).text_color(c.get(Token::Ink)).child(t.target.clone())),
            );
            for (i, cap) in t.caps.iter().enumerate() {
                let tone = if cap.over() { Token::Human } else { Token::Ink2 };
                let mut line = div().px(px(12.)).py(px(2.)).flex().items_center().gap(px(10.)).child(small(c, tone, cap.words()));
                if cap.over() {
                    let (target, ir, words) = (cap.target.clone(), cap.ir.clone(), cap.words());
                    line = line.child(
                        button(SharedString::from(format!("cap-{}-{i}", t.target)), "Accept more than the cap…", true, c).on_click(
                            cx.listener(move |this, _, _, cx| {
                                this.hand.drawer =
                                    Some(HandDrawer::Cap { target: target.clone(), ir: ir.clone(), words: words.clone(), error: None });
                                cx.notify();
                            }),
                        ),
                    );
                }
                col = col.child(line);
            }
            if t.rows.is_empty() {
                col = col.child(
                    small(c, Token::Ink3, "No drift and no hand code: every file is as the engine wrote it.").px(px(12.)).py(px(4.)),
                );
                continue;
            }
            let header = ["File", "Unit", "State", "Rung", "Reason", "Owner", ""];
            col = col.child(
                div()
                    .px(px(12.))
                    .py(px(3.))
                    .flex()
                    .gap(px(8.))
                    .border_b_1()
                    .border_color(c.get(Token::Line))
                    .children(header.iter().enumerate().map(|(k, h)| cell(k).child(small(c, Token::Ink3, *h)).into_any_element())),
            );
            for (r, row) in t.rows.iter().enumerate() {
                let state_tone = match row.state.as_str() {
                    "person" => Token::Ok,
                    "escalated" | "edited" | "stale" => Token::Bad,
                    _ => Token::Human,
                };
                let path = row.path.clone();
                let mut acts = div().flex().gap(px(6.));
                for act in row.acts() {
                    let row2 = row.clone();
                    acts = acts.child(if self.hand.busy {
                        disabled_button(act.word(), "a call is running", c).into_any_element()
                    } else {
                        button(SharedString::from(format!("hand-{}-{r}-{}", t.target, act.word())), act.word(), act == HandAct::Decide, c)
                            .on_click(cx.listener(move |this, _, w, cx| this.hand_open(&row2, act, w, cx)))
                            .into_any_element()
                    });
                }
                let file = path.rsplit('/').next().unwrap_or(&path).to_string();
                col = col.child(
                    div()
                        .px(px(12.))
                        .py(px(3.))
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .child(
                            cell(0).child(
                                div()
                                    .id(SharedString::from(format!("hand-file-{}-{r}", t.target)))
                                    .aria_label(format!("Open {}", path))
                                    .cursor_pointer()
                                    .pressable(c)
                                    .text_color(c.get(Token::Accent))
                                    .child(file)
                                    .on_click(cx.listener(move |this, _, _, cx| this.open_code(path.clone(), cx))),
                            ),
                        )
                        .child(cell(1).child(small(c, Token::Ink2, row.unit.clone().unwrap_or_default())))
                        .child(cell(2).child(small(c, state_tone, row.state.clone())))
                        .child(cell(3).child(small(c, Token::Ink2, row.rung.clone().unwrap_or_else(|| "—".into()))))
                        .child(cell(4).child(small(c, Token::Ink2, row.reason.clone().unwrap_or_else(|| "—".into()))))
                        .child(cell(5).child(small(c, Token::Ink2, row.owner.clone().unwrap_or_else(|| "—".into()))))
                        .child(cell(6).child(acts)),
                );
                if let Some(m) = row.message.as_ref().filter(|_| row.state != "person") {
                    col = col.child(small(c, Token::Ink3, m.clone()).pl(px(24.)).pb(px(3.)));
                }
            }
        }
        col.into_any_element()
    }

    pub(crate) fn render_hand_drawer(&mut self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !matches!(self.center, Center::Hand) {
            return None;
        }
        let c = self.colors();
        let busy = self.hand.busy;
        let (title, body): (String, AnyElement) = match self.hand.drawer.as_ref()? {
            HandDrawer::Adopt { row, rung, reason, owner, error } => {
                let mut b = div().flex().flex_col().gap(px(8.)).child(small(
                    c,
                    Token::Ink,
                    format!("Keep what you wrote in {} as code people write.", row.path),
                ));
                b = b.child(small(c, Token::Ink2, "Rung"));
                for (k, (value, name, why)) in [
                    ("seed", "Seed", "The IR suffices to write it again: a cold generation outside the tree must pass."),
                    ("unit", "Unit", "Kept as it is, with a reason; it counts against the cap."),
                ]
                .into_iter()
                .enumerate()
                {
                    let chosen = *rung == value;
                    b = b.child(choice(("rung", k), chosen, name, why, c).on_click(cx.listener(move |this, _, _, cx| {
                        if let Some(HandDrawer::Adopt { rung, .. }) = this.hand.drawer.as_mut() {
                            *rung = value;
                        }
                        cx.notify();
                    })));
                }
                if *rung == "unit" {
                    b = b.child(small(c, Token::Ink2, "Reason"));
                    for (k, (value, words)) in hand::REASONS.iter().chain(std::iter::once(&hand::IR_GAP)).enumerate() {
                        let (value, words): (&'static str, &'static str) = (value, words);
                        let chosen = *reason == Some(value);
                        let why = if value == "ir-gap" { "The engine refuses it: this case is a code flow." } else { "" };
                        b = b.child(choice(("reason", k), chosen, words, why, c).on_click(cx.listener(move |this, _, _, cx| {
                            if let Some(HandDrawer::Adopt { reason, .. }) = this.hand.drawer.as_mut() {
                                *reason = Some(value);
                            }
                            cx.notify();
                        })));
                    }
                }
                b = b.child(Input::new(owner));
                b = b.child(small(c, Token::Ink3, "The code must pass every check of its IR: format, rules, lint, build and tests."));
                if let Some(e) = error {
                    b = b.child(small(c, Token::Bad, e.clone()));
                }
                let ready = *rung == "seed" || reason.is_some();
                b = b.child(if busy || !ready {
                    disabled_button("Adopt", if busy { "a call is running" } else { "choose a reason" }, c).into_any_element()
                } else {
                    button("hand-adopt", "Adopt", true, c).on_click(cx.listener(|this, _, _, cx| this.hand_adopt(cx))).into_any_element()
                });
                ("Adopt".into(), b.into_any_element())
            }
            HandDrawer::Decide { record, path, diff, error } => {
                let e = record.escalation.clone().unwrap_or_default();
                let mut b = div().flex().flex_col().gap(px(8.)).child(small(
                    c,
                    Token::Ink,
                    format!(
                        "{path} is escalated ({}): its code no longer meets its contract{}.",
                        e.kind,
                        e.stage.map(|s| format!(" at the {s} stage")).unwrap_or_default()
                    ),
                ));
                for p in &e.problems {
                    b = b.child(small(c, Token::Ink2, format!("• {p}")));
                }
                if let Some(passes) = e.proposal_passes {
                    b = b.child(small(
                        c,
                        Token::Ink2,
                        if passes { "The proposal passes the checks." } else { "The proposal does not pass the checks." },
                    ));
                }
                b = b.child(match diff {
                    Some(d) => div()
                        .h(px(220.))
                        .border_1()
                        .border_color(c.get(Token::Line))
                        .child(Editor::new(d).readonly(true).bordered(false).h_full())
                        .into_any_element(),
                    None => small(
                        c,
                        Token::Ink3,
                        if e.proposal.is_some() { "Reading the proposal…" } else { "No proposal for this escalation." },
                    )
                    .into_any_element(),
                });
                for (k, (value, name, why)) in hand::DECIDE.into_iter().enumerate() {
                    let refusal = hand::decide_refusal(record, value);
                    let recommended = e.default.as_deref() == Some(value);
                    let label = if recommended { format!("{name} (recommended)") } else { name.to_string() };
                    b = b.child(small(c, Token::Ink3, why));
                    b = b.child(match (&refusal, busy) {
                        (Some(r), _) => disabled_button(label, r.clone(), c).into_any_element(),
                        (None, true) => disabled_button(label, "a call is running", c).into_any_element(),
                        (None, false) => button(("decide", k), label, recommended, c)
                            .on_click(cx.listener(move |this, _, _, cx| this.hand_decide(value, cx)))
                            .into_any_element(),
                    });
                }
                if let Some(err) = error {
                    b = b.child(small(c, Token::Bad, err.clone()));
                }
                ("Decide on an escalation".into(), b.into_any_element())
            }
            HandDrawer::Cap { words, error, .. } => {
                let mut b = div().flex().flex_col().gap(px(8.)).child(small(c, Token::Ink, words.clone())).child(small(
                    c,
                    Token::Ink2,
                    "Accepting signs this count as the owner. The other way out is to take code back into the IR, a hook or L4.",
                ));
                if let Some(e) = error {
                    b = b.child(small(c, Token::Bad, e.clone()));
                }
                b = b.child(if busy {
                    disabled_button("Accept and sign", "a call is running", c).into_any_element()
                } else {
                    button("hand-cap", "Accept and sign", true, c)
                        .on_click(cx.listener(|this, _, _, cx| this.hand_cap(cx)))
                        .into_any_element()
                });
                ("Accept more than the cap".into(), b.into_any_element())
            }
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
                .child(div().p(px(12.)).border_b_1().border_color(c.get(Token::Line)).font_weight(FontWeight::SEMIBOLD).child(title))
                .child(div().id("hand-drawer").flex_1().min_h_0().overflow_y_scroll().p(px(12.)).child(body))
                .child(div().p(px(12.)).border_t_1().border_color(c.get(Token::Line)).child(
                    button("hand-later", "Later", false, c).on_click(cx.listener(|this, _, _, cx| {
                        this.hand.drawer = None;
                        cx.notify();
                    })),
                ))
                .into_any_element(),
        )
    }
}

/// A column of the table: fixed widths, the file and the acts take what is left.
fn cell(k: usize) -> Div {
    let d = div().overflow_hidden().whitespace_nowrap();
    match k {
        0 => d.flex_1().min_w(px(140.)),
        1 => d.w(px(220.)),
        2 => d.w(px(120.)),
        3 | 4 => d.w(px(90.)),
        5 => d.w(px(110.)),
        _ => d.flex_shrink_0(),
    }
}

fn choice(id: impl Into<ElementId>, chosen: bool, name: &str, why: &str, c: Colors) -> Stateful<Div> {
    div()
        .id(id)
        .tab_index(0)
        .role(Role::RadioButton)
        .aria_label(name.to_string())
        .aria_description(why.to_string())
        .focus_visible(|s| s.border_color(c.get(Token::Accent)).border_2())
        .p(px(8.))
        .rounded(px(5.))
        .border_1()
        .cursor_pointer()
        .border_color(if chosen { c.get(Token::Accent) } else { c.get(Token::Line) })
        .child(div().font_weight(FontWeight::SEMIBOLD).text_color(c.get(Token::Ink)).child(name.to_string()))
        .when(!why.is_empty(), |d| d.child(small(c, Token::Ink3, why.to_string())))
}
