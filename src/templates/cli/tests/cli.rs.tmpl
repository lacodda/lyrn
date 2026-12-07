//! Tests that run the built binary, the way a user does.
//!
//! Unit tests check that a function is right; these check that the command is
//! there, spelled the way the docs say, and exits with the code a script would
//! branch on.

use assert_cmd::Command;
use predicates::prelude::*;

fn bin() -> Command {
    Command::cargo_bin("{{ name }}").unwrap()
}

#[test]
fn greets_by_default() {
    bin().arg("hello").assert().success().stdout(predicate::str::contains("Hello, world!"));
}

#[test]
fn greets_by_name() {
    bin().args(["hello", "friend"]).assert().success().stdout(predicate::str::contains("Hello, friend!"));
}

/// What went wrong, then what to do about it, on a line of its own.
#[test]
fn a_failure_says_what_to_do_about_it() {
    let what = predicate::str::starts_with("error: there is nobody to greet");
    let then = predicate::str::contains("\n  → pass a name");
    bin().args(["hello", "  "]).env("NO_COLOR", "1").assert().failure().stderr(what.and(then));
}

/// Colour is the terminal's to want and the environment's to refuse: forced
/// by `CLICOLOR_FORCE`, and refused by `NO_COLOR` whatever else is set.
#[test]
fn colour_is_forced_and_refused_by_the_environment() {
    let forced = bin().args(["hello", "  "]).env_remove("NO_COLOR").env("CLICOLOR_FORCE", "1").assert().failure();
    let said = String::from_utf8_lossy(&forced.get_output().stderr).into_owned();
    assert!(said.contains("\x1b["), "CLICOLOR_FORCE=1 left `error:` plain: {said:?}");
    let refused = bin().args(["hello", "  "]).env("NO_COLOR", "1").env("CLICOLOR_FORCE", "1").assert().failure();
    let said = String::from_utf8_lossy(&refused.get_output().stderr).into_owned();
    assert!(!said.contains('\x1b'), "NO_COLOR=1 was painted over: {said:?}");
}

/// A reader that goes away early - `{{ name }} hello | head -0`, a pager quit
/// on its first screen - is the ordinary end of a pipe. `println!` panics
/// there and the run exits with 101, which a script reads as a crash. The
/// pipe is closed before the program starts, so its first write meets the
/// closed end whatever the timing, on every system.
#[test]
fn a_closed_pipe_ends_the_run_as_it_would_have() {
    let (reader, writer) = std::io::pipe().unwrap();
    drop(reader);
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_{{ name }}")).arg("hello").stdout(writer).output().unwrap();
    let said = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(0), "a closed pipe ended the run with {:?}: {said}", out.status);
    assert!(!said.contains("panicked"), "{said}");
}

#[test]
fn reports_its_version() {
    bin().arg("--version").assert().success().stdout(predicate::str::contains(env!("CARGO_PKG_VERSION")));
}

#[test]
fn an_unknown_command_fails_rather_than_doing_nothing() {
    bin().arg("nonesuch").assert().failure();
}
