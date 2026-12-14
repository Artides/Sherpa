//! I4 in the window: the IR view (plan 7.5). YAML with the outline in the Structure tab, findings and diagnostics in the
//! margin, the version switcher, the Markdown view, the graphs as lists, vectors and views on demand; a draft's element
//! edited in a side buffer and sent as `ir.edit`; Open next version (`ir.bump`) and Rename (`ir.rename`) in the drawer.
//! Every rule and state comes from `ide_core::ir`; nothing here writes a file.

use std::rc::Rc;
use std::sync::Arc;

use gpui_kit::component::input::{Editor, EditorState, Input, InputState, LineDecoration, LineDecorationProvider, Position};
use gpui_kit::component::text::TextView;
use gpui_kit::prelude::*;
use gpui_kit::*;
use ide_core::acts::{ActError, Acts};
use ide_core::ir::{
    self, Bumped, Door, EditOutcome, ElementEdit, Graph, IrDoc, IrFinding, LEVELS, RenameError, RenameNext, RenamePreview, RenameRefusal,
    Renamed, Shown,
};
use ide_core::theme::{Token, size};
use ide_core::yaml::ElementKind;
use serde_json::Value;

use crate::chrome::ChipState;
use crate::colors::Colors;
use crate::shell::{Center, Pressable, Shell, button, disabled_button, tab_button_dyn};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum IrMode {
    Yaml,
    Markdown,
    Graph,
    Vectors,
    Views,
}

impl IrMode {
    const ALL: [IrMode; 5] = [IrMode::Yaml, IrMode::Markdown, IrMode::Graph, IrMode::Vectors, IrMode::Views];

    fn word(self) -> &'static str {
        match self {
            IrMode::Yaml => "YAML",
            IrMode::Markdown => "Markdown",
            IrMode::Graph => "Graph",
            IrMode::Vectors => "Vectors",
            IrMode::Views => "Views",
        }
    }
}

/// What the IR drawer holds (the same 336 px drawer as the packets, nothing dimmed).
pub(crate) enum IrDrawer {
    Bump { level: Option<&'static str>, done: Option<Bumped> },
    Rename { element: String, preview: Option<RenamePreview>, input: Entity<InputState>, done: Option<Result<Renamed, RenameRefusal>> },
    Usages { element: String, refs: Option<ir::Refs> },
    Finding { finding: IrFinding, text: Entity<InputState> },
}

/// The side buffer: one element of a draft, as the person types it.
pub(crate) struct Buffer {
    edit: ElementEdit,
    editor: Entity<EditorState>,
    outcome: Option<EditOutcome>,
    /// The edit was applied: offer the flow from it.
    applied: bool,
}

#[derive(Default)]
pub(crate) struct IrUi {
    pub(crate) id: Option<String>,
    pub(crate) doc: Option<IrDoc>,
    mode: Option<IrMode>,
    loading: bool,
    error: Option<String>,
    notice: Option<(Token, String)>,
    markdown: Option<String>,
    graphs: Option<Vec<Graph>>,
    vectors: Option<String>,
    views: Option<String>,
    findings: Vec<IrFinding>,
    diagnostics: Vec<ir::Diagnostic>,
    pub(crate) selected: Option<String>,
    editor: Option<Entity<EditorState>>,
    /// The text read last, waiting for the next frame to get its editor (which needs the window).
    pending_text: Option<String>,
    pending_line: Option<usize>,
    /// The second half of a jump: the scroll, a frame after the cursor moved (the cursor's own scroll runs first).
    pending_scroll: Option<usize>,
    pending_buffer: Option<ElementEdit>,
    buffer: Option<Buffer>,
    pub(crate) drawer: Option<IrDrawer>,
    busy: Option<String>,
    /// A deep link to follow once the IR is read (`--open ir-edit:…`, `bump:…`, `rename:…`, `ir:<IR>:<mode|version>`).
    pub(crate) link: Option<(String, Option<String>)>,
    _decorations: Vec<Box<dyn std::any::Any>>,
}

/// The margin: a band on every line that holds a finding (needs a person) or a diagnostic (failed).
struct Bands {
    rows: Vec<(usize, Hsla)>,
}

impl LineDecorationProvider for Bands {
    fn line_decorations(&self, rows: std::ops::Range<usize>, _cx: &App) -> Vec<LineDecoration> {
        self.rows.iter().filter(|(r, _)| rows.contains(r)).map(|(r, c)| LineDecoration::new(*r).with_background(*c)).collect()
    }
}

fn small(c: Colors, tone: Token, text: impl Into<SharedString>) -> Div {
    div().text_size(px(size::SMALL_TEXT)).text_color(c.get(tone)).child(text.into())
}

fn banner(c: Colors, tone: Token, text: String) -> Div {
    div().p(px(8.)).rounded(px(5.)).border_1().border_color(c.get(tone)).text_color(c.get(tone)).child(text)
}

fn act_error(e: &ActError) -> (Token, String) {
    match e {
        ActError::Conflict(_) => (Token::Human, format!("{e}. Read again: the view shows the file as it is now; redo your act on it.")),
        ActError::Refused(_) => (Token::Blocked, e.to_string()),
        _ => (Token::Bad, e.to_string()),
    }
}

impl Shell {
    fn ir_acts(&mut self) -> Option<Arc<Acts>> {
        self.work_acts()
    }

    /// Opens the IR view on one IR (from the tree, Go to anything or `--open`).
    pub(crate) fn open_ir(&mut self, id: String, cx: &mut Context<Self>) {
        if self.ir.id.as_deref() != Some(id.as_str()) {
            self.ir = IrUi { id: Some(id.clone()), ..Default::default() };
        }
        self.center = Center::Ir(id.clone());
        self.load_ir(Shown::Working, cx);
        cx.notify();
    }

