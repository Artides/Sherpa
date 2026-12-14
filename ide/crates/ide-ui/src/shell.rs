//! The shell of plan 7.1: toolbar with the activity view, navigator (Project, Flows, Structure), editor area, inspector,
//! bottom panel (Findings, Problems, Output), status bar; Go to anything; Settings (7.9).

use std::path::PathBuf;
use std::sync::Arc;

use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::prelude::*;
use gpui_kit::*;
use ide_core::activity::{self, SegmentState};
use ide_core::goto::{self, Hit};
use ide_core::session::Connected;
use ide_core::settings::{self, Settings};
use ide_core::theme::{Appearance, Token, size};
use ide_core::tree::{self, Mark, Row, RowKind, TreeState};
use ide_core::{Connection, Session, SessionOptions, SigningState, Snapshot};

use crate::Launch;
use crate::colors::Colors;
use crate::work::{StartMode, Work};

actions!(
    sherpa_ide,
    [
        GoToAnything,
        CloseOverlay,
        SelectNext,
        SelectPrevious,
        Expand,
        Collapse,
        Activate,
        FocusNavigator,
        ShowProject,
        ShowFlows,
        ShowStructure,
        CycleTheme,
        CycleDensity,
        OpenSettings,
        RestartEngine,
        NextBottomTab,
        FocusEditor,
        SaveFile,
        OpenFolder,
    ]
);

/// `modk!("p")`: the command key on macOS, control elsewhere.
#[cfg(target_os = "macos")]
macro_rules! modk {
    ($k:literal) => {
        concat!("cmd-", $k)
    };
}
#[cfg(not(target_os = "macos"))]
macro_rules! modk {
    ($k:literal) => {
        concat!("ctrl-", $k)
    };
}

pub fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new(modk!("p"), GoToAnything, None),
        KeyBinding::new(modk!("shift-t"), CycleTheme, None),
        KeyBinding::new(modk!("shift-d"), CycleDensity, None),
        KeyBinding::new(modk!(","), OpenSettings, None),
        KeyBinding::new(modk!("shift-r"), RestartEngine, None),
        KeyBinding::new(modk!("j"), NextBottomTab, None),
        KeyBinding::new(modk!("0"), FocusNavigator, None),
        KeyBinding::new(modk!("1"), ShowProject, None),
        KeyBinding::new(modk!("2"), ShowFlows, None),
        KeyBinding::new(modk!("3"), ShowStructure, None),
        KeyBinding::new(modk!("e"), FocusEditor, None),
        KeyBinding::new(modk!("s"), SaveFile, None),
        KeyBinding::new(modk!("o"), OpenFolder, None),
        KeyBinding::new("down", SelectNext, Some("Navigator")),
        KeyBinding::new("up", SelectPrevious, Some("Navigator")),
        KeyBinding::new("right", Expand, Some("Navigator")),
        KeyBinding::new("left", Collapse, Some("Navigator")),
        KeyBinding::new("enter", Activate, Some("Navigator")),
        KeyBinding::new("space", Activate, Some("Navigator")),
        KeyBinding::new("down", SelectNext, Some("Goto")),
        KeyBinding::new("up", SelectPrevious, Some("Goto")),
        KeyBinding::new("enter", Activate, Some("Goto")),
        KeyBinding::new("escape", CloseOverlay, Some("Goto")),
    ]);
}

/// The deep links `--open` takes besides a file (I3 to I5).
const LINKS: [&str; 13] =
    ["flow:", "packet:", "ir:", "ir-edit:", "bump:", "rename:", "code:", "unlock:", "diff:", "codeflow:", "discard:", "hand:", "story:"];

#[derive(Clone, Copy, PartialEq, Eq)]
enum NavTab {
    Project,
    Flows,
    Structure,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum BottomTab {
    Findings,
    Problems,
    Output,
}

#[derive(Clone, PartialEq, Eq)]
pub(crate) enum Center {
    File,
    Settings,
    Flow(String),
    Inbox,
    Start,
    Ir(String),
    /// The diff of a target's edit (plan 7.6).
    Diff(String),
    /// Hand code and drift, a table per target (plan 7.8).
    Hand,
    /// The storyboard canvas (plan 7.7).
    Story,
}

struct Goto {
    input: Entity<InputState>,
    hits: Vec<Hit>,
    selected: usize,
}

/// The fields of the Settings page.
struct Form {
    repository: Entity<InputState>,
    command: Entity<InputState>,
    node: Entity<InputState>,
    key: Entity<InputState>,
    watch: Entity<InputState>,
}

pub struct Shell {
    pub(crate) launch: Launch,
    pub(crate) runtime: tokio::runtime::Handle,
    pub(crate) session: Option<Session>,
    pub(crate) snapshot: Arc<Snapshot>,
    pub(crate) settings: Settings,
    pub(crate) settings_folder: PathBuf,
    notice: Option<String>,
    /// The IDE stopped unexpectedly in an earlier launch: the report's path, until the person dismisses it (I9).
    crash: Option<std::path::PathBuf>,
    /// Start-up timings already logged: 1 the first frame, 2 the tree with the engine's state (plan 8.1).
    marks: u8,
    tree: TreeState,
    rows: Vec<Row>,
    selected: Option<String>,
    nav: NavTab,
    bottom: BottomTab,
    pub(crate) center: Center,
    pub(crate) work: Work,
    pub(crate) ir: crate::irview::IrUi,
    pub(crate) code: crate::codeview::CodeUi,
    pub(crate) hand: crate::handview::HandUi,
    pub(crate) story: crate::storyview::StoryUi,
    pub(crate) intel: crate::intelview::IntelUi,
    goto: Option<Goto>,
    form: Form,
    navigator_focus: FocusHandle,
    goto_focus: FocusHandle,
    scroll: UniformListScrollHandle,
    system_dark: bool,
    navigator_focused: bool,
    /// A file whose row is selected as soon as the tree shows it (`--open`).
    select_path: Option<String>,
    /// A flow, its packet or the inbox to show once the engine has answered (`--open flow:CH-n`, `packet:CH-n`, `inbox`).
    pending_open: Option<String>,
    _subscriptions: Vec<Subscription>,
}

fn input(window: &mut Window, cx: &mut App, value: String, placeholder: &str) -> Entity<InputState> {
    let placeholder = placeholder.to_string();
    cx.new(|cx| InputState::new(window, cx).placeholder(placeholder).default_value(value))
}

fn path_text(p: &Option<PathBuf>) -> String {
    p.as_ref().map(|p| p.display().to_string()).unwrap_or_default()
}

impl Shell {
    pub fn new(launch: Launch, runtime: tokio::runtime::Handle, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let settings_folder = settings::folder();
        let crash = ide_core::diag::unseen_crashes(&settings_folder).pop();
        let (settings, notice) = match Settings::load(&settings_folder) {
            Ok(s) => (s, None),
            Err(e) => (Settings::default(), Some(format!("{e}. The defaults are used."))),
        };
        let form = Form {
            repository: input(window, cx, path_text(&settings.engine_repository), "The engine's repository (optional)"),
            command: input(
                window,
                cx,
                settings.engine_command.clone().unwrap_or_default().join(" "),
                "A full command for the engine (optional)",
            ),
            node: input(window, cx, path_text(&settings.node), "node (from the PATH)"),
            key: input(window, cx, path_text(&settings.signing_key), "The path of your signing key, e.g. ~/.ssh/id_ed25519"),
            watch: input(window, cx, settings.watch_seconds().to_string(), "2"),
        };
        let system_dark = matches!(window.appearance(), WindowAppearance::Dark | WindowAppearance::VibrantDark);
        let appearance_sub = cx.observe_window_appearance(window, |this, window, cx| {
            this.system_dark = matches!(window.appearance(), WindowAppearance::Dark | WindowAppearance::VibrantDark);
            this.sync_component_theme(window, cx);
            cx.notify();
        });
        let first = Arc::new(Snapshot {
            revision: 0,
            connection: Connection::Starting,
            project: ide_core::Project { root: launch.root.clone(), ..Default::default() },
            problems: Vec::new(),
            output: Default::default(),
            last_change_by: None,
            loaded: false,
        });
        let navigator_focus = cx.focus_handle();
        let mut shell = Self {
            launch,
            runtime,
            session: None,
            snapshot: first,
            settings,
            settings_folder,
            notice,
            crash,
            marks: 0,
            tree: TreeState::default(),
            rows: Vec::new(),
            selected: None,
            nav: NavTab::Project,
            bottom: BottomTab::Problems,
            center: Center::File,
            work: Work::new(window, cx),
            ir: Default::default(),
            code: Default::default(),
            hand: Default::default(),
            story: Default::default(),
            intel: Default::default(),
            goto: None,
            form,
            navigator_focus: navigator_focus.clone(),
            goto_focus: cx.focus_handle(),
            scroll: UniformListScrollHandle::new(),
            system_dark,
            navigator_focused: true,
            select_path: None,
            pending_open: None,
            _subscriptions: vec![appearance_sub],
        };
        shell.start_session(cx);
        shell.wire_ask(window, cx);
        shell.sync_component_theme(window, cx);
        if let Some(link) = shell.launch.open.clone().filter(|o| o == "inbox" || LINKS.iter().any(|p| o.starts_with(p))) {
            shell.pending_open = Some(link);
        } else if let Some(path) = shell.launch.open.clone() {
            shell.tree.reveal(&path);
            shell.select_path = Some(path.clone());
            shell.pending_open = Some(format!("code:{path}"));
        }
        navigator_focus.focus(window, cx);
        shell
    }

