//! The toolkit layer (plan 8.1): windows, widgets, the theme mapped to GPUI. Thin: every rule and state lives in
//! `ide-core`; this crate draws its view-models and sends back what the person did.

mod codeview;
mod colors;
mod handview;
mod intelview;
mod irview;
mod shell;
mod storyview;
mod work;

use std::path::PathBuf;

use gpui_kit::*;

pub use shell::Shell;

/// What the binary hands over.
pub struct Launch {
    pub root: PathBuf,
    /// The engine's repository when the IDE runs from it.
    pub repository: Option<PathBuf>,
    pub version: String,
    /// A file to open at start, from the project's root.
    pub open: Option<String>,
}

/// Opens a window on a project: the first one, or one for a flow that lives in a worktree (rule 3.13), each with its own
/// engine and connection.
pub(crate) fn open_project_window(launch: Launch, runtime: tokio::runtime::Handle, cx: &mut App) {
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::centered(None, size(px(1360.), px(860.)), cx))),
        titlebar: Some(TitlebarOptions { title: Some(format!("Sherpa IDE — {}", launch.root.display()).into()), ..Default::default() }),
        ..Default::default()
    };
    open_window(options, cx, move |window, cx| cx.new(|cx| Shell::new(launch, runtime, window, cx))).detach();
}

/// Opens the window and runs until it closes.
pub fn run(launch: Launch) {
    // The engine's connection runs on Tokio; the UI thread never waits on it (plan 8.1).
    let runtime = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().expect("the async runtime");
    let handle = runtime.handle().clone();
    application().with_assets(assets::Assets).run(move |cx| {
        init(cx);
        shell::bind_keys(cx);
        open_project_window(launch, handle, cx);
        cx.on_window_closed(|cx, _| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();
        cx.activate(true);
    });
    drop(runtime);
}
