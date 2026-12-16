//! The text of an engine prompt, from `prompts/`. Prompts are files so that a change to one is a change G0 can see.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

static CACHE: Mutex<Option<HashMap<(PathBuf, String), String>>> = Mutex::new(None);

/// The prompt `name` of the engine at `engine_root`, trimmed as JavaScript's `trim()` trims.
pub fn prompt(engine_root: &Path, name: &str) -> std::io::Result<String> {
    let key = (engine_root.to_path_buf(), name.to_string());
    if let Some(text) = CACHE
        .lock()
        .unwrap()
        .get_or_insert_with(HashMap::new)
        .get(&key)
    {
        return Ok(text.clone());
    }
    let text = std::fs::read_to_string(engine_root.join("prompts").join(format!("{name}.md")))?;
    let text = js_trim(&text).to_string();
    CACHE
        .lock()
        .unwrap()
        .get_or_insert_with(HashMap::new)
        .insert(key, text.clone());
    Ok(text)
}

/// `String.prototype.trim`: ECMAScript white space and line terminators.
pub fn js_trim(text: &str) -> &str {
    let ws = |c: char| {
        matches!(
            c,
            '\u{9}'
                | '\u{a}'
                | '\u{b}'
                | '\u{c}'
                | '\u{d}'
                | ' '
                | '\u{a0}'
                | '\u{1680}'
                | '\u{2000}'
                ..='\u{200a}'
                    | '\u{2028}'
                    | '\u{2029}'
                    | '\u{202f}'
                    | '\u{205f}'
                    | '\u{3000}'
                    | '\u{feff}'
        )
    };
    text.trim_matches(ws)
}
