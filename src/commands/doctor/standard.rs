//! `standard` and `mark`: what `lyrn.toml` and the files of the standard say.
//!
//! The files are the ones `lyrn adopt` would add - the same template, the same
//! list, the same rule for a file kept under another name - so the doctor's
//! finding and adopt's tree can never disagree about what is missing. In a lyrn
//! project `--fix` writes a missing one back, as adopt's own reckoning has it.

use std::path::Path;

use super::{Finding, Outcome, Repair, Repo, plural, some_of, summary};
use crate::commands::ci::{Os, jobs_on};
use crate::commands::{adopt, assets};
use crate::model::Form;
use crate::repo::already_there;
use crate::template::{self, Kind};
use crate::templates::{self, dowel};
use crate::workflows::{self, Workflow};
use crate::{prepare, systems};

pub fn check(repo: &Repo) -> Outcome {
    // A place `lyrn upgrade` left for a person, still waiting: the file is
    // neither the repository's version nor the standard's. Looked for first,
    // since a lyrn.toml that holds one does not parse.
    let unresolved: Vec<String> = templates::STANDARD
        .iter()
        .filter(|path| repo.read_text(path).is_some_and(|text| text.lines().any(|l| l == "<<<<<<< yours")))
        .map(|path| path.to_string())
        .collect();
    let mut findings = Vec::new();
    if !unresolved.is_empty() {
        findings.push(
            Finding::fail(format!(
                "{} {} a place `lyrn upgrade` left for a hand: {}",
                plural(unresolved.len(), "file", "files"),
                if unresolved.len() == 1 { "keeps" } else { "keep" },
                some_of(&unresolved, 5)
            ))
            .fix("keep what both sides meant between `<<<<<<< yours` and `>>>>>>> standard ...`, drop the markers, commit"),
        );
    }

    // The job a tag waits for answers for every other job of the file, or a
    // job it leaves out can be red under a release.
    if let Some(text) = repo.read_text(summary::FILE)
        && let Some(unwaited) = summary::unwaited(&text).filter(|u| !u.is_empty())
    {
        let jobs: Vec<String> = unwaited.iter().map(|j| format!("`{j}`")).collect();
        findings.push(
            Finding::fail(format!(
                "the `ci` job of {} does not wait for {}: a release tag would go out with {} red",
                summary::FILE,
                jobs.join(", "),
                if jobs.len() == 1 { "it" } else { "them" }
            ))
            .fix("list every other job of the file under its `needs`")
            .repair(Repair::new(
                summary::FILE,
                summary::wait_for_every_job(&text),
                "lists every job under the `ci` job's needs",
            )),
        );
    }

    if let Some(ci) = repo.workflows.iter().find(|w| w.file == summary::FILE) {
        findings.extend(started_by_hand(ci));
        findings.extend(macos_on_every_push(ci));
    }

    // Before the steps that move into one: what they are added to is right by
    // then, and `--fix` writes a file's last repair last.
    findings.extend(actions_without_a_shell(repo));
    findings.extend(prepared_by_hand(repo));
    findings.extend(shopfronts_runner(repo));

    let facts = match &repo.facts {
        Ok(facts) => facts,
        Err(reason) => {
            findings.push(Finding::fail(reason.clone()).fix("fix the manifest; nothing can read it as it is"));
            return Outcome::Found(findings);
        }
    };
    let form = match facts.form(&repo.root) {
        Ok((form, _)) if form.adoptable() => form,
        Ok((form, _)) => return Outcome::Skip(format!("a `{form}` is added to a repository, not one itself")),
        Err(reason) => return Outcome::Skip(format!("lyrn cannot tell the form: {}", first_line(&reason.to_string()))),
    };
    let template = match template::for_form(form) {
        Ok(template) => template,
        Err(reason) => return Outcome::Found(vec![Finding::fail(format!("the `{form}` template cannot be read: {reason}"))]),
    };
    let Kind::Lyrn(native) = &template.kind else {
        unreachable!("a form's template is a lyrn template; `for_form` refuses anything else")
    };

    findings.extend(no_winget(repo, form));

    let files = templates::standard_files(&native.files);
    let missing: Vec<String> = files
        .iter()
        .filter(|f| already_there(&repo.root, Path::new(&f.path)).is_none())
        .map(|f| f.path.clone())
        .collect();

    let behind = match (&facts.standard, native.manifest.standard.as_str()) {
        (Some(theirs), ours) if !ours.is_empty() && crate::standard::order(theirs, ours) == std::cmp::Ordering::Less => Some((theirs.clone(), ours)),
        _ => None,
    };

    if missing.is_empty() {
        if let Some((theirs, ours)) = behind {
            findings.push(
                Finding::warn(format!("on the standard {theirs}; lyrn writes {ours}"))
                    .fix("`lyrn upgrade` merges what changed since into the files, and commits it"),
            );
        }
        return Outcome::from_findings(findings, || format!("all {} files of the `{form}` standard", files.len()));
    }

    // A lyrn project lacks only what the standard gained since, or what was
    // deleted: each file is written back as adopt writes it, fitted to the
    // repository, from the same reckoning - never a second rendering of it.
    if facts.has_lyrn_toml
        && let Ok(adoption) = adopt::plan(&repo.root, repo, facts, &adopt::Asked::default(), false, |_| {})
        && !adoption.missing.files.is_empty()
    {
        for file in adoption.missing.files {
            let path = file.path.to_string_lossy().replace('\\', "/");
            findings.push(
                Finding::fail(format!("{path}, a file of the `{form}` standard, is missing"))
                    .fix("`lyrn doctor --fix` writes it as `lyrn adopt` would, and touches nothing that is there")
                    .repair(Repair::new(path, file.contents, "written as `lyrn adopt` writes it")),
            );
        }
        return Outcome::Found(findings);
    }

    let what = if facts.has_lyrn_toml {
        format!(
            "{} of the `{form}` standard missing: {}",
            plural(missing.len(), "file", "files"),
            some_of(&missing, 5)
        )
    } else {
        format!(
            "not a lyrn project yet - no lyrn.toml - and {} of the `{form}` standard missing: {}",
            plural(missing.len(), "file", "files"),
            some_of(&missing, 5)
        )
    };
    findings.push(Finding::fail(what).fix("`lyrn adopt` adds exactly these and touches nothing that is there"));
    Outcome::Found(findings)
}