    fn appearance(&self) -> Appearance {
        self.settings.theme.appearance(self.system_dark)
    }

    pub(crate) fn colors(&self) -> Colors {
        Colors::new(self.appearance())
    }

    /// The component library's own theme follows ours, so inputs and the editor match.
    fn sync_component_theme(&self, window: &mut Window, cx: &mut App) {
        let mode =
            if self.appearance() == Appearance::Dark { component::theme::ThemeMode::Dark } else { component::theme::ThemeMode::Light };
        component::theme::Theme::change(mode, Some(window), cx);
        component::theme::Theme::update(cx, |theme| {
            theme.font_size = px(size::UI_TEXT);
            theme.mono_font_size = px(size::CODE_TEXT);
        });
    }

    fn start_session(&mut self, cx: &mut Context<Self>) {
        // Dropping the previous session stops its engine.
        self.session = None;
        let _guard = self.runtime.enter();
        let session = Session::open(SessionOptions {
            root: self.launch.root.clone(),
            settings: self.settings.clone(),
            repository: self.launch.repository.clone(),
            env: Vec::new(),
            login_path: self.launch.login_path.clone(),
            version: self.launch.version.clone(),
        });
        let mut receiver = session.subscribe();
        self.session = Some(session);
        cx.spawn(async move |this, cx| {
            loop {
                let snapshot = receiver.borrow_and_update().clone();
                if this.update(cx, |this, cx| this.apply(snapshot, cx)).is_err() {
                    break;
                }
                if receiver.changed().await.is_err() {
                    break;
                }
            }
        })
        .detach();
    }

    fn apply(&mut self, snapshot: Arc<Snapshot>, cx: &mut Context<Self>) {
        let connected_now =
            matches!(snapshot.connection, Connection::Connected(_)) && !matches!(self.snapshot.connection, Connection::Connected(_));
        let _ = connected_now;
        let drift_changed = snapshot.project.drift != self.snapshot.project.drift;
        self.snapshot = snapshot;
        if drift_changed {
            // The open file may have changed on disk: show its new bytes, unless the person has unsaved text in it.
            self.code_reload_if_clean(cx);
        }
        self.rebuild_rows();
        self.follow_link(cx);
        cx.notify();
    }

    fn follow_link(&mut self, cx: &mut Context<Self>) {
        let Some(link) = self.pending_open.clone() else { return };
        if link == "inbox" {
            if matches!(self.snapshot.connection, Connection::Connected(_)) {
                self.pending_open = None;
                self.open_inbox(cx);
            }
            return;
        }
        let (kind, id) = link.split_once(':').unwrap_or_default();
        if kind == "story" {
            // `story:` the app level; `story:<feature>`; `story:<feature>:<screen>` (I7).
            if !matches!(self.snapshot.connection, Connection::Connected(_)) || self.snapshot.project.state.irs.is_empty() {
                return;
            }
            self.pending_open = None;
            self.story.link = Some(id.to_string());
            self.open_story(cx);
            return;
        }
        if kind == "hand" {
            // `hand:` the table; `hand:adopt:<file>` with the Adopt drawer of that file open (I6).
            if !matches!(self.snapshot.connection, Connection::Connected(_)) || self.snapshot.project.state.targets.is_empty() {
                return;
            }
            self.pending_open = None;
            self.hand.link = id.strip_prefix("adopt:").map(String::from);
            self.open_hand(cx);
            return;
        }
        if matches!(kind, "code" | "unlock" | "diff" | "codeflow" | "discard") {
            // `code:<file>`, `unlock:<file>`, `diff:<target>`, `codeflow:<target>`, `discard:<target>` (I5).
            if !matches!(self.snapshot.connection, Connection::Connected(_)) || self.snapshot.project.state.targets.is_empty() {
                return;
            }
            self.pending_open = None;
            match kind {
                "code" | "unlock" => {
                    self.code.link = (kind == "unlock").then(|| "unlock".to_string());
                    self.tree.reveal(id);
                    self.select_path = Some(id.to_string());
                    self.open_code(id.to_string(), cx);
                }
                "diff" => self.open_diff(id.to_string(), cx),
                "discard" => {
                    self.open_diff(id.to_string(), cx);
                    self.code_open_discard(id.to_string(), cx);
                }
                _ => {
                    self.open_diff(id.to_string(), cx);
                    self.code.link = Some(format!("start:{id}"));
                }
            }
            return;
        }
        if matches!(kind, "ir" | "ir-edit" | "bump" | "rename") {
            // `ir:<IR>[:markdown|graph|vectors|views|<version>]`, `ir-edit:<IR>:<address>`, `bump:<IR>`, `rename:<IR>:<element>`.
            let (ir, arg) = id.split_once(':').map(|(a, b)| (a.to_string(), Some(b.to_string()))).unwrap_or((id.to_string(), None));
            if matches!(self.snapshot.connection, Connection::Connected(_)) && self.snapshot.project.state.irs.iter().any(|i| i.id == ir) {
                self.pending_open = None;
                if matches!(kind, "ir-edit" | "rename") {
                    self.nav = NavTab::Structure;
                }
                self.open_ir(ir, cx);
                // After open_ir, which starts the IR's state afresh.
                self.ir.link = Some((kind.to_string(), arg));
            }
            return;
        }
        if !self.snapshot.project.flows.contains_key(id) {
            return;
        }
        self.pending_open = None;
        self.open_flow(id.to_string(), cx);
        if kind == "packet" {
            self.show_packet(id.to_string(), cx);
        }
    }

