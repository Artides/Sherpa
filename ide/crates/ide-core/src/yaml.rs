//! The structure of an IR file's YAML as the IR view shows it (plan 5.1.2, 7.5): its elements, where each one is in the
//! text, and the text of one element for the side buffer. The engine gives no structure projection (follow-up F-17), so the
//! IDE parses the YAML it was served by `ir.read`; it never writes it.
//!
//! An element's **address** is the one the engine's `ir.edit` resolves (`src/core/spec/reviser.ts`, `resolve`): segments
//! joined by `/`, a key in a map, or the `id` of an item in a list, e.g. `screens/NoteList/viewState/states/loading`.
//! Lines are 1-based everywhere in this module.

use saphyr_parser::{Event, Marker, Parser, Span};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ElementKind {
    /// A key at the top of the file (`screens`, `title`, …).
    Section,
    /// An item of a list that has an `id`: what the IR calls an element.
    Item,
    /// Any other key, under a section or an item.
    Key,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Element {
    pub address: String,
    /// The item's `id`, or the key.
    pub name: String,
    pub kind: ElementKind,
    /// How many items and sections enclose it (a section is 0).
    pub depth: usize,
    /// The line a reveal lands on: the key's line, or the line of the item's `id`.
    pub line: usize,
    /// The lines the element's value spans.
    pub first: usize,
    pub last: usize,
    /// The value is a list: `add` may name it.
    pub list: bool,
    /// The value is a scalar.
    pub scalar: bool,
    /// Where the value's text starts and ends (character indexes, end exclusive), and the column it starts at.
    start: usize,
    end: usize,
    column: usize,
}

/// The elements of one YAML text, in the order of the text.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Outline {
    pub elements: Vec<Element>,
    /// Why the text could not be read whole; the elements read before the error are kept.
    pub error: Option<String>,
    text: String,
}

#[derive(Debug)]
enum Value {
    Scalar(String),
    Seq(Vec<Node>),
    Map(Vec<(String, usize, Node)>),
}

#[derive(Debug)]
struct Node {
    value: Value,
    start: Marker,
    /// The last line that holds a character of the node.
    last: usize,
    /// Just after the node's last character that is not white space (a character index).
    end: usize,
}

struct Reader<'a> {
    parser: Parser<'a, saphyr_parser::StrInput<'a>>,
    chars: Vec<char>,
}

impl Reader<'_> {
    fn next(&mut self) -> Result<Option<(Event<'static>, Span)>, String> {
        match self.parser.next_event() {
            None => Ok(None),
            Some(Ok((event, span))) => Ok(Some((owned(event), span))),
            Some(Err(e)) => Err(format!("line {}, column {}: {}", e.marker().line(), e.marker().col() + 1, e.info())),
        }
    }

    /// The line of the last character in the span that is not white space, and the index just after it; `None` for an
    /// empty span.
    fn last_char(&self, span: Span) -> Option<(usize, usize)> {
        let (from, to) = (span.start.index(), span.end.index().min(self.chars.len()));
        if from >= to {
            return None;
        }
        let mut line = span.start.line();
        let mut last = None;
        for (i, c) in self.chars[from..to].iter().enumerate() {
            if *c == '\n' {
                line += 1;
            } else if !c.is_whitespace() {
                last = Some((line, from + i + 1));
            }
        }
        last
    }

    /// Reads the node that starts with `event`.
    fn node(&mut self, event: Event<'static>, span: Span) -> Result<Node, String> {
        let start = span.start;
        let (mut last, mut end) = self.last_char(span).unwrap_or((start.line(), start.index()));
        let mut grow = |at: Option<(usize, usize)>| {
            if let Some((line, index)) = at
                && index > end
            {
                (last, end) = (line, index);
            }
        };
        let value = match event {
            Event::Scalar(text, ..) => Value::Scalar(text.into_owned()),
            Event::Alias(_) => Value::Scalar("*alias".into()),
            Event::SequenceStart(..) => {
                let mut items = Vec::new();
                loop {
                    let (event, span) = self.next()?.ok_or("the text ends inside a list")?;
                    if matches!(event, Event::SequenceEnd) {
                        grow(self.last_char(span));
                        break;
                    }
                    let item = self.node(event, span)?;
                    grow(Some((item.last, item.end)));
                    items.push(item);
                }
                Value::Seq(items)
            }
            Event::MappingStart(..) => {
                let mut entries = Vec::new();
                loop {
                    let (event, span) = self.next()?.ok_or("the text ends inside a map")?;
                    if matches!(event, Event::MappingEnd) {
                        grow(self.last_char(span));
                        break;
                    }
                    let key_line = span.start.line();
                    let key = match &event {
                        Event::Scalar(text, ..) => text.to_string(),
                        _ => "?".to_string(),
                    };
                    let key_node = self.node(event, span)?;
                    let (event, span) = self.next()?.ok_or("the text ends after a key")?;
                    let value = self.node(event, span)?;
                    grow(Some((key_node.last, key_node.end)));
                    grow(Some((value.last, value.end)));
                    entries.push((key, key_line, value));
                }
                Value::Map(entries)
            }
            other => return Err(format!("unexpected {other:?} at line {}", start.line())),
        };
        Ok(Node { value, start, last, end })
    }
}

