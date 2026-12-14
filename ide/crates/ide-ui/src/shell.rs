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
use ide_core::theme::{Appearance, Density, ThemeMode, Token, size};
use ide_core::tree::{self, Mark, Row, RowKind, TreeState};
use ide_core::{Connection, Session, SessionOptions, SigningState, Snapshot};

use crate::Launch;
use crate::chrome::ChipState;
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
        ThemeSystem,
        ThemeLimestone,
        ThemeGranite,
        DensityCompact,
        DensityRegular,
        DensityComfortable,
        ToggleMotion,
        TogglePanel,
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
        KeyBinding::new(modk!("k"), GoToAnything, None),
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

/// The menu bar: theme, density and motion live in View (and Settings), never in a bar (brief 1.15).
pub fn set_menus(cx: &mut App) {
    cx.set_menus([
        Menu::new("sherpa IDE").items([
            MenuItem::action("Settings…", OpenSettings),
            MenuItem::separator(),
            MenuItem::action("Open project…", OpenFolder),
        ]),
        Menu::new("View").items([
            MenuItem::action("Go to anything", GoToAnything),
            MenuItem::action("Show or hide the panel", TogglePanel),
            MenuItem::separator(),
            MenuItem::action("Theme: follow the system", ThemeSystem),
            MenuItem::action("Theme: Limestone (light)", ThemeLimestone),
            MenuItem::action("Theme: Granite (dark)", ThemeGranite),
            MenuItem::separator(),
            MenuItem::action("Density: compact", DensityCompact),
            MenuItem::action("Density: regular", DensityRegular),
            MenuItem::action("Density: comfortable", DensityComfortable),
            MenuItem::separator(),
            MenuItem::action("Reduce motion", ToggleMotion),
        ]),
    ]);
}

/// The deep links `--open` takes besides a file (I3 to I5).
const LINKS: [&str; 13] =
    ["flow:", "packet:", "ir:", "ir-edit:", "bump:", "rename:", "code:", "unlock:", "diff:", "codeflow:", "discard:", "hand:", "story:"];

