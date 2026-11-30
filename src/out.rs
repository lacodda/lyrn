//! How lyrn prints: for a person at a terminal, for a pipe or a log, and for a
//! script.
//!
//! Every line lyrn writes goes through here, so the three readers are served
//! in one place rather than at three hundred `println!`s:
//!
//! - **A person at a terminal** - the marks of a report (`✓`, `✗`, `!`, `→`)
//!   and the `error:` and `warning:` that open a diagnostic are in colour,
//!   where the stream is a terminal and the environment does not say
//!   otherwise (see [`colour`]).
//! - **A pipe or a log** - the same lines without colour. A reader that goes
//!   away early (`lyrn new app | head -2`) costs the rest of what lyrn says and
//!   never the work: a write into a closed pipe is dropped, and the generation
//!   goes on to its first commit. `println!` would panic there, between two
//!   hooks, and leave a half-made repository behind.
//! - **A script** - `--quiet` keeps what was asked for and what went wrong:
//!   the steps of a run and the advice after it are dropped, a command's
//!   answer - a report, a listing, a dry run's tree - is printed, and errors
//!   and warnings always are. A command that prints data takes `--json`, and
//!   then stdout carries one document and nothing else.
//!
//! The crate denies `print!` and its kin (the lints at the top of `main.rs`),
//! so a new line cannot bypass the readers by accident.

use std::fmt::Display;
use std::io::{IsTerminal, Write};
use std::sync::atomic::{AtomicBool, Ordering};

/// What a line is, which decides whether `--quiet` keeps it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// What the command was asked for: a report, a listing, a tree.
    Answer,
    /// What a run says about itself as it goes, and what to do after it.
    Step,
}

static QUIET: AtomicBool = AtomicBool::new(false);
static COLOUR_OUT: AtomicBool = AtomicBool::new(false);
static COLOUR_ERR: AtomicBool = AtomicBool::new(false);
/// The reader of stdout has gone: nothing more is written there.
static GONE: AtomicBool = AtomicBool::new(false);
/// A write to stdout failed for a reason other than a closed pipe, and that
/// has been said once on stderr.
static FAILED_SAID: AtomicBool = AtomicBool::new(false);

/// Fixes this run's readers, right after the command line is parsed and
/// before anything prints. Hands the colour decision to `console`, which
/// paints dialoguer's prompts, so a prompt and a report agree.
pub fn init(quiet: bool) {
    let env = |name: &str| std::env::var(name).ok();
    QUIET.store(quiet, Ordering::Relaxed);
    COLOUR_OUT.store(colour(std::io::stdout().is_terminal(), &env), Ordering::Relaxed);
    COLOUR_ERR.store(colour(std::io::stderr().is_terminal(), &env), Ordering::Relaxed);
    dialoguer::console::set_colors_enabled(COLOUR_OUT.load(Ordering::Relaxed));
    dialoguer::console::set_colors_enabled_stderr(COLOUR_ERR.load(Ordering::Relaxed));
}

/// Whether `--quiet` was given.
pub fn quiet() -> bool {
    QUIET.load(Ordering::Relaxed)
}

/// Whether to write colour to a stream.
///
/// The order is anstream's, which clap's own help and errors follow, so lyrn
/// and its `--help` agree: a non-empty `NO_COLOR` (https://no-color.org)
/// first, then `CLICOLOR_FORCE` other than `0`, then `CLICOLOR=0`, then
/// whether the stream is a terminal. The same order as kasl's.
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

/// Writes `text` and a line break to stdout, unless `--quiet` drops it.
pub fn line(kind: Kind, text: &dyn Display) {
    part(kind, &format_args!("{text}\n"));
}

/// Writes `text` to stdout with no line break - the start of a line a step
/// finishes later - and flushes it, so the person sees it before the wait.
pub fn part(kind: Kind, text: &dyn Display) {
    if kind == Kind::Step && quiet() {
        return;
    }
    if GONE.load(Ordering::Relaxed) {
        return;
    }
    let text = text.to_string();
    let text = if COLOUR_OUT.load(Ordering::Relaxed) { paint(&text) } else { text };
    let mut stdout = std::io::stdout().lock();
    let written = stdout.write_all(text.as_bytes()).and_then(|()| stdout.flush());
    if let Err(error) = written {
        lost(&error);
    }
}

/// A warning: on stderr, whatever `--quiet` says, opened by `warning:`.
pub fn warning(text: &dyn Display) {
    diagnostic("warning: ", text);
}

