//! A template from a GitHub repository, at a tag whose CI passed.
//!
//! The order is what makes the check mean something. The tag is resolved to a
//! commit first; the CI is asked about that commit, not about the tag's name;
//! and the clone is held to the same commit. A tag moved between the question
//! and the clone is a refusal, so the files a project is generated from are
//! always the files the CI built.

use std::error::Error;
use std::path::Path;
use std::process::Command as Process;
use std::time::Duration;

use serde_json::Value;

use super::{Origin, Template, load_dir};
use crate::fail::{Recipe, could_not_start};

/// Where repositories are cloned from.
const GITHUB: &str = "https://github.com";
/// Where the CI of a commit is asked about.
const GITHUB_API: &str = "https://api.github.com";

/// The base both are read from. The variables exist for the tests, which
/// stand a local repository and a local API in for GitHub's; nothing else
/// should need them.
pub fn git_base() -> String {
    std::env::var("LYRN_GITHUB_GIT").unwrap_or_else(|_| GITHUB.to_string())
}

/// `owner/name` of a repository by its remote: GitHub's over HTTPS or SSH,
/// or one under the base the tests stand in for GitHub.
pub fn slug_of(url: &str) -> Option<String> {
    if let Some(slug) = crate::repo::github_repo(url) {
        return Some(slug);
    }
    let base = git_base();
    if base == GITHUB {
        return None;
    }
    let posix = |s: &str| s.replace('\\', "/");
    let rest = posix(url).strip_prefix(posix(&base).trim_end_matches('/'))?.trim_matches('/').to_string();
    let rest = rest.strip_suffix(".git").unwrap_or(&rest);
    let (owner, name) = rest.split_once('/')?;
    (!owner.is_empty() && !name.is_empty() && !name.contains('/')).then(|| format!("{owner}/{name}"))
}

fn api_base() -> String {
    std::env::var("LYRN_GITHUB_API").unwrap_or_else(|_| GITHUB_API.to_string())
}

/// Fetch `owner/repo` at `tag`, if the tag's commit passed its CI.
pub fn fetch(owner: &str, repo: &str, tag: &str) -> Result<Template, Box<dyn Error>> {
    let name = format!("{owner}/{repo}");
    let url = format!("{}/{owner}/{repo}.git", git_base().trim_end_matches('/'));

    let tags = remote_tags(&url, &name)?;
    let commit = tags.iter().find(|t| t.name == tag).map(|t| t.commit.clone()).ok_or_else(|| {
        let newest: Vec<&str> = tags.iter().take(5).map(|t| t.name.as_str()).collect();
        if newest.is_empty() {
            Recipe::boxed(
                format!("`{name}` has no tags; a template is used at a tag, so its CI can be asked about exactly those files"),
                "tag a commit of it whose CI passed",
            )
        } else {
            format!("`{name}` has no tag `{tag}` (its newest: {})", newest.join(", ")).into()
        }
    })?;

    ci(&name, &commit)?.require(&name, tag, &commit)?;

    let checkout = tempfile::Builder::new().prefix("lyrn-template-").tempdir()?;
    let dir = checkout.path().join("checkout");
    clone(&url, tag, &dir)?;
    let cloned = git_output(&dir, &["rev-parse", "HEAD"])?;
    if cloned != commit {
        return Err(Recipe::boxed(
            format!(
                "the tag `{tag}` of `{name}` moved while lyrn was reading it ({} became {}); nothing was generated",
                short(&commit),
                short(&cloned)
            ),
            "run again",
        ));
    }

    // Read whole into memory here: the checkout is gone when this returns.
    load_dir(
        &dir,
        Origin::GitHub {
            repo: name,
            tag: tag.to_string(),
            commit,
        },
    )
}

pub fn short(commit: &str) -> &str {
    &commit[..commit.len().min(12)]
}

/// A tag passed over on the way to the newest one whose CI passed, and why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PassedOver {
    pub tag: String,
    pub why: String,
}