/// Whether the CI can be started by hand. A run GitHub lost - one that ended
/// before it had a job, as in an outage - cannot be run again, and without this
/// its commit gets a CI only with another commit on top of it.
fn started_by_hand(ci: &Workflow) -> Option<Finding> {
    if ci.starts_on("workflow_dispatch") {
        return None;
    }
    let finding = Finding::fail(format!(
        "{} cannot be started by hand: a run GitHub lost leaves its commit unchecked for good",
        ci.file
    ))
    .fix("add `workflow_dispatch:` under its `on:`");
    Some(match workflows::with_dispatch(&ci.text) {
        Some(text) => finding.repair(Repair::new(ci.file.clone(), text, "starts by hand too")),
        None => finding,
    })
}

/// GitHub has few machines with macOS, and a push stands in their queue.
fn macos_on_every_push(ci: &Workflow) -> Option<Finding> {
    let jobs: Vec<String> = jobs_on(ci, "main", Os::Mac).iter().map(|job| format!("`{job}`")).collect();
    if jobs.is_empty() {
        return None;
    }
    Some(
        Finding::warn(format!(
            "{} asks for macOS on every push, in {}: the machines are few, and a push waits for one",
            ci.file,
            jobs.join(", ")
        ))
        .fix("macOS in a release, once a day and by hand, as the standard's ci.yml asks for it: `lyrn upgrade` brings that one"),
    )
}