#[derive(Clone, Copy, PartialEq, Eq)]
enum NavTab {
    Project,
    Flows,
    Issues,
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
    /// No sherpa project in the folder: what to do first (brief section 4).
    Welcome,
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
    /// The bottom panel stays closed until something is put there (brief 1.15).
    bottom_open: bool,
    /// The window title shown, kept as "sherpa IDE — <project name>" (brief 0.4).
    title: String,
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
            bottom_open: false,
            title: String::new(),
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
        if shell.launch.open.as_deref() == Some("settings") {
            // `--open settings`: the Settings page, for the report's captures (I10).
            shell.center = Center::Settings;
        } else if let Some(link) = shell.launch.open.clone().filter(|o| o == "inbox" || LINKS.iter().any(|p| o.starts_with(p))) {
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
        let c = self.colors();
        component::theme::Theme::update(cx, |theme| {
            theme.font_size = px(size::UI_TEXT);
            theme.mono_font_size = px(size::CODE_TEXT);
            theme.font_family = crate::chrome::UI_FONT.into();
            theme.mono_font_family = crate::chrome::MONO_FONT.into();
            // The editor and the inputs sit on our grounds, not the library's (brief section 2: the editor island is
            // `canvas`).
            theme.colors.background = c.get(Token::Canvas);
            theme.colors.popover = c.get(Token::Raised);
            let mut highlight = (*theme.highlight_theme).clone();
            highlight.style.editor_background = Some(c.get(Token::Canvas));
            theme.highlight_theme = std::sync::Arc::new(highlight);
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
        // A folder with no `.sherpa/` opens on Welcome (brief section 4); presentation only.
        if matches!(self.snapshot.connection, Connection::Connected(_))
            && self.snapshot.loaded
            && !self.snapshot.project.has_sherpa
            && self.center == Center::File
        {
            self.center = Center::Welcome;
        }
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
                    self.nav = NavTab::Project;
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
            NavTab::Issues => Vec::new(),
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

    /// Shows the generated code in the navigator (the IR view's "Edit the code" door).
    pub(crate) fn reveal_generated(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.nav = NavTab::Project;
        self.tree.set_open("section:generated", true);
        self.rebuild_rows();
        if let Some(i) = self.rows.iter().position(|r| r.key == "section:generated") {
            self.select(i, cx);
        }
        self.navigator_focus.focus(window, cx);
    }

    fn set_theme(&mut self, theme: ThemeMode, window: &mut Window, cx: &mut Context<Self>) {
        let settings = Settings { theme, ..self.settings.clone() };
        self.set_settings(settings, window, cx);
    }

    fn set_density(&mut self, density: Density, window: &mut Window, cx: &mut Context<Self>) {
        let settings = Settings { density, ..self.settings.clone() };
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
        if !self.bottom_open {
            self.bottom_open = true;
            cx.notify();
            return;
        }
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
        .border_color(transparent_black())
        .focus_visible(|s| s.bg(c.get(Token::AccentSoft)))
        .px(px(10.))
        .py(px(4.))
        .rounded(px(5.))
        .cursor_pointer()
        .text_color(if active { c.get(Token::Ink) } else { c.get(Token::Ink3) })
        // The active tab is marked by a 2 px accent underline (brief section 2).
        .border_b(px(size::TAB_UNDERLINE))
        .rounded(px(0.))
        .when(active, |d| d.font_weight(FontWeight::SEMIBOLD).border_color(c.get(Token::Accent)))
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
    /// The title bar (brief section 2): traffic lights, the mark and the lowercase name, the project and flow switchers,
    /// Go to anything, the needs-you count and the one primary action. Nothing else: no theme or density buttons.
    fn render_title_bar(&self, c: Colors, cx: &mut Context<Self>) -> impl IntoElement {
        let project = &self.snapshot.project;
        let needs = project.needs_you();
        let primary = self.primary_action();
        let current = self.current_flow();
        div()
            .id("title-bar")
            .h(px(size::TITLE_BAR))
            .flex_shrink_0()
            .flex()
            .items_center()
            .gap(px(10.))
            // Room for the traffic lights, which the window draws over this bar.
            .pl(px(80.))
            .pr(px(10.))
            .bg(c.get(Token::Frame))
            .window_control_area(WindowControlArea::Drag)
            .child(crate::chrome::mark(self.appearance(), size::MARK))
            .child(div().font_weight(FontWeight::BOLD).text_color(c.get(Token::Ink)).child("sherpa"))
            .child(
                div()
                    .id("project-switch")
                    .pressable(c)
                    .aria_label(format!("Project {}: open another project (⌘O)", project.name()))
                    .flex()
                    .items_center()
                    .gap(px(4.))
                    .px(px(8.))
                    .h(px(size::FIELD_HEIGHT))
                    .rounded(px(6.))
                    .cursor_pointer()
                    .hover(|d| d.bg(c.get(Token::Hover)))
                    .text_color(c.get(Token::Ink2))
                    .child(project.name())
                    .child(icon("chevron-down", 12., c.get(Token::Ink3)))
                    .on_click(cx.listener(|this, _, _, cx| this.open_folder(cx))),
            )
            .child(
                div()
                    .id("flow-switch")
                    .pressable(c)
                    .aria_label("Flows: show the project's flows")
                    .flex()
                    .items_center()
                    .gap(px(4.))
                    .px(px(8.))
                    .h(px(size::FIELD_HEIGHT))
                    .rounded(px(6.))
                    .cursor_pointer()
                    .hover(|d| d.bg(c.get(Token::Hover)))
                    .text_color(c.get(Token::Ink2))
                    .child(current.clone().unwrap_or_else(|| "No flow".into()))
                    .child(icon("chevron-down", 12., c.get(Token::Ink3)))
                    .on_click(cx.listener(|this, _, w, cx| this.show_tab(NavTab::Flows, w, cx))),
            )
            .child(div().flex_1())
            .child(
                div()
                    .id("goto-field")
                    .pressable(c)
                    .aria_label("Go to anything (⌘K)")
                    .w(px(size::SEARCH_WIDTH))
                    .h(px(size::FIELD_HEIGHT))
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .px(px(10.))
                    .rounded(px(7.))
                    .bg(c.get(Token::Island))
                    .border_1()
                    .border_color(c.get(Token::Line))
                    .cursor_text()
                    .text_color(c.get(Token::Ink3))
                    .child(icon("search", 14., c.get(Token::Ink3)))
                    .child(div().flex_1().child("Go to anything…"))
                    .child(div().text_size(px(size::SMALL_TEXT)).child("⌘K"))
                    .on_click(cx.listener(|this, _, w, cx| this.go_to_anything(&GoToAnything, w, cx))),
            )
            .child(div().flex_1())
            .when(needs > 0, |d| {
                d.child(
                    div()
                        .id("needs-you")
                        .cursor_pointer()
                        .pressable(c)
                        .on_click(cx.listener(|this, _, _, cx| this.open_inbox(cx)))
                        .h(px(24.))
                        .flex()
                        .items_center()
                        .gap(px(5.))
                        .px(px(9.))
                        .rounded(px(12.))
                        .bg(c.get(Token::HumanTint))
                        .border_1()
                        .border_color(c.get(Token::Human).opacity(0.4))
                        .text_color(c.get(Token::Human))
                        .font_weight(FontWeight::BOLD)
                        .aria_label(format!("{needs} need you: open the inbox"))
                        .child("●")
                        .child(format!("{needs} need you")),
                )
            })
            .when_some(primary, |d, (label, act)| {
                d.child(
                    div()
                        .id("primary-action")
                        .pressable(c)
                        .aria_label(label.clone())
                        .h(px(size::FIELD_HEIGHT))
                        .flex()
                        .items_center()
                        .px(px(12.))
                        .rounded(px(7.))
                        .bg(c.get(Token::Accent))
                        .hover(|d| d.bg(c.get(Token::AccentHover)))
                        .text_color(c.get(Token::OnAccent))
                        .font_weight(FontWeight::SEMIBOLD)
                        .cursor_pointer()
                        .child(label)
                        .on_click(cx.listener(move |this, _, w, cx| this.run_primary(act.clone(), w, cx))),
                )
            })
    }

    /// The flow shown in the bars: the one open in the centre, else the last one not over.
    fn current_flow(&self) -> Option<String> {
        match &self.center {
            Center::Flow(id) => Some(id.clone()),
            _ => self.snapshot.project.flows.keys().last().cloned(),
        }
    }

    /// The one primary action (brief 1.11), with a real verb; none when the view already shows the same act.
    fn primary_action(&self) -> Option<(String, Primary)> {
        let project = &self.snapshot.project;
        if !matches!(self.snapshot.connection, Connection::Connected(_)) || !project.has_sherpa {
            return None;
        }
        if let Some((id, f)) = project.flows.iter().find(|(_, f)| f.waiting.is_some()) {
            if self.center == Center::Flow(id.clone()) {
                return None;
            }
            let what = f.waiting.as_ref().map(|w| w.what.clone()).unwrap_or_default();
            let verb = match what.as_str() {
                "answer" => "Answer",
                "approve" => "Review and approve",
                "intent" => "Say the intent of",
                "resolve" | "decide" => "Decide on",
                _ => "Open",
            };
            return Some((format!("{verb} {id}"), Primary::Flow(id.clone())));
        }
        if project.state.inbox.iter().any(|e| e.status == "open") {
            return (self.center != Center::Inbox).then(|| ("Open the inbox".to_string(), Primary::Inbox));
        }
        if self.center == Center::Start {
            return None;
        }
        Some(("Start a flow".into(), Primary::Start))
    }

    fn run_primary(&mut self, act: Primary, window: &mut Window, cx: &mut Context<Self>) {
        match act {
            Primary::Flow(id) => self.open_flow(id, cx),
            Primary::Inbox => self.open_inbox(cx),
            Primary::Start => self.open_start(StartMode::Interview, None, window, cx),
        }
    }

    /// The pipeline bar (brief section 2): the flow, its stages from `flow.status`, the gates as stations, the cost.
    /// With no flow, the project summary: each gate's state over the project.
    fn render_pipeline_bar(&self, window: &Window, c: Colors, cx: &mut Context<Self>) -> impl IntoElement {
        let project = &self.snapshot.project;
        let width = f32::from(window.viewport_size().width);
        let collapsed = width < size::PIPELINE_COLLAPSE;
        let wide = width >= 1380.0;
        let current = self.current_flow();
        let status = current.as_ref().and_then(|id| project.flows.get(id));
        let segments = activity::segments(project);
        let mut bar = div()
            .id("pipeline-bar")
            .h(px(size::PIPELINE_BAR))
            .flex_shrink_0()
            .flex()
            .items_center()
            .gap(px(10.))
            .px(px(12.))
            .bg(c.get(Token::Frame))
            .overflow_hidden();
        match (&current, status) {
            (Some(id), Some(status)) => {
                let title = flow_title(status);
                let mode = if status.is_b() { "Code" } else { "Spec" };
                let id_open = id.clone();
                bar = bar.child(
                    div()
                        .id("pipeline-flow")
                        .pressable(c)
                        .aria_label(format!("{title} · {id}: open the flow"))
                        .flex()
                        .flex_shrink_0()
                        .items_center()
                        .gap(px(6.))
                        .px(px(8.))
                        .h(px(size::FIELD_HEIGHT))
                        .rounded(px(7.))
                        .bg(c.get(Token::Island))
                        .border_1()
                        .border_color(c.get(Token::Line))
                        .cursor_pointer()
                        .child(div().font_weight(FontWeight::SEMIBOLD).child(title))
                        .child(
                            div()
                                .font_family(crate::chrome::MONO_FONT)
                                .text_size(px(size::MONO_SMALL))
                                .text_color(c.get(Token::Ink3))
                                .child(id.clone()),
                        )
                        .child(
                            div()
                                .px(px(5.))
                                .rounded(px(4.))
                                .border_1()
                                .border_color(c.get(Token::Line))
                                .text_size(px(size::SMALL_TEXT))
                                .text_color(c.get(Token::Ink2))
                                .child(mode),
                        )
                        .on_click(cx.listener(move |this, _, _, cx| this.open_flow(id_open.clone(), cx))),
                );
                if collapsed {
                    let cur = ide_core::flow::spine(status).into_iter().find(|p| p.state == ide_core::flow::PhaseState::Current);
                    bar = bar.child(crate::chrome::chip(
                        ChipState::Run,
                        cur.map(|p| p.label).unwrap_or("Done").to_string(),
                        size::STATION,
                        c,
                    ));
                } else {
                    // The stages: dots joined by short segments; done filled, current accent with a ring, later hollow.
                    let mut stages = div().flex().items_center().gap(px(4.)).flex_shrink_0();
                    for (i, p) in ide_core::flow::spine(status).into_iter().enumerate() {
                        let state = p.state;
                        if i > 0 {
                            stages = stages.child(div().w(px(10.)).h(px(1.)).bg(c.get(Token::LineStrong)));
                        }
                        let dot = div().w(px(10.)).h(px(10.)).rounded_full().flex_shrink_0().map(|d| match state {
                            ide_core::flow::PhaseState::Past => d.bg(c.get(Token::Ok)),
                            ide_core::flow::PhaseState::Current => {
                                d.bg(c.get(Token::Accent)).border_2().border_color(c.get(Token::AccentSoft))
                            }
                            ide_core::flow::PhaseState::Future => d.border_1().border_color(c.get(Token::LineStrong)),
                        });
                        let current = state == ide_core::flow::PhaseState::Current;
                        // Only the current stage is named; every dot says its stage in a tooltip and to VoiceOver (I10: the bar
                        // holds the stages and the gates at 1440 px).
                        let tip = format!(
                            "{} · {}",
                            p.label,
                            match state {
                                ide_core::flow::PhaseState::Past => "done",
                                ide_core::flow::PhaseState::Current => "now",
                                ide_core::flow::PhaseState::Future => "later",
                            }
                        );
                        let named = tip.clone();
                        stages = stages.child(
                            div()
                                .id(("stage", i))
                                .aria_label(named)
                                .tooltip(move |w, cx| gpui_kit::component::tooltip::Tooltip::new(tip.clone()).build(w, cx))
                                .flex()
                                .items_center()
                                .gap(px(4.))
                                .child(dot)
                                .when(current, |d| {
                                    d.child(
                                        div()
                                            .text_size(px(12.))
                                            .whitespace_nowrap()
                                            .when(current, |d| d.font_weight(FontWeight::BOLD).text_color(c.get(Token::Ink)))
                                            .when(!current, |d| d.text_color(c.get(Token::Ink3)))
                                            .child(p.label),
                                    )
                                }),
                        );
                    }
                    bar = bar.child(stages);
                    bar = bar.child(div().w(px(1.)).h(px(20.)).bg(c.get(Token::Line)));
                    // During a flow the gates are named only; their state is the glyph, and the word is in the tooltip.
                    bar = bar.child(self.stations(&segments, false, c));
                }
                bar = bar.child(div().flex_1());
                if let Some(n) = self.work.numbers.get(id) {
                    bar = bar.child(crate::chrome::facts([("cost".to_string(), crate::chrome::dollars(n.dollars))], c));
                }
            }
            _ => {
                bar =
                    bar.child(div().flex_shrink_0().font_weight(FontWeight::SEMIBOLD).text_color(c.get(Token::Ink2)).child(project.name()));
                bar = bar.child(div().flex_shrink_0().text_size(px(12.)).text_color(c.get(Token::Ink3)).child(format!(
                    "{} brief(s) · {} IR · no open flow",
                    project.state.briefs.len(),
                    project.state.irs.len()
                )));
                bar = bar.child(div().w(px(1.)).h(px(20.)).bg(c.get(Token::Line)));
                if collapsed {
                    let worst =
                        segments.iter().map(|s| ChipState::of_segment(s.state)).find(|s| *s != ChipState::Pass).unwrap_or(ChipState::Pass);
                    bar = bar.child(crate::chrome::chip(worst, worst.word(), size::STATION, c));
                } else {
                    bar = bar.child(self.stations(&segments, wide, c));
                }
            }
        }
        bar
    }

    fn stations(&self, segments: &[activity::Segment], wide: bool, c: Colors) -> Div {
        let current = segments.iter().position(|s| s.state != SegmentState::Passed);
        div().flex().items_center().gap(px(6.)).children(segments.iter().enumerate().map(|(i, s)| {
            crate::chrome::station(("station", i), ChipState::of_segment(s.state), &s.name, s.gate, Some(i) == current, wide, c)
        }))
    }

    /// The rail (brief section 2): what the navigator shows, the inbox and hand code; Settings at the bottom.
    fn render_rail(&self, c: Colors, cx: &mut Context<Self>) -> impl IntoElement {
        let item = |id: &'static str, glyph: &'static str, label: &'static str, active: bool| {
            div()
                .id(id)
                .pressable(c)
                .aria_label(label)
                .tooltip(move |w, cx| gpui_kit::component::tooltip::Tooltip::new(label).build(w, cx))
                .w(px(size::RAIL_BUTTON))
                .h(px(size::RAIL_BUTTON))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(7.))
                .cursor_pointer()
                .when(active, |d| d.bg(c.get(Token::SelActive)))
                .when(!active, |d| d.hover(|d| d.bg(c.get(Token::Hover))))
                .child(icon(glyph, 18., if active { c.get(Token::Accent) } else { c.get(Token::Ink2) }))
        };
        let center = &self.center;
        let issues = self.issue_count();
        div()
            .w(px(size::RAIL))
            .h_full()
            .flex_shrink_0()
            .flex()
            .flex_col()
            .items_center()
            .gap(px(4.))
            .py(px(4.))
            .child(
                item("rail-project", "folder", "Project", self.nav == NavTab::Project)
                    .on_click(cx.listener(|this, _, w, cx| this.show_tab(NavTab::Project, w, cx))),
            )
            .child(
                item("rail-flows", "refresh-cw", "Flows", self.nav == NavTab::Flows)
                    .on_click(cx.listener(|this, _, w, cx| this.show_tab(NavTab::Flows, w, cx))),
            )
            .child(
                div()
                    .relative()
                    .child(
                        item("rail-issues", "triangle-alert", "Issues", self.nav == NavTab::Issues)
                            .on_click(cx.listener(|this, _, w, cx| this.show_tab(NavTab::Issues, w, cx))),
                    )
                    .when(issues > 0, |d| d.child(div().absolute().top(px(-2.)).right(px(-4.)).child(crate::chrome::bubble(issues, c)))),
            )
            .child(
                item("rail-inbox", "inbox", "Inbox", *center == Center::Inbox).on_click(cx.listener(|this, _, _, cx| this.open_inbox(cx))),
            )
            .child(
                item("rail-hand", "user", "Hand code", *center == Center::Hand).on_click(cx.listener(|this, _, _, cx| this.open_hand(cx))),
            )
            .child(
                item("rail-story", "map", "Storyboard", *center == Center::Story)
                    .on_click(cx.listener(|this, _, _, cx| this.open_story(cx))),
            )
            .child(div().flex_1())
            .child(
                item("rail-settings", "settings", "Settings", *center == Center::Settings)
                    .on_click(cx.listener(|this, _, w, cx| this.open_settings(&OpenSettings, w, cx))),
            )
    }

    fn issue_count(&self) -> usize {
        let findings: usize = self.snapshot.project.state.findings.iter().map(|f| f.findings.len()).sum();
        findings + self.snapshot.problems.len()
    }

    fn render_navigator(&mut self, c: Colors, cx: &mut Context<Self>) -> impl IntoElement {
        let (row_height, padding) = self.settings.density.metrics();
        let focused = self.navigator_focused;
        let title = match self.nav {
            NavTab::Project => "Project",
            NavTab::Flows => "Flows",
            NavTab::Issues => "Issues",
        };
        let body: AnyElement = if self.nav == NavTab::Issues {
            self.render_issues(c)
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
                            let ir_kind = (row.kind == RowKind::Ir)
                                .then(|| row.key.strip_prefix("ir:"))
                                .flatten()
                                .and_then(|id| this.snapshot.project.state.irs.iter().find(|x| x.id == id))
                                .map(|x| x.kind.clone());
                            this.tree_row(i, row, is_selected, focused, ir_kind, row_height, padding, c, cx)
                        })
                        .collect::<Vec<_>>()
                }),
            )
            .track_scroll(&self.scroll)
            .flex_1()
            .into_any_element()
        };
        // The outline of the open IR, under the tree (brief: Structure is the outline of the open file).
        let structure = (self.nav == NavTab::Project && matches!(self.center, Center::Ir(_))).then(|| {
            div()
                .h(px(260.))
                .flex_shrink_0()
                .flex()
                .flex_col()
                .border_t_1()
                .border_color(c.get(Token::Line))
                .child(div().px(px(12.)).pt(px(8.)).pb(px(4.)).child(crate::chrome::section("STRUCTURE", c)))
                .child(div().flex_1().min_h_0().child(self.render_structure(c, cx)))
        });
        crate::chrome::island(c, Token::Island)
            .key_context("Navigator")
            .track_focus(&self.navigator_focus)
            .w(px(size::NAVIGATOR))
            .h_full()
            .flex_shrink_0()
            .flex()
            .flex_col()
            // Focus is always visible (5.1.12): the island's border in the accent colour while it holds the keyboard.
            .when(focused, |d| d.border_color(c.get(Token::Accent)))
            .child(div().px(px(12.)).pt(px(10.)).pb(px(6.)).child(crate::chrome::section(title.to_uppercase(), c)))
            .child(div().flex_1().min_h_0().flex().flex_col().child(body))
            .children(structure)
    }

    #[allow(clippy::too_many_arguments)]
    fn tree_row(
        &self,
        i: usize,
        row: Row,
        is_selected: bool,
        focused: bool,
        ir_kind: Option<String>,
        row_height: f32,
        padding: f32,
        c: Colors,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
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
        // The first state mark becomes the row's state chip; the count of findings a bubble; the rest stay as words.
        let mut chip = None;
        let mut count = None;
        let mut rest = Vec::new();
        for m in &row.marks {
            if chip.is_none()
                && let Some(state) = ChipState::of_glyph(m.glyph)
            {
                chip = Some((state, m.word.clone()));
                continue;
            }
            if count.is_none()
                && m.glyph == ide_core::tree::Glyph::Warning
                && let Some(n) = m.word.split_whitespace().next().and_then(|n| n.parse::<usize>().ok())
            {
                count = Some((n, m.word.clone()));
                continue;
            }
            rest.push(m.clone());
        }
        let (version, lock) = match (&row.kind, &row.detail) {
            (RowKind::Ir, Some(d)) => {
                let mut parts = d.split(" · ");
                let v = parts.next().unwrap_or_default().to_string();
                (Some(v), parts.next() == Some("frozen"))
            }
            _ => (None, false),
        };
        div()
            .id(("row", i))
            .w_full()
            .overflow_hidden()
            .h(px(row_height))
            .pl(px(padding - 4.0 + 14.0 * row.depth as f32))
            .pr(px(padding - 4.0))
            .mx(px(4.))
            .rounded(px(6.))
            .flex()
            .items_center()
            .gap(px(6.))
            .cursor_pointer()
            // The navigator keeps the keyboard and moves with the arrows: a row is no Tab stop, but VoiceOver hears it,
            // and the selected one as focused (I9).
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
            .child(div().w(px(10.)).flex_shrink_0().text_color(c.get(Token::Ink3)).child(disclosure))
            .when_some(row.target.as_ref().filter(|_| row.kind == RowKind::Target), |d, t| {
                d.child(div().w(px(8.)).h(px(8.)).flex_shrink_0().rounded_full().bg(c.get(tree::tone_of_target(t))))
            })
            .when_some(ir_kind, |d, k| d.child(crate::chrome::kind_glyph(&k, c)))
            .child(
                div()
                    .text_color(label_color)
                    .when(row.kind == RowKind::Section, |d| d.font_weight(FontWeight::SEMIBOLD))
                    .when(row.kind == RowKind::Ir, |d| d.font_family(crate::chrome::MONO_FONT))
                    .min_w_0()
                    .overflow_hidden()
                    .text_ellipsis()
                    .whitespace_nowrap()
                    .child(row.label.clone()),
            )
            .when_some(version, |d, v| {
                d.child(
                    div()
                        .flex_shrink_0()
                        .font_family(crate::chrome::MONO_FONT)
                        .text_size(px(size::MONO_SMALL))
                        .text_color(c.get(Token::Ink3))
                        .child(v),
                )
            })
            .when(row.kind != RowKind::Ir, |d| {
                d.when_some(row.detail.clone(), |d, detail| {
                    d.child(
                        div()
                            .flex_shrink_0()
                            .text_size(px(size::SMALL_TEXT))
                            .text_color(c.get(Token::Ink3))
                            .whitespace_nowrap()
                            .child(detail),
                    )
                })
            })
            .child(div().flex_1().min_w_0())
            .when(lock, |d| d.child(div().flex_shrink_0().text_size(px(size::SMALL_TEXT)).text_color(c.get(Token::Ink3)).child("▣")))
            .when_some(count, |d, (n, _)| d.child(crate::chrome::bubble(n, c)))
            .when_some(chip, |d, (state, word)| {
                // In the tree the chip is compact: the glyph and a short word; the gate's code is in the tooltip.
                let short =
                    if row.kind == RowKind::Ir { String::new() } else { word.split_whitespace().next().unwrap_or_default().to_string() };
                let tip = word.clone();
                d.child(
                    div()
                        .id(("row-chip", i))
                        .tooltip(move |w, cx| gpui_kit::component::tooltip::Tooltip::new(tip.clone()).build(w, cx))
                        .child(crate::chrome::chip(state, short, size::TREE_CHIP, c)),
                )
            })
            // Escape-hatch levels and other words stay in tooltips for IR rows (brief 1.8); other rows keep one.
            .when(row.kind != RowKind::Ir, |d| d.children(rest.into_iter().take(1).map(|m| glyph(&m, c).flex_shrink_0())))
    }

    /// Issues: the findings and problems of the project, one line each.
    fn render_issues(&self, c: Colors) -> AnyElement {
        let mut list = div().id("issues").size_full().overflow_y_scroll().flex().flex_col().px(px(8.)).gap(px(2.));
        for p in &self.snapshot.problems {
            list = list.child(
                div().flex().gap(px(6.)).py(px(4.)).child(div().text_color(c.get(Token::Bad)).child("✕")).child(div().child(p.clone())),
            );
        }
        for f in &self.snapshot.project.state.findings {
            for x in &f.findings {
                let tone = if x.severity == "blocking" || x.severity == "error" { Token::Bad } else { Token::Human };
                list = list.child(
                    div()
                        .flex()
                        .flex_col()
                        .py(px(4.))
                        .border_l_2()
                        .border_color(c.get(tone))
                        .pl(px(8.))
                        .child(div().text_color(c.get(Token::Ink)).child(x.message.clone()))
                        .child(
                            div()
                                .text_size(px(size::SMALL_TEXT))
                                .text_color(c.get(Token::Ink3))
                                .child(format!("{} · {} · {}", x.severity, f.gate, f.artifact)),
                        ),
                );
            }
        }
        if self.issue_count() == 0 {
            list = list.child(div().p(px(8.)).text_color(c.get(Token::Ink3)).child("No issues."));
        }
        list.into_any_element()
    }
}