/// The newest tag of a repository past `after` whose CI passed, if one did,
/// and the newer ones that did not.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Newest {
    pub tag: Option<RemoteTag>,
    pub passed_over: Vec<PassedOver>,
}

/// The newest tag of `owner/repo` after `after`, by version, whose commit
/// passed its CI. Tags are asked about newest first and the asking stops at
/// the first green one: a tag whose CI is red is not a release, and the one
/// below it still is.
pub fn newest_green_after(owner: &str, repo: &str, after: &str) -> Result<Newest, Box<dyn Error>> {
    let name = format!("{owner}/{repo}");
    let url = format!("{}/{owner}/{repo}.git", git_base().trim_end_matches('/'));
    let mut tags = remote_tags(&url, &name)?;
    tags.retain(|t| crate::registries::version_cmp(&t.name, after).is_gt());
    tags.sort_by(|a, b| crate::registries::version_cmp(&b.name, &a.name));
    let mut passed_over = Vec::new();
    for tag in tags {
        let why = match ci(&name, &tag.commit)? {
            Verdict::Green => return Ok(Newest { tag: Some(tag), passed_over }),
            Verdict::NoCi => "no CI result on its commit".to_string(),
            Verdict::Running(names) => format!("its CI is still running ({})", names.join(", ")),
            Verdict::Failed(names) => format!("its CI failed: {}", names.join(", ")),
        };
        passed_over.push(PassedOver { tag: tag.name, why });
    }
    Ok(Newest { tag: None, passed_over })
}

/// The template `owner/repo` at each of `revisions` - a commit, and the tag
/// it is recorded under - read from one clone of the repository.
///
/// Each is checked out by its commit, never by its tag: the commit is what a
/// project was generated from, or what the CI was asked about. A tag given as
/// `held` has to point at its commit still, as when a project is generated: a
/// tag moved since would make `lyrn.toml` name files nobody built.
pub fn read_at(owner: &str, repo: &str, revisions: &[Revision<'_>]) -> Result<Vec<Template>, Box<dyn Error>> {
    let name = format!("{owner}/{repo}");
    let url = format!("{}/{owner}/{repo}.git", git_base().trim_end_matches('/'));
    let checkout = tempfile::Builder::new().prefix("lyrn-template-").tempdir()?;
    let dir = checkout.path().join("clone");
    let output = git()
        .args(["clone", "--quiet", "--no-checkout", "--config", "core.autocrlf=false", &url])
        .arg(&dir)
        .output()
        .map_err(|e| could_not_start("git", e))?;
    if !output.status.success() {
        return Err(format!("could not clone `{name}`: {}", String::from_utf8_lossy(&output.stderr).trim()).into());
    }

    let mut templates = Vec::new();
    for revision in revisions {
        if git_output(&dir, &["cat-file", "-e", &format!("{}^{{commit}}", revision.commit)]).is_err() {
            return Err(format!(
                "`{name}` no longer has the commit {} that {} was: its history was rewritten, and there is nothing to read it at",
                short(revision.commit),
                revision.tag
            )
            .into());
        }
        if revision.held {
            let now = git_output(&dir, &["rev-parse", &format!("refs/tags/{}^{{commit}}", revision.tag)]).unwrap_or_default();
            if now != revision.commit {
                return Err(Recipe::boxed(
                    format!(
                        "the tag `{}` of `{name}` moved while lyrn was reading it ({} became {}); nothing was written",
                        revision.tag,
                        short(revision.commit),
                        short(&now)
                    ),
                    "run again",
                ));
            }
        }
        git_output(&dir, &["-c", "advice.detachedHead=false", "checkout", "--quiet", "--force", revision.commit])?;
        // Read whole into memory: the next revision is checked out over it.
        templates.push(load_dir(
            &dir,
            Origin::GitHub {
                repo: name.clone(),
                tag: revision.tag.to_string(),
                commit: revision.commit.to_string(),
            },
        )?);
    }
    Ok(templates)
}

/// One revision of a template to read: the commit, the tag it goes by, and
/// whether that tag must still point at it.
pub struct Revision<'a> {
    pub commit: &'a str,
    pub tag: &'a str,
    pub held: bool,
}