/// A program that goes to the registries and to Windows, and not to winget,
/// which Windows itself carries. Three projects of the line wrote this job each
/// on its own before the forms had it.
fn no_winget(repo: &Repo, form: Form) -> Option<Finding> {
    if !matches!(form, Form::Cli | Form::Workspace) {
        return None;
    }
    let publish = repo.workflows.iter().find(|w| w.file == ".github/workflows/publish.yml")?;
    let config = furca_release::Config::load(&repo.root).ok()?;
    let for_windows = config.page.as_ref()?.assets.iter().any(|a| a.contains("-pc-windows-msvc.zip"));
    if !for_windows || publish.text.contains("winget") {
        return None;
    }
    let finding = Finding::warn(format!("{} sends the program to every registry but winget", publish.file));
    let slug = repo.facts.as_ref().ok().and_then(|_| crate::repo::origin_repo(&repo.root));
    let (owner, _) = slug.as_deref()?.split_once('/')?;
    // The job waits for the one that waits for the page, and reads the tag
    // from the input: a file of an older shape has neither.
    let fits = publish.jobs().iter().any(|job| job.id == "release") && !publish.starts_on("push");
    Some(if fits {
        let job = include_str!("../../templates/community/release/winget.yml.tmpl")
            .replace("{{ owner }}", owner)
            .replace("{{ name }}", &config.project.name);
        finding
            .fix("the forms' `winget` job: it passes with a notice until WINGET_TOKEN is set and winget-pkgs has the package")
            .repair(Repair::new(
                publish.file.clone(),
                format!("{}\n{}", publish.text.trim_end(), job),
                "sends each version to winget",
            ))
    } else {
        finding.fix("once ci.yml releases in one pass, `lyrn doctor --fix` adds the job: https://lyrn.lacodda.com/concepts/one-pass-release/")
    })
}

/// A composite action of the repository's own with a script that names no
/// shell. A job has one for such a step, an action has not: GitHub refuses the
/// whole file, and every job that takes it is red before its first command.
fn actions_without_a_shell(repo: &Repo) -> Vec<Finding> {
    repo.files
        .iter()
        .filter(|file| prepare::is_action(file))
        .filter_map(|file| {
            let (right, scripts) = prepare::with_shells(&repo.read_text(file)?)?;
            Some(
                Finding::fail(format!(
                    "{file} has {} with no `shell:`: GitHub refuses the whole action, and every job that takes it",
                    plural(scripts, "script", "scripts")
                ))
                .fix("a step of an action has no shell of its own: say `shell: bash` above each `run:`")
                .repair(Repair::new(file.clone(), right, "names the shell of every script")),
            )
        })
        .collect()
}

/// Steps a job prepares its build with by hand, beside the hook that would
/// run them: the second copy of what the action is for, and the line the
/// standard's next change collides with.
fn prepared_by_hand(repo: &Repo) -> Vec<Finding> {
    let standard = prepare::Standard::read();
    let mut findings = Vec::new();
    let mut all: Vec<prepare::Hand> = Vec::new();
    for file in repo.files.iter().filter(|f| workflows::is_workflow(f)) {
        let Some(text) = repo.read_text(file) else { continue };
        let hooked = prepare::hooked_jobs(&text);
        if hooked.is_empty() {
            continue;
        }
        let Some((kept, hands)) = prepare::take_out(&text, &|job| hooked.iter().any(|j| j == job), &standard) else {
            continue;
        };
        let mut jobs: Vec<&String> = hands.iter().flat_map(|h| &h.jobs).collect();
        jobs.sort();
        jobs.dedup();
        let what: Vec<String> = hands.iter().map(|h| format!("`{}`", h.what)).collect();
        findings.push(
            Finding::warn(format!(
                "{file} prepares the build by hand in {} beside the standard's hook: {}",
                plural(jobs.len(), "job", "jobs"),
                what.join(", ")
            ))
            .fix(format!("say it once in {}: the hook runs it in every job that builds", prepare::ACTION))
            .repair(Repair::new(file.clone(), kept, "leaves the build's preparation to the hook")),
        );
        prepare::gather(&mut all, hands);
    }
    if all.is_empty() {
        return findings;
    }
    let existing = repo.read_text(prepare::ACTION);
    let action = match &existing {
        Some(text) => prepare::add_to(text, &all),
        None => prepare::action(&all),
    };
    if existing.as_deref() != Some(action.as_str()) {
        let what: Vec<String> = all.iter().map(|h| format!("`{}`", h.what)).collect();
        findings.push(
            Finding::warn(format!("{} does not hold {} yet", prepare::ACTION, what.join(", ")))
                .fix("put the steps the jobs set up by hand under its `runs.steps`")
                .repair(Repair::new(prepare::ACTION, action, "holds the build's preparation for every job")),
        );
    }
    findings
}

