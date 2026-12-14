//! The toolkit layer (plan 8.1): windows, widgets, the theme mapped to GPUI. Thin: every rule and state lives in
//! `ide-core`; this crate draws its view-models and sends back what the person did.

mod chrome;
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
    /// The login shell's `PATH` when the IDE did not start from a terminal (opened from the Finder), for the engine.
    pub login_path: Option<ide_core::login::LoginPath>,
}

/// Opens a window on a project: the first one, or one for a flow that lives in a worktree (rule 3.13), each with its own
/// engine and connection.
pub(crate) fn open_project_window(launch: Launch, runtime: tokio::runtime::Handle, cx: &mut App) {
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::centered(None, window_size(), cx))),
        // The title bar is drawn by the shell (44 px, brief section 2); the window keeps its title for the Dock, Mission
        // Control and VoiceOver: "sherpa IDE — <project>", never the folder's path.
        titlebar: Some(TitlebarOptions {
            title: Some(
                format!("sherpa IDE — {}", launch.root.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()).into(),
            ),
            appears_transparent: true,
            traffic_light_position: Some(point(px(14.), px(15.))),
        }),
        ..Default::default()
    };
    open_window(options, cx, move |window, cx| cx.new(|cx| Shell::new(launch, runtime, window, cx))).detach();
}

/// The first window's size: 1360×860, or `SHERPA_IDE_WINDOW=<w>x<h>` (the captures of the reports use 1440x900).
fn window_size() -> Size<Pixels> {
    let asked = std::env::var("SHERPA_IDE_WINDOW").ok().and_then(|v| {
        let (w, h) = v.split_once('x')?;
        Some((w.trim().parse::<f32>().ok()?, h.trim().parse::<f32>().ok()?))
    });
    let (w, h) = asked.unwrap_or((1360., 860.));
    size(px(w), px(h))
}

/// Opens the window and runs until it closes. With `ask`, it first asks for the project's folder (an app opened from the
/// Finder with no project opened before), and quits if the person cancels.
pub fn run(launch: Launch, ask: bool) {
    // The engine's connection runs on Tokio; the UI thread never waits on it (plan 8.1).
    let runtime = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().expect("the async runtime");
    let handle = runtime.handle().clone();
    application().with_assets(assets::Assets).run(move |cx| {
        init(cx);
        chrome::load_fonts(cx);
        shell::bind_keys(cx);
        shell::set_menus(cx);
        if ask {
            ask_and_open(launch, handle, true, cx);
        } else {
            open_project_window(launch, handle, cx);
        }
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

/// Asks for a project folder and opens a window on it, with the rest of `template`. Cancelled: nothing opens, and with
/// `quit_if_cancelled` the IDE quits (no window would be left).
pub(crate) fn ask_and_open(template: Launch, runtime: tokio::runtime::Handle, quit_if_cancelled: bool, cx: &mut App) {
    let answer =
        cx.prompt_for_paths(PathPromptOptions { files: false, directories: true, multiple: false, prompt: Some("Open project".into()) });
    cx.spawn(async move |cx| {
        let chosen = match answer.await {
            Ok(Ok(Some(paths))) => paths.into_iter().next(),
            _ => None,
        };
        cx.update(|cx| match chosen {
            Some(root) => {
                let root = std::fs::canonicalize(&root).unwrap_or(root);
                ide_core::login::remember_project(&ide_core::settings::folder(), &root);
                ide_core::diag::log(format!("opened {}", root.display()));
                open_project_window(Launch { root, open: None, ..template }, runtime, cx);
            }
            None if quit_if_cancelled && cx.windows().is_empty() => cx.quit(),
            None => {}
        });
    })
    .detach();
}