/// The error a run failed with, and what to do about it when the error says.
pub fn error(text: &dyn Display, recipe: Option<&str>) {
    diagnostic("error: ", text);
    if let Some(recipe) = recipe {
        diagnostic("", &format_args!("  → {recipe}"));
    }
}

/// A line on stderr beside the output: what a run says about itself rather
/// than about what was asked, so a pipe reading stdout never receives it.
pub fn aside(text: &dyn Display) {
    diagnostic("", text);
}

fn diagnostic(prefix: &str, text: &dyn Display) {
    let text = format!("{prefix}{text}\n");
    let text = if COLOUR_ERR.load(Ordering::Relaxed) { paint(&text) } else { text };
    // Nothing is left to tell when stderr itself is gone: the exit code
    // still says how the run went.
    let mut stderr = std::io::stderr().lock();
    let _ = stderr.write_all(text.as_bytes()).and_then(|()| stderr.flush());
}

/// Prints `value` as the run's one JSON document on stdout.
pub fn json(value: &impl serde::Serialize) -> Result<(), Box<dyn std::error::Error>> {
    let text = serde_json::to_string_pretty(value)?;
    raw(&format!("{text}\n"));
    Ok(())
}

/// Writes text a program reads - a JSON document, a completion script - as
/// it is: never painted, whatever the terminal, and kept by `--quiet`.
pub fn raw(text: &str) {
    if GONE.load(Ordering::Relaxed) {
        return;
    }
    let mut stdout = std::io::stdout().lock();
    let written = stdout.write_all(text.as_bytes()).and_then(|()| stdout.flush());
    if let Err(error) = written {
        lost(&error);
    }
}

/// A write to stdout that failed: a reader that went away is the expected
/// end of `| head`, and anything else is said once, so a full disk under a
/// redirect does not pass in silence.
fn lost(error: &std::io::Error) {
    GONE.store(true, Ordering::Relaxed);
    if is_a_closed_pipe(error) || FAILED_SAID.swap(true, Ordering::Relaxed) {
        return;
    }
    aside(&format_args!("lyrn: stopped writing to stdout - {error}; the run goes on"));
}

/// Whether a write failed because the reader of the pipe has gone.
pub fn is_a_closed_pipe(error: &std::io::Error) -> bool {
    // 232 and 109 are Windows' "the pipe is being closed" and "the pipe has
    // been ended"; the standard library reads both as BrokenPipe, and the
    // numbers stay in case a version reads one as something else.
    error.kind() == std::io::ErrorKind::BrokenPipe || matches!(error.raw_os_error(), Some(232 | 109))
}

const RED: &str = "\x1b[31m";
const GREEN: &str = "\x1b[32m";
const YELLOW: &str = "\x1b[33m";
const CYAN: &str = "\x1b[36m";
const BOLD: &str = "\x1b[1m";
const RESET: &str = "\x1b[0m";

/// The colours of a text: the mark a line of a report opens with, the word a
/// diagnostic opens with, and the heading a report opens with. Only the
/// opening of a line is read - a `✗` inside a sentence is a word of it.
pub fn paint(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 16);
    for line in text.split_inclusive('\n') {
        out.push_str(&paint_line(line));
    }
    out
}

fn paint_line(line: &str) -> String {
    let indent = line.len() - line.trim_start_matches(' ').len();
    let (lead, rest) = line.split_at(indent);
    for (word, colour) in [("error:", RED), ("warning:", YELLOW)] {
        if indent == 0
            && let Some(after) = rest.strip_prefix(word)
        {
            return format!("{BOLD}{colour}{word}{RESET}{after}");
        }
    }
    let mut chars = rest.chars();
    let mark = chars.next();
    let spaced = chars.next() == Some(' ');
    let colour = match mark {
        Some('✓') if spaced => Some(GREEN),
        Some('✗') if spaced => Some(RED),
        Some('!') if spaced => Some(YELLOW),
        Some('→') if spaced => Some(CYAN),
        _ => None,
    };
    if let (Some(mark), Some(colour)) = (mark, colour) {
        let after = &rest[mark.len_utf8()..];
        return format!("{lead}{colour}{mark}{RESET}{after}");
    }
    // `lyrn doctor: ~/app` - the heading a report opens with.
    if indent == 0
        && let Some(heading) = rest.strip_prefix("lyrn ")
        && let Some((command, _)) = heading.split_once(':')
        && !command.is_empty()
        && command.chars().all(|c| c.is_ascii_lowercase() || c == ' ' || c == '-')
    {
        let end = "lyrn ".len() + command.len() + 1;
        return format!("{BOLD}{}{RESET}{}", &rest[..end], &rest[end..]);
    }
    line.to_string()
}

