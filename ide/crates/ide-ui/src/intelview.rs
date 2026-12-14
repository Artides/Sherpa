//! Code intelligence in the code view (I8, decision 0010): the open file handed to its language server, the editor's
//! completion, hover and definition hooks answered by it, its diagnostics in the editor, and one line saying what is
//! offered and, when not everything is, why. The client is `ide_editor::lsp`; this file only adapts it.

use std::path::PathBuf;
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use gpui_kit::component::highlighter::Diagnostic;
use gpui_kit::component::input::{CompletionProvider, DefinitionProvider, EditorState, HoverProvider, Rope};
use gpui_kit::prelude::*;
use gpui_kit::{App, Context, Entity, Task, Window};
use ide_editor::lsp::{Attached, Event, Health, Intel, Server, path_of, swift, text};
use lsp_types::{CompletionContext, CompletionResponse, Hover, LocationLink, ShowDocumentParams};

use crate::shell::Shell;
use ide_core::theme::Token;

/// The editor's hook for Go to definition into another document.
type ShowDocument = Rc<dyn Fn(&ShowDocumentParams, &mut Window, &mut App) -> bool>;

/// A file as its server knows it: the server's copy of the text is kept equal to the editor's before every question.
struct Doc {
    server: Arc<Server>,
    path: PathBuf,
    sent: Mutex<String>,
}

impl Doc {
    fn sync(&self, text: &str) {
        let mut sent = self.sent.lock().expect("doc text");
        if *sent != text {
            self.server.change(&self.path, text);
            *sent = text.to_string();
        }
    }
}

#[derive(Default)]
pub(crate) struct IntelUi {
    intel: Option<Arc<Intel>>,
    attached: Option<Attached>,
    doc: Option<Arc<Doc>>,
    /// The line under the file's strip, with the editor it was computed for.
    pub(crate) health: Option<Health>,
    /// One automatic start again after the server stopped while this file was open.
    restarted: bool,
    _events: Option<Task<()>>,
    _diagnostics: Option<Task<()>>,
}

/// Runs a future on the engine's runtime and gives its result to the UI's executor.
fn on_runtime<T: Send + 'static>(
    runtime: &tokio::runtime::Handle,
    cx: &App,
    f: impl std::future::Future<Output = Result<T, String>> + Send + 'static,
) -> Task<anyhow::Result<T>> {
    let handle = runtime.spawn(f);
    cx.background_spawn(async move {
        match handle.await {
            Ok(r) => r.map_err(anyhow::Error::msg),
            Err(e) => Err(anyhow::Error::msg(e.to_string())),
        }
    })
}

struct Provider {
    doc: Arc<Doc>,
    runtime: tokio::runtime::Handle,
}

impl CompletionProvider for Provider {
    fn completions(
        &self,
        rope: &Rope,
        offset: usize,
        _trigger: CompletionContext,
        _window: &mut Window,
        cx: &mut App,
    ) -> Task<anyhow::Result<CompletionResponse>> {
        let text = rope.to_string();
        self.doc.sync(&text);
        let at = text::position_of(&text, offset);
        let doc = self.doc.clone();
        on_runtime(&self.runtime, cx, async move {
            Ok(doc.server.completion(&doc.path, at).await?.unwrap_or(CompletionResponse::Array(vec![])))
        })
    }

    /// After a `.`, and as a word is typed.
    fn is_completion_trigger(&self, _offset: usize, new_text: &str, _cx: &mut App) -> bool {
        new_text == "." || (!new_text.is_empty() && new_text.chars().all(|c| c.is_alphanumeric() || c == '_'))
    }
}

impl HoverProvider for Provider {
    fn hover(&self, rope: &Rope, offset: usize, _window: &mut Window, cx: &mut App) -> Task<anyhow::Result<Option<Hover>>> {
        let text = rope.to_string();
        self.doc.sync(&text);
        let at = text::position_of(&text, offset);
        let doc = self.doc.clone();
        on_runtime(&self.runtime, cx, async move { doc.server.hover(&doc.path, at).await })
    }
}

impl DefinitionProvider for Provider {
    fn definitions(&self, rope: &Rope, offset: usize, _window: &mut Window, cx: &mut App) -> Task<anyhow::Result<Vec<LocationLink>>> {
        let text = rope.to_string();
        self.doc.sync(&text);
        let at = text::position_of(&text, offset);
        let doc = self.doc.clone();
        on_runtime(&self.runtime, cx, async move { doc.server.definition(&doc.path, at).await })
    }
}