    fn rebuild_rows(&mut self) {
        let all = tree::rows(&self.snapshot.project, &self.tree);
        self.rows = match self.nav {
            NavTab::Project => all,
            NavTab::Flows => all
                .into_iter()
                .filter(|r| r.key.starts_with("flow:") || r.key == "message:no-flows")
                .map(|r| Row { depth: 0, ..r })
                .collect(),
            NavTab::Structure => Vec::new(),
        };
        if let Some(path) = &self.select_path
            && let Some(row) = self.rows.iter().find(|r| r.path.as_ref() == Some(path))
        {
            self.selected = Some(row.key.clone());
            self.select_path = None;
        }
    }

    fn selected_index(&self) -> Option<usize> {
        self.selected.as_ref().and_then(|k| self.rows.iter().position(|r| &r.key == k))
    }

    fn select(&mut self, index: usize, cx: &mut Context<Self>) {
        if let Some(row) = self.rows.get(index) {
            self.selected = Some(row.key.clone());
            self.scroll.scroll_to_item(index, ScrollStrategy::Center);
            cx.notify();
        }
    }

    fn activate_row(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(row) = self.rows.get(index).cloned() else { return };
        self.selected = Some(row.key.clone());
        if let Some(id) = row.key.strip_prefix("flow:") {
            self.open_flow(id.to_string(), cx);
        } else if row.key == "story-view" {
            self.open_story(cx);
        } else if row.key == "hand-view" {
            self.open_hand(cx);
        } else if row.open.is_some() {
            self.tree.toggle(&row.key, row.kind);
            self.rebuild_rows();
        } else if let Some(path) = row.path {
            self.open_file(path, window, cx);
        }
        cx.notify();
    }

    fn open_file(&mut self, path: String, _window: &mut Window, cx: &mut Context<Self>) {
        // An IR file opens in the IR view (7.5), never as a plain file.
        if let Some(id) = self.snapshot.project.state.irs.iter().find(|i| i.path == path).map(|i| i.id.clone()) {
            self.open_ir(id, cx);
            return;
        }
        self.open_code(path, cx);
    }

    fn set_settings(&mut self, settings: Settings, window: &mut Window, cx: &mut Context<Self>) {
        let restart = settings.engine_repository != self.settings.engine_repository
            || settings.engine_command != self.settings.engine_command
            || settings.node != self.settings.node
            || settings.watch_seconds != self.settings.watch_seconds;
        match settings.save(&self.settings_folder) {
            Ok(()) => {
                self.notice = None;
                self.settings = settings;
                self.sync_component_theme(window, cx);
                if restart {
                    self.start_session(cx);
                }
            }
            Err(e) => self.notice = Some(e.to_string()),
        }
        cx.notify();
    }

    fn save_form(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let value = |e: &Entity<InputState>, cx: &App| e.read(cx).value().trim().to_string();
        let path = |s: String| (!s.is_empty()).then(|| PathBuf::from(s));
        let command = value(&self.form.command, cx);
        let watch = value(&self.form.watch, cx);
        let watch_seconds = if watch.is_empty() {
            None
        } else {
            match watch.parse::<u32>() {
                Ok(n) => Some(n),
                Err(_) => {
                    self.notice = Some("The engine's check interval must be a whole number of seconds.".into());
                    cx.notify();
                    return;
                }
            }
        };
        let settings = Settings {
            engine_repository: path(value(&self.form.repository, cx)),
            engine_command: (!command.is_empty()).then(|| command.split_whitespace().map(String::from).collect()),
            node: path(value(&self.form.node, cx)),
            signing_key: path(value(&self.form.key, cx)),
            watch_seconds,
            ..self.settings.clone()
        };
        self.set_settings(settings, window, cx);
    }

    // ---- actions ----

    fn go_to_anything(&mut self, _: &GoToAnything, window: &mut Window, cx: &mut Context<Self>) {
        let input = cx.new(|cx| InputState::new(window, cx).placeholder("Go to a file, an IR, a brief, a flow"));
        let sub = cx.subscribe_in(&input, window, |this, state, event: &InputEvent, window, cx| match event {
            InputEvent::Change => {
                let query = state.read(cx).value().to_string();
                if let Some(goto) = &mut this.goto {
                    goto.hits = goto::search(&this.snapshot.project, &query, 12);
                    goto.selected = 0;
                }
                cx.notify();
            }
            InputEvent::PressEnter { .. } => this.goto_open(window, cx),
            _ => {}
        });
        self._subscriptions.push(sub);
        input.update(cx, |s, cx| s.focus(window, cx));
        self.goto = Some(Goto { input, hits: Vec::new(), selected: 0 });
        cx.notify();
    }

    fn goto_open(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(goto) = self.goto.take() else { return };
        let Some(hit) = goto.hits.get(goto.selected).cloned() else {
            self.goto = Some(goto);
            return;
        };
        self.nav = NavTab::Project;
        if let Some(path) = &hit.path {
            self.tree.reveal(path);
        }
        self.rebuild_rows();
        if let Some(i) = self.rows.iter().position(|r| r.key == hit.key) {
            self.select(i, cx);
        }
        if let Some(path) = hit.path {
            self.open_file(path, window, cx);
        }
        self.navigator_focus.focus(window, cx);
        cx.notify();
    }

    fn close_overlay(&mut self, _: &CloseOverlay, window: &mut Window, cx: &mut Context<Self>) {
        // Esc closes the drawer first (plan 5.1.12), then Go to anything.
        if self.goto.is_none() {
            self.ir.drawer = None;
            self.code.drawer = None;
            self.hand.drawer = None;
            self.work.shown = None;
        }
        self.goto = None;
        self.navigator_focus.focus(window, cx);
        cx.notify();
    }

    fn select_next(&mut self, _: &SelectNext, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(goto) = &mut self.goto {
            goto.selected = (goto.selected + 1).min(goto.hits.len().saturating_sub(1));
            cx.notify();
            return;
        }
        let next = self.selected_index().map(|i| i + 1).unwrap_or(0);
        if next < self.rows.len() {
            self.select(next, cx);
        }
    }

    fn select_previous(&mut self, _: &SelectPrevious, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(goto) = &mut self.goto {
            goto.selected = goto.selected.saturating_sub(1);
            cx.notify();
            return;
        }
        let previous = self.selected_index().map(|i| i.saturating_sub(1)).unwrap_or(0);
        self.select(previous, cx);
    }

    fn expand(&mut self, _: &Expand, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(row) = self.selected_index().and_then(|i| self.rows.get(i)).cloned() {
            if row.open == Some(false) {
                self.tree.set_open(&row.key, true);
                self.rebuild_rows();
            } else if row.open == Some(true)
                && let Some(i) = self.selected_index()
            {
                self.select(i + 1, cx);
            }
            cx.notify();
        }
    }

    fn collapse(&mut self, _: &Collapse, _: &mut Window, cx: &mut Context<Self>) {
        let Some(index) = self.selected_index() else { return };
        let row = self.rows[index].clone();
        if row.open == Some(true) {
            self.tree.set_open(&row.key, false);
            self.rebuild_rows();
        } else if let Some(parent) = self.rows[..index].iter().rposition(|r| r.depth < row.depth) {
            self.select(parent, cx);
        }
        cx.notify();
    }

