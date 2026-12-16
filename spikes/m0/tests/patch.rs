//! Spike: recorded operations as RFC 6902 JSON Patches (plan §3.2), and UUIDv7 IDs (§3.8).

use serde_json::json;

#[test]
fn diff_apply_round_trip() {
    let before = json!({"id": "lend.loans", "screens": [{"id": "List", "title": "Loans"}], "version": "0.1.0"});
    let after = json!({"id": "lend.loans", "screens": [{"id": "List", "title": "My loans"}, {"id": "Detail", "title": "Loan"}], "version": "0.1.0"});
    let patch = json_patch::diff(&before, &after);
    println!("{}", serde_json::to_string(&patch).unwrap());
    let mut doc = before.clone();
    json_patch::patch(&mut doc, &patch).unwrap();
    assert_eq!(doc, after);
}

#[test]
fn uuid_v7_sorts_by_time() {
    let a = uuid::Uuid::now_v7();
    std::thread::sleep(std::time::Duration::from_millis(2));
    let b = uuid::Uuid::now_v7();
    println!("{a} < {b}");
    assert!(a < b);
}