/// The words of a diagnostic list for the strip: "2 errors, 1 warning".
pub(crate) fn count_words(errors: usize, warnings: usize) -> Option<String> {
    let plural = |n: usize, w: &str| format!("{n} {w}{}", if n == 1 { "" } else { "s" });
    match (errors, warnings) {
        (0, 0) => None,
        (e, 0) => Some(plural(e, "error")),
        (0, w) => Some(plural(w, "warning")),
        (e, w) => Some(format!("{}, {}", plural(e, "error"), plural(w, "warning"))),
    }
}

impl Shell {
    fn intel(&mut self) -> Arc<Intel> {
        if self.intel.intel.is_none() {
            // The engine always runs on this machine in this window (the launch's root is a local folder).
            let program = std::env::var(swift::PROGRAM_VARIABLE).ok();
            self.intel.intel = Some(Arc::new(Intel::new(&self.launch.root, &self.settings_folder, false).with_program(program)));
        }
        self.intel.intel.clone().expect("intel")
    }

    /// Forgets the file shown before: closed on its server, providers gone with its editor.
    fn intel_detach(&mut self) {
        if let Some(doc) = self.intel.doc.take() {
            doc.server.close(&doc.path);
        }
        self.intel.attached = None;
        self.intel.health = None;
        self.intel._events = None;
        self.intel._diagnostics = None;
    }

    /// Hands the file just put in the editor to its server, and wires the editor to it.
    pub(crate) fn intel_attach(&mut self, editor: Entity<EditorState>, text: String, restarted: bool, cx: &mut Context<Self>) {
        self.intel_detach();
        self.intel.restarted = restarted;
        let Some(rel) = self.code.path.clone() else { return };
        let intel = self.intel();
        let task = self.runtime.spawn({
            let rel = rel.clone();
            async move { intel.attach(&rel, &text).await.map(|a| (a, text)) }
        });
        cx.spawn(async move |this, cx| {
            let Ok(Some((attached, text))) = task.await else { return };
            let _ = this.update(cx, |this, cx| {
                if this.code.path.as_deref() != Some(rel.as_str()) {
                    if let Some(s) = &attached.server {
                        s.close(&attached.path);
                    }
                    return;
                }
                this.intel.health = Some(attached.health.clone());
                if let Some(server) = attached.server.clone() {
                    let doc = Arc::new(Doc { server: server.clone(), path: attached.path.clone(), sent: Mutex::new(text) });
                    let provider = Rc::new(Provider { doc: doc.clone(), runtime: this.runtime.clone() });
                    let shell = cx.entity().downgrade();
                    let show: ShowDocument = Rc::new(move |params, _window, cx| {
                        let Some(path) = path_of(params.uri.as_str()) else { return false };
                        let line = params.selection.map(|r| r.start.line as usize + 1).unwrap_or(1);
                        shell.update(cx, |this: &mut Shell, cx| this.intel_show_definition(path, line, cx)).unwrap_or(false)
                    });
                    editor.update(cx, |e, _| {
                        let lsp = e.lsp_mut();
                        lsp.completion_provider = Some(provider.clone());
                        lsp.hover_provider = Some(provider.clone());
                        lsp.definition_provider = Some(provider);
                        lsp.show_document = Some(show);
                    });
                    this.intel.doc = Some(doc);
                    this.intel_listen(server, editor.clone(), cx);
                    this.intel_refresh(editor, Duration::ZERO, cx);
                }
                this.intel.attached = Some(attached);
                cx.notify();
            });
        })
        .detach();
    }

    /// Follows the server: new diagnostics, indexing coming and going, its stop.
    fn intel_listen(&mut self, server: Arc<Server>, editor: Entity<EditorState>, cx: &mut Context<Self>) {
        let mut events = server.subscribe();
        self.intel._events = Some(cx.spawn(async move |this, cx| {
            while let Ok(event) = events.recv().await {
                let stop = matches!(event, Event::Exited(_));
                let Ok(()) = this.update(cx, |this, cx| {
                    match &event {
                        Event::Diagnostics(_) | Event::Refresh => this.intel_refresh(editor.clone(), Duration::ZERO, cx),
                        Event::Busy(busy) => {
                            if let (Some(a), Some(intel)) = (&this.intel.attached, &this.intel.intel) {
                                this.intel.health = Some(intel.health(a));
                            }
                            if !busy {
                                this.intel_refresh(editor.clone(), Duration::ZERO, cx);
                            }
                        }
                        Event::Exited(_) => this.intel_stopped(server.clone(), editor.clone(), cx),
                    }
                    cx.notify();
                }) else {
                    return;
                };
                if stop {
                    return;
                }
            }
        }));
    }