    fn activate(&mut self, _: &Activate, window: &mut Window, cx: &mut Context<Self>) {
        if self.goto.is_some() {
            self.goto_open(window, cx);
        } else if let Some(i) = self.selected_index() {
            self.activate_row(i, window, cx);
        }
    }

    fn show_tab(&mut self, tab: NavTab, window: &mut Window, cx: &mut Context<Self>) {
        self.nav = tab;
        self.rebuild_rows();
        self.navigator_focus.focus(window, cx);
        cx.notify();
    }

    fn cycle_theme(&mut self, _: &CycleTheme, window: &mut Window, cx: &mut Context<Self>) {
        let settings = Settings { theme: self.settings.theme.next(), ..self.settings.clone() };
        self.set_settings(settings, window, cx);
    }

    fn cycle_density(&mut self, _: &CycleDensity, window: &mut Window, cx: &mut Context<Self>) {
        let settings = Settings { density: self.settings.density.next(), ..self.settings.clone() };
        self.set_settings(settings, window, cx);
    }

    fn open_settings(&mut self, _: &OpenSettings, window: &mut Window, cx: &mut Context<Self>) {
        self.center = Center::Settings;
        self.form.repository.update(cx, |s, cx| s.focus(window, cx));
        cx.notify();
    }

    fn restart_engine(&mut self, _: &RestartEngine, _: &mut Window, cx: &mut Context<Self>) {
        match &self.session {
            Some(session) => session.restart(),
            None => self.start_session(cx),
        }
        cx.notify();
    }

    fn next_bottom_tab(&mut self, _: &NextBottomTab, _: &mut Window, cx: &mut Context<Self>) {
        self.bottom = match self.bottom {
            BottomTab::Findings => BottomTab::Problems,
            BottomTab::Problems => BottomTab::Output,
            BottomTab::Output => BottomTab::Findings,
        };
        cx.notify();
    }

    fn focus_editor(&mut self, _: &FocusEditor, window: &mut Window, cx: &mut Context<Self>) {
        self.code_focus(window, cx);
    }
}

// ---- drawing ----

fn glyph(mark: &Mark, c: Colors) -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(3.))
        .px(px(5.))
        .rounded(px(4.))
        .text_size(px(size::SMALL_TEXT))
        .text_color(c.get(mark.tone))
        .child(mark.glyph.symbol())
        .child(mark.word.clone())
}

fn tab_button(id: &'static str, label: String, active: bool, c: Colors) -> Stateful<Div> {
    tab_button_dyn(id, label, active, c)
}

pub(crate) fn tab_button_dyn(id: impl Into<ElementId>, label: String, active: bool, c: Colors) -> Stateful<Div> {
    div()
        .id(id)
        // Reached with Tab, pressed with Enter or Space, named to VoiceOver (I9, the accessibility pass).
        .tab_index(0)
        .role(Role::Tab)
        .aria_label(label.clone())
        .border_1()
        .border_color(transparent_black())
        .focus_visible(|s| s.border_color(c.get(Token::Accent)))
        .px(px(10.))
        .py(px(4.))
        .rounded(px(5.))
        .cursor_pointer()
        .text_color(if active { c.get(Token::Ink) } else { c.get(Token::Ink3) })
        .when(active, |d| d.bg(c.get(Token::Sel)))
        .hover(|d| d.bg(c.get(Token::Hover)))
        .child(label)
}

/// What makes a clickable element usable without a mouse (I9, the accessibility pass): a Tab stop, pressed with Enter or
/// Space (GPUI turns those into its click), a ring while the keyboard has it, and a role VoiceOver announces.
pub(crate) trait Pressable: StatefulInteractiveElement + Styled + Sized {
    fn pressable(self, c: Colors) -> Self {
        self.tab_index(0).role(Role::Button).focus_visible(|s| s.border_1().border_color(c.get(Token::Accent)))
    }
}

impl<E: StatefulInteractiveElement + Styled> Pressable for E {}

pub(crate) fn button(id: impl Into<ElementId>, label: impl Into<SharedString>, primary: bool, c: Colors) -> Stateful<Div> {
    let label: SharedString = label.into();
    div()
        .id(id)
        // Reached with Tab, pressed with Enter or Space, named to VoiceOver (I9, the accessibility pass).
        .tab_index(0)
        .role(Role::Button)
        .aria_label(label.clone())
        .focus_visible(|s| s.border_color(c.get(Token::Accent)).border_2())
        .px(px(10.))
        .py(px(3.))
        .rounded(px(5.))
        .cursor_pointer()
        .border_1()
        .when(primary, |d| {
            d.bg(c.get(Token::Accent))
                .text_color(c.get(Token::OnAccent))
                .border_color(c.get(Token::Accent))
                .hover(|d| d.bg(c.get(Token::AccentHover)))
        })
        .when(!primary, |d| {
            d.bg(c.get(Token::Raised))
                .text_color(c.get(Token::Ink))
                .border_color(c.get(Token::LineStrong))
                .hover(|d| d.bg(c.get(Token::Hover)))
        })
        .child(label)
}

pub(crate) fn disabled_button(label: impl Into<SharedString>, why: impl Into<SharedString>, c: Colors) -> Div {
    let why: SharedString = why.into();
    let label: SharedString = label.into();
    div()
        .flex()
        .gap(px(6.))
        .items_center()
        .child(
            div()
                .px(px(10.))
                .py(px(3.))
                .rounded(px(5.))
                .border_1()
                .border_color(c.get(Token::Line))
                .text_color(c.get(Token::Disabled))
                .child(label),
        )
        .child(div().text_size(px(size::SMALL_TEXT)).text_color(c.get(Token::Ink3)).child(why))
}

