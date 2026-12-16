//! Spike: pack templates in `minijinja` (plan §3.9), with generic naming filters and strict undefined.

use minijinja::{Environment, UndefinedBehavior, context};

fn pascal(s: &str) -> String {
    s.split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|p| !p.is_empty())
        .map(|p| {
            let mut c = p.chars();
            c.next().map(|f| f.to_ascii_uppercase().to_string() + c.as_str()).unwrap_or_default()
        })
        .collect()
}

#[test]
fn swift_template() {
    let mut env = Environment::new();
    env.set_undefined_behavior(UndefinedBehavior::Strict);
    env.set_syntax(minijinja::syntax::SyntaxConfig::builder().trim_blocks(true).lstrip_blocks(true).build().unwrap());
    env.add_filter("pascal", |s: String| pascal(&s));
    env.add_template(
        "state.swift",
        "enum {{ machine.id | pascal }}State: String, Codable {\n{% for s in machine.states %}\n    case {{ s }}\n{% endfor %}\n}\n",
    )
    .unwrap();
    let t = env.get_template("state.swift").unwrap();
    let out = t
        .render(context! { machine => context! { id => "loan-lifecycle", states => vec!["lent", "due", "returned"] } })
        .unwrap();
    println!("{out}");
    let missing = t.render(context! { machine => context! { id => "x" } });
    println!("missing field -> {missing:?}");
    assert!(missing.is_err());
}
