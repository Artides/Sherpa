//! The CEL property suite (S7-R2): random typed expressions over a fixed scope, checked and evaluated with random values.
//! Most expressions are well typed; some take an operand of another type, some are cut or changed as text, so that the
//! errors of the parser, the checker and the evaluator are compared as well as the results.

use crate::generate::{Rng, number, text};
use serde_json::{Value, json};

#[derive(Clone, Copy, PartialEq)]
enum T {
    Int,
    Uint,
    Double,
    Str,
    Bool,
    Bytes,
    Ts,
    Dur,
    ListInt,
    ListStr,
    MapInt,
    Dyn,
}

const ALL: [T; 12] = [
    T::Int,
    T::Uint,
    T::Double,
    T::Str,
    T::Bool,
    T::Bytes,
    T::Ts,
    T::Dur,
    T::ListInt,
    T::ListStr,
    T::MapInt,
    T::Dyn,
];

const SCOPE: &[(&str, &str)] = &[
    ("i", "int"),
    ("j", "int"),
    ("d", "double"),
    ("s", "string"),
    ("b", "bool"),
    ("l", "list<int>"),
    ("m", "map<string, int>"),
    ("t", "timestamp"),
    ("u", "duration"),
    ("y", "bytes"),
    ("ls", "list<string>"),
    ("ld", "list<double>"),
    ("z", "unit"),
];

fn var(t: T) -> Option<&'static str> {
    Some(match t {
        T::Int => ["i", "j"][0],
        T::Double => "d",
        T::Str => "s",
        T::Bool => "b",
        T::ListInt => "l",
        T::MapInt => "m",
        T::Ts => "t",
        T::Dur => "u",
        T::Bytes => "y",
        T::ListStr => "ls",
        T::Dyn => "z",
        T::Uint => return None,
    })
}

const STRINGS: &[&str] = &[
    "",
    "a",
    "abc",
    "héllo",
    "a,b,c",
    " pad ",
    "12",
    "-7",
    "3.5",
    "1e3",
    "true",
    "False",
    "t",
    "inf",
    "NaN",
    "0x1f",
    "1h30m",
    "90s",
    "1.5s",
    "-2m",
    "2026-01-02T03:04:05Z",
    "2026-01-02T03:04:05.250+01:00",
    "1970-01-01T00:00:00Z",
    "😀x",
    "a\\nb",
    "Europe/Rome",
    "America/New_York",
    "+05:30",
    "UTC",
    "[a-c]+",
    "^h.l",
    "\\\\s",
    "(",
    "aGk=",
];
const PATTERNS: &[&str] = &[
    "^a", "b$", "[0-9]+", ".*", "\\\\s", "\\\\d{2}", "(a|b)", "é", "[", "(?i)A", "^\\\\w+$", "x*?",
];

fn lit_str(rng: &mut Rng) -> String {
    let s = *rng.pick(STRINGS);
    if rng.below(3) == 0 {
        format!("\"{s}\"")
    } else {
        format!("'{s}'")
    }
}

fn lit(rng: &mut Rng, t: T) -> String {
    match t {
        T::Int => (*rng.pick(&[
            "0",
            "1",
            "2",
            "-1",
            "7",
            "42",
            "-100",
            "9007199254740993",
            "9223372036854775807",
            "-9223372036854775808",
            "0x10",
            "1000000",
        ]))
        .into(),
        T::Uint => (*rng.pick(&["0u", "1u", "7u", "18446744073709551615u", "0x10u"])).into(),
        T::Double => (*rng.pick(&[
            "0.0", "1.5", "-2.25", "1e3", "2.5e-3", "1e308", "0.1", "3.0", ".5",
        ]))
        .into(),
        T::Str => lit_str(rng),
        T::Bool => (*rng.pick(&["true", "false"])).into(),
        T::Bytes => (*rng.pick(&["b'abc'", "b''", "b'\\xff'", "b\"é\""])).into(),
        T::Ts => format!("timestamp({})", lit_str(rng)),
        T::Dur => format!("duration({})", lit_str(rng)),
        T::ListInt => (*rng.pick(&["[]", "[1, 2, 3]", "[0]", "[-1, 5]"])).into(),
        T::ListStr => (*rng.pick(&["['a', 'b']", "[]", "['x']"])).into(),
        T::MapInt => (*rng.pick(&["{'a': 1}", "{}", "{'a': 1, 'b': 2}", "{'b': 0}"])).into(),
        T::Dyn => (*rng.pick(&[
            "null",
            "[1, 'a']",
            "{1: 'a'}",
            "{'k': [1]}",
            "dyn(1)",
            "[[1], []]",
            "{true: 1}",
        ]))
        .into(),
    }
}

