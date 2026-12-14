//! The `sherpa-ide` binary. Until the toolkit is chosen (end of I0) it only says what it is.

fn main() {
    println!(
        "sherpa-ide {}: the window arrives once the toolkit is chosen (docs/ide/plan.md, I0)",
        env!("CARGO_PKG_VERSION")
    );
}
