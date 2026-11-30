//! How lyrn prints, held through the real binary: a reader that goes away,
//! `--quiet`, colour by the environment, and an error with its recipe.

mod common;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Stdio;

use common::lyrn;

/// The cli form exported as a template, without its `cargo fetch`: the first
/// commit is what the tests watch, and a fetch would be minutes of network.
fn template_without_a_fetch(at: &Path) -> PathBuf {
    let template = at.join("template-cli");
    lyrn()
        .args(["template", "export", "cli", "--repo", "owner/template-cli", "--path"])
        .arg(&template)
        .assert()
        .success();
    let manifest = fs::read_to_string(template.join("template.toml")).unwrap();
    let kept: Vec<&str> = manifest.split("[[hooks]]").filter(|part| !part.contains("\"cargo\", \"fetch\"")).collect();
    fs::write(template.join("template.toml"), kept.join("[[hooks]]")).unwrap();
    template
}

/// The subjects of a repository's history, newest first.
fn subjects(root: &Path) -> String {
    let out = std::process::Command::new("git")
        .args(["log", "--format=%s"])
        .current_dir(root)
        .output()
        .unwrap();
    String::from_utf8_lossy(&out.stdout).into_owned()
}

/// `lyrn new ... | head -2`: the reader closes the pipe, and the run goes on
/// to its first commit rather than dying between two hooks with the files
/// written and nothing committed (wish 4219).
#[test]
fn a_reader_that_goes_away_costs_the_words_not_the_first_commit() {
    let dir = tempfile::tempdir().unwrap();
    let template = template_without_a_fetch(dir.path());
    let root = dir.path().join("demo-tool");
    // A process of its own rather than assert_cmd's, which reads stdout to
    // the end: here nobody does.
    let mut child = std::process::Command::new(env!("CARGO_BIN_EXE_lyrn"))
        .env("LYRN_HOME", concat!(env!("CARGO_TARGET_TMPDIR"), "/empty-lyrn-home"))
        .env("LYRN_TURNOUT", "no-such-turnout-lyrn-test")
        .env("LYRN_RIGGER", "no-such-rigger-lyrn-test")
        .env("GIT_AUTHOR_NAME", "Ada Lovelace")
        .env("GIT_AUTHOR_EMAIL", "ada@example.com")
        .env("GIT_COMMITTER_NAME", "Ada Lovelace")
        .env("GIT_COMMITTER_EMAIL", "ada@example.com")
        .args(["new", "demo-tool", "--yes", "--repo", "owner/demo-tool", "--template"])
        .arg(&template)
        .arg("--path")
        .arg(&root)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    // Gone before lyrn says much: every line after this is a write into a
    // closed pipe.
    drop(child.stdout.take());
    let output = child.wait_with_output().unwrap();
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{:?}\n{stderr}", output.status);
    assert!(!stderr.contains("panicked"), "{stderr}");
    assert!(!stderr.contains("stopped writing"), "a closed pipe is the reader's choice, not news:\n{stderr}");
    assert_eq!(subjects(&root).trim(), "feat: scaffold the project with lyrn");
}

/// `--quiet` keeps what was asked for: a run's steps and its advice go, a
/// dry run's tree and a listing stay.
#[test]
fn quiet_keeps_the_answer_and_drops_the_steps() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("demo");
    let loud = lyrn()
        .args(["new", "demo", "--yes", "--no-hooks", "--path"])
        .arg(&root)
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    assert!(String::from_utf8_lossy(&loud).contains("Created "), "{}", String::from_utf8_lossy(&loud));

    let root = dir.path().join("quiet");
    let quiet = lyrn()
        .args(["new", "quiet", "--yes", "--no-hooks", "--quiet", "--path"])
        .arg(&root)
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    assert_eq!(String::from_utf8_lossy(&quiet), "", "a quiet run that worked says nothing");
    assert!(root.join("package.json").is_file(), "and it did the work");

    let tree = lyrn()
        .args(["-q", "new", "tree", "--yes", "--no-hooks", "--dry-run", "--path"])
        .arg(dir.path().join("tree"))
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    assert!(String::from_utf8_lossy(&tree).contains("package.json"), "a dry run's tree is its answer");

    let forms = lyrn().args(["forms", "--quiet"]).assert().success().get_output().stdout.clone();
    assert!(String::from_utf8_lossy(&forms).contains("--with"), "a listing is its answer");
}