fn owned(event: Event<'_>) -> Event<'static> {
    match event {
        Event::Scalar(text, style, anchor, _) => Event::Scalar(text.into_owned().into(), style, anchor, None),
        Event::SequenceStart(anchor, _) => Event::SequenceStart(anchor, None),
        Event::MappingStart(anchor, _) => Event::MappingStart(anchor, None),
        Event::Alias(a) => Event::Alias(a),
        Event::SequenceEnd => Event::SequenceEnd,
        Event::MappingEnd => Event::MappingEnd,
        Event::StreamStart => Event::StreamStart,
        Event::StreamEnd => Event::StreamEnd,
        Event::DocumentStart(b) => Event::DocumentStart(b),
        Event::DocumentEnd => Event::DocumentEnd,
        Event::Nothing => Event::Nothing,
    }
}

/// Reads the document's root node.
fn root(text: &str) -> Result<Option<Node>, String> {
    let mut reader = Reader { parser: Parser::new_from_str(text), chars: text.chars().collect() };
    loop {
        match reader.next()? {
            None => return Ok(None),
            Some((Event::StreamStart | Event::DocumentStart(_) | Event::Nothing, _)) => {}
            Some((Event::StreamEnd | Event::DocumentEnd, _)) => return Ok(None),
            Some((event, span)) => return reader.node(event, span).map(Some),
        }
    }
}

/// Checks that a text is YAML with one value, before it is sent as an operation's `yaml`.
pub fn check(text: &str) -> Result<(), String> {
    match root(text) {
        Ok(Some(_)) => Ok(()),
        Ok(None) => Err("the text holds no value".into()),
        Err(e) => Err(format!("this is not YAML: {e}")),
    }
}

/// The YAML as JSON, for views that read the IR's content (the storyboard, 7.7) rather than its text. Scalars stay strings:
/// the views compare IDs and show titles. The engine serves no structured IR (F-17, F-23); this never writes the IR.
pub fn to_json(text: &str) -> Result<serde_json::Value, String> {
    fn json(node: &Node) -> serde_json::Value {
        match &node.value {
            Value::Scalar(s) => serde_json::Value::String(s.clone()),
            Value::Seq(items) => serde_json::Value::Array(items.iter().map(json).collect()),
            Value::Map(entries) => serde_json::Value::Object(entries.iter().map(|(k, _, v)| (k.clone(), json(v))).collect()),
        }
    }
    match root(text) {
        Ok(Some(node)) => Ok(json(&node)),
        Ok(None) => Ok(serde_json::Value::Null),
        Err(e) => Err(format!("this is not YAML: {e}")),
    }
}

fn id_of(node: &Node) -> Option<&str> {
    match &node.value {
        Value::Map(entries) => entries.iter().find(|(k, ..)| k == "id").and_then(|(_, _, v)| match &v.value {
            Value::Scalar(s) => Some(s.as_str()),
            _ => None,
        }),
        _ => None,
    }
}

fn id_line(node: &Node) -> usize {
    match &node.value {
        Value::Map(entries) => entries.iter().find(|(k, ..)| k == "id").map(|(_, line, _)| *line).unwrap_or(node.start.line()),
        _ => node.start.line(),
    }
}

fn join(prefix: &str, segment: &str) -> String {
    if prefix.is_empty() { segment.to_string() } else { format!("{prefix}/{segment}") }
}

impl Outline {
    pub fn parse(text: &str) -> Self {
        let mut outline = Outline { text: text.to_string(), ..Default::default() };
        match root(text) {
            Ok(Some(node)) => {
                if let Value::Map(entries) = &node.value {
                    for (key, line, value) in entries {
                        outline.push(key, key, ElementKind::Section, 0, *line, value);
                        outline.walk(key, value, 1);
                    }
                }
            }
            Ok(None) => {}
            Err(e) => outline.error = Some(e),
        }
        outline
    }

    fn push(&mut self, address: &str, name: &str, kind: ElementKind, depth: usize, line: usize, value: &Node) {
        self.elements.push(Element {
            address: address.to_string(),
            name: name.to_string(),
            kind,
            depth,
            line,
            first: value.start.line(),
            last: value.last.max(value.start.line()),
            list: matches!(value.value, Value::Seq(_)),
            scalar: matches!(value.value, Value::Scalar(_)),
            start: value.start.index(),
            end: value.end.max(value.start.index()),
            column: value.start.col(),
        });
    }

    fn walk(&mut self, prefix: &str, node: &Node, depth: usize) {
        match &node.value {
            Value::Scalar(_) => {}
            Value::Map(entries) => {
                for (key, line, value) in entries {
                    let address = join(prefix, key);
                    self.push(&address, key, ElementKind::Key, depth, *line, value);
                    self.walk(&address, value, depth);
                }
            }
            Value::Seq(items) => {
                for item in items {
                    // Only an item with an id has an address: a list without ids is edited as a whole.
                    if let Some(id) = id_of(item) {
                        let address = join(prefix, id);
                        self.push(&address, id, ElementKind::Item, depth, id_line(item), item);
                        self.walk(&address, item, depth + 1);
                    }
                }
            }
        }
    }

    /// What the Structure tab lists: sections and items, not every key.
    pub fn entries(&self) -> impl Iterator<Item = &Element> {
        self.elements.iter().filter(|e| e.kind != ElementKind::Key)
    }

    pub fn get(&self, address: &str) -> Option<&Element> {
        self.elements.iter().find(|e| e.address == address)
    }

    /// The innermost section or item whose lines hold `line`.
    pub fn at_line(&self, line: usize) -> Option<&Element> {
        self.entries().filter(|e| e.line <= line && line <= e.last).max_by_key(|e| (e.depth, e.line))
    }

    /// The first section or item with this name: where a finding's `element` or a reference lands.
    pub fn named(&self, name: &str) -> Option<&Element> {
        self.entries().find(|e| e.name == name)
    }

    /// The YAML of one element's value, as the side buffer shows it: its own lines, without the indentation of where it
    /// sits, so that it is what an `ir.edit` operation's `yaml` holds.
    pub fn text_of(&self, address: &str) -> Option<String> {
        let element = self.get(address)?;
        // The value starts at a column of its line: what comes before it (the key, the dash) is replaced by spaces, so
        // its own lines keep their relative indentation.
        let body: String = self.text.chars().skip(element.start).take(element.end - element.start).collect();
        let text = " ".repeat(element.column) + &body;
        let indent = text.lines().filter(|l| !l.trim().is_empty()).map(|l| l.len() - l.trim_start().len()).min().unwrap_or(0);
        let out = text.lines().map(|l| if l.len() >= indent { &l[indent..] } else { l.trim_start() }).collect::<Vec<_>>().join("\n");
        Some(out.trim_end().to_string())
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn yaml_becomes_json_with_string_scalars() {
        let v = super::to_json("a: 1\nb: [x, {id: y, n: 2}]\nc:\n  - id: z\n").unwrap();
        assert_eq!(v, serde_json::json!({"a": "1", "b": ["x", {"id": "y", "n": "2"}], "c": [{"id": "z"}]}));
        assert!(super::to_json("a: [").is_err());
    }

    use super::*;

    const TEXT: &str = "\
id: notes.feature
title: Notes
risk: {level: low}
screens:
  - id: NoteList
    title: Note list
    params: []
    viewState:
      states:
        - id: loading
          title: Loading
        - {id: loaded, title: Loaded}
  - id: NoteEdit
    title: Note editor
    description: |
      Two lines
      of text.
";

    #[test]
    fn addresses_are_keys_and_ids_as_the_engine_resolves_them() {
        let o = Outline::parse(TEXT);
        assert!(o.error.is_none());
        let names: Vec<_> = o.entries().map(|e| e.address.as_str()).collect();
        assert_eq!(
            names,
            [
                "id",
                "title",
                "risk",
                "screens",
                "screens/NoteList",
                "screens/NoteList/viewState/states/loading",
                "screens/NoteList/viewState/states/loaded",
                "screens/NoteEdit"
            ]
        );
        assert!(o.get("screens/NoteList/title").is_some_and(|e| e.scalar));
        assert!(o.get("screens/NoteList/viewState/states").is_some_and(|e| e.list));
    }

    #[test]
    fn an_element_spans_its_lines_and_its_text_is_dedented() {
        let o = Outline::parse(TEXT);
        let list = o.get("screens/NoteList").unwrap();
        assert_eq!((list.line, list.first, list.last), (5, 5, 12));
        assert_eq!(o.text_of("screens/NoteList/viewState/states/loading").unwrap(), "id: loading\ntitle: Loading");
        assert_eq!(o.text_of("screens/NoteList/viewState/states/loaded").unwrap(), "{id: loaded, title: Loaded}");
        assert_eq!(o.text_of("title").unwrap(), "Notes");
        assert_eq!(o.text_of("risk").unwrap(), "{level: low}");
        let edit = o.text_of("screens/NoteEdit").unwrap();
        assert!(edit.starts_with("id: NoteEdit\ntitle: Note editor\ndescription: |\n  Two lines"), "{edit}");
        assert_eq!(o.get("screens/NoteEdit").unwrap().last, 17);
    }

    #[test]
    fn a_line_belongs_to_the_innermost_element() {
        let o = Outline::parse(TEXT);
        assert_eq!(o.at_line(11).unwrap().address, "screens/NoteList/viewState/states/loading");
        assert_eq!(o.at_line(7).unwrap().address, "screens/NoteList");
        assert_eq!(o.named("NoteEdit").unwrap().line, 13);
    }

    #[test]
    fn every_element_of_the_samples_irs_reads_back_as_yaml() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../examples/notes/.sherpa/ir");
        let mut seen = 0;
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().is_none_or(|e| e != "yaml") {
                continue;
            }
            let text = std::fs::read_to_string(&path).unwrap();
            let o = Outline::parse(&text);
            assert!(o.error.is_none(), "{}: {:?}", path.display(), o.error);
            for e in o.entries() {
                let element = o.text_of(&e.address).unwrap();
                check(&element).unwrap_or_else(|err| panic!("{} {}: {err}\n{element}", path.display(), e.address));
                assert!(e.first <= e.last && e.last <= text.lines().count(), "{} {}", path.display(), e.address);
            }
            seen += 1;
        }
        assert_eq!(seen, 4);
    }

    #[test]
    fn broken_yaml_is_said_not_hidden() {
        assert!(check("a: [1, 2").is_err());
        assert!(check("{id: x}").is_ok());
        let o = Outline::parse("a: 1\nb: [\n");
        assert!(o.error.is_some());
    }
}