impl Shell {
    fn render_toolbar(&self, c: Colors, cx: &mut Context<Self>) -> impl IntoElement {
        let project = &self.snapshot.project;
        let segments = activity::segments(project);
        let needs = project.needs_you();
        // The flow shown: the one open in the centre, else the last one not over.
        let current = match &self.center {
            Center::Flow(id) => Some(id.clone()),
            _ => project.flows.keys().last().cloned(),
        };
        let flow = current.clone().unwrap_or_else(|| "No flow".into());
        // The activity view follows that flow's spine when there is one (7.2); else the project's gates.
        let spine = current.as_ref().and_then(|id| project.flows.get(id)).map(ide_core::flow::spine);
        div()
            .h(px(size::TOOLBAR))
            .flex()
            .items_center()
            .gap(px(12.))
            .px(px(12.))
            .bg(c.get(Token::Frame))
            .border_b_1()
            .border_color(c.get(Token::Line))
            .child(div().font_weight(FontWeight::SEMIBOLD).text_color(c.get(Token::Ink)).child(project.name()))
            .child(
                div()
                    .px(px(8.))
                    .py(px(2.))
                    .rounded(px(5.))
                    .border_1()
                    .border_color(c.get(Token::Line))
                    .text_color(c.get(Token::Ink2))
                    .child(flow),
            )
            .when_some(current.clone(), |d, id| {
                d.child(button("open-flow", "Open", false, c).on_click(cx.listener(move |this, _, _, cx| this.open_flow(id.clone(), cx))))
            })
            .when_some(spine, |d, spine| {
                d.child(div().flex().gap(px(3.)).children(spine.into_iter().map(|p| {
                    let tone = match p.state {
                        ide_core::flow::PhaseState::Past => Token::Ok,
                        ide_core::flow::PhaseState::Current => Token::Accent,
                        ide_core::flow::PhaseState::Future => Token::Ink3,
                    };
                    // Compact: the current phase by name, the others by their glyph, named in the flow panel.
                    let current = p.state == ide_core::flow::PhaseState::Current;
                    let glyph = match p.state {
                        ide_core::flow::PhaseState::Past => "✓",
                        ide_core::flow::PhaseState::Current => "◐",
                        ide_core::flow::PhaseState::Future => "○",
                    };
                    div()
                        .px(px(4.))
                        .py(px(1.))
                        .rounded(px(4.))
                        .when(current, |d| d.border_1().border_color(c.get(Token::Accent)))
                        .text_size(px(size::SMALL_TEXT))
                        .text_color(c.get(tone))
                        .child(if current { format!("{glyph} {}", p.label) } else { glyph.to_string() })
                })))
            })
            .when(current.is_none(), |d| {
                d.child(div().flex().gap(px(4.)).children(segments.into_iter().map(|s| {
                    let tone = s.state.tone();
                    div()
                        .flex()
                        .items_center()
                        .gap(px(4.))
                        .px(px(6.))
                        .py(px(2.))
                        .rounded(px(5.))
                        .border_1()
                        .border_color(c.get(tone))
                        .when(s.state == SegmentState::NotRun, |d| d.border_dashed())
                        .text_size(px(size::SMALL_TEXT))
                        .text_color(c.get(tone))
                        .child(s.state.glyph().symbol())
                        .child(div().text_color(c.get(Token::Ink2)).child(s.name.clone()))
                        .child(div().text_color(c.get(Token::Ink3)).child(s.gate))
                })))
            })
            .child(div().flex_1())
            .child(
                button("start-flow", "Start flow", false, c)
                    .on_click(cx.listener(|this, _, w, cx| this.open_start(StartMode::Interview, None, w, cx))),
            )
            .child(button("inbox", "Inbox", false, c).on_click(cx.listener(|this, _, _, cx| this.open_inbox(cx))))
            .when(needs > 0, |d| {
                d.child(
                    div()
                        .id("needs-you")
                        .cursor_pointer()
                        .pressable(c)
                        .on_click(cx.listener(|this, _, _, cx| this.open_inbox(cx)))
                        .px(px(8.))
                        .py(px(2.))
                        .rounded(px(5.))
                        .bg(c.get(Token::HumanTint))
                        .text_color(c.get(Token::Human))
                        .aria_label(format!("Needs you: {needs}, open the inbox"))
                        .child(format!("● needs you · {needs}")),
                )
            })
            .child(
                button("theme", format!("Theme: {}", self.settings.theme.word()), false, c)
                    .on_click(cx.listener(|this, _, window, cx| this.cycle_theme(&CycleTheme, window, cx))),
            )
            .child(
                button("density", format!("Density: {}", self.settings.density.word()), false, c)
                    .on_click(cx.listener(|this, _, window, cx| this.cycle_density(&CycleDensity, window, cx))),
            )
    }