/// The shopfronts' check builds the program on the system its release goes
/// out for, by release.toml's `[page] assets`, not on whichever one the file
/// was last edited to say.
fn shopfronts_runner(repo: &Repo) -> Option<Finding> {
    let text = repo.read_text(systems::SHOPFRONTS)?;
    let now = systems::runner_of(&text)?;
    let wanted = systems::shopfronts_runner(&repo.root);
    if systems::of_label(&now) == systems::of_label(wanted) {
        return None;
    }
    let file = systems::SHOPFRONTS;
    let finding = if systems::windows_only(&repo.root) {
        Finding::fail(format!(
            "{file} checks the program on `{now}`, and release.toml sends it out for Windows alone: the commands it reads are another system's build's, if it builds"
        ))
    } else {
        Finding::warn(format!(
            "{file} checks the program on `{now}`, and release.toml sends it out beyond Windows: the commands it reads are a build for one system of several"
        ))
    };
    let finding = finding.fix(format!("`runs-on: {wanted}` for the `check` job"));
    // Only a file that installs lyrn on the system it is moved to can move:
    // before the standard 2026.11.7 the shopfronts installed it for Linux alone.
    let installs_there = match systems::of_label(wanted) {
        systems::System::Windows => text.contains("install.ps1"),
        _ => text.contains("install.sh"),
    };
    Some(if installs_there {
        finding.repair(Repair::new(
            file,
            systems::with_runner(&text, wanted),
            format!("checks the program on {wanted}"),
        ))
    } else {
        finding.fix(format!(
            "`lyrn upgrade` first - its shopfronts install lyrn on every system - then `runs-on: {wanted}` for the `check` job"
        ))
    })
}

pub fn check_mark(repo: &Repo) -> Outcome {
    let Ok(facts) = &repo.facts else {
        return Outcome::Skip("the manifests do not parse - `standard` reports it".to_string());
    };
    if !facts.has_lyrn_toml {
        return Outcome::Skip("no lyrn.toml to say".to_string());
    }
    match facts.mark.as_deref() {
        // `chosen` over the umbrella mark's masters says what is not so.
        Some("chosen") if repo.read_bytes(assets::L).is_some_and(|master| dowel::is_umbrella_l(&master)) => {
            let mut finding = Finding::warn("lyrn.toml says `mark = \"chosen\"`, and assets/ holds the line's umbrella mark")
                .fix("`lyrn assets --from <directory>` takes in a mark of its own; until then `mark = \"placeholder\"`");
            if let Some(text) = repo.read_text("lyrn.toml") {
                finding = finding.repair(Repair::new(
                    "lyrn.toml",
                    text.replace("mark = \"chosen\"", "mark = \"placeholder\""),
                    "says what assets/ holds",
                ));
            }
            Outcome::Found(vec![finding])
        }
        Some("chosen") => Outcome::Pass("a mark of its own".to_string()),
        Some("placeholder") => Outcome::Found(vec![
            Finding::warn("the project wears the line's placeholder mark, not one of its own")
                .fix("choose its mark, put it in assets/, then set `mark = \"chosen\"` in lyrn.toml"),
        ]),
        Some(other) => Outcome::Found(vec![
            Finding::fail(format!("lyrn.toml says `mark = \"{other}\"`, which means nothing")).fix("`placeholder` or `chosen`"),
        ]),
        None => Outcome::Skip("lyrn.toml does not say; it was written before lyrn recorded the mark".to_string()),
    }
}

