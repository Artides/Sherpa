//! I0's live check: the engine of this repository starts on a copy of the sample and answers the handshake.
//! No model is called and no platform tool runs.

use serde_json::json;
use sherpa_protocol::{ErrorKind, Signing};
use sherpa_testkit::Sample;

#[tokio::test(flavor = "multi_thread")]
async fn serve_answers_hello_on_a_copy_of_the_sample() {
    let sample = Sample::copy().expect("copy the sample");
    let client = sample.serve(0).expect("start sherpa serve");

    // A call before the handshake is refused (plan, section 3.1).
    let early = client.call("workspace.state", json!({})).await;
    match early {
        Err(sherpa_client::ClientError::Rpc(e)) => assert_eq!(e.kind(), ErrorKind::Hello),
        other => panic!(
            "expected -32002, got {other:?}; stderr: {:?}",
            client.stderr_tail()
        ),
    }

    let hello = client
        .hello(env!("CARGO_PKG_VERSION"))
        .await
        .unwrap_or_else(|e| panic!("hello failed: {e}"));
    assert_eq!(hello.protocol, "1.1.0");
    assert_eq!(hello.engine.name, "sherpa");
    assert_eq!(
        hello.capabilities.signing,
        Signing::Local,
        "standard streams are a local connection"
    );
    assert!(hello.methods.iter().any(|m| m == "flow.status"));

    let state = client
        .call("workspace.state", json!({}))
        .await
        .expect("workspace.state");
    assert_eq!(
        state["irs"].as_array().map(Vec::len),
        Some(4),
        "the sample has four IR files"
    );

    let status = client
        .shutdown()
        .await
        .expect("the engine ends when its input closes");
    assert!(status.success(), "engine exit status {status:?}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_protocol_of_another_major_is_refused() {
    let sample = Sample::copy().expect("copy the sample");
    let client = sample.serve(0).expect("start sherpa serve");
    let answer = client
        .call(
            "rpc.hello",
            json!({"protocol": "2.0", "client": {"name": "sherpa-ide", "version": "0"}}),
        )
        .await;
    match answer {
        Err(sherpa_client::ClientError::Rpc(e)) => {
            assert_eq!(e.kind(), ErrorKind::Protocol);
            assert_eq!(e.data["server"], json!("1.1.0"));
        }
        other => panic!("expected -32003, got {other:?}"),
    }
    client.shutdown().await.expect("shutdown");
}