/// One choice of a Settings group: its id, label, whether it is in effect, and what choosing it does.
type Choice = (&'static str, String, bool, Box<dyn Fn(&mut Shell, &mut Window, &mut Context<Shell>)>);

/// What the title bar's primary action does.
#[derive(Clone)]
enum Primary {
    Flow(String),
    Inbox,
    Start,
}

/// A short title for a flow, from its record; the ID is shown beside it, never alone (brief 1.9).
fn flow_title(status: &ide_core::model::FlowStatus) -> String {
    let text = |k: &str| status.change.get(k).and_then(serde_json::Value::as_str).map(str::to_string);
    let mut title = text("title").or_else(|| text("intent")).unwrap_or_else(|| {
        match (status.is_b(), status.change.get("target").and_then(serde_json::Value::as_str)) {
            (true, Some(t)) => format!("Code change · {t}"),
            (true, None) => "Code change".into(),
            (false, _) => match status.entry.as_deref() {
                Some("interview") => "New app".into(),
                Some("feature") => "New feature".into(),
                _ => "Spec change".into(),
            },
        }
    });
    if title.chars().count() > 42 {
        title = title.chars().take(41).collect::<String>() + "…";
    }
    title
}

/// Copy as CLI (brief 1.13): the CLI command of an act, to the clipboard.
pub(crate) fn copy_cli(id: impl Into<ElementId>, command: String, c: Colors) -> Stateful<Div> {
    div()
        .id(id)
        .pressable(c)
        .aria_label(format!("Copy as CLI: {command}"))
        .tooltip({
            let command = command.clone();
            move |w, cx| gpui_kit::component::tooltip::Tooltip::new(format!("Copy as CLI · {command}")).build(w, cx)
        })
        .flex()
        .items_center()
        .gap(px(4.))
        .px(px(8.))
        .h(px(24.))
        .rounded(px(6.))
        .border_1()
        .border_color(c.get(Token::Line))
        .cursor_pointer()
        .text_size(px(12.))
        .text_color(c.get(Token::Ink2))
        .hover(|d| d.bg(c.get(Token::Hover)))
        .child(icon("copy", 12., c.get(Token::Ink3)))
        .child("Copy as CLI")
        .on_click(move |_, _, cx| cx.write_to_clipboard(ClipboardItem::new_string(command.clone())))
}

/// A Lucide icon of the bundled set, in a colour.
pub(crate) fn icon(name: &str, side: f32, color: Hsla) -> Svg {
    svg().path(format!("icons/{name}.svg")).w(px(side)).h(px(side)).flex_shrink_0().text_color(color)
}

impl Shell {
    /// The inspector (brief section 2): File, Connections, Provenance. With nothing selected, the open file's facts.
    /// Theme, density and motion: here and in the View menu, never in a bar (brief 1.15).
    fn render_appearance(&self, c: Colors, cx: &mut Context<Self>) -> impl IntoElement {
        let group = |title: &'static str, options: Vec<Choice>, cx: &mut Context<Self>| {
            div().flex().flex_col().gap(px(4.)).child(crate::chrome::section(title, c)).child(div().flex().gap(px(6.)).children(
                options.into_iter().map(|(id, label, on, act)| {
                    let act = std::rc::Rc::new(act);
                    div()
                        .id(id)
                        .pressable(c)
                        .role(Role::RadioButton)
                        .aria_label(format!("{title}: {label}"))
                        .when(on, |d| d.aria_selected(true))
                        .h(px(size::FIELD_HEIGHT))
                        .px(px(10.))
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .rounded(px(7.))
                        .border_1()
                        .border_color(if on { c.get(Token::Accent) } else { c.get(Token::Line) })
                        .bg(if on { c.get(Token::AccentSoft) } else { c.get(Token::Raised) })
                        .cursor_pointer()
                        .child(div().text_color(if on { c.get(Token::Accent) } else { c.get(Token::Ink3) }).child(if on {
                            "◉"
                        } else {
                            "○"
                        }))
                        .child(label)
                        .on_click(cx.listener(move |this, _, w, cx| act(this, w, cx)))
                }),
            ))
        };
        let t = self.settings.theme;
        let d = self.settings.density;
        let m = self.settings.reduce_motion;
        let theme = group(
            "Theme",
            vec![
                (
                    "s-theme-system",
                    ThemeMode::System.word().to_string(),
                    t == ThemeMode::System,
                    Box::new(|this, w, cx| this.set_theme(ThemeMode::System, w, cx)),
                ),
                (
                    "s-theme-light",
                    ThemeMode::Light.word().to_string(),
                    t == ThemeMode::Light,
                    Box::new(|this, w, cx| this.set_theme(ThemeMode::Light, w, cx)),
                ),
                (
                    "s-theme-dark",
                    ThemeMode::Dark.word().to_string(),
                    t == ThemeMode::Dark,
                    Box::new(|this, w, cx| this.set_theme(ThemeMode::Dark, w, cx)),
                ),
            ],
            cx,
        );
        let density = group(
            "Density",
            vec![
                (
                    "s-density-compact",
                    Density::Compact.word().to_string(),
                    d == Density::Compact,
                    Box::new(|this, w, cx| this.set_density(Density::Compact, w, cx)),
                ),
                (
                    "s-density-regular",
                    Density::Regular.word().to_string(),
                    d == Density::Regular,
                    Box::new(|this, w, cx| this.set_density(Density::Regular, w, cx)),
                ),
                (
                    "s-density-comfortable",
                    Density::Comfortable.word().to_string(),
                    d == Density::Comfortable,
                    Box::new(|this, w, cx| this.set_density(Density::Comfortable, w, cx)),
                ),
            ],
            cx,
        );
        let motion = group(
            "Motion",
            vec![
                (
                    "s-motion-system",
                    "Like the system".to_string(),
                    !m,
                    Box::new(|this, w, cx| {
                        let s = Settings { reduce_motion: false, ..this.settings.clone() };
                        this.set_settings(s, w, cx);
                    }),
                ),
                (
                    "s-motion-reduced",
                    "Reduced".to_string(),
                    m,
                    Box::new(|this, w, cx| {
                        let s = Settings { reduce_motion: true, ..this.settings.clone() };
                        this.set_settings(s, w, cx);
                    }),
                ),
            ],
            cx,
        );
        div().flex().flex_col().gap(px(12.)).child(theme).child(density).child(motion)
    }

    /// Welcome: no sherpa project in this folder (brief section 4). New project, Open folder, the CLI that starts one.
    fn render_welcome(&self, c: Colors, cx: &mut Context<Self>) -> AnyElement {
        let root = self.snapshot.project.root.display().to_string();
        // The engine has no `sherpa init`: a new project is the first flow A, from an interview (README).
        let init = "sherpa flow create <brief> --request \"<what the app does>\"".to_string();
        div()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .child(
                div()
                    .w(px(460.))
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(14.))
                    .child(crate::chrome::logo(self.appearance(), 168.))
                    .child(div().text_color(c.get(Token::Ink2)).child(format!("This folder has no sherpa project yet: {root}")))
                    .child(
                        div()
                            .flex()
                            .gap(px(8.))
                            .child(
                                button("w-new", "New sherpa project…", true, c)
                                    .on_click(cx.listener(|this, _, w, cx| this.open_start(StartMode::Interview, None, w, cx))),
                            )
                            .child(button("w-open", "Open folder…", false, c).on_click(cx.listener(|this, _, _, cx| this.open_folder(cx)))),
                    )
                    .child(
                        div()
                            .w_full()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .p(px(8.))
                            .rounded(px(8.))
                            .bg(c.get(Token::Island))
                            .child(div().flex_1().font_family(crate::chrome::MONO_FONT).text_size(px(size::CODE_TEXT)).child(init.clone()))
                            .child(copy_cli("w-copy", init, c)),
                    ),
            )
            .into_any_element()
    }

    fn render_inspector(&self, c: Colors) -> impl IntoElement {
        let row = self.selected.as_ref().and_then(|k| self.rows.iter().find(|r| &r.key == k));
        let mut file = div().flex().flex_col().gap(px(2.));
        let mut provenance = div().flex().flex_col().gap(px(2.));
        let title;
        // What is open in the centre wins over the tree's selection when the selection opens nothing (brief: never
        // "Nothing selected").
        let open_ir = match &self.center {
            Center::Ir(id) => self.snapshot.project.state.irs.iter().find(|i| &i.id == id),
            _ => None,
        };
        if let Some(ir) = open_ir {
            title = Some((ir.id.clone(), format!("{} · IR", ir.kind)));
            file = file
                .child(crate::chrome::fact_line("Kind", ir.kind.clone(), c))
                .child(crate::chrome::fact_line("Version", format!("{} {}", ir.version, if ir.is_draft() { "draft" } else { "frozen" }), c))
                .child(crate::chrome::fact_line("File", ir.path.clone(), c));
            if let Some(doc) = &self.ir.doc {
                provenance = provenance.child(crate::chrome::fact_line("Status", doc.read.status.clone(), c));
            }
        } else if let Some(row) = row {
            title = Some((row.label.clone(), row.detail.clone().unwrap_or_default()));
            if let Some(p) = &row.path {
                file = file.child(crate::chrome::fact_line("Path", p.clone(), c));
                for (label, value) in self.code_provenance(p) {
                    provenance = provenance.child(crate::chrome::fact_line(label, value, c));
                }
                if let Some(d) = self.snapshot.project.drift_of(p) {
                    provenance = provenance.child(crate::chrome::fact_line(
                        "Drift",
                        format!("{}{}", d.state, if d.restorable { " · restorable" } else { "" }),
                        c,
                    ));
                    if let Some(u) = &d.unit {
                        provenance = provenance.child(crate::chrome::fact_line("Unit", u.clone(), c));
                    }
                }
            }
            if !row.marks.is_empty() {
                file = file.child(div().pt(px(4.)).flex().flex_wrap().gap(px(4.)).children(row.marks.iter().map(|m| glyph(m, c))));
            }
        } else {
            let project = &self.snapshot.project;
            title = Some((project.name(), "project".into()));
            file = file
                .child(crate::chrome::fact_line("Folder", project.root.display().to_string(), c))
                .child(crate::chrome::fact_line("Briefs", project.state.briefs.len().to_string(), c))
                .child(crate::chrome::fact_line("IR files", project.state.irs.len().to_string(), c))
                .child(crate::chrome::fact_line("Flows", project.flows.len().to_string(), c))
                .child(crate::chrome::fact_line("Targets", project.state.targets.keys().cloned().collect::<Vec<_>>().join(" · "), c));
        }
        let block = |name: &'static str, body: Div| {
            div()
                .flex()
                .flex_col()
                .gap(px(6.))
                .px(px(14.))
                .py(px(10.))
                .border_t_1()
                .border_color(c.get(Token::Line))
                .child(crate::chrome::section(name, c))
                .child(body)
        };
        let connections = div().text_color(c.get(Token::Ink3)).text_size(px(12.)).child(
            "What this element links to shows on the storyboard: select a screen or a feature there (follow-up F-21 for generated code).",
        );
        crate::chrome::island(c, Token::Island)
            .id("inspector")
            .w(px(size::INSPECTOR))
            .h_full()
            .flex_shrink_0()
            .flex()
            .flex_col()
            .overflow_y_scroll()
            .when_some(title, |d, (name, kind)| {
                d.child(
                    div()
                        .px(px(14.))
                        .pt(px(12.))
                        .pb(px(10.))
                        .flex()
                        .flex_col()
                        .child(div().font_weight(FontWeight::SEMIBOLD).text_color(c.get(Token::Ink)).child(name))
                        .child(div().text_size(px(12.)).text_color(c.get(Token::Ink3)).child(kind)),
                )
            })
            .child(block("File", file))
            .child(block("Connections", connections))
            .child(block("Provenance", provenance))
    }

    /// The bottom panel: closed until something is put there (brief 1.15). Findings, Problems, Output.
    fn render_bottom(&self, c: Colors, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        if !self.bottom_open {
            return None;
        }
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
                .map(|l| div().font_family(crate::chrome::MONO_FONT).text_color(c.get(Token::Ink2)).child(l.clone()).into_any_element())
                .collect(),
        };
        let count_findings = project.state.findings.iter().map(|f| f.findings.len()).sum::<usize>();
        Some(
            crate::chrome::island(c, Token::Island)
                .h(px(size::BOTTOM_PANEL))
                .flex_shrink_0()
                .flex()
                .flex_col()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(4.))
                        .p(px(4.))
                        .child(
                            tab_button("b-findings", format!("Findings · {count_findings}"), self.bottom == BottomTab::Findings, c)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.bottom = BottomTab::Findings;
                                    cx.notify();
                                })),
                        )
                        .child(
                            tab_button("b-problems", format!("Problems · {problem_count}"), self.bottom == BottomTab::Problems, c)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.bottom = BottomTab::Problems;
                                    cx.notify();
                                })),
                        )
                        .child(tab_button("b-output", "Output".into(), self.bottom == BottomTab::Output, c).on_click(cx.listener(
                            |this, _, _, cx| {
                                this.bottom = BottomTab::Output;
                                cx.notify();
                            },
                        )))
                        .child(div().flex_1())
                        .child(tab_button("b-close", "Close panel".into(), false, c).on_click(cx.listener(|this, _, _, cx| {
                            this.bottom_open = false;
                            cx.notify();
                        }))),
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
                        .text_size(px(12.))
                        .children(lines),
                ),
        )
    }

    /// The status bar (brief section 2): connection, engine and protocol, the compact Ask sherpa input, the calls with
    /// Cancel, signing, problems.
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
                format!("sherpa serve {engine} · protocol {protocol} · {how}")
            }
            _ => String::new(),
        };
        let signing = match connection {
            Connection::Connected(c) => match self.snapshot.project.signing(c.signing, self.settings.signing_key.as_deref()) {
                SigningState::Enabled { .. } => (Token::Ok, "✓ signing on".to_string()),
                SigningState::Disabled { reason } => (Token::Blocked, format!("॥ {reason}")),
            },
            _ => (Token::Blocked, "॥ signing: not connected".into()),
        };
        let problems = self.snapshot.problems.len();
        div()
            .h(px(size::STATUS_BAR))
            .flex_shrink_0()
            .px(px(10.))
            .flex()
            .items_center()
            .gap(px(14.))
            .bg(c.get(Token::Frame))
            .text_size(px(size::STATUS_TEXT))
            .child(div().w(px(240.)).flex_shrink_0().child({
                use gpui_kit::component::Sizable;
                Input::new(&self.work.ask).small()
            }))
            .child(div().flex().gap(px(4.)).flex_shrink_0().text_color(c.get(tone)).child(glyph).child(connection.word()))
            .child(div().flex_shrink_0().text_color(c.get(Token::Ink3)).child(engine))
            .child(
                div()
                    .id("status-signing")
                    .text_color(c.get(signing.0))
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .max_w(px(360.))
                    .tooltip({
                        let text = signing.1.clone();
                        move |w, cx| gpui_kit::component::tooltip::Tooltip::new(text.clone()).build(w, cx)
                    })
                    .child(signing.1),
            )
            .child(div().flex_1())
            .child(
                div()
                    .id("status-problems")
                    .pressable(c)
                    .cursor_pointer()
                    .aria_label(format!("{problems} problem(s): open the panel"))
                    .text_color(if problems > 0 { c.get(Token::Bad) } else { c.get(Token::Ink3) })
                    .child(format!("{} {problems} problem(s)", if problems > 0 { "✕" } else { "✓" }))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.bottom = BottomTab::Problems;
                        this.bottom_open = !this.bottom_open;
                        cx.notify();
                    })),
            )
            .child(match self.busy_words() {
                Some(words) => div()
                    .flex()
                    .gap(px(6.))
                    .items_center()
                    .child(div().text_color(c.get(Token::Accent)).child(format!("◐ {words}")))
                    .child(
                        div()
                            .id("status-cancel")
                            .aria_label("Cancel the running call")
                            .cursor_pointer()
                            .pressable(c)
                            .text_color(c.get(Token::Ink2))
                            .child("Cancel")
                            .on_click(cx.listener(|this, _, _, cx| this.cancel_running(cx))),
                    )
                    .into_any_element(),
                None => div().text_color(c.get(Token::Ink3)).child("All calls idle").into_any_element(),
            })
    }
}