/// The error on one line and what gets past it on the next, for the ways a
/// run most often fails.
#[test]
fn an_error_says_what_to_do_about_it() {
    let dir = tempfile::tempdir().unwrap();
    let taken = dir.path().join("taken");
    fs::create_dir_all(&taken).unwrap();
    fs::write(taken.join("notes.txt"), "mine").unwrap();
    let plain = dir.path().join("plain");
    fs::create_dir_all(&plain).unwrap();

    let cases: Vec<(Vec<String>, &str, &str)> = vec![
        (
            vec!["status".into(), dir.path().join("nowhere").display().to_string()],
            "is not a directory",
            "inside the repository",
        ),
        (
            vec!["new".into(), "Demo App".into(), "--yes".into(), "--no-hooks".into()],
            "the name starts with `D`",
            "lowercase letters, digits and hyphens",
        ),
        (
            vec![
                "new".into(),
                "taken".into(),
                "--yes".into(),
                "--no-hooks".into(),
                "--path".into(),
                taken.display().to_string(),
            ],
            "already exists and is not empty",
            "`lyrn init`",
        ),
        (vec!["upgrade".into(), plain.display().to_string()], "has no lyrn.toml", "`lyrn adopt`"),
    ];
    for (args, what, recipe) in cases {
        let output = lyrn().env_remove("CLICOLOR_FORCE").args(&args).assert().failure().get_output().clone();
        let stderr = String::from_utf8_lossy(&output.stderr);
        let lines: Vec<&str> = stderr.lines().collect();
        let at = lines
            .iter()
            .position(|l| l.starts_with("error: "))
            .unwrap_or_else(|| panic!("{args:?}: no error line in\n{stderr}"));
        assert!(lines[at..].iter().any(|l| l.contains(what)), "{args:?}: not `{what}` in\n{stderr}");
        let then = lines[at..]
            .iter()
            .find(|l| l.starts_with("  → "))
            .unwrap_or_else(|| panic!("{args:?}: no recipe in\n{stderr}"));
        assert!(then.contains(recipe), "{args:?}: the recipe is not `{recipe}`:\n{stderr}");
        assert!(!stderr.contains('\x1b'), "{args:?}: colour into a pipe:\n{stderr}");
    }
}

/// Colour is the environment's to ask for and to refuse, in anstream's order.
#[test]
fn colour_is_forced_and_refused_by_the_environment() {
    let nowhere = tempfile::tempdir().unwrap().path().join("nowhere");
    let stderr = |env: &[(&str, &str)]| {
        // What the machine running the tests says about colour is not the
        // case under test.
        let mut command = lyrn();
        command.env_remove("NO_COLOR").env_remove("CLICOLOR").env_remove("CLICOLOR_FORCE");
        for (key, value) in env {
            command.env(key, value);
        }
        let output = command.arg("status").arg(&nowhere).assert().failure().get_output().clone();
        String::from_utf8_lossy(&output.stderr).into_owned()
    };
    let forced = stderr(&[("CLICOLOR_FORCE", "1")]);
    assert!(forced.contains("\x1b[31merror:\x1b[0m"), "{forced:?}");
    assert!(forced.contains("\x1b[36m→\x1b[0m"), "the recipe's mark too: {forced:?}");
    let refused = stderr(&[("CLICOLOR_FORCE", "1"), ("NO_COLOR", "1")]);
    assert!(!refused.contains('\x1b'), "NO_COLOR wins: {refused:?}");
}
