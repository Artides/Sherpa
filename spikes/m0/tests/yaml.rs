//! Spike: YAML reading with spans (plan §3.6), `saphyr-parser`.

use saphyr_parser::Parser;

fn events(src: &str) -> Vec<String> {
    let mut out = Vec::new();
    for item in Parser::new_from_str(src) {
        match item {
            Ok((event, span)) => out.push(format!(
                "{:?} @ {}:{} (char {}) .. {}:{}",
                event,
                span.start.line(),
                span.start.col(),
                span.start.index(),
                span.end.line(),
                span.end.col()
            )),
            Err(e) => {
                out.push(format!("ERROR {e}"));
                break;
            }
        }
    }
    out
}

#[test]
fn spans_of_a_small_ir() {
    let src = "kind: feature\nid: lend.loans\ntitle: \"Prêts 😀\"\nscreens:\n  - id: List\n    title: |\n      Two\n      lines\n";
    for e in events(src) {
        println!("{e}");
    }
}

#[test]
fn what_the_engine_must_refuse_is_visible() {
    for src in ["a: 1\na: 2\n", "a: &x 1\nb: *x\n", "a: 1\n---\nb: 2\n", "a: !custom 1\n", "a: [1, 2\n"] {
        println!("--- {src:?}");
        for e in events(src) {
            println!("  {e}");
        }
    }
}

#[test]
fn yaml_12_core_scalars_arrive_as_text_with_style() {
    for e in events("a: yes\nb: 0o17\nc: 1e3\nd: ~\ne: '1'\n") {
        println!("{e}");
    }
}

#[test]
fn ten_megabytes_parse_quickly() {
    let mut src = String::from("items:\n");
    for i in 0..200_000 {
        src.push_str(&format!("  - id: item{i}\n    title: \"An item number {i}\"\n"));
    }
    let t = std::time::Instant::now();
    let n = Parser::new_from_str(&src).count();
    println!("{} bytes, {n} events in {:?}", src.len(), t.elapsed());
}