    fn render_navigator(&mut self, c: Colors, cx: &mut Context<Self>) -> impl IntoElement {
        let (row_height, padding) = self.settings.density.metrics();
        let focused = self.navigator_focused;
        let tabs = div()
            .flex()
            .gap(px(4.))
            .p(px(6.))
            .border_b_1()
            .border_color(c.get(Token::Line))
            .child(
                tab_button("nav-project", "Project".into(), self.nav == NavTab::Project, c)
                    .on_click(cx.listener(|this, _, w, cx| this.show_tab(NavTab::Project, w, cx))),
            )
            .child(
                tab_button("nav-flows", "Flows".into(), self.nav == NavTab::Flows, c)
                    .on_click(cx.listener(|this, _, w, cx| this.show_tab(NavTab::Flows, w, cx))),
            )
            .child(
                tab_button("nav-structure", "Structure".into(), self.nav == NavTab::Structure, c)
                    .on_click(cx.listener(|this, _, w, cx| this.show_tab(NavTab::Structure, w, cx))),
            );
        let body: AnyElement = if self.nav == NavTab::Structure {
            self.render_structure(c, cx)
        } else {
            let selected = self.selected.clone();
            uniform_list(
                "tree",
                self.rows.len(),
                cx.processor(move |this, range: std::ops::Range<usize>, _window, cx| {
                    let c = this.colors();
                    range
                        .map(|i| {
                            let row = this.rows[i].clone();
                            let is_selected = selected.as_deref() == Some(row.key.as_str());
                            let disclosure = match row.open {
                                Some(true) => "▾",
                                Some(false) => "▸",
                                None => " ",
                            };
                            let label_color = match row.kind {
                                RowKind::Section => c.get(Token::Ink2),
                                RowKind::Message => c.get(Token::Ink3),
                                _ => c.get(Token::Ink),
                            };
                            div()
                                .id(("row", i))
                                .w_full()
                                .overflow_hidden()
                                .h(px(row_height))
                                .pl(px(padding + 14.0 * row.depth as f32))
                                .pr(px(padding))
                                .flex()
                                .items_center()
                                .gap(px(6.))
                                .cursor_pointer()
                                // The navigator keeps the keyboard and moves with the arrows: a row is no Tab stop, but
                                // VoiceOver hears it, and the selected one as focused (I9).
                                .role(Role::TreeItem)
                                .aria_label(match &row.detail {
                                    Some(d) => format!("{}, {d}", row.label),
                                    None => row.label.clone(),
                                })
                                .when(is_selected, |d| d.aria_active_descendant())
                                .when(is_selected, |d| d.bg(if focused { c.get(Token::SelActive) } else { c.get(Token::Sel) }))
                                .when(!is_selected, |d| d.hover(|d| d.bg(c.get(Token::Hover))))
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    this.navigator_focus.focus(window, cx);
                                    this.activate_row(i, window, cx);
                                }))
                                .child(div().w(px(10.)).text_color(c.get(Token::Ink3)).child(disclosure))
                                .when_some(row.target.as_ref().filter(|_| row.kind == RowKind::Target), |d, t| {
                                    d.child(div().w(px(8.)).h(px(8.)).rounded_full().bg(c.get(tree::tone_of_target(t))))
                                })
                                .child(
                                    div()
                                        .text_color(label_color)
                                        .when(row.kind == RowKind::Section, |d| {
                                            d.font_weight(FontWeight::SEMIBOLD).text_size(px(size::SMALL_TEXT))
                                        })
                                        .flex_shrink_0()
                                        .whitespace_nowrap()
                                        .child(row.label.clone()),
                                )
                                .when_some(row.detail.clone(), |d, detail| {
                                    d.child(
                                        div()
                                            .flex_shrink_0()
                                            .text_size(px(size::SMALL_TEXT))
                                            .text_color(c.get(Token::Ink3))
                                            .whitespace_nowrap()
                                            .child(detail),
                                    )
                                })
                                // The marks take what is left and are clipped first, from the last: the name and the
                                // first state always show.
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .overflow_hidden()
                                        .flex()
                                        .children(row.marks.iter().map(|m| glyph(m, c).flex_shrink_0())),
                                )
                        })
                        .collect::<Vec<_>>()
                }),
            )
            .track_scroll(&self.scroll)
            .flex_1()
            .into_any_element()
        };
        div()
            .key_context("Navigator")
            .track_focus(&self.navigator_focus)
            .w(px(size::NAVIGATOR))
            .h_full()
            .flex()
            .flex_col()
            .bg(c.get(Token::Island))
            .border_r_1()
            .border_color(c.get(Token::Line))
            // Focus is always visible (5.1.12): a bar in the accent colour while the navigator holds it.
            .child(div().h(px(2.)).w_full().when(focused, |d| d.bg(c.get(Token::Accent))))
            .child(tabs)
            .child(body)
    }

    fn render_center(&mut self, c: Colors, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        if let Some(down) = self.render_connection_problem(c, cx) {
            return down;
        }
        match self.center.clone() {
            Center::Settings => self.render_settings(c, cx).into_any_element(),
            Center::File => self.render_code(c, window, cx),
            Center::Diff(target) => self.render_diff(&target, c, cx),
            Center::Hand => self.render_hand(c, window, cx),
            Center::Story => self.render_story(c, window, cx),
            Center::Flow(id) => self.render_flow(&id, window, cx),
            Center::Inbox => self.render_inbox(window, cx),
            Center::Start => self.render_start(cx),
            Center::Ir(_) => self.render_ir(window, cx),
        }
    }

    fn render_connection_problem(&self, c: Colors, cx: &mut Context<Self>) -> Option<AnyElement> {
        let (title, body, stderr, server): (&str, String, Vec<String>, Option<String>) = match &self.snapshot.connection {
            Connection::NotFound { message } => ("The engine was not found", message.clone(), Vec::new(), None),
            Connection::HelloFailed { message, server } => {
                ("The engine refused the connection", message.clone(), Vec::new(), server.clone())
            }
            Connection::Exited { message, stderr } => ("The engine exited", message.clone(), stderr.clone(), None),
            _ => return None,
        };
        let panel = div()
            .size_full()
            .p(px(24.))
            .flex()
            .flex_col()
            .gap(px(12.))
            .bg(c.get(Token::Canvas))
            .child(
                div()
                    .flex()
                    .gap(px(8.))
                    .items_center()
                    .text_color(c.get(Token::Bad))
                    .child("✕")
                    .child(div().font_weight(FontWeight::SEMIBOLD).child(title)),
            )
            .child(div().text_color(c.get(Token::Ink)).child(body))
            .when_some(server, |d, s| {
                d.child(div().text_color(c.get(Token::Ink2)).child(format!(
                    "The engine speaks protocol {s}; this IDE speaks 1.x. Use an IDE built for {s}, or an engine of protocol 1."
                )))
            })
            .when(!stderr.is_empty(), |d| {
                d.child(div().text_color(c.get(Token::Ink2)).child("The last lines the engine wrote:")).child(
                    div()
                        .p(px(10.))
                        .rounded(px(6.))
                        .bg(c.get(Token::Island))
                        .font_family(component::theme::Theme::global(cx).mono_font_family.clone())
                        .text_size(px(size::CODE_TEXT))
                        .text_color(c.get(Token::Ink2))
                        .children(stderr.into_iter().map(|l| div().child(l))),
                )
            })
            .child(
                div()
                    .flex()
                    .gap(px(8.))
                    .child(
                        button("restart", "Restart the engine", true, c)
                            .on_click(cx.listener(|this, _, w, cx| this.restart_engine(&RestartEngine, w, cx))),
                    )
                    .child(
                        button("open-settings", "Settings…", false, c)
                            .on_click(cx.listener(|this, _, w, cx| this.open_settings(&OpenSettings, w, cx))),
                    ),
            );
        Some(panel.into_any_element())
    }

    fn render_settings(&self, c: Colors, cx: &mut Context<Self>) -> impl IntoElement {
        let field = |label: &'static str, hint: &'static str, input: &Entity<InputState>| {
            div()
                .flex()
                .flex_col()
                .gap(px(4.))
                .child(div().text_color(c.get(Token::Ink)).child(label))
                .child(Input::new(input))
                .child(div().text_size(px(size::SMALL_TEXT)).text_color(c.get(Token::Ink3)).child(hint))
        };
        let choice = |id: &'static str, label: String| button(id, label, false, c);
        div()
            .id("settings")
            .size_full()
            .overflow_y_scroll()
            .p(px(24.))
            .flex()
            .flex_col()
            .gap(px(16.))
            .bg(c.get(Token::Canvas))
            .child(div().font_weight(FontWeight::SEMIBOLD).text_color(c.get(Token::Ink)).child("Settings"))
            .child(
                div()
                    .text_size(px(size::SMALL_TEXT))
                    .text_color(c.get(Token::Ink3))
                    .child(format!("Kept in {} for you alone, never in a project.", self.settings_folder.display())),
            )
            .when_some(self.notice.clone(), |d, n| {
                d.child(div().p(px(8.)).rounded(px(5.)).bg(c.get(Token::BadTint)).text_color(c.get(Token::Bad)).child(n))
            })
            .child(field("Engine repository", "Discovery then runs dist/ or the sources there (plan 7.1).", &self.form.repository))
            .child(field("Engine command", "A full command line; serve --root … is added. Wins over the repository.", &self.form.command))
            .child(field("Node", "Node 22 or later. Empty: node from the PATH.", &self.form.node))
            .child(field(
                "Signing key",
                "A path only: the IDE never reads or sends the key. A key held by ssh-agent with confirmation is recommended.",
                &self.form.key,
            ))
            .child(field(
                "Engine check interval (seconds)",
                "How often the engine looks for changes made outside (serve --watch).",
                &self.form.watch,
            ))
            .child(
                div()
                    .flex()
                    .gap(px(8.))
                    .flex_wrap()
                    .child(
                        choice("s-theme", format!("Theme: {}", self.settings.theme.word()))
                            .on_click(cx.listener(|this, _, w, cx| this.cycle_theme(&CycleTheme, w, cx))),
                    )
                    .child(
                        choice("s-density", format!("Density: {}", self.settings.density.word()))
                            .on_click(cx.listener(|this, _, w, cx| this.cycle_density(&CycleDensity, w, cx))),
                    )
                    .child(
                        choice("s-motion", format!("Reduce motion: {}", if self.settings.reduce_motion { "on" } else { "off" })).on_click(
                            cx.listener(|this, _, w, cx| {
                                let s = Settings { reduce_motion: !this.settings.reduce_motion, ..this.settings.clone() };
                                this.set_settings(s, w, cx);
                            }),
                        ),
                    )
                    .child(
                        choice("s-events", format!("Events console: {}", if self.settings.events_console { "on" } else { "off" }))
                            .on_click(cx.listener(|this, _, w, cx| {
                                let s = Settings { events_console: !this.settings.events_console, ..this.settings.clone() };
                                this.set_settings(s, w, cx);
                            })),
                    ),
            )
            .child(
                div()
                    .flex()
                    .gap(px(8.))
                    .child(button("s-save", "Save", true, c).on_click(cx.listener(|this, _, w, cx| this.save_form(w, cx))))
                    .child(button("s-close", "Close", false, c).on_click(cx.listener(|this, _, _, cx| {
                        this.center = Center::File;
                        cx.notify();
                    }))),
            )
    }

    fn render_inspector(&self, c: Colors) -> impl IntoElement {
        let row = self.selected.as_ref().and_then(|k| self.rows.iter().find(|r| &r.key == k));
        let line = |label: &str, value: String| {
            div()
                .flex()
                .flex_col()
                .child(div().text_size(px(size::SMALL_TEXT)).text_color(c.get(Token::Ink3)).child(label.to_string()))
                .child(div().text_color(c.get(Token::Ink)).child(value))
        };
        let mut body = div().flex().flex_col().gap(px(10.)).p(px(12.));
        match row {
            None => body = body.child(div().text_color(c.get(Token::Ink3)).child("Nothing selected.")),
            Some(row) => {
                body = body.child(line("Name", row.label.clone()));
                if let Some(d) = &row.detail {
                    body = body.child(line("Detail", d.clone()));
                }
                if let Some(p) = &row.path {
                    body = body.child(line("Path", p.clone()));
                    for (label, value) in self.code_provenance(p) {
                        body = body.child(line(label, value));
                    }
                    if let Some(d) = self.snapshot.project.drift_of(p) {
                        body = body.child(line("Drift", format!("{}{}", d.state, if d.restorable { " · restorable" } else { "" })));
                        if let Some(u) = &d.unit {
                            body = body.child(line("Unit", u.clone()));
                        }
                    }
                }
                if !row.marks.is_empty() {
                    body = body.child(div().flex().flex_wrap().gap(px(4.)).children(row.marks.iter().map(|m| glyph(m, c))));
                }
            }
        }
        div()
            .w(px(size::INSPECTOR))
            .h_full()
            .flex()
            .flex_col()
            .bg(c.get(Token::Island))
            .border_l_1()
            .border_color(c.get(Token::Line))
            .child(
                div()
                    .flex()
                    .gap(px(4.))
                    .p(px(6.))
                    .border_b_1()
                    .border_color(c.get(Token::Line))
                    .child(tab_button("insp-file", "File".into(), true, c))
                    .child(div().px(px(10.)).py(px(4.)).text_color(c.get(Token::Disabled)).child("Connections"))
                    .child(div().px(px(10.)).py(px(4.)).text_color(c.get(Token::Disabled)).child("Provenance")),
            )
            .child(body)
    }

    fn render_bottom(&self, c: Colors, cx: &mut Context<Self>) -> impl IntoElement {
        let project = &self.snapshot.project;
        let findings: Vec<(String, String, String)> = project
            .state
            .findings
            .iter()
            .flat_map(|f| f.findings.iter().map(move |x| (format!("{} {}", f.gate, f.artifact), x.severity.clone(), x.message.clone())))
            .collect();
        let mut problems: Vec<String> = self.snapshot.problems.clone();
        if let Connection::NotFound { message } | Connection::HelloFailed { message, .. } | Connection::Exited { message, .. } =
            &self.snapshot.connection
        {
            problems.insert(0, message.clone());
        }
        let problem_count = problems.len();
        let lines: Vec<AnyElement> = match self.bottom {
            BottomTab::Findings if findings.is_empty() => {
                vec![div().text_color(c.get(Token::Ink3)).child("No findings.").into_any_element()]
            }
            BottomTab::Findings => findings
                .into_iter()
                .map(|(at, severity, message)| {
                    let tone = if severity == "blocking" || severity == "error" { Token::Bad } else { Token::Human };
                    div()
                        .flex()
                        .gap(px(8.))
                        .child(div().text_color(c.get(tone)).child(format!("▲ {severity}")))
                        .child(div().text_color(c.get(Token::Ink3)).child(at))
                        .child(div().text_color(c.get(Token::Ink)).child(message))
                        .into_any_element()
                })
                .collect(),
            BottomTab::Problems if problems.is_empty() => {
                vec![div().text_color(c.get(Token::Ink3)).child("No problems.").into_any_element()]
            }
            BottomTab::Problems => {
                problems.into_iter().map(|p| div().text_color(c.get(Token::Bad)).child(format!("✕ {p}")).into_any_element()).collect()
            }
            BottomTab::Output if !self.settings.events_console => {
                vec![
                    div()
                        .text_color(c.get(Token::Ink3))
                        .child("The events console is off: turn it on in Settings (⌘,).")
                        .into_any_element(),
                ]
            }
            BottomTab::Output => self
                .snapshot
                .output
                .iter()
                .rev()
                .take(200)
                .map(|l| div().text_color(c.get(Token::Ink2)).child(l.clone()).into_any_element())
                .collect(),
        };
        let count_findings = project.state.findings.iter().map(|f| f.findings.len()).sum::<usize>();
        div()
            .h(px(size::BOTTOM_PANEL))
            .flex()
            .flex_col()
            .bg(c.get(Token::Island))
            .border_t_1()
            .border_color(c.get(Token::Line))
            .child(
                div()
                    .flex()
                    .gap(px(4.))
                    .p(px(4.))
                    .child(
                        tab_button("b-findings", format!("Findings · {count_findings}"), self.bottom == BottomTab::Findings, c).on_click(
                            cx.listener(|this, _, _, cx| {
                                this.bottom = BottomTab::Findings;
                                cx.notify();
                            }),
                        ),
                    )
                    .child(tab_button("b-problems", format!("Problems · {problem_count}"), self.bottom == BottomTab::Problems, c).on_click(
                        cx.listener(|this, _, _, cx| {
                            this.bottom = BottomTab::Problems;
                            cx.notify();
                        }),
                    ))
                    .child(tab_button("b-output", "Output".into(), self.bottom == BottomTab::Output, c).on_click(cx.listener(
                        |this, _, _, cx| {
                            this.bottom = BottomTab::Output;
                            cx.notify();
                        },
                    ))),
            )
            .child(
                div()
                    .id("bottom-body")
                    .flex_1()
                    .overflow_y_scroll()
                    .px(px(12.))
                    .pb(px(6.))
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .text_size(px(size::SMALL_TEXT))
                    .children(lines),
            )
    }

    fn render_status(&self, c: Colors, cx: &mut Context<Self>) -> impl IntoElement {
        let connection = &self.snapshot.connection;
        let (tone, glyph) = match connection {
            Connection::Connected(_) => (Token::Ok, "✓"),
            Connection::Starting => (Token::Accent, "◐"),
            _ => (Token::Bad, "✕"),
        };
        let engine = match connection {
            Connection::Connected(Connected { engine, protocol, found_by, .. }) => {
                let how = match found_by {
                    ide_core::Discovery::Setting => "from Settings",
                    ide_core::Discovery::RepositoryBuild => "repository build",
                    ide_core::Discovery::RepositorySources => "repository sources",
                    ide_core::Discovery::Path => "sherpa on the PATH",
                };
                format!("engine {engine} · protocol {protocol} · {how}")
            }
            _ => String::new(),
        };
        let signing = match connection {
            Connection::Connected(c) => match self.snapshot.project.signing(c.signing, self.settings.signing_key.as_deref()) {
                SigningState::Enabled { key } => (Token::Ok, format!("✓ signing with {}", key.display())),
                SigningState::Disabled { reason } => (Token::Blocked, format!("॥ {reason}")),
            },
            _ => (Token::Blocked, "॥ signing: not connected".into()),
        };
        div()
            .h(px(size::STATUS_BAR))
            .px(px(10.))
            .flex()
            .items_center()
            .gap(px(14.))
            .bg(c.get(Token::Frame))
            .border_t_1()
            .border_color(c.get(Token::Line))
            .text_size(px(size::SMALL_TEXT))
            .child(div().flex().gap(px(4.)).text_color(c.get(tone)).child(glyph).child(connection.word()))
            .child(div().text_color(c.get(Token::Ink3)).child(engine))
            .child(div().text_color(c.get(signing.0)).overflow_hidden().whitespace_nowrap().max_w(px(520.)).child(signing.1))
            .child(div().flex_1())
            .child(div().w(px(360.)).child(Input::new(&self.work.ask)))
            .child(match self.busy_words() {
                Some(words) => div()
                    .flex()
                    .gap(px(6.))
                    .items_center()
                    .child(div().text_color(c.get(Token::Accent)).child(format!("◐ {words}")))
                    .child(
                        div()
                            .id("status-cancel")
                            .cursor_pointer()
                            .pressable(c)
                            .text_color(c.get(Token::Ink2))
                            .child("Cancel")
                            .on_click(cx.listener(|this, _, _, cx| this.cancel_running(cx))),
                    )
                    .into_any_element(),
                None => div().text_color(c.get(Token::Ink3)).child("no call running").into_any_element(),
            })
    }

    fn render_goto(&self, c: Colors, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        let goto = self.goto.as_ref()?;
        let hits = goto.hits.iter().enumerate().map(|(i, h)| {
            let selected = i == goto.selected;
            div()
                .id(("hit", i))
                .px(px(10.))
                .py(px(4.))
                .flex()
                .gap(px(8.))
                .cursor_pointer()
                .pressable(c)
                .rounded(px(4.))
                .when(selected, |d| d.bg(c.get(Token::SelActive)))
                .hover(|d| d.bg(c.get(Token::Hover)))
                .on_click(cx.listener(move |this, _, w, cx| {
                    if let Some(g) = &mut this.goto {
                        g.selected = i;
                    }
                    this.goto_open(w, cx);
                }))
                .child(div().w(px(36.)).text_size(px(size::SMALL_TEXT)).text_color(c.get(Token::Ink3)).child(h.kind.word()))
                .child(div().text_color(c.get(Token::Ink)).child(h.label.clone()))
                .child(
                    div()
                        .text_size(px(size::SMALL_TEXT))
                        .text_color(c.get(Token::Ink3))
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .child(h.detail.clone()),
                )
        });
        Some(
            div().absolute().top(px(56.)).left_0().right_0().flex().justify_center().child(
                div()
                    .key_context("Goto")
                    .track_focus(&self.goto_focus)
                    .w(px(560.))
                    .p(px(8.))
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .rounded(px(8.))
                    .bg(c.get(Token::Raised))
                    .border_1()
                    .border_color(c.get(Token::LineStrong))
                    .shadow_lg()
                    .child(Input::new(&goto.input))
                    .children(hits)
                    .when(goto.hits.is_empty(), |d| {
                        d.child(
                            div()
                                .px(px(10.))
                                .text_size(px(size::SMALL_TEXT))
                                .text_color(c.get(Token::Ink3))
                                .child("Type to search. ↑↓ choose, ⏎ opens, esc closes."),
                        )
                    }),
            ),
        )
    }
}