fn leaf(rng: &mut Rng, t: T) -> String {
    if t == T::Int && rng.below(2) == 0 {
        return (*rng.pick(&["i", "j"])).into();
    }
    match var(t) {
        Some(v) if rng.below(2) == 0 => v.into(),
        _ => lit(rng, t),
    }
}

/// A well-typed expression of `t`, mostly; one in ten draws an operand of any type.
fn expr(rng: &mut Rng, t: T, depth: u32) -> String {
    if depth == 0 || rng.below(4) == 0 {
        return leaf(rng, t);
    }
    if rng.below(12) == 0 {
        let other = *rng.pick(&ALL);
        return expr(rng, other, depth - 1);
    }
    let d = depth - 1;
    macro_rules! e {
        ($t:expr) => {{
            let tt = $t;
            expr(rng, tt, d)
        }};
    }
    let pick = |rng: &mut Rng, n: u64| rng.below(n);
    let any = |rng: &mut Rng| *rng.pick(&ALL);
    match t {
        T::Int => match pick(rng, 16) {
            0 => format!("{} + {}", e!(T::Int), e!(T::Int)),
            1 => format!("{} - {}", e!(T::Int), e!(T::Int)),
            2 => format!("({}) * {}", e!(T::Int), e!(T::Int)),
            3 => format!("{} / {}", e!(T::Int), e!(T::Int)),
            4 => format!("{} % {}", e!(T::Int), e!(T::Int)),
            5 => format!("-{}", e!(T::Int)),
            6 => format!(
                "size({})",
                e!(*rng.pick(&[T::Str, T::Bytes, T::ListInt, T::MapInt, T::ListStr]))
            ),
            7 => format!(
                "int({})",
                e!(*rng.pick(&[T::Double, T::Str, T::Int, T::Uint, T::Ts]))
            ),
            8 => format!("{}.indexOf({})", e!(T::Str), e!(T::Str)),
            9 => format!("{}[{}]", e!(T::ListInt), e!(T::Int)),
            10 => format!("{}[{}]", e!(T::MapInt), lit_str(rng)),
            11 => {
                let g = *rng.pick(&[
                    "getHours",
                    "getFullYear",
                    "getMonth",
                    "getDate",
                    "getDayOfMonth",
                    "getDayOfWeek",
                    "getDayOfYear",
                    "getMinutes",
                    "getSeconds",
                    "getMilliseconds",
                ]);
                if rng.below(2) == 0 {
                    format!("{}.{g}()", e!(T::Ts))
                } else {
                    format!("{}.{g}({})", e!(T::Ts), lit_str(rng))
                }
            }
            12 => format!(
                "{}.{}()",
                e!(T::Dur),
                rng.pick(&["getHours", "getMinutes", "getSeconds", "getMilliseconds"])
            ),
            13 => format!("{} ? {} : {}", e!(T::Bool), e!(T::Int), e!(T::Int)),
            14 => format!("cel.bind(v, {}, v * 2 + {})", e!(T::Int), e!(T::Int)),
            _ => format!("{}.at({})", e!(T::Bytes), e!(T::Int)),
        },
        T::Uint => match pick(rng, 5) {
            0 => format!("uint({})", e!(*rng.pick(&[T::Int, T::Double, T::Str]))),
            1 => format!("{} + {}", e!(T::Uint), e!(T::Uint)),
            2 => format!("{} - {}", e!(T::Uint), e!(T::Uint)),
            3 => format!("{} * {}", e!(T::Uint), e!(T::Uint)),
            _ => format!("{} / {}", e!(T::Uint), e!(T::Uint)),
        },
        T::Double => match pick(rng, 7) {
            0 => format!("{} + {}", e!(T::Double), e!(T::Double)),
            1 => format!("{} * {}", e!(T::Double), e!(T::Double)),
            2 => format!("{} / {}", e!(T::Double), e!(T::Double)),
            3 => format!(
                "double({})",
                e!(*rng.pick(&[T::Int, T::Str, T::Uint, T::Double]))
            ),
            4 => format!("-{}", e!(T::Double)),
            5 => format!("ld[{}]", e!(T::Int)),
            _ => format!("{} - {}", e!(T::Double), e!(T::Double)),
        },
        T::Str => match pick(rng, 12) {
            0 => format!("{} + {}", e!(T::Str), e!(T::Str)),
            1 => format!("string({})", e!(any(rng))),
            2 => format!(
                "{}.{}()",
                e!(T::Str),
                rng.pick(&["lowerAscii", "upperAscii", "trim"])
            ),
            3 => format!("{}.substring({})", e!(T::Str), e!(T::Int)),
            4 => format!("{}.substring({}, {})", e!(T::Str), e!(T::Int), e!(T::Int)),
            5 => format!("{}.join({})", e!(T::ListStr), lit_str(rng)),
            6 => format!("{}[{}]", e!(T::ListStr), e!(T::Int)),
            7 => format!("{} ? {} : {}", e!(T::Bool), e!(T::Str), e!(T::Str)),
            8 => format!(
                "{}.{}()",
                e!(T::Bytes),
                rng.pick(&["hex", "base64", "string"])
            ),
            9 => format!("string({})", e!(T::Dur)),
            10 => format!("{}.join()", e!(T::ListStr)),
            _ => format!("string({})", e!(T::Ts)),
        },
        T::Bool => match pick(rng, 18) {
            0..=3 => {
                let a = any(rng);
                let b = if rng.below(3) == 0 { any(rng) } else { a };
                format!(
                    "{} {} {}",
                    e!(a),
                    rng.pick(&["==", "!=", "<", "<=", ">", ">="]),
                    e!(b)
                )
            }
            4 => format!("{} && {}", e!(T::Bool), e!(T::Bool)),
            5 => format!("{} || {}", e!(T::Bool), e!(T::Bool)),
            6 => format!("!{}", e!(T::Bool)),
            7 => format!("{} in {}", e!(T::Int), e!(T::ListInt)),
            8 => format!("{} in {}", lit_str(rng), e!(T::MapInt)),
            9 => format!(
                "{}.{}({})",
                e!(T::Str),
                rng.pick(&["contains", "startsWith", "endsWith"]),
                e!(T::Str)
            ),
            10 => format!("{}.matches('{}')", e!(T::Str), rng.pick(PATTERNS)),
            11 => format!(
                "{}.{}(x, {})",
                e!(T::ListInt),
                rng.pick(&["all", "exists", "exists_one"]),
                {
                    let k = e!(T::Int);
                    format!("x {} {}", rng.pick(&[">", "<", "==", "!=", "%2 =="]), k)
                }
            ),
            12 => format!(
                "has({}.{})",
                rng.pick(&["m", "z"]),
                rng.pick(&["a", "b", "k"])
            ),
            13 => format!("bool({})", e!(T::Str)),
            14 => format!("{} in {}", e!(T::Str), e!(T::ListStr)),
            15 => format!("{}.exists(k, {}[k] > {})", e!(T::MapInt), "m", e!(T::Int)),
            16 => format!("{} == {}", e!(T::Dyn), e!(T::Dyn)),
            _ => format!("({})", e!(T::Bool)),
        },
        T::Bytes => match pick(rng, 3) {
            0 => format!("bytes({})", e!(T::Str)),
            1 => format!("{} + {}", e!(T::Bytes), e!(T::Bytes)),
            _ => lit(rng, T::Bytes),
        },
        T::Ts => match pick(rng, 5) {
            0 => format!("timestamp({})", e!(T::Int)),
            1 => format!("{} + {}", e!(T::Ts), e!(T::Dur)),
            2 => format!("{} - {}", e!(T::Ts), e!(T::Dur)),
            3 => format!("{} + {}", e!(T::Dur), e!(T::Ts)),
            _ => lit(rng, T::Ts),
        },
        T::Dur => match pick(rng, 4) {
            0 => format!("{} - {}", e!(T::Ts), e!(T::Ts)),
            1 => format!("{} + {}", e!(T::Dur), e!(T::Dur)),
            2 => format!("{} - {}", e!(T::Dur), e!(T::Dur)),
            _ => lit(rng, T::Dur),
        },
        T::ListInt => match pick(rng, 5) {
            0 => format!("{} + {}", e!(T::ListInt), e!(T::ListInt)),
            1 => format!("{}.map(x, x * {})", e!(T::ListInt), e!(T::Int)),
            2 => format!("{}.filter(x, x % 2 == {})", e!(T::ListInt), e!(T::Int)),
            3 => format!("[{}, {}]", e!(T::Int), e!(T::Int)),
            _ => format!("{}.map(x, x > 0, x - 1)", e!(T::ListInt)),
        },
        T::ListStr => match pick(rng, 4) {
            0 => format!("{}.split({})", e!(T::Str), lit_str(rng)),
            1 => format!("{}.split({}, {})", e!(T::Str), lit_str(rng), e!(T::Int)),
            2 => format!("{}.map(x, x + {})", e!(T::ListStr), e!(T::Str)),
            _ => format!("[{}, {}]", e!(T::Str), e!(T::Str)),
        },
        T::MapInt => match pick(rng, 2) {
            0 => format!("{{{}: {}, 'b': {}}}", lit_str(rng), e!(T::Int), e!(T::Int)),
            _ => lit(rng, T::MapInt),
        },
        T::Dyn => match pick(rng, 7) {
            0 => format!("dyn({})", e!(any(rng))),
            1 => format!("type({})", e!(any(rng))),
            2 => format!("[{}, {}]", e!(any(rng)), e!(any(rng))),
            3 => format!("{{{}: {}}}", e!(any(rng)), e!(any(rng))),
            4 => format!("z.{}", rng.pick(&["a", "k", "b"])),
            5 => format!("z[{}]", e!(any(rng))),
            _ => lit(rng, T::Dyn),
        },
    }
}