/// A line of what the command was asked for: a report, a listing, a tree.
/// `--quiet` keeps it.
macro_rules! say {
    () => {
        $crate::out::line($crate::out::Kind::Answer, &"")
    };
    ($($arg:tt)*) => {
        $crate::out::line($crate::out::Kind::Answer, &format_args!($($arg)*))
    };
}

/// Text of the answer with no line break added: a report built whole, which
/// ends in its own. `--quiet` keeps it.
macro_rules! say_part {
    ($($arg:tt)*) => {
        $crate::out::part($crate::out::Kind::Answer, &format_args!($($arg)*))
    };
}

/// A line a run says about itself as it goes, or of the advice after it.
/// `--quiet` drops it.
macro_rules! step {
    () => {
        $crate::out::line($crate::out::Kind::Step, &"")
    };
    ($($arg:tt)*) => {
        $crate::out::line($crate::out::Kind::Step, &format_args!($($arg)*))
    };
}

/// The start of a step's line, finished later by `step!`: `pnpm install... `
/// and then `done`. `--quiet` drops both halves.
macro_rules! step_part {
    ($($arg:tt)*) => {
        $crate::out::part($crate::out::Kind::Step, &format_args!($($arg)*))
    };
}

/// A warning on stderr, whatever `--quiet` says: `warning: ...`.
macro_rules! warn {
    ($($arg:tt)*) => {
        $crate::out::warning(&format_args!($($arg)*))
    };
}

/// A line on stderr beside the output, whatever `--quiet` says.
macro_rules! aside {
    ($($arg:tt)*) => {
        $crate::out::aside(&format_args!($($arg)*))
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    fn env<'a>(pairs: &'a [(&'a str, &'a str)]) -> impl Fn(&str) -> Option<String> + 'a {
        move |name| pairs.iter().find(|(k, _)| *k == name).map(|(_, v)| v.to_string())
    }

    #[test]
    fn colour_follows_no_color_then_the_force_then_the_terminal() {
        assert!(colour(true, &env(&[])));
        assert!(!colour(false, &env(&[])));
        assert!(!colour(true, &env(&[("NO_COLOR", "1")])));
        assert!(colour(true, &env(&[("NO_COLOR", "")])), "an empty NO_COLOR asks for nothing");
        assert!(!colour(true, &env(&[("NO_COLOR", "1"), ("CLICOLOR_FORCE", "1")])), "NO_COLOR wins");
        assert!(colour(false, &env(&[("CLICOLOR_FORCE", "1")])));
        assert!(!colour(false, &env(&[("CLICOLOR_FORCE", "0")])));
        assert!(!colour(true, &env(&[("CLICOLOR", "0")])));
    }

    #[test]
    fn only_the_opening_of_a_line_is_painted() {
        assert_eq!(paint("✓ readme    holds\n"), format!("{GREEN}✓{RESET} readme    holds\n"));
        assert_eq!(paint("    ✗ b\n"), format!("    {RED}✗{RESET} b\n"));
        assert_eq!(paint("      → do this\n"), format!("      {CYAN}→{RESET} do this\n"));
        assert_eq!(paint("! node\n"), format!("{YELLOW}!{RESET} node\n"));
        assert_eq!(paint("error: no\n"), format!("{BOLD}{RED}error:{RESET} no\n"));
        assert_eq!(paint("lyrn doctor: ~/app\n"), format!("{BOLD}lyrn doctor:{RESET} ~/app\n"));
        assert_eq!(paint("a ✗ inside\n"), "a ✗ inside\n");
        assert_eq!(paint("!important\n"), "!important\n", "a mark is followed by a space");
        assert_eq!(paint("lyrn 2.23.0: a version, not a heading\n"), "lyrn 2.23.0: a version, not a heading\n");
        assert_eq!(
            paint("  error: indented is a word of a sentence\n"),
            "  error: indented is a word of a sentence\n"
        );
    }

    #[test]
    fn a_closed_pipe_is_told_from_other_failures() {
        assert!(is_a_closed_pipe(&std::io::Error::from(std::io::ErrorKind::BrokenPipe)));
        assert!(is_a_closed_pipe(&std::io::Error::from_raw_os_error(232)));
        assert!(!is_a_closed_pipe(&std::io::Error::from(std::io::ErrorKind::StorageFull)));
    }
}
