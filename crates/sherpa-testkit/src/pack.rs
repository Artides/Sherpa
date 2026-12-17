//! A small iOS-like pack for engine tests: one unit of each writer, with templates whose output
//! names the element, so a change of the IR shows in the bytes. The real packs come in M4 (e).

use std::collections::BTreeMap;

use sherpa_base::{Diagnostic, Severity};
use sherpa_pack::load::{Files, Pack, load};

/// The manifest's fixed part.
pub const HEAD: &str = r#"sherpa: "1.0"
target: ios
version: 1.0.0
title: Test
language: test
release:
  buildMax: 2100000000
platform:
  words: [zorbo]
  os: "17.0"
header: "// sherpa {{ stamp.unit }} {{ stamp.ir }}@{{ stamp.version }} {{ stamp.key }}"
types: {string: String, int: Int, double: Double, bool: Bool, bytes: Data, timestamp: Date, duration: Duration, unit: Void, list: "[{0}]", optional: "{0}?", map: "[{0}: {1}]"}
reserved: [default]
quoting: {open: '"', close: '"', escapes: {"\"": "\\\""}}
stubMarker: "not implemented: generated stub"
read:
  sources: '\.swift$'
  problems: ['^(?<file>[^: ]+):(?<line>\d+): error: (?<message>.*)$', '^error: (?<message>.*)$']
  test: "Test (?<name>\\w+) (?<result>passed|failed)"
  passed: passed
  testName: "test_{{ scenario }}"
  public: '^public (?<kind>func|struct) (?<name>\w+)'
  import: '^import (?<module>\S+)'
  moduleImport: "{{ file.id | pascal }}"
  mark: '^// trace:(?<id>\S+)'
ignore: ["**/xcuserdata/**"]
hooks:
  dir: "native/{{ pack.target }}/hooks/{{ file.id | pascal }}"
settings:
  destination: {scope: machine, type: string, group: build, description: The simulator.}
"#;

/// The units of the default test pack.
pub const UNITS: &str = r#"units:
  - {id: type, kind: domain, from: types, path: "Sources/{{ file.id | pascal }}/{{ element.id | pascal }}.swift", writer: template, template: templates/Type.tpl}
  - {id: screenContract, kind: feature, from: screens, path: "Sources/{{ file.id | pascal }}/{{ element.id }}Contract.swift", writer: template, template: templates/Screen.tpl}
  - {id: useCase, kind: feature, from: useCases, path: "Sources/{{ file.id | pascal }}/{{ element.id | pascal }}.swift", writer: model, stub: templates/Stub.tpl}
  - {id: vectors, kind: feature, from: file, path: "Tests/{{ file.id | pascal }}/vectors.json", writer: data, data: vectors, test: true}
  - {id: domainVectors, kind: domain, from: file, path: "Tests/{{ file.id | pascal }}/vectors.json", writer: data, data: vectors, test: true}
  - {id: portContract, kind: port, from: file, path: "Sources/{{ file.id | pascal }}/Contract.swift", writer: template, template: templates/Port.tpl}
  - {id: screenModel, kind: feature, from: screens, path: "Sources/{{ file.id | pascal }}/{{ element.id }}Model.swift", writer: model, stub: templates/Stub.tpl}
  - {id: app, kind: composition, from: file, path: "App/{{ file.id | pascal }}App.swift", writer: template, template: templates/App.tpl}
"#;

/// The default templates.
pub const TEMPLATES: &[(&str, &str)] = &[
    (
        "templates/Type.tpl",
        "public struct {{ element.id | pascal }} {}\n",
    ),
    (
        "templates/Screen.tpl",
        "public struct {{ element.id }}Contract {}\n",
    ),
    (
        "templates/Stub.tpl",
        "public func {{ element.id }}() { fatalError(\"not implemented: generated stub\") }\n",
    ),
    (
        "templates/Port.tpl",
        "public struct {{ file.id | pascal }}Contract {}\n",
    ),
    ("templates/App.tpl", "public struct App {}\n"),
];

/// The files of a pack: `HEAD`, then `units`, then `more`, then `templates`.
#[must_use]
pub fn files(units: &str, more: &str, templates: &[(&str, &str)]) -> Files {
    let mut all: Files = BTreeMap::new();
    all.insert(
        "pack.yaml".to_owned(),
        format!("{HEAD}{units}{more}").into_bytes(),
    );
    for (p, t) in templates {
        all.insert((*p).to_owned(), t.as_bytes().to_vec());
    }
    all
}

/// Loads `files` as the `ios` pack.
///
/// # Errors
///
/// Its error diagnostics, when it does not load.
pub fn load_files(files: Files) -> Result<Pack, Vec<Diagnostic>> {
    load_for(files, "ios")
}

/// Loads `files` as the pack of `target`: the manifest's `target` is replaced, so one test pack
/// stands for both platforms of an app.
///
/// # Errors
///
/// Its error diagnostics, when it does not load.
pub fn load_for(mut files: Files, target: &str) -> Result<Pack, Vec<Diagnostic>> {
    if let Some(manifest) = files.get_mut("pack.yaml") {
        let text = String::from_utf8_lossy(manifest).replacen(
            "\ntarget: ios\n",
            &format!("\ntarget: {target}\n"),
            1,
        );
        *manifest = text.into_bytes();
    }
    let loaded = load(files, Some(target));
    let errors: Vec<Diagnostic> = loaded
        .diagnostics
        .into_iter()
        .filter(|d| d.severity == Severity::Error)
        .collect();
    match loaded.pack {
        Some(p) if errors.is_empty() => Ok(p),
        _ => Err(errors),
    }
}

/// The default test pack.
///
/// # Errors
///
/// As [`load_files`].
pub fn default() -> Result<Pack, Vec<Diagnostic>> {
    load_files(files(UNITS, "", TEMPLATES))
}

/// The folder of the engine's pack for `target`, in the repository.
#[must_use]
pub fn engine_folder(target: &str) -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../packs")
        .join(target)
}

/// Loads the engine's pack for `target` from the repository, with every diagnostic it gives.
///
/// # Errors
///
/// An I/O error reading the folder.
pub fn engine_loaded(target: &str) -> std::io::Result<sherpa_pack::load::Loaded> {
    let (files, mut read) = sherpa_pack::load::read_folder(&engine_folder(target))?;
    let mut loaded = load(files, Some(target));
    read.append(&mut loaded.diagnostics);
    loaded.diagnostics = read;
    Ok(loaded)
}