/// Text changes that reach the parser's errors.
fn damage(rng: &mut Rng, e: &str) -> String {
    let chars: Vec<char> = e.chars().collect();
    let at = rng.below(chars.len() as u64 + 1) as usize;
    let piece = *rng.pick(&[
        "(", ")", "'", "\"", "\"\"\"", ".", ",", "[", "}", "\n", "1.", "1e", "0x", "as", "if", "?",
        "&&", "@", "\\", "u", "r'", "b", "..", "!",
    ]);
    match rng.below(3) {
        0 => chars[..at].iter().collect(),
        1 => {
            chars[..at].iter().collect::<String>() + piece + &chars[at..].iter().collect::<String>()
        }
        _ => {
            let mut c = chars.clone();
            if at < c.len() {
                c.remove(at);
            }
            c.into_iter().collect()
        }
    }
}

fn wire_value(rng: &mut Rng, reference: &str) -> Value {
    if rng.below(25) == 0 {
        return crate::generate::value(rng, 2);
    }
    match reference {
        "int" => match rng.below(6) {
            0 => json!(*rng.pick(&[9007199254740991i64, -9007199254740991, 1 << 60, i64::MAX])),
            1 => json!(if rng.below(10) == 0 {
                number(rng)
            } else {
                (rng.below(1 << 20) as f64) / 4.0
            }),
            _ => json!(rng.below(200) as i64 - 100),
        },
        "double" => match rng.below(3) {
            0 => json!(number(rng)),
            _ => json!((rng.below(2000) as f64 - 1000.0) / 8.0),
        },
        "string" => {
            if rng.below(3) == 0 {
                json!(text(rng))
            } else {
                json!(*rng.pick(STRINGS))
            }
        }
        "bool" => json!(rng.below(2) == 0),
        "timestamp" => json!(*rng.pick(&[
            "2026-01-02T03:04:05Z",
            "1970-01-01T00:00:00Z",
            "2026-03-29T01:30:00.250Z",
            "2024-02-29T23:59:59.999Z",
            "0001-01-01T00:00:00Z",
            "9999-12-31T23:59:59Z",
            "2026-13-01T00:00:00Z",
            "yesterday",
            "2026-10-25T00:30:00Z"
        ])),
        "duration" => json!(if rng.below(20) == 0 {
            *rng.pick(&["bad", "", "1x"])
        } else {
            *rng.pick(&[
                "90s",
                "0s",
                "-3.5s",
                "0.25s",
                "1h30m",
                "1.000000001s",
                "315576000000s",
                "5m",
                "-0.5s",
            ])
        }),
        "bytes" => json!(*rng.pick(&["aGk=", "", "AAEC/w==", "aGVsbG8gd29ybGQ=", "!!", "aGk"])),
        "unit" => crate::generate::value(rng, 3),
        r => {
            let inner = &r[r.find('<').unwrap() + 1..r.len() - 1];
            if let Some(v) = inner.strip_prefix("string, ") {
                let mut m = serde_json::Map::new();
                for _ in 0..rng.below(4) {
                    m.insert(
                        (*rng.pick(&["a", "b", "k", "0", "10", "1"])).into(),
                        wire_value(rng, v),
                    );
                }
                Value::Object(m)
            } else {
                Value::Array((0..rng.below(5)).map(|_| wire_value(rng, inner)).collect())
            }
        }
    }
}

