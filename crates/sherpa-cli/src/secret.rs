//! `target.secret --prompt` on the command line (13-targets-release.md FS-REL-12): the person's
//! terminal, read without echo, and the operating system's credential store, behind the
//! protocol's [`Terminal`] and [`SecretStore`] so tests use stand-ins. The value goes from the
//! terminal to the store and nowhere else: it is never an argument of a program, never written
//! under the project and never printed.

use std::io::{BufRead as _, IsTerminal as _, Write as _};

use sherpa_protocol::dispatch::{SecretStore, Terminal};

/// The process's standard input and error, when standard input is a terminal.
#[derive(Debug, Default, Clone, Copy)]
pub struct Tty;

impl Terminal for Tty {
    fn is_terminal(&self) -> bool {
        std::io::stdin().is_terminal()
    }

    fn read_hidden(&self, prompt: &str) -> std::io::Result<String> {
        let stdin = std::io::stdin();
        let mut err = std::io::stderr();
        err.write_all(prompt.as_bytes())?;
        err.flush()?;
        let echoing = rustix::termios::tcgetattr(&stdin)?;
        let mut silent = echoing.clone();
        silent.local_modes.remove(rustix::termios::LocalModes::ECHO);
        rustix::termios::tcsetattr(&stdin, rustix::termios::OptionalActions::Now, &silent)?;
        let mut line = String::new();
        let read = stdin.lock().read_line(&mut line);
        // The echo comes back whatever the read did.
        let restored =
            rustix::termios::tcsetattr(&stdin, rustix::termios::OptionalActions::Now, &echoing);
        err.write_all(b"\n")?;
        read?;
        restored?;
        let end = line.trim_end_matches(['\n', '\r']).len();
        line.truncate(end);
        Ok(line)
    }
}

/// The macOS keychain, through its command-line tool `security`. The item is written by a
/// command given on the tool's standard input (`security -i`), so the value is never an argument
/// any process listing shows; `-T ""` leaves the item's trusted applications empty, so every later
/// read asks the person (decision 0141).
#[derive(Debug, Default, Clone, Copy)]
pub struct Keychain;

/// `text` as one quoted word of `security -i`'s command line.
fn quoted(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for c in text.chars() {
        if matches!(c, '"' | '\\') {
            out.push('\\');
        }
        out.push(c);
    }
    out.push('"');
    out
}

/// The command that stores `value` as the item `service`/`account`, replacing one there.
#[must_use]
pub fn store_command(service: &str, account: &str, value: &str) -> String {
    format!(
        "add-generic-password -U -s {} -a {} -T \"\" -w {}\n",
        quoted(service),
        quoted(account),
        quoted(value)
    )
}

impl SecretStore for Keychain {
    fn store(&self, service: &str, account: &str, value: &str) -> Result<(), String> {
        if !cfg!(target_os = "macos") {
            return Err("this system has no credential store the engine supports".to_owned());
        }
        if [service, account, value]
            .iter()
            .any(|t| t.contains(['\n', '\r']))
        {
            return Err("a line end cannot be stored".to_owned());
        }
        let mut child = std::process::Command::new("security")
            .arg("-i")
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::piped())
            .spawn()
            .map_err(|e| format!("security could not start: {e}"))?;
        {
            let Some(mut input) = child.stdin.take() else {
                return Err("security took no input".to_owned());
            };
            input
                .write_all(store_command(service, account, value).as_bytes())
                .map_err(|e| format!("security took no input: {e}"))?;
        }
        let out = child
            .wait_with_output()
            .map_err(|e| format!("security did not end: {e}"))?;
        // `security -i` exits 0 even when a command fails; a failed command says so on standard
        // error, which is not repeated here in case it echoes what it was given.
        if out.status.success() && out.stderr.is_empty() {
            Ok(())
        } else {
            Err(format!(
                "the keychain refused the item (security exited {})",
                out.status.code().unwrap_or(-1)
            ))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::store_command;

    #[test]
    fn the_command_quotes_every_word() {
        assert_eq!(
            store_command("sherpa.abc", "android.keystorePassword", r#"a "b" \c"#),
            "add-generic-password -U -s \"sherpa.abc\" -a \"android.keystorePassword\" -T \"\" -w \"a \\\"b\\\" \\\\c\"\n"
        );
    }
}
