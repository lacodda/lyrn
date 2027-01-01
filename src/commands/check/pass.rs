//! One pass from a release commit to the release, held to what `release.toml`
//! says of it.
//!
//! Where the workflow that checks a commit also sets the tag, three files tell
//! one story: `ci.yml` packs the archives and sets the tag, `release.toml`
//! says which archives and which workflow the packages go out from, and
//! `publish.yml` sends them. Each is right on its own while the release is
//! wrong: a `publish.yml` that waits for a tag nobody's push brings - a tag
//! pushed with the workflow's own token starts nothing - an archive promised
//! and never packed, a `release.yml` left behind that makes the page a second
//! time. None of it shows before the tag is out.

use std::path::Path;

use regex::Regex;

use crate::commands::doctor::Finding;
use crate::workflows::{self, Workflow};

/// The workflow that puts a release out by itself, and the job that sets the
/// tag.
struct Pass<'a> {
    workflow: &'a Workflow,
    job: String,
}

/// What the workflows of a repository and its `release.toml` disagree about,
/// where a release is one pass; nothing where a tag still starts it.
///
/// `text` reads a file of the repository as it is about to be: `lyrn upgrade`
/// asks before it has written one.
pub fn findings(root: &Path, files: &[String], text: &dyn Fn(&str) -> Option<String>) -> Vec<Finding> {
    let read: Vec<Workflow> = files
        .iter()
        .filter(|file| workflows::is_workflow(file))
        .filter_map(|file| workflows::parse(file, text(file)?).ok())
        .collect();
    let Some(pass) = find(&read) else { return Vec::new() };
    let mut found = Vec::new();
    found.extend(tagged_early(&pass));
    found.extend(read.iter().filter_map(|other| second_page(&pass, other)));
    if let Ok(config) = furca_release::Config::load(root) {
        found.extend(packages(&pass, &read, config.ci.publish.as_deref()));
        if let Some(page) = &config.page {
            found.extend(archives(&pass, &page.assets));
            found.extend(channels(&pass, &page.assets));
        }
    }
    found
}

/// The workflow that puts releases out in one pass, if one does.
pub fn workflow(workflows: &[Workflow]) -> Option<&str> {
    find(workflows).map(|pass| pass.workflow.file.as_str())
}

/// The workflow a push of a branch starts that sets a tag.
fn find(workflows: &[Workflow]) -> Option<Pass<'_>> {
    let sets = Regex::new(r"(?m)\bgit\b[^\n]*\bpush\b[^\n]*refs/tags/").expect("a valid pattern");
    workflows.iter().filter(|w| w.starts_on("push")).find_map(|workflow| {
        let job = workflow
            .jobs()
            .into_iter()
            .find(|job| job.steps.iter().any(|s| s.run.is_some_and(|run| sets.is_match(run))))?;
        Some(Pass {
            workflow,
            job: job.id.to_string(),
        })
    })
}

/// A job the tag does not wait for: it can be red under a release.
fn tagged_early(pass: &Pass) -> Option<Finding> {
    let jobs = pass.workflow.jobs();
    let waits_for = |start: &str| {
        let mut waited: Vec<String> = Vec::new();
        let mut next = vec![start.to_string()];
        while let Some(id) = next.pop() {
            for need in jobs.iter().filter(|j| j.id == id).flat_map(|j| j.needs()) {
                if !waited.contains(&need) {
                    waited.push(need.clone());
                    next.push(need);
                }
            }
        }
        waited
    };
    let before = waits_for(&pass.job);
    let left: Vec<String> = jobs
        .iter()
        .filter(|job| job.id != pass.job && !before.iter().any(|b| b == job.id) && !waits_for(job.id).contains(&pass.job))
        .map(|job| format!("`{}`", job.id))
        .collect();
    (!left.is_empty()).then(|| {
        Finding::fail(format!(
            "the `{}` job of {} sets the tag without waiting for {}",
            pass.job,
            pass.workflow.name(),
            left.join(", ")
        ))
        .fix("a tag is set once every other job is green: add them to its `needs`, or to those of the job it waits for")
    })
}

/// A workflow a pushed tag starts that makes a release page as well.
fn second_page(pass: &Pass, other: &Workflow) -> Option<Finding> {
    if other.file == pass.workflow.file || !other.starts_on_a_tag() {
        return None;
    }
    let makes = Regex::new(r"\bgh\s+release\s+create\b").expect("a valid pattern");
    let page = other
        .jobs()
        .iter()
        .flat_map(|j| &j.steps)
        .any(|step| step.run.is_some_and(|run| makes.is_match(run)) || step.uses.is_some_and(|uses| uses.starts_with("softprops/action-gh-release@")));
    page.then(|| {
        Finding::fail(format!(
            "{} makes a release page for a pushed tag, and {} makes one for the same release",
            other.name(),
            pass.workflow.name()
        ))
        .fix(format!(
            "`git rm {}`: what it packs is packed by the jobs of {} that check it",
            other.file,
            pass.workflow.name()
        ))
    })
}

