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
    if verb == "cel.check" || verb == "cel.eval" {
        return Some(crate::cel::requests(verb, n, seed));
    }
    let mut rng = Rng::new(seed);
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        out.push(match verb {
            "json.canonical" => json!({"id": i, "verb": verb, "value": value(&mut rng, 4)}),
            // A map at the top, as every file the engine writes.
            "yaml.stringify" => {
                let mut map = serde_json::Map::new();
                for _ in 0..1 + rng.below(4) {
                    map.insert(key(&mut rng), value(&mut rng, 4));
                }
                json!({"id": i, "verb": verb, "value": map})
            }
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

/// Every value the repository keeps (S7-R1 acceptance): its YAML files as read and its JSON files, each asked as
/// `json.canonical` and `hash`, and its text as `hash`.
pub fn corpus_value_requests(repo: &std::path::Path, verb: &str) -> Vec<Value> {
    let skip = ["node_modules", "target", "ide", ".git"];
    let mut files: Vec<std::path::PathBuf> = walkdir::WalkDir::new(repo)
        .into_iter()
        .filter_entry(|e| {
            !(e.depth() == 1 && skip.contains(&e.file_name().to_string_lossy().as_ref()))
        })
        .filter_map(Result::ok)
        .filter(|e| {
            e.file_type().is_file()
                && e.path()
                    .extension()
                    .is_some_and(|x| x == "yaml" || x == "yml" || x == "json")
        })
        .map(|e| e.into_path())
        .collect();
    files.sort();
    let mut out = Vec::new();
    for path in files {
        let Ok(text) = std::fs::read_to_string(&path) else {
            continue;
        };
        let value = if path.extension().is_some_and(|x| x == "json") {
            serde_json::from_str::<Value>(&text).ok()
        } else {
            sherpa_yaml::document::SourceDocument::parse(&text)
                .ok()
                .filter(|d| d.syntax.is_empty())
                .map(|d| d.value)
        };
        let id = out.len();
        match (verb, value) {
            ("json.canonical", Some(v)) => out.push(json!({"id": id, "verb": verb, "value": v})),
            ("hash", v) => {
                if let Some(v) = v {
                    out.push(json!({"id": id, "verb": verb, "value": v}));
                }
                out.push(json!({"id": out.len(), "verb": verb, "text": text}));
            }
            _ => {}
        }
    }
    out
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

/// A world of the settings suite (S7-R1): a person's settings folder, a home folder, a few projects, the variables of the
/// process, and a request for every field of every pack of every project.
pub struct SettingsWorld {
    pub env: Vec<(String, String)>,
    pub requests: Vec<Value>,
}

const SETTING_TEXTS: &[&str] = &[
    "ABCDE12345",
    "abcde12345",
    "ABCDE1234",
    "com.example.notes",
    "com.example",
    "Notes",
    "app.notes_x",
    "automatic",
    "manual",
    "iphone",
    "universal",
    "spm",
    "xcframework",
    "keychain:asc/key",
    "env:TOKEN",
    "file:~/k.p8",
    "secret-service:x",
    "plain-secret",
    "~/Library/Android/sdk",
    "~/a//b/../c/",
    "~",
    "~/",
    "/opt/sdk",
    "platform=iOS Simulator,name=Phone",
    "https://repo.example",
    "https:// x",
    "sha256:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef",
    "g:a",
    "x",
    "",
    "é中😀",
    "1.5",
];

fn setting_value(rng: &mut Rng) -> Value {
    match rng.below(8) {
        0 => json!({"debug": rng.pick(SETTING_TEXTS), "release": rng.pick(SETTING_TEXTS)}),
        1 => json!({"debug": rng.pick(SETTING_TEXTS)}),
        2 => json!(rng.below(100)),
        3 => json!([rng.pick(SETTING_TEXTS)]),
        _ => json!(rng.pick(SETTING_TEXTS)),
    }
}

fn fields_of(rng: &mut Rng, fields: &[(String, String)], only_strings: bool) -> Value {
    let mut by_target = serde_json::Map::new();
    for (target, field) in fields {
        if rng.below(4) != 0 {
            continue;
        }
        let v = if only_strings {
            json!(rng.pick(SETTING_TEXTS))
        } else {
            setting_value(rng)
        };
        by_target.entry(target.clone()).or_insert_with(|| json!({}))[field] = v;
    }
    Value::Object(by_target)
}

/// Writes world `w` under `dir` and returns its variables and requests. `fields` are the (target, field) pairs the packs declare.
pub fn settings_world(
    rng: &mut Rng,
    repo: &std::path::Path,
    dir: &std::path::Path,
    fields: &[(String, String)],
) -> std::io::Result<SettingsWorld> {
    let _ = std::fs::remove_dir_all(dir);
    let home = dir.join("settings");
    let user = dir.join("user");
    std::fs::create_dir_all(home.join("projects"))?;
    std::fs::create_dir_all(&user)?;
    let sample = repo.join("examples/notes/.sherpa");
    let config = std::fs::read_to_string(sample.join("config.yaml"))?;
    let mut requests = Vec::new();
    for r in 0..3 {
        let root = dir.join(format!("p{r}"));
        let sherpa = root.join(".sherpa");
        for target in ["ios", "android"] {
            std::fs::create_dir_all(sherpa.join("packs").join(target))?;
            std::fs::copy(
                sample.join("packs").join(target).join("pack.yaml"),
                sherpa.join("packs").join(target).join("pack.yaml"),
            )?;
        }
        let mut extra = serde_json::Map::new();
        // Project values: strings or {debug, release} maps of strings, as the config schema allows.
        let settings = fields_of(rng, fields, false);
        let settings: serde_json::Map<String, Value> = settings
            .as_object()
            .unwrap()
            .iter()
            .map(|(t, f)| {
                let kept = f
                    .as_object()
                    .unwrap()
                    .iter()
                    .filter(|(_, v)| {
                        v.is_string()
                            || v.as_object()
                                .is_some_and(|m| m.values().all(Value::is_string))
                    })
                    .map(|(k, v)| (k.clone(), v.clone()))
                    .collect();
                (t.clone(), Value::Object(kept))
            })
            .collect();
        if rng.below(3) != 0 {
            extra.insert("settings".into(), Value::Object(settings));
        }
        if rng.below(4) == 0 {
            extra.insert("adapters".into(), fields_of(rng, fields, true));
        }
        let mut text = config.clone();
        if !extra.is_empty() {
            text.push_str(&sherpa_yaml::write::stringify(&Value::Object(extra)));
        }
        std::fs::write(sherpa.join("config.yaml"), text)?;
        let root_text = root.display().to_string();
        if rng.below(2) == 0 {
            let hash = &sha256_hex(root_text.as_bytes())[..16];
            std::fs::write(
                home.join("projects").join(format!("{hash}.yaml")),
                sherpa_yaml::write::stringify(&fields_of(rng, fields, false)),
            )?;
        }
        for (target, field) in fields {
            requests.push(json!({"verb": "settings.resolve", "root": root_text, "target": target, "field": field}));
        }
        requests.push(json!({"verb": "settings.resolve", "root": root_text, "target": "ios", "field": "nothing"}));
        requests.push(json!({"verb": "settings.resolve", "root": root_text, "target": "web", "field": "team"}));
    }
    if rng.below(4) != 0 {
        std::fs::write(
            home.join("machine.yaml"),
            sherpa_yaml::write::stringify(&fields_of(rng, fields, false)),
        )?;
    }
    if rng.below(3) != 0 {
        std::fs::write(
            home.join("settings.yaml"),
            sherpa_yaml::write::stringify(&json!({"targets": fields_of(rng, fields, false)})),
        )?;
    }
    if rng.below(2) == 0 {
        std::fs::create_dir_all(user.join("Library/Android/sdk"))?;
    }
    let mut env = vec![
        ("HOME".to_string(), user.display().to_string()),
        ("SHERPA_HOME".to_string(), home.display().to_string()),
    ];
    if rng.below(3) == 0 {
        env.push(("SHERPA_IDENTITY_OVERRIDE".into(), "1".into()));
    }
    if rng.below(3) == 0 {
        env.push(("ANDROID_HOME".into(), rng.pick(SETTING_TEXTS).to_string()));
    }
    for (target, field) in fields {
        if rng.below(8) == 0 {
            let snake: String = field
                .chars()
                .flat_map(|c| {
                    if c.is_ascii_uppercase() {
                        vec!['_', c]
                    } else {
                        vec![c.to_ascii_uppercase()]
                    }
                })
                .collect();
            let suffix = if rng.below(3) == 0 { "_RELEASE" } else { "" };
            env.push((
                format!("SHERPA_{}_{snake}{suffix}", target.to_uppercase()),
                rng.pick(SETTING_TEXTS).to_string(),
            ));
        }
    }
    Ok(SettingsWorld { env, requests })
}

fn sha256_hex(bytes: &[u8]) -> String {
    use sha2::Digest;
    sha2::Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}
