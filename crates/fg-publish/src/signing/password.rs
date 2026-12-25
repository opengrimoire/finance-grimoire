//! Typing a password. It is never an argument of a command, and the terminal does not show it.

use std::io::{self, BufRead, Write};

use pkcs8::der::zeroize::Zeroizing;

use super::SigningError;

/// Shortest password for a new key.
const MINIMUM: usize = 12;

/// Asks for the password of a key that exists.
///
/// # Errors
///
/// Fails if the password cannot be read.
pub fn ask(question: &str) -> Result<Zeroizing<String>, SigningError> {
    type_hidden(question).map_err(SigningError::Input)
}

/// Asks twice for the password of a new key.
///
/// # Errors
///
/// Fails if the password cannot be read, is too short, or is not typed twice in the same way.
pub fn ask_new(question: &str) -> Result<Zeroizing<String>, SigningError> {
    let password = ask(question)?;
    if password.chars().count() < MINIMUM {
        return Err(SigningError::ShortPassword(MINIMUM));
    }
    if ask("The same password again")? != password {
        return Err(SigningError::OtherPassword);
    }
    Ok(password)
}

fn type_hidden(question: &str) -> io::Result<Zeroizing<String>> {
    eprint!("{question}: ");
    io::stderr().flush()?;
    let mut line = Zeroizing::new(String::new());
    let length = {
        let _hidden = terminal::hide()?;
        io::stdin().lock().read_line(&mut line)?
    };
    eprintln!();
    if length == 0 {
        return Err(io::ErrorKind::UnexpectedEof.into());
    }
    Ok(Zeroizing::new(
        line.trim_end_matches(['\r', '\n']).to_owned(),
    ))
}

#[cfg(unix)]
mod terminal {
    use std::io::{self, IsTerminal};

    use rustix::termios::{LocalModes, OptionalActions, Termios, tcgetattr, tcsetattr};

    /// Shows typed text again when it goes away.
    pub struct Hidden(Option<Termios>);

    /// Stops the terminal from showing typed text. Without a terminal, there is nothing to hide.
    pub fn hide() -> io::Result<Hidden> {
        let input = io::stdin();
        if !input.is_terminal() {
            return Ok(Hidden(None));
        }
        let before = tcgetattr(&input)?;
        let mut quiet = before.clone();
        quiet.local_modes.remove(LocalModes::ECHO);
        tcsetattr(&input, OptionalActions::Flush, &quiet)?;
        Ok(Hidden(Some(before)))
    }

    impl Drop for Hidden {
        fn drop(&mut self) {
            if let Some(before) = &self.0
                && let Err(error) = tcsetattr(io::stdin(), OptionalActions::Flush, before)
            {
                eprintln!("the terminal does not show typed text again: {error}. Run `stty echo`.");
            }
        }
    }
}

#[cfg(not(unix))]
mod terminal {
    use std::io::{self, IsTerminal};

    /// Nothing to undo.
    pub struct Hidden;

    /// Refuses a terminal, because this system would show the password.
    pub fn hide() -> io::Result<Hidden> {
        if io::stdin().is_terminal() {
            return Err(io::Error::new(
                io::ErrorKind::Unsupported,
                "type passwords on Linux or macOS",
            ));
        }
        Ok(Hidden)
    }
}
