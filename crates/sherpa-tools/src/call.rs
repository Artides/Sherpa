//! What a program is asked to do, and how it ended.

use std::collections::BTreeMap;
use std::fmt;
use std::time::Duration;

use serde::{Deserialize, Serialize};

/// One run of a program. Paths are relative to the runner's root, so a call is the same on every
/// machine and can be recorded and replayed.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct ToolCall {
    /// The program, found on `PATH` (no shell is involved).
    pub program: String,
    /// Its arguments, passed as they are.
    pub args: Vec<String>,
    /// The working folder, relative to the runner's root (`""` is the root).
    #[serde(default)]
    pub cwd: String,
    /// Variables added to the environment, sorted.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub env: BTreeMap<String, String>,
    /// How long the program may run.
    #[serde(with = "seconds")]
    pub timeout: Duration,
}

impl ToolCall {
    /// A call of `program` with `args` in the root folder, limited to `timeout`.
    pub fn new(
        program: impl Into<String>,
        args: impl IntoIterator<Item = impl Into<String>>,
        timeout: Duration,
    ) -> Self {
        Self {
            program: program.into(),
            args: args.into_iter().map(Into::into).collect(),
            cwd: String::new(),
            env: BTreeMap::new(),
            timeout,
        }
    }

    /// The same call in the folder `cwd`, relative to the root.
    #[must_use]
    pub fn in_folder(mut self, cwd: impl Into<String>) -> Self {
        self.cwd = cwd.into();
        self
    }

    /// The same call with one more environment variable.
    #[must_use]
    pub fn with_env(mut self, name: impl Into<String>, value: impl Into<String>) -> Self {
        self.env.insert(name.into(), value.into());
        self
    }
}

impl fmt::Display for ToolCall {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.program)?;
        for arg in &self.args {
            write!(f, " {arg}")?;
        }
        if !self.cwd.is_empty() {
            write!(f, " (in {})", self.cwd)?;
        }
        Ok(())
    }
}

/// How a program ended.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", tag = "kind", content = "value")]
pub enum Exit {
    /// It exited with this code.
    Code(i32),
    /// A signal ended it (not one the runner sent).
    Signal(i32),
    /// It ran past its time limit and the runner stopped it.
    TimedOut,
    /// A person cancelled and the runner stopped it.
    Cancelled,
}

impl Exit {
    /// Whether the program exited with code 0.
    #[must_use]
    pub const fn success(self) -> bool {
        matches!(self, Self::Code(0))
    }
}

/// What a program did.
#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct ToolOutcome {
    /// How it ended.
    pub exit: Exit,
    /// Everything it wrote to standard output, as text (invalid UTF-8 replaced).
    pub stdout: String,
    /// Everything it wrote to standard error, as text (invalid UTF-8 replaced).
    pub stderr: String,
}

mod seconds {
    use std::time::Duration;

    use serde::{Deserialize, Deserializer, Serializer};

    pub fn serialize<S: Serializer>(d: &Duration, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_u64(d.as_secs())
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Duration, D::Error> {
        u64::deserialize(d).map(Duration::from_secs)
    }
}
