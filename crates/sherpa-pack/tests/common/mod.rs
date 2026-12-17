//! The test pack every integration test of the crate starts from.

/// A valid manifest with one template unit.
pub const MANIFEST: &str = r#"sherpa: "1.0"
target: ios
version: 1.0.0
title: Test
language: test
release:
  buildMax: 2100000000
platform:
  words: [zorbo]
  os: "17.0"
header: "// sherpa {{ stamp.unit }}"
types:
  string: String
  int: Int
  double: Double
  bool: Bool
  bytes: Bytes
  timestamp: Timestamp
  duration: TimeSpan
  unit: Void
  list: "[{0}]"
  optional: "{0}?"
  map: "[{0}: {1}]"
reserved: [default]
escape: "`{0}`"
quoting:
  open: '"'
  close: '"'
  escapes: {"\\": "\\\\", "\"": "\\\"", "\n": "\\n", "\t": "\\t"}
placeholder: "%{n}$@"
stubMarker: "not implemented: generated stub"
units:
  - {id: port, kind: port, from: file, path: "Sources/{{ file.id | pascal }}/Port.swift", writer: template, template: templates/Port.tpl}
read:
  sources: '\.swift$'
  problems: ['^error: (?<message>.*)$']
  test: "Test (?<name>\\w+) (?<result>passed|failed)"
  passed: passed
  testName: "test_{{ scenario }}"
  public: '^public (?<kind>func|struct) (?<name>\w+)'
  import: '^import (?<module>\S+)'
  moduleImport: "{{ file.id | pascal }}"
  mark: '^// trace:(?<id>\S+)'
"#;