/// A tag and the commit it points at.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemoteTag {
    pub name: String,
    pub commit: String,
}

fn remote_tags(url: &str, name: &str) -> Result<Vec<RemoteTag>, Box<dyn Error>> {
    let output = git()
        .args(["ls-remote", "--tags", "--sort=-version:refname", url])
        .output()
        .map_err(|e| could_not_start("git", e))?;
    if !output.status.success() {
        return Err(format!("could not read `{name}` from GitHub: {}", String::from_utf8_lossy(&output.stderr).trim()).into());
    }
    Ok(parse_tags(&String::from_utf8_lossy(&output.stdout)))
}

/// Read `git ls-remote --tags`: one `<commit>\trefs/tags/<name>` per line,
/// and for an annotated tag a second, `^{}`, line with the commit it points
/// at. The peeled line wins - the first names the tag object, which no CI
/// has ever run on.
pub fn parse_tags(listing: &str) -> Vec<RemoteTag> {
    let mut tags: Vec<RemoteTag> = Vec::new();
    for line in listing.lines() {
        let Some((commit, reference)) = line.split_once('\t') else { continue };
        let Some(name) = reference.strip_prefix("refs/tags/") else { continue };
        match name.strip_suffix("^{}") {
            Some(name) => match tags.iter_mut().find(|t| t.name == name) {
                Some(tag) => tag.commit = commit.to_string(),
                None => tags.push(RemoteTag {
                    name: name.to_string(),
                    commit: commit.to_string(),
                }),
            },
            None if tags.iter().any(|t| t.name == name) => {}
            None => tags.push(RemoteTag {
                name: name.to_string(),
                commit: commit.to_string(),
            }),
        }
    }
    tags
}

fn clone(url: &str, tag: &str, dir: &Path) -> Result<(), Box<dyn Error>> {
    // Line endings as committed: a template's bytes are what its CI built,
    // and a checkout that turns LF into CRLF generates something else.
    let output = git()
        .args([
            "-c",
            "core.autocrlf=false",
            "-c",
            "advice.detachedHead=false",
            "clone",
            "--quiet",
            "--depth",
            "1",
            "--branch",
            tag,
            url,
        ])
        .arg(dir)
        .output()
        .map_err(|e| could_not_start("git", e))?;
    if !output.status.success() {
        return Err(format!("could not clone `{url}` at `{tag}`: {}", String::from_utf8_lossy(&output.stderr).trim()).into());
    }
    Ok(())
}

fn git() -> Process {
    let mut command = Process::new("git");
    // A repository that is private or missing makes git ask for a password,
    // and a prompt nobody is going to answer hangs the run.
    command.env("GIT_TERMINAL_PROMPT", "0");
    command
}

fn git_output(dir: &Path, args: &[&str]) -> Result<String, Box<dyn Error>> {
    let output = git().args(args).current_dir(dir).output().map_err(|e| could_not_start("git", e))?;
    if !output.status.success() {
        return Err(format!("`git {}` failed: {}", args.join(" "), String::from_utf8_lossy(&output.stderr).trim()).into());
    }
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
}

/// What the CI said about a commit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verdict {
    /// Something ran, it all finished, and nothing failed.
    Green,
    /// Nothing ran on the commit, or all of it was skipped.
    NoCi,
    /// Still running: the names of what has not finished.
    Running(Vec<String>),
    /// Finished and failed: each name with how it ended.
    Failed(Vec<String>),
}

