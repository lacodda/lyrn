//! `next`: the branch the next major version is made on, where there is one.
//!
//! What `main` releases has to be there too, and a commit there has to be
//! checked: both are easy to forget, and neither shows until the major version
//! goes out without a fix its users already had.

use super::{Finding, Git, Outcome, Repo, summary};
use crate::workflows::{self, Start};

const BRANCH: &str = "next";

pub fn check(repo: &Repo) -> Outcome {
    let Some(git) = &repo.git else {
        return Outcome::Skip("not a git repository".to_string());
    };
    let Some(next) = tip(git, BRANCH) else {
        return Outcome::Skip(format!("no `{BRANCH}` branch: one line of versions"));
    };
    let mut findings = Vec::new();
    findings.extend(unchecked(git, &next));
    let main = ["main", "master"].iter().find_map(|branch| tip(git, branch));
    if let Some(main) = &main {
        findings.extend(without_a_release(git, main, &next));
    }
    Outcome::from_findings(findings, || format!("`{BRANCH}` is checked on every push and has every release of `main`"))
}

/// The branch as the remote has it, or as this clone does.
fn tip(git: &Git, branch: &str) -> Option<String> {
    [format!("refs/remotes/origin/{branch}"), format!("refs/heads/{branch}")]
        .into_iter()
        .find(|name| git.run(&["rev-parse", "--verify", "--quiet", name]).is_some())
}

/// GitHub starts what the pushed commit carries, so the branch's own ci.yml is
/// the one to read.
fn unchecked(git: &Git, next: &str) -> Option<Finding> {
    let text = git.run(&["show", &format!("{next}:{}", summary::FILE)])?;
    let ci = workflows::parse(summary::FILE, text).ok()?;
    let Start::Not(reason) = ci.starts_on_push(BRANCH, None) else {
        return None;
    };
    Some(
        Finding::fail(format!("a commit on `{BRANCH}` is not checked: its {} {reason}", ci.name()))
            .fix(format!("on `{BRANCH}`: name it beside `main` under the push's `branches`")),
    )
}

/// The newest release of `main` that `next` does not have.
fn without_a_release(git: &Git, main: &str, next: &str) -> Option<Finding> {
    let tag = git.run(&["describe", "--tags", "--abbrev=0", "--match", "v[0-9]*", main])?;
    let tag = tag.trim();
    if git.run(&["merge-base", "--is-ancestor", tag, next]).is_some() {
        return None;
    }
    let count = git.run(&["rev-list", "--count", "--no-merges", &format!("{next}..{tag}")])?;
    let commits = match count.trim() {
        "1" => "1 commit".to_string(),
        n => format!("{n} commits"),
    };
    Some(
        Finding::warn(format!(
            "`{BRANCH}` does not have {tag}: {commits} of `main` would be missing from the next major version"
        ))
        .fix(format!("on `{BRANCH}`: `git merge main`, after every release of `main`")),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    fn git(root: &Path, args: &[&str]) {
        let status = std::process::Command::new("git")
            .args(["-c", "user.name=Test", "-c", "user.email=test@example.com"])
            .args(args)
            .current_dir(root)
            .output()
            .unwrap();
        assert!(status.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&status.stderr));
    }

    fn commit(root: &Path, file: &str, text: &str) {
        let path = root.join(file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
        git(root, &["add", "."]);
        git(root, &["commit", "--quiet", "-m", file]);
    }

    fn said(root: &Path) -> Outcome {
        check(&Repo::read(root))
    }

    fn found(outcome: Outcome) -> Vec<String> {
        match outcome {
            Outcome::Found(findings) => findings.into_iter().map(|f| f.what).collect(),
            _ => Vec::new(),
        }
    }

    #[test]
    fn a_release_of_main_and_a_push_that_starts_nothing_are_named() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let ci = "on:\n  push:\n    branches: [main]\njobs: {}\n";
        git(root, &["init", "--quiet", "--initial-branch=main"]);
        commit(root, ".github/workflows/ci.yml", ci);
        assert!(matches!(said(root), Outcome::Skip(_)), "one line of versions has nothing to look at");

        git(root, &["branch", "next"]);
        commit(root, "fix.txt", "one");
        // Work on main alone is not a release yet.
        let first = found(said(root));
        assert_eq!(first.len(), 1, "{first:?}");
        assert!(
            first[0].starts_with("a commit on `next` is not checked: its ci.yml starts on pushes to main"),
            "{first:?}"
        );

        git(root, &["tag", "-a", "v1.0.1", "-m", "v1.0.1"]);
        git(root, &["checkout", "--quiet", "next"]);
        commit(root, ".github/workflows/ci.yml", &ci.replace("[main]", "[main, next]"));
        assert_eq!(
            found(said(root)),
            ["`next` does not have v1.0.1: 1 commit of `main` would be missing from the next major version"]
        );

        git(root, &["merge", "--quiet", "--no-edit", "main"]);
        assert!(matches!(said(root), Outcome::Pass(_)));
    }
}