/// The packages go out from the workflow `release.toml` names, and the pass is
/// what starts it.
fn packages(pass: &Pass, workflows: &[Workflow], publish: Option<&str>) -> Option<Finding> {
    let publish = publish?;
    let ours = pass.workflow.name();
    if publish == ours {
        return None;
    }
    // furca says of a workflow that is not there that it is not.
    let workflow = workflows.iter().find(|w| w.name() == publish)?;
    if !workflow.starts_on("workflow_dispatch") {
        return Some(
            Finding::fail(format!(
                "release.toml sends the packages out from {publish}, which nothing can start: a tag {ours} pushes starts no workflow"
            ))
            .fix(format!("give {publish} `workflow_dispatch` with a `tag` input, and start it from {ours}")),
        );
    }
    let starts = Regex::new(&format!(r"\bgh\s+workflow\s+run\s+{}\b", regex::escape(publish))).expect("a valid pattern");
    (!starts.is_match(&pass.workflow.text)).then(|| {
        Finding::fail(format!("release.toml sends the packages out from {publish}, and {ours} never starts it")).fix(format!(
            "after the tag, in {ours}: `gh workflow run {publish} --ref \"$TAG\" -f tag=\"$TAG\"`, with `actions: write` for the job"
        ))
    })
}

/// Every system `release.toml` promises an archive for is one the pass names.
fn archives(pass: &Pass, assets: &[String]) -> Option<Finding> {
    let target = Regex::new(r"\b(?:x86_64|aarch64|i686|armv7)-[a-z0-9_]+-[a-z0-9_]+(?:-[a-z0-9_]+)?").expect("a valid pattern");
    let mut missing: Vec<String> = assets
        .iter()
        .filter_map(|asset| target.find(asset).map(|m| m.as_str().to_string()))
        .filter(|target| !pass.workflow.text.contains(target.as_str()))
        .collect();
    missing.sort();
    missing.dedup();
    (!missing.is_empty()).then(|| {
        Finding::warn(format!(
            "release.toml promises an archive for {}, and {} names no such target",
            missing.join(", "),
            pass.workflow.name()
        ))
        .fix("pack it where its system is checked, or take it out of `[page] assets`")
    })
}

