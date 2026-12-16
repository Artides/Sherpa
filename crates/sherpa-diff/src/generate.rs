//! Seeded generators for the probe's property suites (C7): values that reach the corners where JavaScript and Rust differ.

use serde_json::{Map, Value, json};

/// SplitMix64, the engine's own generator (R0-04).
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Rng {
        Rng(seed)
    }
    pub fn draw(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    pub fn below(&mut self, n: u64) -> u64 {
        self.draw() % n.max(1)
    }
    pub fn pick<'a, T>(&mut self, items: &'a [T]) -> &'a T {
        &items[self.below(items.len() as u64) as usize]
    }
}

/// A number: the corners first, then any finite double.
pub fn number(rng: &mut Rng) -> f64 {
    const CORNERS: &[f64] = &[
        0.0,
        -0.0,
        1.0,
        -1.0,
        0.1,
        0.2,
        0.3,
        1e21,
        1e20,
        9.999999999999999e20,
        1e-7,
        1e-6,
        9.99999999999999e-8,
        0.000001,
        5e-324,
        1.7976931348623157e308,
        9007199254740991.0,
        9007199254740992.0,
        9007199254740993.0,
        18446744073709551616.0,
        4294967295.0,
        123456789.12345679,
        2.5e-7,
        1.5e300,
        -2.2250738585072014e-308,
    ];
    match rng.below(4) {
        0 => *rng.pick(CORNERS),
        1 => (rng.below(2_000_001) as f64) - 1_000_000.0,
        2 => {
            let mantissa = (rng.below(1_000_000_000) as f64) / 10f64.powi(rng.below(12) as i32);
            mantissa * 10f64.powi(rng.below(60) as i32 - 30)
        }
        _ => loop {
            let x = f64::from_bits(rng.draw());
            if x.is_finite() {
                break x;
            }
        },
    }
}

/// A text: ASCII, escapes and control characters, the BMP's private use, astral characters.
pub fn text(rng: &mut Rng) -> String {
    const PIECES: &[&str] = &[
        "a", "Z", " ", "\"", "\\", "/", "\n", "\t", "\u{0}", "\u{1f}", "\u{7f}", "é", "ß", "中",
        "\u{E000}", "\u{FF61}", "\u{FFFF}", "😀", "𝄞", "\u{2028}", "0", "-", "_",
    ];
    let n = rng.below(12);
    (0..n).map(|_| *rng.pick(PIECES)).collect()
}

/// A key: index-like and almost index-like, then any text.
pub fn key(rng: &mut Rng) -> String {
    const KEYS: &[&str] = &[
        "0",
        "1",
        "2",
        "10",
        "01",
        "-1",
        "4294967294",
        "4294967295",
        "9999999999",
        "1.5",
        "a",
        "b",
        "__proto__",
        "constructor",
        "",
        "😀",
        "\u{FF61}",
        "\u{E000}",
    ];
    if rng.below(2) == 0 {
        (*rng.pick(KEYS)).to_string()
    } else {
        text(rng)
    }
}

/// A JSON value, at most `depth` deep.
pub fn value(rng: &mut Rng, depth: u32) -> Value {
    let kind = if depth == 0 {
        rng.below(4)
    } else {
        rng.below(6)
    };
    match kind {
        0 => Value::Null,
        1 => Value::Bool(rng.below(2) == 0),
        2 => serde_json::Number::from_f64(number(rng))
            .map(Value::Number)
            .unwrap_or(Value::Null),
        3 => Value::String(text(rng)),
        4 => Value::Array((0..rng.below(5)).map(|_| value(rng, depth - 1)).collect()),
        _ => {
            let mut map = Map::new();
            for _ in 0..rng.below(6) {
                let k = key(rng);
                let v = value(rng, depth - 1);
                map.insert(k, v);
            }
            Value::Object(map)
        }
    }
}

/// The requests of a property suite for a probe verb.
pub fn requests(verb: &str, n: usize, seed: u64) -> Option<Vec<Value>> {
    let mut rng = Rng::new(seed);
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        out.push(match verb {
            "json.canonical" => json!({"id": i, "verb": verb, "value": value(&mut rng, 4)}),
            "hash" => {
                if rng.below(3) == 0 {
                    json!({"id": i, "verb": verb, "text": text(&mut rng)})
                } else {
                    json!({"id": i, "verb": verb, "value": value(&mut rng, 4)})
                }
            }
            "tokens.estimate" => json!({"id": i, "verb": verb, "texts": (0..rng.below(5)).map(|_| text(&mut rng)).collect::<Vec<_>>()}),
            _ => return None,
        });
    }
    Some(out)
}

/// The YAML files of the repository, the corpus of the parser's property suite (S7-R1).
pub fn yaml_corpus(repo: &std::path::Path) -> Vec<String> {
    let skip = ["node_modules", "target", "ide", ".git"];
    let mut out: Vec<(String, String)> = walkdir::WalkDir::new(repo)
        .into_iter()
        .filter_entry(|e| {
            !(e.depth() == 1 && skip.contains(&e.file_name().to_string_lossy().as_ref()))
                && e.file_name() != "cases"
        })
        .filter_map(Result::ok)
        .filter(|e| {
            e.file_type().is_file()
                && e.path()
                    .extension()
                    .is_some_and(|x| x == "yaml" || x == "yml")
        })
        .filter_map(|e| {
            std::fs::read_to_string(e.path())
                .ok()
                .map(|t| (e.path().to_string_lossy().into_owned(), t))
        })
        .collect();
    out.sort();
    out.into_iter().map(|(_, t)| t).collect()
}

/// A corpus file with a few edits: characters YAML gives a meaning to, inserted, deleted or replacing others.
pub fn mutate(rng: &mut Rng, text: &str) -> String {
    const PIECES: &[&str] = &[
        " ", "  ", "\t", "\n", "\r\n", "\r", "-", "- ", ":", ": ", "?", "? ", ",", "[", "]", "{",
        "}", "#", " #", "&", "&a ", "*", "*a", "!", "!!", "!!str ", "!x ", "|", "|-", ">", ">+",
        "'", "\"", "%", "@", "`", "---", "...", "\\", "\\x", "\\u00e9", "~", "null", "true",
        "0x1F", "0o17", "1e3", ".inf", ".nan", "-0", "a", "Z", "0", "é", "😀", "\u{FEFF}", "\u{0}",
        "<<",
    ];
    let mut units: Vec<char> = text.chars().collect();
    let edits = 1 + rng.below(3);
    for _ in 0..edits {
        let at = rng.below(units.len() as u64 + 1) as usize;
        match rng.below(3) {
            0 => {
                let piece: Vec<char> = rng.pick(PIECES).chars().collect();
                units.splice(at..at, piece);
            }
            1 => {
                if at < units.len() {
                    let n = (1 + rng.below(3) as usize).min(units.len() - at);
                    units.drain(at..at + n);
                }
            }
            _ => {
                if at < units.len() {
                    let piece: Vec<char> = rng.pick(PIECES).chars().collect();
                    units.splice(at..at + 1, piece);
                }
            }
        }
    }
    units.into_iter().collect()
}

/// The requests of the parser's property suite: every corpus file as it is, then mutated ones.
pub fn yaml_requests(corpus: &[String], n: usize, seed: u64) -> Vec<Value> {
    let mut rng = Rng::new(seed);
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let text = if i < corpus.len() {
            corpus[i].clone()
        } else {
            let base = rng.pick(corpus).clone();
            mutate(&mut rng, &base)
        };
        out.push(json!({"id": i, "verb": "yaml.parse", "text": text}));
    }
    out
}