impl Shell {
    /// Logs the start-up timings the budget of plan 8.1 reads: the first frame, then the first frame whose tree shows the
    /// engine's state of the project.
    fn mark_startup(&mut self) {
        if self.marks & 1 == 0 {
            self.marks |= 1;
            ide_core::diag::mark("window drawn");
        }
        if self.marks & 2 == 0 && self.snapshot.loaded && !self.rows.is_empty() {
            self.marks |= 2;
            ide_core::diag::mark("tree drawn");
        }
    }

    /// ⌘O: another project, in a window of its own.
    fn open_folder(&mut self, cx: &mut Context<Self>) {
        let template = crate::Launch {
            root: self.launch.root.clone(),
            repository: self.launch.repository.clone(),
            version: self.launch.version.clone(),
            open: None,
            login_path: self.launch.login_path.clone(),
        };
        crate::ask_and_open(template, self.runtime.clone(), false, cx);
    }

    fn render_crash(&self, c: Colors, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        let report = self.crash.clone()?;
        Some(
            div()
                .id("crash-banner")
                .flex()
                .items_center()
                .gap(px(12.))
                .px(px(12.))
                .py(px(6.))
                .bg(c.get(Token::HumanTint))
                .text_color(c.get(Token::Ink))
                .child(div().flex_1().child(format!(
                    "Sherpa IDE stopped unexpectedly last time. The report is {}; nothing was sent anywhere.",
                    report.display()
                )))
                .child(button("crash-show", "Show in Finder", false, c).on_click({
                    let report = report.clone();
                    move |_, _, _| {
                        let _ = std::process::Command::new("open").arg("-R").arg(&report).spawn();
                    }
                }))
                .child(button("crash-dismiss", "Dismiss", false, c).on_click(cx.listener(|this, _, _, cx| {
                    this.crash = None;
                    cx.notify();
                }))),
        )
    }
}