fn first_line(text: &str) -> &str {
    text.lines().next().unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn repo_with(files: &[(&str, &str)]) -> (tempfile::TempDir, Repo) {
        let dir = tempfile::tempdir().unwrap();
        for (path, text) in files {
            let file = dir.path().join(path);
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(file, text).unwrap();
        }
        let repo = Repo::on_disk(dir.path());
        (dir, repo)
    }

    #[test]
    fn a_ci_nobody_can_start_by_hand_is_given_the_way() {
        let file = ".github/workflows/ci.yml";
        let jobs = "jobs:\n  check:\n    runs-on: ubuntu-latest\n    steps:\n      - run: cargo test\n";
        for (on, right) in [
            (
                "on:\n  push:\n    branches: [main]\n  # Every request.\n  pull_request:\n    paths-ignore: ['docs/**']\n\n",
                "on:\n  push:\n    branches: [main]\n  # Every request.\n  pull_request:\n    paths-ignore: ['docs/**']\n  workflow_dispatch:\n\n",
            ),
            ("on: push\n", "on: [push, workflow_dispatch]\n"),
            ("on: [push, pull_request]\n", "on: [push, pull_request, workflow_dispatch]\n"),
        ] {
            let ci = workflows::parse(file, format!("name: CI\n{on}{jobs}")).unwrap();
            let finding = started_by_hand(&ci).expect(on);
            let repair = finding.repair.expect(on);
            assert_eq!(String::from_utf8(repair.contents.clone()).unwrap(), format!("name: CI\n{right}{jobs}"));
            let fixed = workflows::parse(file, String::from_utf8(repair.contents).unwrap()).unwrap();
            assert!(started_by_hand(&fixed).is_none(), "{right}");
        }
    }

    #[test]
    fn a_program_for_windows_goes_to_winget_too() {
        let toml = "[project]\nname = \"demo\"\nchangelog = \"CHANGELOG.md\"\nmanifests = [\"Cargo.toml\"]\n\n[gate]\ncommands = [\"true\"]\n\n[ci]\nprovider = \"github\"\nworkflow = \"ci.yml\"\npublish = \"publish.yml\"\n\n[page]\nassets = [\"demo-{tag}-x86_64-pc-windows-msvc.zip\"]\n";
        let publish = "on:\n  workflow_dispatch:\n    inputs:\n      tag:\n        required: true\njobs:\n  release:\n    runs-on: ubuntu-latest\n    steps:\n      - run: wait\n";
        let files = |publish: &str, toml: &str| {
            let (dir, _) = repo_with(&[
                ("Cargo.toml", "[package]\nname = \"demo\"\nversion = \"0.1.0\"\nedition = \"2024\"\n"),
                ("CHANGELOG.md", "# Changelog\n"),
                (".github/workflows/ci.yml", "on: push\njobs: {}\n"),
                (".github/workflows/publish.yml", publish),
                ("release.toml", toml),
            ]);
            for args in [&["init", "--quiet"][..], &["remote", "add", "origin", "https://github.com/Acme/demo.git"]] {
                assert!(std::process::Command::new("git").args(args).current_dir(dir.path()).status().unwrap().success());
            }
            let repo = Repo::on_disk(dir.path());
            (dir, repo)
        };
        let (_dir, repo) = files(publish, toml);
        assert!(
            no_winget(&repo, Form::Desktop).is_none(),
            "a desktop app is not installed by a portable archive"
        );
        let repair = no_winget(&repo, Form::Cli).expect("winget is named").repair.expect("and written");
        let fixed = String::from_utf8(repair.contents).unwrap();
        assert!(fixed.contains("identifier: Acme.demo\n") && !fixed.contains("{{ name }}"), "{fixed}");
        let (_dir, repo) = files(&fixed, toml);
        assert_eq!(repo.workflows.iter().find(|w| w.name() == "publish.yml").unwrap().jobs().len(), 2);
        assert!(no_winget(&repo, Form::Cli).is_none());

        // An older shape is told, and not written into: the job would read a
        // tag nobody gives it.
        let (_dir, repo) = files(&publish.replace("on:\n", "on:\n  push:\n    tags: ['v*']\n"), toml);
        assert!(no_winget(&repo, Form::Cli).expect("winget is named").repair.is_none());
        // Nothing for Windows, nothing for winget.
        let (_dir, repo) = files(publish, &toml.replace("x86_64-pc-windows-msvc.zip", "x86_64-unknown-linux-musl.tar.gz"));
        assert!(no_winget(&repo, Form::Cli).is_none());
    }

    #[test]
    fn macos_on_every_push_is_said_and_macos_once_a_day_is_not() {
        let ci = |os: &str| {
            let text = format!(
                "on:\n  push:\n    branches: [main]\n  schedule:\n    - cron: '17 6 * * *'\njobs:\n  check:\n    runs-on: ${{{{ matrix.os }}}}\n    strategy:\n      matrix:\n        os: {os}\n    steps:\n      - run: cargo test\n"
            );
            workflows::parse(".github/workflows/ci.yml", text).unwrap()
        };
        let said = macos_on_every_push(&ci("[ubuntu-latest, macos-latest]")).expect("macOS on a push is named");
        assert_eq!(said.level, super::super::Level::Warn);
        assert!(said.what.contains("in `check`"), "{}", said.what);
        let daily = "${{ fromJSON(github.event_name == 'schedule' && '[\"macos-latest\"]' || '[\"ubuntu-latest\"]') }}";
        assert!(macos_on_every_push(&ci(daily)).is_none());
    }

    /// A lyrn project that lacks a file of the standard is told so file by
    /// file, and `--fix` writes each back exactly as `lyrn adopt` would; a
    /// repository that is not one yet is adopt's to bring, whole.
    #[test]
    fn a_missing_file_of_a_lyrn_project_is_written_back_as_adopt_writes_it() {
        use crate::repo::Facts;

        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        std::fs::create_dir_all(root.join("src")).unwrap();
        std::fs::write(
            root.join("Cargo.toml"),
            "[package]\nname = \"demo-app\"\nversion = \"0.1.0\"\nedition = \"2024\"\n",
        )
        .unwrap();
        std::fs::write(root.join("src/main.rs"), "fn main() {}\n").unwrap();
        std::fs::write(root.join("CONTRIBUTING.md"), "# Contributing\n").unwrap();
        let asked = adopt::Asked {
            form: Some(Form::Cli),
            ..Default::default()
        };
        let adoption = adopt::plan(root, &Repo::on_disk(root), &Facts::read(root).unwrap(), &asked, false, |_| {}).unwrap();
        crate::generate::write(&adoption.missing, root).unwrap();
        let llms = std::fs::read(root.join("llms.txt")).unwrap();
        assert!(String::from_utf8_lossy(&llms).contains("[Contributing](CONTRIBUTING.md)"));
        assert!(matches!(check(&Repo::on_disk(root)), Outcome::Pass(_)), "{:?}", check(&Repo::on_disk(root)));

        std::fs::remove_file(root.join("llms.txt")).unwrap();
        let Outcome::Found(findings) = check(&Repo::on_disk(root)) else {
            panic!("a lyrn project without llms.txt passed");
        };
        assert_eq!(findings.len(), 1, "{findings:?}");
        assert!(findings[0].what.starts_with("llms.txt, a file of the `cli` standard"), "{}", findings[0].what);
        let repair = findings[0].repair.as_ref().expect("a missing file of a lyrn project is written back by --fix");
        assert_eq!(repair.path, "llms.txt");
        assert_eq!(repair.contents, llms, "--fix writes another llms.txt than adopt");

        std::fs::remove_file(root.join("lyrn.toml")).unwrap();
        let Outcome::Found(findings) = check(&Repo::on_disk(root)) else {
            panic!("a repository with neither lyrn.toml nor llms.txt passed");
        };
        assert!(findings.iter().all(|f| f.repair.is_none()), "{findings:?}");
        assert!(
            findings.iter().any(|f| f.fix.as_deref().is_some_and(|fix| fix.contains("`lyrn adopt`"))),
            "{findings:?}"
        );
    }

    const CHOSEN: &str = "[project]\nname = \"demo\"\nform = \"cli\"\nmark = \"chosen\"\n";
    const UMBRELLA: &str = include_str!("../../templates/dowel/marks/lacodda-L.svg");

    /// `chosen` over the umbrella mark says what is not so, and is said back.
    #[test]
    fn chosen_over_the_umbrella_mark_is_said_back() {
        let (_dir, repo) = repo_with(&[("lyrn.toml", CHOSEN), ("assets/logo.svg", UMBRELLA)]);
        let Outcome::Found(findings) = check_mark(&repo) else {
            panic!("the umbrella mark passed for a mark of its own");
        };
        let repair = findings[0].repair.as_ref().expect("it can be said right by a repair");
        assert!(String::from_utf8_lossy(&repair.contents).contains("mark = \"placeholder\""));

        let (_dir, repo) = repo_with(&[("lyrn.toml", CHOSEN), ("assets/logo.svg", "<svg/>")]);
        assert!(matches!(check_mark(&repo), Outcome::Pass(_)));
    }

    const HOOKED: &str = "jobs:\n  check:\n    runs-on: ubuntu-latest\n    steps:\n      - uses: actions/checkout@v7\n      - uses: Swatinem/rust-cache@v2\n      - uses: arduino/setup-protoc@v3\n        with:\n          repo-token: ${{ secrets.GITHUB_TOKEN }}\n      - if: hashFiles('.github/actions/prepare/action.yml') != ''\n        uses: ./.github/actions/prepare\n      - run: cargo test\n";

    /// A step set up by hand beside the hook is the hook's: the repair takes
    /// it out of the job and into the action, and then there is nothing to say.
    #[test]
    fn what_a_job_prepares_by_hand_beside_the_hook_is_the_hook_s() {
        let (_dir, repo) = repo_with(&[("lyrn.toml", CHOSEN), (".github/workflows/ci.yml", HOOKED)]);
        let found = prepared_by_hand(&repo);
        assert_eq!(found.len(), 2, "{found:?}");
        assert!(
            found[0]
                .what
                .contains("ci.yml prepares the build by hand in 1 job beside the standard's hook: `arduino/setup-protoc`")
        );
        assert!(found[1].what.contains("does not hold `arduino/setup-protoc` yet"));
        let workflow = String::from_utf8_lossy(&found[0].repair.as_ref().unwrap().contents).into_owned();
        let action = String::from_utf8_lossy(&found[1].repair.as_ref().unwrap().contents).into_owned();
        assert!(!workflow.contains("setup-protoc"), "{workflow}");
        assert!(action.contains("repo-token: ${{ github.token }}"), "{action}");

        let (_dir, repo) = repo_with(&[("lyrn.toml", CHOSEN), (".github/workflows/ci.yml", &workflow), (prepare::ACTION, &action)]);
        assert!(prepared_by_hand(&repo).is_empty());
        // Without the hook nothing would run the step in its place: no finding.
        let unhooked = HOOKED.replace(
            "      - if: hashFiles('.github/actions/prepare/action.yml') != ''\n        uses: ./.github/actions/prepare\n",
            "",
        );
        let (_dir, repo) = repo_with(&[("lyrn.toml", CHOSEN), (".github/workflows/ci.yml", &unhooked)]);
        assert!(prepared_by_hand(&repo).is_empty());
    }

    /// The action lyrn 2.28.0 wrote: refused by GitHub, and right after `--fix`.
    #[test]
    fn an_action_s_script_names_its_shell() {
        const ACTION: &str = "name: Prepare\nruns:\n  using: composite\n  steps:\n    - name: Install NASM\n      run: sudo apt-get install -y nasm\n";
        let (_dir, repo) = repo_with(&[("lyrn.toml", CHOSEN), (prepare::ACTION, ACTION), ("action.yaml", ACTION)]);
        let found = actions_without_a_shell(&repo);
        assert_eq!(found.len(), 2, "{found:?}");
        let ours = found.iter().find(|f| f.what.starts_with(prepare::ACTION)).unwrap();
        assert_eq!(ours.level, super::super::Level::Fail);
        assert!(ours.what.contains("1 script with no `shell:`"), "{}", ours.what);
        let right = String::from_utf8_lossy(&ours.repair.as_ref().unwrap().contents).into_owned();
        assert!(right.contains("      shell: bash\n      run: sudo"), "{right}");
        let (_dir, repo) = repo_with(&[("lyrn.toml", CHOSEN), (prepare::ACTION, &right)]);
        assert!(actions_without_a_shell(&repo).is_empty());
    }

    const SHOPFRONTS: &str = "jobs:\n  check:\n    runs-on: ubuntu-latest\n    steps:\n      - run: curl -fsSL https://x/tools/install.sh | sh\n      - shell: pwsh\n        run: irm https://x/tools/install.ps1 | iex\n";
    const WINDOWS_ONLY: &str = "[page]\nassets = [\"demo-{tag}-x86_64-pc-windows-msvc.zip\", \"update.txt\"]\n";

    /// nitid's case: a program for Windows alone, its shopfronts checked on
    /// Linux - and the repair moves the check where the release goes.
    #[test]
    fn the_shopfronts_check_the_program_where_it_goes_out() {
        let (_dir, repo) = repo_with(&[("release.toml", WINDOWS_ONLY), (systems::SHOPFRONTS, SHOPFRONTS)]);
        let finding = shopfronts_runner(&repo).expect("Linux is not where it goes out");
        assert_eq!(finding.level, super::super::Level::Fail);
        let repaired = String::from_utf8_lossy(&finding.repair.as_ref().unwrap().contents).into_owned();
        assert_eq!(systems::runner_of(&repaired).as_deref(), Some("windows-latest"));

        let (_dir, repo) = repo_with(&[("release.toml", WINDOWS_ONLY), (systems::SHOPFRONTS, &repaired)]);
        assert!(shopfronts_runner(&repo).is_none());
        // A program for every system is checked on Linux.
        let (_dir, repo) = repo_with(&[("release.toml", "[page]\nassets = []\n"), (systems::SHOPFRONTS, &repaired)]);
        assert_eq!(shopfronts_runner(&repo).map(|f| f.level), Some(super::super::Level::Warn));
        // A file that installs lyrn for Linux alone cannot just move.
        let linux_only = SHOPFRONTS.replace("      - shell: pwsh\n        run: irm https://x/tools/install.ps1 | iex\n", "");
        let (_dir, repo) = repo_with(&[("release.toml", WINDOWS_ONLY), (systems::SHOPFRONTS, &linux_only)]);
        let finding = shopfronts_runner(&repo).unwrap();
        assert!(finding.repair.is_none() && finding.fix.as_deref().is_some_and(|f| f.contains("`lyrn upgrade` first")));
    }

    /// A job of the repository's own that the tag's check does not wait for
    /// is found, and the repair makes it wait.
    #[test]
    fn the_check_a_tag_waits_for_waits_for_every_job() {
        let ci = "jobs:\n  check:\n    runs-on: x\n  web:\n    runs-on: x\n  ci:\n    if: always()\n    needs:\n      - check\n    runs-on: x\n";
        let (_dir, repo) = repo_with(&[("lyrn.toml", CHOSEN), (summary::FILE, ci)]);
        let Outcome::Found(findings) = check(&repo) else {
            panic!("a summary job that skips `web` passed");
        };
        let finding = findings.iter().find(|f| f.what.contains("does not wait for `web`")).expect("the job is named");
        let repaired = String::from_utf8_lossy(&finding.repair.as_ref().expect("a repair").contents).into_owned();
        assert_eq!(summary::unwaited(&repaired), Some(Vec::new()), "{repaired}");

        let (_dir, repo) = repo_with(&[("lyrn.toml", CHOSEN), (summary::FILE, &repaired)]);
        let waits = |outcome: &Outcome| matches!(outcome, Outcome::Found(f) if f.iter().any(|f| f.what.contains("does not wait for")));
        assert!(!waits(&check(&repo)), "a summary that waits for every job is not a finding");
    }
}