impl Shell {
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
            Center::Welcome => self.render_welcome(c, cx),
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
        div()
            .id("settings")
            .size_full()
            .overflow_y_scroll()
            .p(px(24.))
            .flex()
            .flex_col()
            .gap(px(16.))
            .bg(c.get(Token::Canvas))
            .child(
                div().text_size(px(size::PAGE_HEADING)).font_weight(FontWeight::SEMIBOLD).text_color(c.get(Token::Ink)).child("Settings"),
            )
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
            .child(self.render_appearance(c, cx))
            .child(
                div().flex().gap(px(8.)).items_center().child(
                    button("s-events", format!("Events console: {}", if self.settings.events_console { "on" } else { "off" }), false, c)
                        .on_click(cx.listener(|this, _, w, cx| {
                            let s = Settings { events_console: !this.settings.events_console, ..this.settings.clone() };
                            this.set_settings(s, w, cx);
                        })),
                ),
            )
            .child(
                div()
                    .p(px(10.))
                    .rounded(px(8.))
                    .bg(c.get(Token::Island))
                    .text_color(c.get(Token::Ink2))
                    .child("Approvals: any team member · official branches are protected by your source control."),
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

    fn render_goto(&self, c: Colors, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        let goto = self.goto.as_ref()?;
        let hits = goto.hits.iter().enumerate().map(|(i, h)| {
            let selected = i == goto.selected;
            div()
                .id(("hit", i))
                .aria_label(format!("{} {}", h.kind.word(), h.label))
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
                    "sherpa IDE stopped unexpectedly last time. The report is {}; nothing was sent anywhere.",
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

impl Shell {
    /// The window title: "sherpa IDE — <project name>", never the folder's path (brief 0.4).
    fn sync_title(&mut self, window: &mut Window) {
        let title = format!("sherpa IDE — {}", self.snapshot.project.name());
        if title != self.title {
            window.set_window_title(&title);
            self.title = title;
        }
    }
}

impl Render for Shell {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // A file read finished: put its text in a new read-only editor with the language of the file.
        self.code_prepare(window, cx);
        self.navigator_focused = self.navigator_focus.contains_focused(window, cx);
        self.mark_startup();
        let c = self.colors();
        self.sync_title(window);
        let drawer = match self.render_drawer(window, cx) {
            Some(d) => Some(d),
            None => self.render_ir_drawer(cx).or_else(|| self.render_code_drawer(cx)).or_else(|| self.render_hand_drawer(cx)),
        };
        div()
            .size_full()
            .relative()
            .font_family(crate::chrome::UI_FONT)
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
            .on_action(cx.listener(|this, _: &ShowStructure, w, cx| this.show_tab(NavTab::Project, w, cx)))
            .on_action(cx.listener(Self::cycle_theme))
            .on_action(cx.listener(Self::cycle_density))
            .on_action(cx.listener(Self::open_settings))
            .on_action(cx.listener(Self::restart_engine))
            .on_action(cx.listener(Self::next_bottom_tab))
            .on_action(cx.listener(Self::focus_editor))
            .on_action(cx.listener(|this, _: &SaveFile, _, cx| this.code_save(cx)))
            .on_action(cx.listener(|this, _: &OpenFolder, _, cx| this.open_folder(cx)))
            .on_action(cx.listener(|this, _: &ThemeSystem, w, cx| this.set_theme(ThemeMode::System, w, cx)))
            .on_action(cx.listener(|this, _: &ThemeLimestone, w, cx| this.set_theme(ThemeMode::Light, w, cx)))
            .on_action(cx.listener(|this, _: &ThemeGranite, w, cx| this.set_theme(ThemeMode::Dark, w, cx)))
            .on_action(cx.listener(|this, _: &DensityCompact, w, cx| this.set_density(Density::Compact, w, cx)))
            .on_action(cx.listener(|this, _: &DensityRegular, w, cx| this.set_density(Density::Regular, w, cx)))
            .on_action(cx.listener(|this, _: &DensityComfortable, w, cx| this.set_density(Density::Comfortable, w, cx)))
            .on_action(cx.listener(|this, _: &ToggleMotion, w, cx| {
                let s = Settings { reduce_motion: !this.settings.reduce_motion, ..this.settings.clone() };
                this.set_settings(s, w, cx);
            }))
            .on_action(cx.listener(|this, _: &TogglePanel, _, cx| {
                this.bottom_open = !this.bottom_open;
                cx.notify();
            }))
            .child(self.render_title_bar(c, cx))
            .child(self.render_pipeline_bar(window, c, cx))
            .children(self.render_crash(c, cx))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .gap(px(size::ISLAND_GAP))
                    .pr(px(size::ISLAND_GAP))
                    .child(self.render_rail(c, cx))
                    .when(self.center != Center::Welcome, |d| d.child(self.render_navigator(c, cx)))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .h_full()
                            .flex()
                            .flex_col()
                            .gap(px(size::ISLAND_GAP))
                            .child(crate::chrome::island(c, Token::Canvas).flex_1().min_h_0().child(self.render_center(c, window, cx)))
                            .children(self.render_bottom(c, cx)),
                    )
                    // A person's act opens in a drawer beside the editor, which narrows (brief 1.6); the inspector
                    // gives it its place while it is open.
                    .map(|d| match drawer {
                        Some(drawer) => d.child(drawer),
                        // The storyboard keeps its own Connections column beside the canvas (I7, decision 0009).
                        None if !matches!(self.center, Center::Welcome | Center::Story) => d.child(self.render_inspector(c)),
                        None => d,
                    }),
            )
            .child(self.render_status(c, cx))
            .children(self.render_goto(c, cx))
    }
}
