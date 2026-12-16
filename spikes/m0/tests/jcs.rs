//! Spike: RFC 8785 canonical JSON (plan §3.8).

use serde_json::json;

/// Test vectors from RFC 8785 §3.2.2 and appendix B.
#[test]
fn rfc_8785_vectors() {
    let input = r#"{"numbers":[333333333.33333329,1E30,4.50,2e-3,0.000000000000000000000000001],"string":"\u20ac$\u000F\u000aA'\u0042\u0022\u005c\\\"\/","literals":[null,true,false]}"#;
    let expected = r#"{"literals":[null,true,false],"numbers":[333333333.3333333,1e+30,4.5,0.002,1e-27],"string":"€$\u000f\nA'B\"\\\\\"/"}"#;
    let v: serde_json::Value = serde_json::from_str(input).unwrap();
    let a = serde_json_canonicalizer::to_string(&v).unwrap();
    let b = serde_jcs::to_string(&v).unwrap();
    println!("canonicalizer: {a}\njcs:           {b}");
    assert_eq!(a, expected);
    let sorted = json!({"\u{20ac}": 1, "\r": 2, "\u{1f600}": 3, "\u{fb33}": 4, "1": 5, "\u{80}": 6, "ö": 7});
    println!("utf16 key order: {}", serde_json_canonicalizer::to_string(&sorted).unwrap());
    println!("jcs key order:   {}", serde_jcs::to_string(&sorted).unwrap());
    for n in [json!(1e21), json!(9007199254740993_u64), json!(-0.0), json!(5e-324)] {
        println!("{n} -> {:?} / {:?}", serde_json_canonicalizer::to_string(&n), serde_jcs::to_string(&n));
    }
}
