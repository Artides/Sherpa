//! Errors as cel-js throws them: a code (the engine maps it to its text) and a message whose first line carries the facts.
//! An error without a code is one JavaScript itself throws; an engine error's message is the engine's text already.

#[derive(Debug, Clone)]
pub struct CelErr {
    pub code: Option<&'static str>,
    pub message: String,
    /// The engine's own `CelError`: its message is shown as it is.
    pub engine: bool,
}

impl CelErr {
    pub fn coded(code: &'static str, message: impl Into<String>) -> CelErr {
        CelErr {
            code: Some(code),
            message: message.into(),
            engine: false,
        }
    }
    /// An error JavaScript throws (a `TypeError`, a `RangeError`): no code, so the engine's fallback text.
    pub fn js(message: impl Into<String>) -> CelErr {
        CelErr {
            code: None,
            message: message.into(),
            engine: false,
        }
    }
    pub fn engine(message: impl Into<String>) -> CelErr {
        CelErr {
            code: None,
            message: message.into(),
            engine: true,
        }
    }
}