    /// Reads the IR (or one of its frozen versions), its G2 findings and `ir.check`. Reads only.
    fn load_ir(&mut self, shown: Shown, cx: &mut Context<Self>) {
        let (Some(id), Some(acts)) = (self.ir.id.clone(), self.ir_acts()) else {
            self.ir.error = Some("The engine is not connected: the IR cannot be read.".into());
            return;
        };
        self.ir.loading = true;
        let previous = self.ir.doc.clone();
        let task = self.runtime.spawn(async move {
            let working = acts.ir_read(&id).await?;
            let doc = match &shown {
                Shown::Working => working,
                Shown::Frozen(_) => acts.ir_show(previous.as_ref().unwrap_or(&working), &shown).await?,
            };
            let findings = acts.ir_findings(&id).await.unwrap_or_default();
            let check = acts.ir_check().await.map(|c| c.diagnostics).unwrap_or_default();
            Ok::<_, ActError>((doc, findings, check))
        });
        cx.spawn(async move |this, cx| {
            let answer = task.await.unwrap_or_else(|e| Err(ActError::Connection(e.to_string())));
            let _ = this.update(cx, |this, cx| {
                this.ir.loading = false;
                match answer {
                    Ok((doc, findings, check)) => {
                        this.ir.error = None;
                        this.ir.diagnostics = check.into_iter().filter(|d| d.file == doc.read.path).collect();
                        this.ir.findings = findings;
                        this.ir.pending_text = Some(doc.text.clone());
                        this.ir.doc = Some(doc);
                        this.ir.markdown = None;
                        this.ir.graphs = None;
                        this.ir.vectors = None;
                        this.ir.views = None;
                        if let Some(mode) = this.ir.mode.filter(|m| *m != IrMode::Yaml) {
                            this.ir_mode(mode, cx);
                        }
                    }
                    Err(e) => this.ir.error = Some(e.to_string()),
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn ir_mode(&mut self, mode: IrMode, cx: &mut Context<Self>) {
        self.ir.mode = Some(mode);
        let (Some(id), Some(acts)) = (self.ir.id.clone(), self.ir_acts()) else { return };
        let missing = match mode {
            IrMode::Yaml => false,
            IrMode::Markdown => self.ir.markdown.is_none(),
            IrMode::Graph => self.ir.graphs.is_none(),
            IrMode::Vectors => self.ir.vectors.is_none(),
            IrMode::Views => self.ir.views.is_none(),
        };
        if !missing {
            cx.notify();
            return;
        }
        let task = self.runtime.spawn(async move {
            let pretty = |v: Result<Value, ActError>| v.map(|v| serde_json::to_string_pretty(&v).unwrap_or_default());
            match mode {
                IrMode::Markdown => acts.ir_markdown(&id).await.map(|t| (Some(t), None, None, None)),
                IrMode::Graph => acts.ir_graph(&id).await.map(|g| (None, Some(g), None, None)),
                IrMode::Vectors => pretty(acts.ir_vectors(&id).await).map(|t| (None, None, Some(t), None)),
                IrMode::Views => pretty(acts.ir_views(&id).await).map(|t| (None, None, None, Some(t))),
                IrMode::Yaml => Ok((None, None, None, None)),
            }
        });
        cx.spawn(async move |this, cx| {
            let answer = task.await.unwrap_or_else(|e| Err(ActError::Connection(e.to_string())));
            let _ = this.update(cx, |this, cx| {
                match answer {
                    Ok((m, g, v, w)) => {
                        this.ir.markdown = m.or(this.ir.markdown.take());
                        this.ir.graphs = g.or(this.ir.graphs.take());
                        this.ir.vectors = v.or(this.ir.vectors.take());
                        this.ir.views = w.or(this.ir.views.take());
                    }
                    Err(e) => this.ir.notice = Some(act_error(&e)),
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    /// Selects an element: the Structure tab marks it and the YAML shows its line.
    pub(crate) fn ir_select(&mut self, address: String, cx: &mut Context<Self>) {
        let line = self.ir.doc.as_ref().and_then(|d| d.outline.get(&address)).map(|e| e.line);
        self.ir.selected = Some(address);
        self.ir.mode = Some(IrMode::Yaml);
        self.ir.pending_line = line;
        cx.notify();
    }

    fn ir_reveal_name(&mut self, name: &str, cx: &mut Context<Self>) {
        if let Some(address) = self.ir.doc.as_ref().and_then(|d| d.outline.named(name)).map(|e| e.address.clone()) {
            self.ir_select(address, cx);
        }
    }

    /// Opens the side buffer on the selected element of a draft.
    #[allow(dead_code)]
    fn ir_edit_selected(&mut self, cx: &mut Context<Self>) {
        let Some(doc) = &self.ir.doc else { return };
        let Some(address) = self.ir.selected.clone() else {
            self.ir.notice = Some((Token::Ink3, "Select an element in the Structure tab (⌘3), then Edit element.".into()));
            cx.notify();
            return;
        };
        match ElementEdit::open(doc, &address) {
            Some(edit) => self.ir.pending_buffer = Some(edit),
            None => self.ir.notice = Some((Token::Blocked, format!("{address} cannot be edited here."))),
        }
        cx.notify();
    }

    fn ir_run<T, F, Fut>(
        &mut self,
        words: &str,
        cx: &mut Context<Self>,
        act: F,
        done: impl FnOnce(&mut Shell, T, &mut Context<Self>) + 'static,
    ) where
        T: Send + 'static,
        F: FnOnce(Arc<Acts>) -> Fut + Send + 'static,
        Fut: std::future::Future<Output = T> + Send + 'static,
    {
        if self.ir.busy.is_some() {
            return;
        }
        let Some(acts) = self.ir_acts() else {
            self.ir.notice = Some((Token::Bad, "The engine is not connected.".into()));
            cx.notify();
            return;
        };
        self.ir.busy = Some(words.to_string());
        self.ir.notice = None;
        let task = self.runtime.spawn(act(acts));
        cx.spawn(async move |this, cx| {
            let Ok(value) = task.await else { return };
            let _ = this.update(cx, |this, cx| {
                this.ir.busy = None;
                done(this, value, cx);
                if let Some(session) = &this.session {
                    session.reload();
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    /// Sends the side buffer as `ir.edit`. A refused edit leaves the buffer as typed, with the engine's reasons.
    fn ir_apply(&mut self, cx: &mut Context<Self>) {
        let (Some(doc), Some(buffer)) = (self.ir.doc.clone(), self.ir.buffer.as_mut()) else { return };
        buffer.edit.text = buffer.editor.read(cx).value().to_string();
        let ops = match buffer.edit.operations() {
            Ok(ops) => ops,
            Err(why) => {
                self.ir.notice = Some((Token::Blocked, why));
                cx.notify();
                return;
            }
        };
        self.ir_run(
            "Sending your edit",
            cx,
            move |acts| async move { acts.ir_edit(&doc, &ops).await },
            |this, answer, cx| match answer {
                Ok(outcome) => {
                    let ok = outcome.applied > 0;
                    if let Some(b) = this.ir.buffer.as_mut() {
                        b.applied = ok;
                        if ok {
                            b.edit.original = b.edit.text.clone();
                        }
                        b.outcome = Some(outcome);
                    }
                    if ok {
                        this.load_ir(Shown::Working, cx);
                    }
                }
                Err(e) => this.ir.notice = Some(act_error(&e)),
            },
        );
    }

    fn ir_bump(&mut self, level: &'static str, cx: &mut Context<Self>) {
        let Some(doc) = self.ir.doc.clone() else { return };
        self.ir_run(
            "Opening the next version",
            cx,
            move |acts| async move { acts.ir_bump(&doc, level).await },
            |this, answer, cx| match answer {
                Ok(bumped) => {
                    this.ir.drawer = Some(IrDrawer::Bump { level: Some(level), done: Some(bumped) });
                    this.load_ir(Shown::Working, cx);
                }
                Err(e) => this.ir.notice = Some(act_error(&e)),
            },
        );
    }

    fn ir_open_rename(&mut self, element: String, window: &mut Window, cx: &mut Context<Self>) {
        let input = cx.new(|cx| InputState::new(window, cx).placeholder("The new ID").default_value(element.clone()));
        self.ir.drawer = Some(IrDrawer::Rename { element: element.clone(), preview: None, input, done: None });
        let Some(id) = self.ir.id.clone() else { return };
        self.ir_run(
            "Finding where it is named",
            cx,
            move |acts| async move { acts.ir_refs(&id, &element).await },
            |this, answer, _cx| match (answer, this.ir.drawer.as_mut()) {
                (Ok(refs), Some(IrDrawer::Rename { preview, .. })) => *preview = Some(refs.preview()),
                (Err(e), _) => this.ir.notice = Some(act_error(&e)),
                _ => {}
            },
        );
    }

    #[allow(dead_code)]
    fn ir_rename(&mut self, cx: &mut Context<Self>) {
        let Some(doc) = self.ir.doc.clone() else { return };
        let Some(IrDrawer::Rename { element, input, .. }) = &self.ir.drawer else { return };
        let (element, to) = (element.clone(), input.read(cx).value().trim().to_string());
        self.ir_run(
            "Renaming",
            cx,
            move |acts| async move { acts.ir_rename(&doc, &element, &to).await },
            |this, answer, cx| {
                let result = match answer {
                    Ok(r) => Ok(r),
                    Err(RenameError::Refused(r)) => Err(r),
                    Err(RenameError::Act(e)) => {
                        this.ir.notice = Some(act_error(&e));
                        return;
                    }
                };
                let ok = result.is_ok();
                if let Some(IrDrawer::Rename { done, .. }) = this.ir.drawer.as_mut() {
                    *done = Some(result);
                }
                if ok {
                    this.load_ir(Shown::Working, cx);
                }
            },
        );
    }

    fn ir_usages(&mut self, element: String, cx: &mut Context<Self>) {
        self.ir.drawer = Some(IrDrawer::Usages { element: element.clone(), refs: None });
        let Some(id) = self.ir.id.clone() else { return };
        self.ir_run(
            "Finding usages",
            cx,
            move |acts| async move { acts.ir_refs(&id, &element).await },
            |this, answer, _cx| match (answer, this.ir.drawer.as_mut()) {
                (Ok(r), Some(IrDrawer::Usages { refs, .. })) => *refs = Some(r),
                (Err(e), _) => this.ir.notice = Some(act_error(&e)),
                _ => {}
            },
        );
    }

    fn ir_finding_act(&mut self, action: &'static str, cx: &mut Context<Self>) {
        let Some(doc) = self.ir.doc.clone() else { return };
        let Some(IrDrawer::Finding { finding, text }) = &self.ir.drawer else { return };
        let (id, words) = (finding.id.clone(), text.read(cx).value().to_string());
        self.ir_run(
            "Sending your answer",
            cx,
            move |acts| async move {
                match action {
                    "accept" | "reject" => acts.finding_answer(&doc, &id, action, &words).await,
                    _ => acts.finding_decide(&doc, &id, action, &words).await,
                }
            },
            |this, answer, cx| match answer {
                Ok(_) => {
                    this.ir.drawer = None;
                    this.load_ir(Shown::Working, cx);
                }
                Err(e) => this.ir.notice = Some(act_error(&e)),
            },
        );
    }

    #[allow(dead_code)]
    fn ir_start_flow(&mut self, cx: &mut Context<Self>) {
        let Some(doc) = self.ir.doc.clone() else { return };
        self.ir_run(
            "Starting a flow from your edit",
            cx,
            move |acts| async move { acts.start_from_edit(&doc).await },
            |this, answer, cx| match answer {
                Ok(v) => {
                    if let Some(id) = v["id"].as_str() {
                        this.open_flow(id.to_string(), cx);
                    }
                }
                Err(e) => this.ir.notice = Some(act_error(&e)),
            },
        );
    }

    /// Makes the editors the last reads asked for: they need the window.
    pub(crate) fn ir_prepare(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(text) = self.ir.pending_text.take() {
            let editor = cx.new(|cx| EditorState::new(window, cx).language("yaml").default_value(text));
            let c = self.colors();
            let mut rows: Vec<(usize, Hsla)> = Vec::new();
            if let Some(doc) = &self.ir.doc {
                rows.extend(self.ir.findings.iter().filter(|f| f.open()).map(|f| (f.line(doc) - 1, c.get(Token::HumanTint))));
            }
            rows.extend(self.ir.diagnostics.iter().filter_map(|d| d.line()).map(|l| (l - 1, c.get(Token::BadTint))));
            let collection = editor.update(cx, |e, cx| e.create_line_decorations_collection(Rc::new(Bands { rows }), cx));
            self.ir._decorations = vec![Box::new(collection)];
            self.ir.editor = Some(editor);
            if self.ir.pending_line.is_none() {
                self.ir.pending_line = self.ir.selected.as_ref().and_then(|a| self.ir.doc.as_ref()?.outline.get(a)).map(|e| e.line);
            }
        }
        if let (Some(line), Some(editor)) = (self.ir.pending_line, self.ir.editor.clone()) {
            // The line is shown near the top once the editor is laid out (its line height is known); until then, wait a frame.
            match editor.read(cx).line_height() {
                Some(_) => {
                    self.ir.pending_line = None;
                    self.ir.pending_scroll = Some(line);
                    editor.update(cx, |e, cx| e.set_cursor_position(Position::new(line.saturating_sub(1) as u32, 0), window, cx));
                    window.request_animation_frame();
                }
                None => window.request_animation_frame(),
            }
        }
        if self.ir.doc.is_some()
            && let Some((kind, arg)) = self.ir.link.take()
        {
            match (kind.as_str(), arg) {
                // The person never edits the IR (plan 0.4 point 9): an old element-edit link only selects the element,
                // and a bump link only opens the IR.
                ("ir-edit", Some(address)) => self.ir_select(address, cx),
                ("bump", _) => {}
                // From the storyboard: select the element and show its line, nothing opened for editing.
                ("reveal", Some(address)) => self.ir_select(address, cx),
                ("rename", Some(element)) => {
                    if let Some(address) = self.ir.doc.as_ref().and_then(|d| d.outline.named(&element)).map(|e| e.address.clone()) {
                        self.ir_select(address, cx);
                    }
                    self.ir_open_rename(element, window, cx);
                }
                ("ir", Some(arg)) => match IrMode::ALL.into_iter().find(|m| m.word().eq_ignore_ascii_case(&arg)) {
                    Some(mode) => self.ir_mode(mode, cx),
                    None => self.load_ir(Shown::Frozen(arg), cx),
                },
                _ => {}
            }
        }
        if self.ir.pending_line.is_none()
            && let (Some(line), Some(editor)) = (self.ir.pending_scroll.take(), self.ir.editor.clone())
            && let Some(height) = editor.read(cx).line_height()
        {
            editor.update(cx, |e, cx| e.set_scroll_y_f64(-(line.saturating_sub(4) as f64) * f64::from(f32::from(height)), cx));
        }
        if let Some(edit) = self.ir.pending_buffer.take() {
            let editor = cx.new(|cx| EditorState::new(window, cx).language("yaml").default_value(edit.text.clone()));
            self.ir.buffer = Some(Buffer { edit, editor, outcome: None, applied: false });
        }
        // A jump asked for during this frame (a deep link, a selection) runs on the next one.
        if self.ir.pending_line.is_some() {
            window.request_animation_frame();
        }
    }

    /// Propose change… (plan 0.4 point 9): the spec flow's start, on this IR, with the intent prefilled when given.
    pub(crate) fn ir_propose(&mut self, text: Option<String>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.ir.id.clone() else { return };
        let text = text.unwrap_or_else(|| format!("Change {id}: "));
        self.open_start_on(crate::work::StartMode::Intent, id, text, window, cx);
    }

    /// Edit the code: the IR's generated code is edited in the code view, and a change there starts a code flow (B).
    fn ir_edit_the_code(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.reveal_generated(window, cx);
        self.ir.notice = Some((
            Token::Ink2,
            "Open a generated file in the navigator (Generated code) and edit it: saving and starting a code flow carries the change back to the IR.".into(),
        ));
        cx.notify();
    }

    /// The outline of the open IR, shown under the navigator's tree.
    pub(crate) fn render_structure(&mut self, c: Colors, cx: &mut Context<Self>) -> AnyElement {
        let Some(doc) = self.ir.doc.as_ref().filter(|_| matches!(self.center, Center::Ir(_))) else {
            return small(c, Token::Ink3, "Open an IR to see its structure.").p(px(12.)).into_any_element();
        };
        let selected = self.ir.selected.clone();
        let mut list = div().id("structure").size_full().overflow_y_scroll().flex().flex_col().py(px(4.));
        if let Some(e) = &doc.outline.error {
            list = list.child(small(c, Token::Bad, format!("Part of the YAML could not be read: {e}")).px(px(12.)));
        }
        for (i, e) in doc.outline.entries().enumerate() {
            let address = e.address.clone();
            let is_selected = selected.as_deref() == Some(address.as_str());
            // A top-level element: an item right under a section, which ir.refs and ir.rename take.
            let top = e.kind == ElementKind::Item && e.depth == 1;
            let mut row = div()
                .id(("structure-row", i))
                .aria_label(format!("{}, line {}", e.name, e.line))
                .h(px(24.))
                .pl(px(12. + 14. * e.depth as f32))
                .pr(px(8.))
                .flex()
                .items_center()
                .gap(px(6.))
                .cursor_pointer()
                .pressable(c)
                .when(is_selected, |d| d.bg(c.get(Token::SelActive)))
                .when(!is_selected, |d| d.hover(|d| d.bg(c.get(Token::Hover))))
                .on_click(cx.listener({
                    let address = address.clone();
                    move |this, _, _, cx| this.ir_select(address.clone(), cx)
                }))
                .child(
                    div()
                        .flex_1()
                        .overflow_hidden()
                        .text_color(if e.kind == ElementKind::Section { c.get(Token::Ink2) } else { c.get(Token::Ink) })
                        .child(e.name.clone()),
                )
                .child(small(c, Token::Ink3, format!("{}", e.line)));
            if is_selected && top {
                let (u, r) = (e.name.clone(), e.name.clone());
                row = row
                    .child(tab_button_dyn(("usages", i), "Usages".into(), false, c).on_click(cx.listener(move |this, _, _, cx| {
                        this.ir_usages(u.clone(), cx);
                    })))
                    .child(
                        tab_button_dyn(("rename", i), "Rename…".into(), false, c)
                            .on_click(cx.listener(move |this, _, w, cx| this.ir_open_rename(r.clone(), w, cx))),
                    );
            }
            list = list.child(row);
        }
        list.into_any_element()
    }

    pub(crate) fn render_ir(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        self.ir_prepare(window, cx);
        let c = self.colors();
        let Some(doc) = self.ir.doc.clone() else {
            let text = match (&self.ir.error, self.ir.loading) {
                (Some(e), _) => small(c, Token::Bad, e.clone()),
                _ => small(c, Token::Ink3, "Reading…"),
            };
            return div().size_full().p(px(16.)).bg(c.get(Token::Canvas)).child(text).into_any_element();
        };
        let mode = self.ir.mode.unwrap_or(IrMode::Yaml);
        // Header: what the IR is, which version is shown, which view.
        let mut versions = div().flex().gap(px(4.)).items_center().child(small(c, Token::Ink3, "Version"));
        for (i, (shown, label)) in doc.versions().into_iter().enumerate() {
            let active = shown == doc.shown;
            versions = versions.child(tab_button_dyn(("ir-version", i), label, active, c).on_click(cx.listener(move |this, _, _, cx| {
                this.load_ir(shown.clone(), cx);
            })));
        }
        let mut modes = div().flex().gap(px(4.));
        for (i, m) in IrMode::ALL.into_iter().enumerate() {
            modes =
                modes.child(tab_button_dyn(("ir-mode", i), m.word().into(), m == mode, c).on_click(cx.listener(move |this, _, _, cx| {
                    this.ir_mode(m, cx);
                })));
        }
        let open_findings = self.ir.findings.iter().filter(|f| f.open()).count();
        let frozen = doc.read.status == "frozen";
        let state = if !self.ir.diagnostics.is_empty() {
            (ChipState::Fail, format!("{} diagnostic(s)", self.ir.diagnostics.len()))
        } else if open_findings > 0 {
            (ChipState::Human, format!("{open_findings} open finding(s)"))
        } else if frozen {
            (ChipState::Locked, "Frozen".to_string())
        } else {
            (ChipState::NotRun, "Draft".to_string())
        };
        // One header line (brief section 4): ID, version switcher, state, then the row of lenses.
        let header = div()
            .px(px(12.))
            .h(px(size::TABS))
            .flex_shrink_0()
            .flex()
            .items_center()
            .gap(px(10.))
            .border_b_1()
            .border_color(c.get(Token::Line))
            .child(crate::chrome::kind_glyph(&doc.read.kind, c))
            .child(div().font_family(crate::chrome::MONO_FONT).font_weight(FontWeight::BOLD).child(doc.read.id.clone()))
            .child(versions)
            .child(crate::chrome::chip(state.0, state.1, size::TREE_CHIP + 3.0, c))
            .when_some(self.ir.busy.clone(), |d, b| d.child(small(c, Token::Accent, format!("{b}…"))));
        // The row of lenses under it (brief section 4).
        let lenses = div()
            .px(px(8.))
            .h(px(size::TABS))
            .flex_shrink_0()
            .flex()
            .items_center()
            .border_b_1()
            .border_color(c.get(Token::Line))
            .child(modes);
        // Plan 5.1.3 and 0.4 point 9: the IR is always read-only, with its two doors.
        let doors: Vec<AnyElement> = match doc.strip().door {
            Door::BackToWorking => vec![
                button("ir-door", Door::BackToWorking.label(), false, c)
                    .on_click(cx.listener(|this, _, _, cx| this.load_ir(Shown::Working, cx)))
                    .into_any_element(),
            ],
            _ => vec![
                button("ir-propose", "Propose change…", false, c)
                    .on_click(cx.listener(|this, _, w, cx| this.ir_propose(None, w, cx)))
                    .into_any_element(),
                button("ir-code", "Edit the code", false, c)
                    .on_click(cx.listener(|this, _, w, cx| this.ir_edit_the_code(w, cx)))
                    .into_any_element(),
                crate::shell::copy_cli("ir-cli", format!("sherpa ir read {}", doc.read.id), c).into_any_element(),
            ],
        };
        let why = if matches!(doc.strip().door, Door::BackToWorking) {
            "Read-only: a frozen version never changes."
        } else if frozen {
            "Read-only: a frozen version never changes; a change opens a new version through a flow."
        } else {
            "Read-only: the IR changes only through a flow (spec or code)."
        };
        let strip_row = crate::chrome::ro_strip(why, doors, c);
        let body: AnyElement = match mode {
            IrMode::Yaml => match &self.ir.editor {
                Some(editor) => Editor::new(editor).readonly(true).bordered(false).h_full().into_any_element(),
                None => small(c, Token::Ink3, "Reading…").p(px(16.)).into_any_element(),
            },
            IrMode::Markdown => match &self.ir.markdown {
                Some(md) => div()
                    .id("ir-markdown")
                    .size_full()
                    .overflow_y_scroll()
                    .p(px(16.))
                    .child(TextView::markdown("ir-markdown-text", md.clone()).selectable(true))
                    .into_any_element(),
                None => small(c, Token::Ink3, "Reading the Markdown view…").p(px(16.)).into_any_element(),
            },
            IrMode::Graph => self.render_graphs(c, cx),
            IrMode::Vectors | IrMode::Views => {
                let text = if mode == IrMode::Vectors { &self.ir.vectors } else { &self.ir.views };
                match text {
                    Some(t) => div()
                        .id("ir-json")
                        .size_full()
                        .overflow_y_scroll()
                        .p(px(12.))
                        .font_family("monospace")
                        .text_size(px(size::CODE_TEXT))
                        .child(t.clone())
                        .into_any_element(),
                    None => small(c, Token::Ink3, "Computing…").p(px(16.)).into_any_element(),
                }
            }
        };
        let mut view = div()
            .size_full()
            .flex()
            .flex_col()
            .bg(c.get(Token::Canvas))
            .child(header)
            .child(lenses)
            .child(strip_row)
            .when_some(self.ir.notice.clone(), |d, (tone, text)| d.child(div().p(px(8.)).child(banner(c, tone, text))))
            .child(div().flex_1().min_h_0().overflow_hidden().child(body));
        // Findings and diagnostics are in the margin as tinted lines (code line diagnostics); the list of them is in
        // Issues and the panel, not under the editor (brief section 5).
        let _ = &mut view;
        view.into_any_element()
    }

    /// The findings and diagnostics by line, under the YAML: each one jumps to its line; a G2 finding opens its acts.
    #[allow(dead_code)]
    fn render_margin_list(&mut self, doc: &IrDoc, c: Colors, cx: &mut Context<Self>) -> AnyElement {
        let mut list = div()
            .id("ir-margin")
            .flex_shrink_0()
            .max_h(px(120.))
            .overflow_y_scroll()
            .px(px(12.))
            .py(px(6.))
            .flex()
            .flex_col()
            .gap(px(2.))
            .border_t_1()
            .border_color(c.get(Token::Line));
        for (i, d) in self.ir.diagnostics.iter().enumerate() {
            let line = d.line().unwrap_or(1);
            list = list.child(
                div()
                    .id(("diag", i))
                    .flex()
                    .gap(px(8.))
                    .cursor_pointer()
                    .pressable(c)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.ir.pending_line = Some(line);
                        cx.notify();
                    }))
                    .child(small(c, Token::Bad, format!("✕ {line}")))
                    .child(small(c, Token::Ink3, d.rule_id.clone()))
                    .child(small(c, Token::Ink, d.message.clone())),
            );
        }
        for (i, f) in self.ir.findings.iter().enumerate() {
            let line = f.line(doc);
            let finding = f.clone();
            let open = f.open();
            list = list.child(
                div()
                    .id(("finding", i))
                    .flex()
                    .gap(px(8.))
                    .cursor_pointer()
                    .pressable(c)
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.ir.pending_line = Some(line);
                        if open {
                            let text = cx.new(|cx| InputState::new(window, cx).placeholder("Your evidence or reason"));
                            this.work.shown = None;
                            this.ir.drawer = Some(IrDrawer::Finding { finding: finding.clone(), text });
                        }
                        cx.notify();
                    }))
                    .child(small(c, if open { Token::Human } else { Token::Ink3 }, format!("▲ {line}")))
                    .child(small(c, Token::Ink3, format!("{} · {}", f.severity, f.status.clone().unwrap_or_else(|| "open".into()))))
                    .child(small(c, Token::Ink, f.message.clone())),
            );
        }
        list.into_any_element()
    }

    /// The element edit tray of I4, no longer shown (plan 0.4 point 9); kept, unused, until the engine side is decided.
    #[allow(dead_code)]
    fn render_buffer(&mut self, c: Colors, cx: &mut Context<Self>) -> Option<AnyElement> {
        let buffer = self.ir.buffer.as_ref()?;
        let busy = self.ir.busy.is_some();
        let mut panel = div()
            .h(px(260.))
            .flex_shrink_0()
            .flex()
            .flex_col()
            .border_t_1()
            .border_color(c.get(Token::LineStrong))
            .bg(c.get(Token::Raised))
            .child(
                div()
                    .px(px(12.))
                    .py(px(6.))
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(div().font_weight(FontWeight::SEMIBOLD).child(format!("Edit {}", buffer.edit.address)))
                    .child(small(c, Token::Ink3, "Sent as ir.edit: the engine writes the file and records the edit as yours.")),
            )
            .child(div().flex_1().min_h_0().child(Editor::new(&buffer.editor).bordered(false).h_full()));
        if let Some(o) = &buffer.outcome {
            let mut lines = div().px(px(12.)).py(px(4.)).flex().flex_col().gap(px(2.));
            if o.applied > 0 {
                lines = lines.child(small(c, Token::Ok, format!("✓ Applied {} operation(s).", o.applied)));
            }
            for r in &o.refused {
                lines = lines.child(small(c, Token::Bad, format!("✕ Refused: {r}")));
            }
            for d in &o.diagnostics {
                lines = lines.child(small(
                    c,
                    Token::Bad,
                    format!("✕ {} {}: {}", d.line().map(|l| l.to_string()).unwrap_or_default(), d.rule_id, d.message),
                ));
            }
            if o.applied == 0 && !o.refused.is_empty() {
                lines = lines.child(small(c, Token::Ink3, "Nothing was written; your text is kept as you typed it."));
            }
            panel = panel.child(lines);
        }
        let applied = buffer.applied;
        let actions = div()
            .px(px(12.))
            .py(px(6.))
            .flex()
            .gap(px(8.))
            .child(if busy {
                disabled_button("Apply", "a call is running", c).into_any_element()
            } else {
                button("ir-apply", "Apply", true, c).on_click(cx.listener(|this, _, _, cx| this.ir_apply(cx))).into_any_element()
            })
            .child(button("ir-close", "Close", false, c).on_click(cx.listener(|this, _, _, cx| {
                this.ir.buffer = None;
                cx.notify();
            })))
            .when(applied && !busy, |d| {
                d.child(
                    button("ir-flow-2", "Start a flow from this edit", false, c)
                        .on_click(cx.listener(|this, _, _, cx| this.ir_start_flow(cx))),
                )
            });
        Some(panel.child(actions).into_any_element())
    }

    fn render_graphs(&mut self, c: Colors, cx: &mut Context<Self>) -> AnyElement {
        let Some(graphs) = self.ir.graphs.clone() else {
            return small(c, Token::Ink3, "Reading the graphs…").p(px(16.)).into_any_element();
        };
        let mut list = div().id("ir-graphs").size_full().overflow_y_scroll().p(px(12.)).flex().flex_col().gap(px(12.)).child(small(
            c,
            Token::Ink3,
            "The projections as lists: the drawn graph arrives with the canvas (I7). Click a node to find it in the YAML.",
        ));
        for (g_i, g) in graphs.into_iter().enumerate() {
            let mut nodes = div().flex().flex_wrap().gap(px(4.));
            for (n_i, (id, label)) in g.nodes.iter().enumerate() {
                let name = id.clone();
                nodes = nodes.child(
                    tab_button_dyn(("node", g_i * 1000 + n_i), format!("{label} ({id})"), false, c)
                        .on_click(cx.listener(move |this, _, _, cx| this.ir_reveal_name(&name, cx))),
                );
            }
            let mut edges = div().flex().flex_col().gap(px(1.));
            for e in &g.edges {
                edges = edges.child(small(c, Token::Ink2, format!("{} —{}→ {}", e.from, e.label, e.to)));
            }
            list = list.child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .p(px(8.))
                    .rounded(px(5.))
                    .border_1()
                    .border_color(c.get(Token::Line))
                    .child(div().font_weight(FontWeight::SEMIBOLD).child(g.title.clone()))
                    .child(small(c, Token::Ink3, format!("{} · {}", g.diagram, g.id)))
                    .child(nodes)
                    .child(edges),
            );
        }
        list.into_any_element()
    }

    /// The IR drawer: Open next version, Rename, Usages, a finding's acts.
    pub(crate) fn render_ir_drawer(&mut self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !matches!(self.center, Center::Ir(_)) {
            return None;
        }
        let c = self.colors();
        let busy = self.ir.busy.is_some();
        let doc = self.ir.doc.clone()?;
        let (title, body): (String, AnyElement) = match self.ir.drawer.as_ref()? {
            IrDrawer::Bump { level, done } => {
                let mut b = div().flex().flex_col().gap(px(10.));
                match done {
                    None => {
                        b = b.child(small(
                            c,
                            Token::Ink2,
                            format!(
                                "{} {} is frozen. A new version opens as a draft; the frozen one stays as it is.",
                                doc.read.id, doc.read.version
                            ),
                        ));
                        for (i, (l, why)) in LEVELS.iter().enumerate() {
                            let l: &'static str = l;
                            let chosen = *level == Some(l);
                            b = b.child(
                                div()
                                    .id(("level", i))
                                    .p(px(8.))
                                    .rounded(px(5.))
                                    .border_1()
                                    .border_color(if chosen { c.get(Token::Accent) } else { c.get(Token::Line) })
                                    .cursor_pointer()
                                    .pressable(c)
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if let Some(IrDrawer::Bump { level, .. }) = this.ir.drawer.as_mut() {
                                            *level = Some(l);
                                        }
                                        cx.notify();
                                    }))
                                    .child(div().font_weight(FontWeight::SEMIBOLD).child(l))
                                    .child(small(c, Token::Ink2, *why)),
                            );
                        }
                        b = b.child(match (level, busy) {
                            (_, true) => disabled_button("Open version", "a call is running", c).into_any_element(),
                            (None, _) => disabled_button("Open version", "choose a level", c).into_any_element(),
                            (Some(l), _) => {
                                let l: &'static str = l;
                                button("bump", format!("Open the {l} version"), true, c)
                                    .on_click(cx.listener(move |this, _, _, cx| this.ir_bump(l, cx)))
                                    .into_any_element()
                            }
                        });
                    }
                    Some(bumped) => {
                        b = b.child(small(c, Token::Ok, format!("✓ {} {} is open as a draft.", doc.read.id, bumped.version)));
                        b = b.child(div().font_weight(FontWeight::SEMIBOLD).child("Impact report"));
                        for line in bumped.lines() {
                            b = b.child(small(c, Token::Ink, line));
                        }
                        b = b.child(small(c, Token::Ink3, format!("Kept in {}", bumped.report)));
                    }
                }
                ("Open next version".into(), b.into_any_element())
            }
            IrDrawer::Rename { element, preview, input, done } => {
                let mut b = div().flex().flex_col().gap(px(8.));
                b = b.child(small(
                    c,
                    Token::Ink2,
                    format!("Where {element} is named in {} and in the files that require it.", doc.read.id),
                ));
                match preview {
                    None => b = b.child(small(c, Token::Ink3, "Finding where it is named…")),
                    Some(p) => {
                        b = b.child(small(
                            c,
                            Token::Ink,
                            format!(
                                "Will change {} place(s); prose that names it is told, not changed ({}).",
                                p.changes.len(),
                                p.prose.len()
                            ),
                        ));
                        for r in p.changes.iter().take(12) {
                            b = b.child(small(c, Token::Ink2, format!("{}:{} · {}", r.ir, r.line, r.kind)));
                        }
                        if !p.frozen.is_empty() {
                            b = b.child(small(
                                c,
                                Token::Human,
                                format!("{} place(s) are in frozen files: the engine will refuse.", p.frozen.len()),
                            ));
                        }
                    }
                }
                b = b.child(Input::new(input));
                match done {
                    None => {
                        // A rename is a spec flow (plan 0.4 point 9): the preview stays, the act proposes it.
                        let (from, input) = (element.clone(), input.clone());
                        b = b
                            .child(small(
                                c,
                                Token::Ink3,
                                "Proposing opens the spec flow's start with this intent; nothing changes until the flow runs.",
                            ))
                            .child(button("rename", "Propose this rename…", true, c).on_click(cx.listener(move |this, _, w, cx| {
                                let to = input.read(cx).value().trim().to_string();
                                let text = format!("Rename {from} to {to}");
                                this.ir.drawer = None;
                                this.ir_propose(Some(text), w, cx);
                            })))
                    }
                    Some(Ok(r)) => {
                        b = b.child(small(
                            c,
                            Token::Ok,
                            format!("✓ {} → {}: {} value(s) changed in {} file(s).", r.from, r.to, r.changed.len(), r.files.len()),
                        ));
                        for f in &r.files {
                            b = b.child(small(c, Token::Ink2, f.clone()));
                        }
                        if !r.prose.is_empty() {
                            b = b.child(small(
                                c,
                                Token::Human,
                                format!("{} prose place(s) still say {}: change them by hand if needed.", r.prose.len(), r.from),
                            ));
                        }
                        if !r.linked.is_empty() {
                            b = b.child(small(c, Token::Ink2, format!("Linked again: {}", r.linked.join(", "))));
                        }
                    }
                    Some(Err(refusal)) => {
                        let next = refusal.next;
                        b = b
                            .child(banner(c, Token::Bad, format!("{} ({})", refusal.message, refusal.rule)))
                            .child(small(c, Token::Ink3, refusal.engine.clone()))
                            .child(button("rename-next", next.label(), false, c).on_click(cx.listener(move |this, _, _, cx| {
                                match next {
                                    RenameNext::OpenNextVersion => {
                                        this.ir.drawer = Some(IrDrawer::Bump { level: Some("major"), done: None })
                                    }
                                    RenameNext::ChooseAnotherName => {
                                        if let Some(IrDrawer::Rename { done, .. }) = this.ir.drawer.as_mut() {
                                            *done = None;
                                        }
                                    }
                                    RenameNext::EditElement => {
                                        this.ir.drawer = None;
                                        this.ir_edit_selected(cx);
                                    }
                                    RenameNext::KeepTheName => this.ir.drawer = None,
                                }
                                cx.notify();
                            })));
                    }
                }
                (format!("Rename {element}"), b.into_any_element())
            }
            IrDrawer::Usages { element, refs } => {
                let mut b = div().flex().flex_col().gap(px(4.));
                match refs {
                    None => b = b.child(small(c, Token::Ink3, "Finding usages…")),
                    Some(r) => {
                        for (i, x) in r.declaration.iter().chain(&r.references).enumerate() {
                            let (same, line) = (x.ir == doc.read.id, x.line);
                            b = b.child(
                                div()
                                    .id(("usage", i))
                                    .aria_label(format!("{}, line {}, {}", x.ir, x.line, x.kind))
                                    .cursor_pointer()
                                    .pressable(c)
                                    .hover(|d| d.bg(c.get(Token::Hover)))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if same {
                                            this.ir.mode = Some(IrMode::Yaml);
                                            this.ir.pending_line = Some(line);
                                        }
                                        cx.notify();
                                    }))
                                    .child(small(
                                        c,
                                        Token::Ink,
                                        format!("{}:{} · {}{}", x.ir, x.line, x.kind, if x.frozen { " · frozen" } else { "" }),
                                    ))
                                    .child(small(c, Token::Ink3, x.text.clone())),
                            );
                        }
                    }
                }
                (format!("Usages of {element}"), b.into_any_element())
            }
            IrDrawer::Finding { finding, text } => {
                let b = div()
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .child(small(
                        c,
                        Token::Ink3,
                        format!("{} · {} · {}", finding.id, finding.severity, finding.check.clone().unwrap_or_default()),
                    ))
                    .child(small(c, Token::Ink, finding.message.clone()))
                    .child(Input::new(text))
                    .child(small(
                        c,
                        Token::Ink3,
                        "Accept or reject answers with evidence. Uphold or dismiss decides with your reason, and is signed.",
                    ))
                    .child(if busy {
                        disabled_button("Answer", "a call is running", c).into_any_element()
                    } else {
                        let mut row = div().flex().flex_wrap().gap(px(6.));
                        for (i, a) in ["accept", "reject", "uphold", "dismiss"].into_iter().enumerate() {
                            row = row.child(
                                button(("finding-act", i), a, false, c)
                                    .on_click(cx.listener(move |this, _, _, cx| this.ir_finding_act(a, cx))),
                            );
                        }
                        row.into_any_element()
                    });
                (format!("Finding of G2 on {}", doc.read.id), b.into_any_element())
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
                .child(div().id("ir-drawer").flex_1().min_h_0().overflow_y_scroll().p(px(12.)).child(body))
                .child(div().p(px(12.)).border_t_1().border_color(c.get(Token::Line)).child(
                    button("ir-later", "Later", false, c).on_click(cx.listener(|this, _, _, cx| {
                        this.ir.drawer = None;
                        cx.notify();
                    })),
                ))
                .into_any_element(),
        )
    }
}
