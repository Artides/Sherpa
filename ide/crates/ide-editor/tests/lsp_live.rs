//! I8 against the real `sourcekit-lsp` on a copy of the sample (decision 0010): the measurements of S2 hold through the
//! IDE's own client. These need Xcode with the iOS simulator SDK, as the macOS CI runner has.

use std::path::Path;
use std::time::{Duration, Instant};

use ide_editor::lsp::{Health, Intel, LOOSE, Server, swift, text};
use lsp_types::{CompletionResponse, HoverContents, MarkedString};
use sherpa_testkit::Sample;

const NOTE_LIST: &str = "generated/ios/Sources/NotesFeature/NoteListModel.swift";
const NATIVE: &str = "native/ios/NoteStore/Sources/NoteStore/JSONFileNoteStore.swift";
const APP: &str = "generated/ios/App/Notes/NotesApp.swift";

fn labels(r: Option<CompletionResponse>) -> Vec<String> {
    match r {
        Some(CompletionResponse::Array(items)) => items,
        Some(CompletionResponse::List(l)) => l.items,
        None => vec![],
    }
    .into_iter()
    .map(|i| i.filter_text.unwrap_or(i.label))
    .collect()
}

/// Asks for completion after the first `anchor` (plus `after` bytes) until `want` is offered: the time since `t0`.
async fn first_completion(server: &Server, path: &Path, text: &str, anchor: &str, want: &str, t0: Instant) -> Duration {
    let at = text::position_of(text, text.find(anchor).expect("anchor") + anchor.len());
    let deadline = Instant::now() + Duration::from_secs(240);
    loop {
        let got = labels(server.completion(path, at).await.unwrap_or(None));
        if got.iter().any(|l| l == want || l.starts_with(&format!("{want}("))) {
            return t0.elapsed();
        }
        assert!(Instant::now() < deadline, "no `{want}` offered in 240 s; last: {got:?}");
        tokio::time::sleep(Duration::from_millis(500)).await;
    }
}

fn hover_text(h: Option<lsp_types::Hover>) -> String {
    match h.map(|h| h.contents) {
        Some(HoverContents::Markup(m)) => m.value,
        Some(HoverContents::Scalar(MarkedString::String(s))) => s,
        Some(HoverContents::Scalar(MarkedString::LanguageString(l))) => l.value,
        Some(HoverContents::Array(a)) => format!("{a:?}"),
        None => String::new(),
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn the_generated_package_answers_and_a_planted_error_is_reported() {
    swift::find(None).expect("this test needs sourcekit-lsp and the iOS simulator SDK (Xcode)");
    let sample = Sample::copy().unwrap();
    let data = tempfile::tempdir().unwrap();
    let intel = Intel::new(&sample.root(), data.path(), false);
    let source = std::fs::read_to_string(sample.root().join(NOTE_LIST)).unwrap();

    let t0 = Instant::now();
    let a = intel.attach(NOTE_LIST, &source).await.expect("a Swift file is served");
    assert!(matches!(a.health, Health::Ready | Health::Indexing), "{:?}", a.health);
    let server = a.server.clone().unwrap();
    let cold = first_completion(&server, &a.path, &source, "&& notes.", "isEmpty", t0).await;

    let t = Instant::now();
    let at = |anchor: &str, plus: usize| text::position_of(&source, source.find(anchor).unwrap() + plus);
    let hover = hover_text(server.hover(&a.path, at("var phase: NoteListPhase", 14)).await.unwrap());
    assert!(hover.contains("enum NoteListPhase"), "{hover}");
    let hover_ms = t.elapsed().as_millis();

    let t = Instant::now();
    let defs = server.definition(&a.path, at("any NoteStore", 6)).await.unwrap();
    let target = ide_editor::lsp::path_of(defs[0].target_uri.as_str()).unwrap();
    assert_eq!(intel.relative(&target).as_deref(), Some("generated/ios/Sources/NotesNoteStore/NoteStore.swift"));
    let definition_ms = t.elapsed().as_millis();

    assert_eq!(server.diagnostics(&a.path).await.unwrap(), vec![], "the generated code has no error");

    // A type error, typed in the editor: the server reports it, and only it.
    let line = "  public var isEmpty: Bool { phase == .loaded && notes.isEmpty }\n";
    let planted = source.replacen(line, &format!("{line}  public var sherpaProbe: Int {{ \"text\" }}\n"), 1);
    server.change(&a.path, &planted);
    let deadline = Instant::now() + Duration::from_secs(120);
    let found = loop {
        let d = server.diagnostics(&a.path).await.unwrap();
        if !d.is_empty() {
            break d;
        }
        assert!(Instant::now() < deadline, "the planted error was not reported");
        tokio::time::sleep(Duration::from_millis(500)).await;
    };
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].message.contains("Cannot convert return expression of type 'String'"), "{}", found[0].message);
    assert_eq!(found[0].range.start.line, 16);

    // Nothing written into the project; the server's build is in the IDE's data folder.
    let package = sample.root().join("generated/ios");
    assert!(!package.join(".build").exists(), "the server wrote a .build into the project");
    assert!(swift::scratch(data.path(), &intel.project().join("generated/ios")).exists());
    let warm = {
        let t = Instant::now();
        server.completion(&a.path, at("&& notes.", 9)).await.unwrap();
        t.elapsed().as_millis()
    };
    eprintln!("S2 in the product: first completion {cold:?} (cold), warm {warm} ms, hover {hover_ms} ms, definition {definition_ms} ms");

    intel.stop_all().await;
    assert_eq!(intel.running().await, 0);
}

#[tokio::test(flavor = "multi_thread")]
async fn the_native_module_has_its_own_server_and_the_app_file_is_partial() {
    swift::find(None).expect("this test needs sourcekit-lsp and the iOS simulator SDK (Xcode)");
    let sample = Sample::copy().unwrap();
    let data = tempfile::tempdir().unwrap();
    let intel = Intel::new(&sample.root(), data.path(), false);

    let source = std::fs::read_to_string(sample.root().join(NATIVE)).unwrap();
    let t0 = Instant::now();
    let a = intel.attach(NATIVE, &source).await.unwrap();
    let server = a.server.clone().unwrap();
    // `notes` here is the module's own array; the native package resolves the generated one through its `path:`.
    let cold = first_completion(&server, &a.path, &source, "      notes.", "removeAll", t0).await;
    eprintln!("native module: first completion {cold:?} (cold)");

    let app = std::fs::read_to_string(sample.root().join(APP)).unwrap();
    let b = intel.attach(APP, &app).await.unwrap();
    assert_eq!(b.health, Health::Partial(LOOSE.into()));
    assert!(b.server.is_some(), "a partial file is still served, about itself");
    assert_eq!(intel.running().await, 2, "one server per package: the native module and the generated package");
    assert!(!sample.root().join("native/ios/NoteStore/.build").exists());
    intel.stop_all().await;
}
