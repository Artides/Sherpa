//! `FakeEngine`: a scripted JSON-RPC peer in the test's own process (plan 8.1), for what the real engine cannot be made to
//! produce on demand. It speaks the wire format of `docs/protocol.md` and logs every request it receives, so a test can
//! assert what the client sent, and what it did not send.
//!
//! A script proves the IDE follows the protocol; it does not prove the engine and the IDE agree (decision 0004).

use std::sync::{Arc, Mutex};

use serde_json::{Value, json};
use sherpa_client::{Client, Wire};

/// What the script answers to one request.
pub enum Reply {
    Result(Value),
    Error {
        code: i64,
        message: String,
        data: Value,
    },
    /// Events sent first, then the reply.
    WithEvents(Vec<Value>, Box<Reply>),
}

impl Reply {
    pub fn error(code: i64, message: &str, data: Value) -> Self {
        Self::Error { code, message: message.to_string(), data }
    }
}

type Script = Box<dyn FnMut(&str, &Value) -> Reply + Send>;

/// A running fake engine. Every request received is in `log`.
pub struct FakeEngine {
    pub log: Arc<Mutex<Vec<(String, Value)>>>,
}

impl FakeEngine {
    /// Starts a fake engine driven by `script`, and a client connected to it.
    pub fn start(script: impl FnMut(&str, &Value) -> Reply + Send + 'static) -> (Client, FakeEngine) {
        let (client_wire, mut engine_wire) = Wire::pair();
        let log: Arc<Mutex<Vec<(String, Value)>>> = Arc::default();
        let mut script: Script = Box::new(script);
        let log_in = log.clone();
        tokio::spawn(async move {
            while let Some(line) = engine_wire.incoming.recv().await {
                let Ok(request) = serde_json::from_str::<Value>(&line) else { continue };
                let method = request["method"].as_str().unwrap_or_default().to_string();
                let params = request["params"].clone();
                log_in.lock().expect("log").push((method.clone(), params.clone()));
                let mut reply = script(&method, &params);
                loop {
                    match reply {
                        Reply::WithEvents(events, then) => {
                            for event in events {
                                let _ =
                                    engine_wire.outgoing.send(json!({"jsonrpc": "2.0", "method": "event", "params": event}).to_string());
                            }
                            reply = *then;
                        }
                        Reply::Result(result) => {
                            let _ = engine_wire.outgoing.send(json!({"jsonrpc": "2.0", "id": request["id"], "result": result}).to_string());
                            break;
                        }
                        Reply::Error { code, message, data } => {
                            let error = json!({"code": code, "message": message, "data": data});
                            let _ = engine_wire.outgoing.send(json!({"jsonrpc": "2.0", "id": request["id"], "error": error}).to_string());
                            break;
                        }
                    }
                }
            }
        });
        (Client::over(client_wire), FakeEngine { log })
    }

    /// The methods received, in order.
    pub fn methods(&self) -> Vec<String> {
        self.log.lock().expect("log").iter().map(|(m, _)| m.clone()).collect()
    }

    /// The answer to `rpc.hello`, as the engine 1.1.0 gives it, with the signing capability given.
    pub fn hello(signing: &str) -> Value {
        json!({
            "protocol": "1.1.0", "engine": {"name": "sherpa", "version": "0.0.0"}, "root": "/fake", "methods": [], "events": [],
            "reserved": {}, "capabilities": {"cancel": true, "progress": true, "versions": true, "signing": signing, "watchSeconds": 0}
        })
    }
}