impl Verdict {
    fn require(self, name: &str, tag: &str, commit: &str) -> Result<(), Box<dyn Error>> {
        // The way round a refusal is named, and it is not a flag: a template
        // nobody's CI has built can still be used, by someone who clones it
        // and so takes the files on their own judgement.
        let own_risk = format!(
            "to use it anyway, clone it and pass the directory: `--template ./{}`",
            name.split('/').nth(1).unwrap_or(name)
        );
        match self {
            Verdict::Green => Ok(()),
            Verdict::NoCi => Err(Recipe::boxed(
                format!(
                    "`{name}@{tag}` has no CI result on its commit {}; lyrn uses a template only once its own CI has generated and built it",
                    short(commit)
                ),
                own_risk,
            )),
            Verdict::Running(names) => Err(Recipe::boxed(
                format!("the CI of `{name}@{tag}` is still running ({})", names.join(", ")),
                "try again once it finishes",
            )),
            Verdict::Failed(names) => Err(Recipe::boxed(
                format!(
                    "the CI of `{name}@{tag}` failed: {}; lyrn does not generate from a template whose CI is red",
                    names.join(", ")
                ),
                own_risk,
            )),
        }
    }
}

/// Weigh a commit's check runs and its commit statuses together: a repository
/// may report through either, and both count.
pub fn verdict(check_runs: &[Value], statuses: &[Value]) -> Verdict {
    let mut running = Vec::new();
    let mut failed = Vec::new();
    let mut passed = 0;

    for run in check_runs {
        let name = run["name"].as_str().unwrap_or("a check").to_string();
        if run["status"].as_str() != Some("completed") {
            running.push(name);
            continue;
        }
        match run["conclusion"].as_str() {
            Some("success") => passed += 1,
            // Neither counts as proof, and neither is a failure: a skipped job
            // is one whose condition did not hold.
            Some("neutral") | Some("skipped") => {}
            other => failed.push(format!("{name} ({})", other.unwrap_or("no conclusion"))),
        }
    }
    for status in statuses {
        let name = status["context"].as_str().unwrap_or("a status").to_string();
        match status["state"].as_str() {
            Some("success") => passed += 1,
            Some("pending") => running.push(name),
            other => failed.push(format!("{name} ({})", other.unwrap_or("no state"))),
        }
    }

    if !failed.is_empty() {
        Verdict::Failed(failed)
    } else if !running.is_empty() {
        Verdict::Running(running)
    } else if passed == 0 {
        Verdict::NoCi
    } else {
        Verdict::Green
    }
}

/// Ask GitHub what the CI said about `commit`.
pub fn ci(name: &str, commit: &str) -> Result<Verdict, Box<dyn Error>> {
    let client = reqwest::blocking::Client::builder()
        .user_agent(concat!("lyrn/", env!("CARGO_PKG_VERSION")))
        .timeout(Duration::from_secs(30))
        .build()?;
    let base = api_base();
    // The token goes to GitHub and nowhere else: a base pointed elsewhere is a
    // test's, and a token has no business leaving for it.
    let token = if base == GITHUB_API { token() } else { None };

    let get = |path: &str| -> Result<Value, Box<dyn Error>> {
        let mut request = client
            .get(format!("{base}/repos/{name}/commits/{commit}/{path}"))
            .header("Accept", "application/vnd.github+json")
            .header("X-GitHub-Api-Version", "2022-11-28");
        if let Some(token) = &token {
            request = request.bearer_auth(token);
        }
        let response = request.send().map_err(|e| format!("could not ask GitHub about the CI of `{name}`: {e}"))?;
        let status = response.status();
        if status.is_success() {
            return Ok(serde_json::from_str(&response.text()?)?);
        }
        let spent = response.headers().get("x-ratelimit-remaining").is_some_and(|v| v == "0");
        Err(match status.as_u16() {
            403 | 429 if spent => Recipe::boxed(
                "GitHub's limit on anonymous questions is spent for the hour",
                "run `gh auth login` or set GH_TOKEN to lift it",
            ),
            404 if token.is_none() => Recipe::boxed(
                format!("GitHub does not show the CI of `{name}`"),
                "if it is private, run `gh auth login` or set GH_TOKEN so lyrn can ask",
            ),
            _ => format!("GitHub answered {status} when asked about the CI of `{name}`").into(),
        })
    };

    let mut check_runs = Vec::new();
    for page in 1..=10 {
        let body = get(&format!("check-runs?per_page=100&page={page}"))?;
        let runs = body["check_runs"].as_array().cloned().unwrap_or_default();
        let total = body["total_count"].as_u64().unwrap_or(0) as usize;
        let empty = runs.is_empty();
        check_runs.extend(runs);
        if empty || check_runs.len() >= total {
            break;
        }
    }
    let combined = get("status")?;
    let statuses = combined["statuses"].as_array().cloned().unwrap_or_default();

    Ok(verdict(&check_runs, &statuses))
}