    /// The server stopped: recorded, then the file is handed to it again once (the limit is the core's).
    fn intel_stopped(&mut self, server: Arc<Server>, editor: Entity<EditorState>, cx: &mut Context<Self>) {
        let intel = self.intel();
        let restarted = self.intel.restarted;
        editor.update(cx, |e, cx| {
            let lsp = e.lsp_mut();
            lsp.completion_provider = None;
            lsp.hover_provider = None;
            lsp.definition_provider = None;
            if let Some(d) = e.diagnostics_mut() {
                d.clear();
            }
            cx.notify();
        });
        self.intel.health = Some(Health::Off("Swift: the language server stopped; it is being started again.".into()));
        let task = self.runtime.spawn(async move { intel.stopped(&server).await });
        cx.spawn(async move |this, cx| {
            let _ = task.await;
            let _ = this.update(cx, |this, cx| {
                if restarted {
                    // Stopped again after the start again: the next file opened finds the limit in the core.
                    this.intel.health = Some(Health::Off(
                        "Highlighting only: the Swift language server stopped again; it is not started again in this window.".into(),
                    ));
                    cx.notify();
                    return;
                }
                let text = editor.read(cx).value().to_string();
                this.intel_attach(editor, text, true, cx);
            });
        })
        .detach();
    }

    /// Pulls the open file's diagnostics after `delay` (a pause in typing), and puts them in the editor.
    pub(crate) fn intel_refresh(&mut self, editor: Entity<EditorState>, delay: Duration, cx: &mut Context<Self>) {
        let Some(doc) = self.intel.doc.clone() else { return };
        let runtime = self.runtime.clone();
        self.intel._diagnostics = Some(cx.spawn(async move |this, cx| {
            if !delay.is_zero() {
                cx.background_executor().timer(delay).await;
            }
            let text = cx.update(|cx| editor.read(cx).value().to_string());
            doc.sync(&text);
            let task = runtime.spawn({
                let doc = doc.clone();
                async move { doc.server.diagnostics(&doc.path).await }
            });
            let Ok(Ok(items)) = task.await else { return };
            let _ = this.update(cx, |this, cx| {
                if !this.intel.doc.as_ref().is_some_and(|d| Arc::ptr_eq(d, &doc)) {
                    return;
                }
                editor.update(cx, |e, cx| {
                    if let Some(set) = e.diagnostics_mut() {
                        set.clear();
                        set.extend(items.into_iter().map(Diagnostic::from));
                    }
                    cx.notify();
                });
                cx.notify();
            });
        }));
    }

    /// The person typed: the server gets the text now, the diagnostics after a pause.
    pub(crate) fn intel_changed(&mut self, editor: Entity<EditorState>, cx: &mut Context<Self>) {
        if let Some(doc) = &self.intel.doc {
            doc.sync(&editor.read(cx).value());
            self.intel_refresh(editor, Duration::from_millis(400), cx);
        }
    }

    /// Go to definition named another file: in the project, it opens in the code view on its line; outside (the SDK's
    /// interfaces), a notice names it. The same file is the editor's own jump.
    fn intel_show_definition(&mut self, path: PathBuf, line: usize, cx: &mut Context<Self>) -> bool {
        let intel = self.intel();
        let rel = intel.relative(&path);
        if rel.is_some() && rel == self.code.path {
            return false;
        }
        match rel {
            Some(rel) => self.open_code_at(rel, line, cx),
            None => {
                let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                self.code.notice =
                    Some((Token::Ink2, format!("The definition is outside the project, in {name} (the SDK or a dependency).")));
                cx.notify();
            }
        }
        true
    }

    /// Errors and warnings of the open file, from its server.
    pub(crate) fn intel_counts(&self, cx: &App) -> (usize, usize) {
        use gpui_kit::component::highlighter::DiagnosticSeverity as S;
        let Some(editor) = &self.code.editor else { return (0, 0) };
        let Some(set) = editor.read(cx).diagnostics() else { return (0, 0) };
        set.iter().fold((0, 0), |(e, w), d| match d.severity {
            S::Error => (e + 1, w),
            S::Warning => (e, w + 1),
            _ => (e, w),
        })
    }
}