/// The list of update channels goes onto the page with the archives. Nothing
/// packs it, so a pass that lays the page out without writing it stays a page
/// short of what `release.toml` says.
fn channels(pass: &Pass, assets: &[String]) -> Option<Finding> {
    let asked = assets.iter().any(|asset| asset == "channels.json");
    (asked && !pass.workflow.text.contains("channels.json")).then(|| {
        Finding::fail(format!("release.toml promises channels.json, and {} never writes it", pass.workflow.name()))
            .fix("before the page is laid out: `furca release channels --with \"$TAG\" --json > page/channels.json`")
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const CI: &str = r#"on:
  push:
    branches: [main]
jobs:
  check:
    runs-on: ubuntu-latest
    steps:
      - run: pack x86_64-unknown-linux-musl
  ci:
    needs: [check]
    if: always()
    runs-on: ubuntu-latest
    steps:
      - run: echo ok
  publish:
    needs: ci
    runs-on: ubuntu-latest
    steps:
      - run: |
          git -c user.name=x tag -a "$TAG" -m "$TAG"
          git push origin "refs/tags/$TAG"
      - run: gh workflow run publish.yml --ref "$TAG" -f tag="$TAG"
"#;
    const PUBLISH: &str = "on:\n  workflow_dispatch:\n    inputs:\n      tag:\n        required: true\njobs: {}\n";
    const TOML: &str = "[project]\nname = \"demo\"\nchangelog = \"CHANGELOG.md\"\nmanifests = [\"Cargo.toml\"]\n\n[gate]\ncommands = [\"true\"]\n\n[ci]\nprovider = \"github\"\nworkflow = \"ci.yml\"\npublish = \"publish.yml\"\n\n[page]\nassets = [\"demo-{tag}-x86_64-unknown-linux-musl.tar.gz\"]\n";

    fn said(files: &[(&str, &str)]) -> Vec<String> {
        let dir = tempfile::tempdir().unwrap();
        for (path, text) in files {
            let path = dir.path().join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        }
        std::fs::write(dir.path().join("Cargo.toml"), "[package]\nname = \"demo\"\nversion = \"0.1.0\"\n").unwrap();
        std::fs::write(dir.path().join("CHANGELOG.md"), "# Changelog\n").unwrap();
        if files.iter().any(|(path, _)| *path == "release.toml") {
            furca_release::Config::load(dir.path()).expect("the release.toml of this test loads");
        }
        let names: Vec<String> = files.iter().map(|(path, _)| path.to_string()).collect();
        findings(dir.path(), &names, &|path| std::fs::read_to_string(dir.path().join(path)).ok())
            .into_iter()
            .map(|f| f.what)
            .collect()
    }

    const AT: &str = ".github/workflows/ci.yml";
    const PUBLISH_AT: &str = ".github/workflows/publish.yml";
    const RELEASE_AT: &str = ".github/workflows/release.yml";

    #[test]
    fn a_pass_that_agrees_with_release_toml_has_nothing_to_say() {
        assert!(said(&[(AT, CI), (PUBLISH_AT, PUBLISH), ("release.toml", TOML)]).is_empty());
    }

    #[test]
    fn a_repository_a_tag_releases_is_left_to_it() {
        let ci = "on: push\njobs:\n  check:\n    runs-on: ubuntu-latest\n    steps:\n      - run: cargo test\n";
        let release = "on:\n  push:\n    tags: ['v*']\njobs:\n  page:\n    steps:\n      - run: gh release create \"$TAG\"\n";
        let publish = "on:\n  push:\n    tags: ['v*']\njobs: {}\n";
        assert!(said(&[(AT, ci), (RELEASE_AT, release), (PUBLISH_AT, publish), ("release.toml", TOML)]).is_empty());
    }

    #[test]
    fn a_job_the_tag_does_not_wait_for_is_named() {
        let ci = format!(
            "{CI}  lint:\n    runs-on: ubuntu-latest\n    steps:\n      - run: lint\n  tell:\n    needs: publish\n    runs-on: ubuntu-latest\n    steps:\n      - run: tell\n"
        );
        assert_eq!(said(&[(AT, &ci)]), ["the `publish` job of ci.yml sets the tag without waiting for `lint`"]);
    }

    #[test]
    fn a_second_page_for_the_same_release_is_named() {
        for (step, on, named) in [
            ("run: gh release create \"$TAG\"", "on:\n  push:\n    tags: ['v*']\n", true),
            ("uses: softprops/action-gh-release@v3", "on:\n  push:\n    tags: ['v*']\n", true),
            ("run: gh release create \"$TAG\"", "on: workflow_dispatch\n", false),
            ("run: cargo test", "on:\n  push:\n    tags: ['v*']\n", false),
        ] {
            let release = format!("{on}jobs:\n  page:\n    steps:\n      - {step}\n");
            let said = said(&[(AT, CI), (RELEASE_AT, &release)]);
            assert_eq!(said.len(), usize::from(named), "{step} {on}: {said:?}");
        }
    }

    #[test]
    fn packages_go_out_from_a_workflow_the_pass_starts() {
        let on_a_tag = "on:\n  push:\n    tags: ['v*']\njobs: {}\n";
        assert_eq!(
            said(&[(AT, CI), (PUBLISH_AT, on_a_tag), ("release.toml", TOML)]),
            ["release.toml sends the packages out from publish.yml, which nothing can start: a tag ci.yml pushes starts no workflow"]
        );
        let ci = CI.replace("gh workflow run publish.yml", "echo");
        assert_eq!(
            said(&[(AT, &ci), (PUBLISH_AT, PUBLISH), ("release.toml", TOML)]),
            ["release.toml sends the packages out from publish.yml, and ci.yml never starts it"]
        );
    }

    #[test]
    fn a_list_of_channels_nobody_writes_is_named() {
        let toml = TOML.replace("musl.tar.gz\"]", "musl.tar.gz\", \"channels.json\"]");
        assert_eq!(
            said(&[(AT, CI), (PUBLISH_AT, PUBLISH), ("release.toml", &toml)]),
            ["release.toml promises channels.json, and ci.yml never writes it"]
        );
        let ci = format!("{CI}      - run: furca release channels --with \"$TAG\" --json > page/channels.json\n");
        assert!(said(&[(AT, &ci), (PUBLISH_AT, PUBLISH), ("release.toml", &toml)]).is_empty());
    }

    #[test]
    fn an_archive_nobody_packs_is_named() {
        let toml = TOML.replace("musl.tar.gz\"]", "musl.tar.gz\", \"demo-{tag}-aarch64-apple-darwin.tar.gz\"]");
        assert_eq!(
            said(&[(AT, CI), (PUBLISH_AT, PUBLISH), ("release.toml", &toml)]),
            ["release.toml promises an archive for aarch64-apple-darwin, and ci.yml names no such target"]
        );
    }
}