/// A GitHub token, if one is at hand. Without one lyrn asks anonymously,
/// which is enough for a public template and sixty questions an hour.
fn token() -> Option<String> {
    crate::github::token()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn run(name: &str, status: &str, conclusion: Option<&str>) -> Value {
        json!({ "name": name, "status": status, "conclusion": conclusion })
    }

    #[test]
    fn everything_passed_is_green() {
        let runs = [run("build", "completed", Some("success")), run("lint", "completed", Some("skipped"))];
        assert_eq!(verdict(&runs, &[]), Verdict::Green);
    }

    #[test]
    fn nothing_at_all_is_no_ci() {
        assert_eq!(verdict(&[], &[]), Verdict::NoCi);
    }

    /// A commit whose every job was skipped has been built by nobody.
    #[test]
    fn nothing_but_skips_is_no_ci() {
        assert_eq!(verdict(&[run("build", "completed", Some("skipped"))], &[]), Verdict::NoCi);
    }

    #[test]
    fn one_failure_among_successes_is_a_failure() {
        let runs = [run("linux", "completed", Some("success")), run("windows", "completed", Some("failure"))];
        assert_eq!(verdict(&runs, &[]), Verdict::Failed(vec!["windows (failure)".into()]));
    }

    #[test]
    fn a_cancelled_or_timed_out_run_is_a_failure() {
        for conclusion in ["cancelled", "timed_out", "action_required", "stale"] {
            let runs = [run("build", "completed", Some("success")), run("test", "completed", Some(conclusion))];
            assert!(matches!(verdict(&runs, &[]), Verdict::Failed(_)), "{conclusion} passed");
        }
    }

    #[test]
    fn an_unfinished_run_is_running() {
        let runs = [run("build", "completed", Some("success")), run("test", "in_progress", None)];
        assert_eq!(verdict(&runs, &[]), Verdict::Running(vec!["test".into()]));
    }

    #[test]
    fn commit_statuses_count_as_well() {
        let ok = json!({ "context": "ci/legacy", "state": "success" });
        let bad = json!({ "context": "ci/legacy", "state": "failure" });
        let pending = json!({ "context": "ci/legacy", "state": "pending" });
        assert_eq!(verdict(&[], std::slice::from_ref(&ok)), Verdict::Green);
        assert!(matches!(verdict(&[], &[bad]), Verdict::Failed(_)));
        assert!(matches!(verdict(&[run("b", "completed", Some("success"))], &[pending]), Verdict::Running(_)));
    }

    #[test]
    fn an_annotated_tag_names_the_commit_it_points_at() {
        let listing = "aaa\trefs/tags/v2.0.0\nbbb\trefs/tags/v1.0.0\nccc\trefs/tags/v1.0.0^{}\n";
        assert_eq!(
            parse_tags(listing),
            vec![
                RemoteTag {
                    name: "v2.0.0".into(),
                    commit: "aaa".into()
                },
                RemoteTag {
                    name: "v1.0.0".into(),
                    commit: "ccc".into()
                },
            ]
        );
    }

    #[test]
    fn the_peeled_line_wins_in_either_order() {
        let listing = "ccc\trefs/tags/v1.0.0^{}\nbbb\trefs/tags/v1.0.0\n";
        assert_eq!(parse_tags(listing)[0].commit, "ccc");
    }

    #[test]
    fn a_refusal_names_the_way_round_it() {
        let err = Verdict::NoCi.require("someone/template-x", "v1", "0123456789abcdef").unwrap_err();
        let recipe = crate::fail::recipe_of(err.as_ref()).unwrap_or_default();
        assert!(recipe.contains("--template ./template-x"), "{recipe}");
    }
}
