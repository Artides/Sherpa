//! The person who gives an act, as git knows them (FS-REL-16).

use std::time::Duration;

use sherpa_base::{Cancel, Diagnostic};
use sherpa_tools::{ToolCall, ToolRunner};

use crate::{NO_AUTHOR, SignError};

/// A person as git gives them.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Author {
    /// The name.
    pub name: String,
    /// `name <email>`.
    pub ident: String,
}

impl Author {
    /// Parses the output of `git var GIT_AUTHOR_IDENT`: `name <email> <seconds> <offset>`.
    #[must_use]
    pub fn parse(line: &str) -> Option<Self> {
        let line = line.trim();
        let close = line.rfind('>')?;
        let ident = line[..=close].trim().to_owned();
        let open = ident.find('<')?;
        let name = ident[..open].trim().to_owned();
        let email = &ident[open + 1..ident.len() - 1];
        (!name.is_empty() && !email.trim().is_empty()).then_some(Self { name, ident })
    }
}

/// The person git names in the project at the runner's root (`git var GIT_AUTHOR_IDENT`). With no
/// identity the act is refused, `act/no-author`: nobody is guessed.
///
/// # Errors
///
/// [`SignError::Refused`] with `act/no-author` when git gives no identity or cannot run.
pub fn author(tools: &dyn ToolRunner, cancel: &Cancel) -> Result<Author, SignError> {
    let call = ToolCall::new("git", ["var", "GIT_AUTHOR_IDENT"], Duration::from_secs(30));
    let refused = || SignError::refused(Diagnostic::error(NO_AUTHOR));
    let outcome = tools.run(&call, cancel).map_err(|_| refused())?;
    if !outcome.exit.success() {
        return Err(refused());
    }
    Author::parse(&outcome.stdout).ok_or_else(refused)
}

#[cfg(test)]
mod tests {
    use super::*;

    // spec: FS-REL-16
    #[test]
    fn parses_git_ident() {
        let a = Author::parse("Ada Lovelace <ada@example.org> 1700000000 +0100\n");
        assert_eq!(
            a,
            Some(Author {
                name: "Ada Lovelace".into(),
                ident: "Ada Lovelace <ada@example.org>".into()
            })
        );
        assert_eq!(Author::parse(""), None);
        assert_eq!(Author::parse("<> 1 +0000"), None);
    }
}