impl Render for Shell {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // A file read finished: put its text in a new read-only editor with the language of the file.
        self.code_prepare(window, cx);
        self.navigator_focused = self.navigator_focus.contains_focused(window, cx);
        self.mark_startup();
        let c = self.colors();
        div()
            .size_full()
            .relative()
            .flex()
            .flex_col()
            .bg(c.get(Token::Frame))
            .text_color(c.get(Token::Ink))
            .text_size(px(size::UI_TEXT))
            .line_height(px(size::UI_LINE))
            .on_action(cx.listener(Self::go_to_anything))
            .on_action(cx.listener(Self::close_overlay))
            .on_action(cx.listener(Self::select_next))
            .on_action(cx.listener(Self::select_previous))
            .on_action(cx.listener(Self::expand))
            .on_action(cx.listener(Self::collapse))
            .on_action(cx.listener(Self::activate))
            .on_action(cx.listener(|this, _: &FocusNavigator, w, cx| this.show_tab(this.nav, w, cx)))
            .on_action(cx.listener(|this, _: &ShowProject, w, cx| this.show_tab(NavTab::Project, w, cx)))
            .on_action(cx.listener(|this, _: &ShowFlows, w, cx| this.show_tab(NavTab::Flows, w, cx)))
            .on_action(cx.listener(|this, _: &ShowStructure, w, cx| this.show_tab(NavTab::Structure, w, cx)))
            .on_action(cx.listener(Self::cycle_theme))
            .on_action(cx.listener(Self::cycle_density))
            .on_action(cx.listener(Self::open_settings))
            .on_action(cx.listener(Self::restart_engine))
            .on_action(cx.listener(Self::next_bottom_tab))
            .on_action(cx.listener(Self::focus_editor))
            .on_action(cx.listener(|this, _: &SaveFile, _, cx| this.code_save(cx)))
            .on_action(cx.listener(|this, _: &OpenFolder, _, cx| this.open_folder(cx)))
            .child(self.render_toolbar(c, cx))
            .children(self.render_crash(c, cx))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .child(self.render_navigator(c, cx))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .h_full()
                            .flex()
                            .flex_col()
                            .child(div().flex_1().min_h_0().child(self.render_center(c, window, cx)))
                            .child(self.render_bottom(c, cx)),
                    )
                    .child(self.render_inspector(c)),
            )
            .child(self.render_status(c, cx))
            .children(self.render_drawer(window, cx))
            .children(if self.work.shown.is_none() { self.render_ir_drawer(cx) } else { None })
            .children(if self.work.shown.is_none() { self.render_code_drawer(cx) } else { None })
            .children(if self.work.shown.is_none() { self.render_hand_drawer(cx) } else { None })
            .children(self.render_goto(c, cx))
    }
}