/// The requests of the suite: `cel.check` and `cel.eval` of the same expressions.
pub fn requests(verb: &str, n: usize, seed: u64) -> Vec<Value> {
    let mut rng = Rng::new(seed);
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let t = *rng.pick(&ALL);
        let depth = 1 + rng.below(4) as u32;
        let mut e = expr(&mut rng, t, depth);
        if rng.below(25) == 0 {
            e = damage(&mut rng, &e);
        }
        let mut scope = serde_json::Map::new();
        for (name, reference) in SCOPE {
            scope.insert((*name).into(), json!(reference));
        }
        if rng.below(60) == 0 {
            scope.insert(
                (*rng.pick(&["string", "cel", "optional", "as", "google"])).into(),
                json!("int"),
            );
        }
        if verb == "cel.check" {
            out.push(json!({"id": i, "verb": verb, "expr": e, "scope": scope}));
            continue;
        }
        let mut values = serde_json::Map::new();
        for (name, reference) in SCOPE {
            if rng.below(150) == 0 {
                continue;
            }
            values.insert((*name).into(), wire_value(&mut rng, reference));
        }
        if let Some(extra) = scope.keys().find(|k| !SCOPE.iter().any(|(n, _)| n == k)) {
            values.insert(extra.clone(), json!(1));
        }
        out.push(json!({"id": i, "verb": verb, "expr": e, "scope": scope, "values": values}));
    }
    out
}
