//! How {{ name }} prints: every line goes through here, so the three readers
//! of a command-line program are served in one place rather than at every
//! `println!`.
//!
//! - **A person at a terminal** sees `error:` in colour, unless the
//!   environment says otherwise: a non-empty `NO_COLOR` (https://no-color.org)
//!   first, then `CLICOLOR_FORCE` other than `0`, then `CLICOLOR=0`, then
//!   whether the stream is a terminal - the order clap's own help follows, so
//!   the program and its `--help` agree.
//! - **A pipe** that goes away early - `{{ name }} hello | head -0`, a pager
//!   quit on the first screen - is the ordinary end of a pipe, not a crash.
//!   `println!` panics there and exits with 101; a write here into a closed
//!   pipe is dropped, the rest of the run's output with it, and the run ends
//!   as it would have.
//! - **A person reading an error** gets what went wrong and, when the code
//!   that failed knows it, what to do about it, on a line of its own:
//!
//! ```text
//! error: cannot read `token`: No matching entry found in secure storage
//!   → store it first: `{{ name }} secret set token`
//! ```
//!
//! The crate denies `print!` and its kin (the lints at the top of `main.rs`),
//! so a new line cannot bypass this by accident.

use std::fmt::{self, Display};
use std::io::{IsTerminal, Write};
use std::sync::atomic::{AtomicBool, Ordering};

/// The reader of stdout has gone: nothing more is written there.
static GONE: AtomicBool = AtomicBool::new(false);

/// Writes `text` and a line break to stdout.
pub fn line(text: impl Display) {
    if GONE.load(Ordering::Relaxed) {
        return;
    }
    let mut stdout = std::io::stdout().lock();
    let written = writeln!(stdout, "{text}").and_then(|()| stdout.flush());
    if let Err(error) = written {
        // Nothing more goes to stdout either way. A reader that went away is
        // the expected end of `| head`; anything else - a full disk under a
        // redirect - is said once, so it does not pass in silence.
        GONE.store(true, Ordering::Relaxed);
        if !is_a_closed_pipe(&error) {
            diagnostic("warning: ", &format_args!("stopped writing to stdout - {error}"));
        }
    }
}

/// The error a run ends with: the whole chain of causes, then the recipe the
/// nearest [`Recipe`] in it carries.
pub fn error(error: &anyhow::Error) {
    diagnostic("error: ", &format_args!("{error:#}"));
    if let Some(recipe) = recipe_of(error) {
        diagnostic("", &format_args!("  → {recipe}"));
    }
}

fn diagnostic(prefix: &str, text: &dyn Display) {
    let painted = !prefix.is_empty() && colour(std::io::stderr().is_terminal(), &|name| std::env::var(name).ok());
    let prefix = if painted { format!("\x1b[1;31m{prefix}\x1b[0m") } else { prefix.to_string() };
    // Nothing is left to tell when stderr itself is gone: the exit code still
    // says how the run went.
    let mut stderr = std::io::stderr().lock();
    let _ = writeln!(stderr, "{prefix}{text}");
}

/// Whether to write colour to a stream that is or is not a terminal, by what
/// the environment says.
pub fn colour(terminal: bool, env: &dyn Fn(&str) -> Option<String>) -> bool {
    let set = |name: &str| env(name).filter(|value| !value.is_empty());
    if set("NO_COLOR").is_some() {
        return false;
    }
    if set("CLICOLOR_FORCE").is_some_and(|value| value != "0") {
        return true;
    }
    if set("CLICOLOR").is_some_and(|value| value == "0") {
        return false;
    }
    terminal
}

/// Whether a write failed because the reader of the pipe has gone.
fn is_a_closed_pipe(error: &std::io::Error) -> bool {
    // 232 and 109 are Windows' "the pipe is being closed" and "the pipe has
    // been ended"; the standard library reads both as BrokenPipe, and the
    // numbers stay in case a version reads one as something else.
    error.kind() == std::io::ErrorKind::BrokenPipe || matches!(error.raw_os_error(), Some(232 | 109))
}

/// An error and what to do about it: the command to run or the thing to
/// change that gets past it, said as an instruction.
#[derive(Debug)]
pub struct Recipe {
    error: anyhow::Error,
    then: String,
}

impl Display for Recipe {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.error)
    }
}

impl std::error::Error for Recipe {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        self.error.source()
    }
}

/// Attaches a recipe where an error is made:
/// `entry.get_password().context("reading the token").recipe("store it first")?`.
pub trait WithRecipe<T> {
    fn recipe(self, then: impl Into<String>) -> anyhow::Result<T>;
}

impl<T, E: Into<anyhow::Error>> WithRecipe<T> for Result<T, E> {
    fn recipe(self, then: impl Into<String>) -> anyhow::Result<T> {
        self.map_err(|error| anyhow::Error::new(Recipe { error: error.into(), then: then.into() }))
    }
}

/// The recipe nearest the top of an error's chain.
pub fn recipe_of(error: &anyhow::Error) -> Option<&str> {
    error.chain().find_map(|cause| cause.downcast_ref::<Recipe>()).map(|recipe| recipe.then.as_str())
}

#[cfg(test)]
mod tests {
    use super::*;
    use anyhow::{Context, anyhow};

    fn env<'a>(vars: &'a [(&'a str, &'a str)]) -> impl Fn(&str) -> Option<String> + 'a {
        move |name| vars.iter().find(|(key, _)| *key == name).map(|(_, value)| value.to_string())
    }

    #[test]
    fn colour_follows_the_terminal_unless_the_environment_says() {
        assert!(colour(true, &env(&[])));
        assert!(!colour(false, &env(&[])));
        assert!(!colour(true, &env(&[("NO_COLOR", "1")])));
        assert!(colour(false, &env(&[("CLICOLOR_FORCE", "1")])));
        assert!(!colour(true, &env(&[("CLICOLOR", "0")])));
        // NO_COLOR wins over a forced colour, and an empty one says nothing.
        assert!(!colour(true, &env(&[("NO_COLOR", "1"), ("CLICOLOR_FORCE", "1")])));
        assert!(colour(true, &env(&[("NO_COLOR", "")])));
        assert!(!colour(false, &env(&[("CLICOLOR_FORCE", "0")])));
    }

    #[test]
    fn a_recipe_is_found_under_the_context_around_it() {
        let failed: anyhow::Result<()> = Err(anyhow!("no such key")).recipe("store it first");
        let error = failed.context("cannot read `token`").unwrap_err();
        assert_eq!(recipe_of(&error), Some("store it first"));
        assert_eq!(format!("{error:#}"), "cannot read `token`: no such key");
    }

    #[test]
    fn an_error_without_a_recipe_has_none() {
        assert_eq!(recipe_of(&anyhow!("plain")), None);
    }
}
