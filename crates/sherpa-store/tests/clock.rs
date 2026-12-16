//! The clock reads ECMAScript's date-time format as `Date.parse` does (data recorded from Node with TZ=UTC), and refuses the
//! legacy forms V8 also reads (0200).

use sherpa_store::clock::{parse_iso_with, to_iso};

const LEGACY: &[&str] = &[
    "275760-09-13",
    "-000000-01-01",
    "2026-12-15 10:00",
    "2026-1-5",
    "2026-12-15T10:00:00+0200",
    "Dec 15 2026",
    "2026-12-15T10",
];

// ts-partial: "clock.test.ts > the clock (S0-15) > stands at the instant given for the whole process (0195)"
#[test]
fn dates_read_as_javascript_reads_them() {
    let data: serde_json::Value =
        serde_json::from_str(include_str!("data/dates-utc.json")).unwrap();
    for case in data.as_array().unwrap() {
        let input = case["input"].as_str().unwrap();
        let got = parse_iso_with(input, |_| 0).map(to_iso);
        let want = case["iso"].as_str().map(String::from);
        if LEGACY.contains(&input) {
            assert_eq!(got, None, "{input}: a legacy form is refused");
            continue;
        }
        assert_eq!(got, want, "{input}");
    }
}
