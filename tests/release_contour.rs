//! The release contour every form writes, held to what furca's release
//! engine reads and to the order a release goes out in.
//!
//! A release is the one moment a project's files are read by machines that
//! are not its CI - the engine, the forge, the registries, a stranger's
//! installer - and a mistake in them shows only then, on a tag that cannot
//! be taken back. So each form's contour is generated here and read the way
//! those machines read it.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use yaml_rust2::{Yaml, YamlLoader};

mod common;

/// The forms that start a repository: the docs form adds to one.
fn forms() -> impl Iterator<Item = &'static str> {
    common::FORMS.iter().copied().filter(|form| *form != "docs")
}

/// Generate `form` with `addons` into a fresh directory.
fn generate(form: &str, addons: &[&str]) -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("demo-tool");
    let mut cmd = common::lyrn();
    cmd.args(["new", "demo-tool", "--yes", "--no-hooks", "--repo", "owner/demo-tool", "--form", form])
        .arg("--path")
        .arg(&root);
    cmd.args(common::host_args(form, addons));
    if !addons.is_empty() {
        cmd.arg("--with").arg(addons.join(","));
    }
    cmd.assert().success();
    (dir, root)
}

/// The generated tree as its first commit: the engine reads a work tree, and
/// holds only the files git tracks.
fn commit(root: &Path) {
    for args in [
        &["init", "--quiet", "--initial-branch=main"][..],
        &["add", "."],
        &[
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@example.com",
            "commit",
            "--quiet",
            "-m",
            "feat: start",
        ],
    ] {
        let status = Command::new("git").args(args).current_dir(root).status().unwrap();
        assert!(status.success(), "git {args:?} in {}", root.display());
    }
}

fn workflow(root: &Path, name: &str) -> Option<Yaml> {
    let text = fs::read_to_string(root.join(".github/workflows").join(name)).ok()?;
    Some(YamlLoader::load_from_str(&text).unwrap().remove(0))
}

/// The jobs of a workflow, by id.
fn jobs(workflow: &Yaml) -> Vec<(String, &Yaml)> {
    workflow["jobs"]
        .as_hash()
        .expect("a workflow has jobs")
        .iter()
        .map(|(id, job)| (id.as_str().unwrap().to_string(), job))
        .collect()
}

fn needs(job: &Yaml) -> Vec<String> {
    match &job["needs"] {
        Yaml::String(one) => vec![one.clone()],
        Yaml::Array(many) => many.iter().filter_map(|n| n.as_str().map(String::from)).collect(),
        _ => Vec::new(),
    }
}

/// Every form writes a release.toml that furca's engine reads without a
/// problem, with every add-on: a key it does not know, a manifest or a
/// workflow that is not there, would stop the first release of a project
/// that was never released by hand.
#[test]
fn every_form_writes_a_release_toml_furca_reads() {
    for form in forms() {
        for addons in common::combinations(form) {
            let (_dir, root) = generate(form, &addons);
            if let Err(error) = furca_release::Config::load(&root) {
                panic!("{form} {addons:?}: furca does not read release.toml: {error}");
            }
        }
    }
}

/// The manifests release.toml names are every file of the project that says
/// its version: one left out keeps the old number after the bump, and the
/// shopfronts disagree from the first release on.
#[test]
fn release_toml_names_every_manifest_that_carries_the_version() {
    for form in forms() {
        for addons in common::combinations(form) {
            let (_dir, root) = generate(form, &addons);
            let config = furca_release::Config::load(&root).unwrap();
            let named: Vec<&str> = config.project.manifests.iter().map(String::as_str).collect();
            for manifest in ["Cargo.toml", "package.json", "tauri.conf.json"] {
                for found in files_named(&root, manifest) {
                    let text = fs::read_to_string(root.join(&found)).unwrap();
                    let versioned = if manifest == "Cargo.toml" {
                        let table: toml::Table = toml::from_str(&text).unwrap();
                        let in_package = table.get("package").and_then(|p| p.get("version")).and_then(|v| v.as_str()).is_some();
                        let in_workspace = table.get("workspace").and_then(|w| w.get("package")).and_then(|p| p.get("version")).is_some();
                        in_package || in_workspace
                    } else {
                        // A private package at 0.0.0 - mono's stand - says it
                        // has no version of its own and never ships.
                        let json: serde_json::Value = serde_json::from_str(&text).unwrap();
                        let placeholder = json["private"] == true && json["version"] == "0.0.0";
                        json.get("version").is_some() && !placeholder
                    };
                    // A member of a workspace takes its version from the root,
                    // which the root's entry covers.
                    let inherits = text.contains("version.workspace = true");
                    if versioned && !inherits {
                        assert!(
                            named.contains(&found.as_str()),
                            "{form} {addons:?}: {found} carries the version and release.toml does not name it"
                        );
                    }
                }
            }
        }
    }
}

/// Every manifest file under `root`, outside dependencies and builds, as a
/// `/`-separated path.
fn files_named(root: &Path, name: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        for entry in fs::read_dir(&dir).unwrap() {
            let path = entry.unwrap().path();
            let file = path.file_name().unwrap().to_string_lossy().into_owned();
            if path.is_dir() {
                if !matches!(file.as_str(), "node_modules" | "target" | ".git" | "dist") {
                    stack.push(path);
                }
            } else if file == name {
                found.push(path.strip_prefix(root).unwrap().to_string_lossy().replace('\\', "/"));
            }
        }
    }
    found
}

/// Every tree a release goes out of: the forms, and lyrn itself.
fn trees() -> Vec<(String, Option<tempfile::TempDir>, PathBuf)> {
    let mut trees: Vec<(String, Option<tempfile::TempDir>, PathBuf)> = forms()
        .map(|form| {
            let (dir, root) = generate(form, &[]);
            (form.to_string(), Some(dir), root)
        })
        .collect();
    trees.push(("lyrn".to_string(), None, Path::new(env!("CARGO_MANIFEST_DIR")).to_path_buf()));
    trees
}

/// The scripts of a job, one after another.
fn scripts(job: &Yaml) -> String {
    let steps = job["steps"].as_vec().expect("a job has steps");
    steps.iter().filter_map(|s| s["run"].as_str()).collect::<Vec<_>>().join("\n")
}

/// A release is one pass of ci.yml: the job that asks furca whether one is due,
/// the checks, the job that answers for all of them, and the one that sets the
/// tag - after it, so a tag only ever names a commit found green. Nothing else
/// of the repository releases, and the engine that decides is the one lyrn
/// itself is built with.
#[test]
fn every_release_is_one_pass() {
    let manifest = fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml")).unwrap();
    let manifest: toml::Table = toml::from_str(&manifest).unwrap();
    let engine = match &manifest["dependencies"]["furca-release"] {
        toml::Value::String(version) => version.clone(),
        table => table["version"].as_str().unwrap().to_string(),
    };
    for (name, _dir, root) in &trees() {
        assert!(
            !root.join(".github/workflows/release.yml").exists(),
            "{name}: a release.yml beside the pass releases twice"
        );
        let ci = workflow(root, "ci.yml").unwrap_or_else(|| panic!("{name}: no ci.yml"));
        let jobs = jobs(&ci);
        let job = |id: &str| {
            jobs.iter()
                .find(|(i, _)| i == id)
                .map(|(_, job)| *job)
                .unwrap_or_else(|| panic!("{name}: no `{id}` job"))
        };

        let plan = job("plan");
        assert!(scripts(plan).contains("furca release due"), "{name}: `plan` does not ask furca");
        let action = plan["steps"]
            .as_vec()
            .unwrap()
            .iter()
            .filter_map(|s| s["uses"].as_str())
            .find(|u| u.starts_with("lacodda/furca@"));
        assert_eq!(action, Some(format!("lacodda/furca@v{engine}").as_str()), "{name}");

        let publish = job("publish");
        assert!(needs(publish).contains(&"ci".to_string()), "{name}: the tag does not wait for `ci`");
        let tags = |job: &Yaml| job["steps"].as_vec().is_some() && scripts(job).contains("refs/tags/$TAG\"\n");
        for (id, job) in &jobs {
            assert_eq!(tags(job), id == "publish", "{name}: `{id}`");
        }
        // The page is put out last: a run that stopped before is started again.
        let script = scripts(publish);
        let order = ["gh release create", "git push origin", "--draft=false"].map(|step| script.find(step).unwrap_or_else(|| panic!("{name}: no `{step}`")));
        assert!(order.is_sorted(), "{name}: {order:?}");

        let mut before: Vec<String> = needs(job("ci"));
        before.extend(["ci".to_string(), "publish".to_string()]);
        for (id, _) in &jobs {
            assert!(before.contains(id), "{name}: `ci` does not wait for `{id}`");
        }

        assert!(
            root.join(".github/workflows/rerun.yml").is_file(),
            "{name}: nothing starts a run again that had no machine"
        );
    }
}

/// Nothing goes to a registry before the release is out: an npm wrapper
/// downloads its binary from the release page, and published first it
/// answers `npm install` with a 404 until the archives arrive - lyrn 2.10.0
/// did, on the CI of its templates. A tag pushed with the workflow's own token
/// starts nothing, so the pass starts publish.yml by name, and every job there
/// needs the one that waits for the page.
#[test]
fn every_publish_waits_for_the_release() {
    let mut held = 0;
    for (name, _dir, root) in &trees() {
        let ci = workflow(root, "ci.yml").unwrap();
        let ci = jobs(&ci);
        let (_, pass) = ci.iter().find(|(id, _)| id == "publish").unwrap();
        let starts = scripts(pass).contains("gh workflow run publish.yml --ref \"$TAG\" -f tag=\"$TAG\"");
        let may_start = pass["permissions"]["actions"].as_str() == Some("write");
        let config = furca_release::Config::load(root).unwrap();
        let Some(publish) = workflow(root, "publish.yml") else {
            assert!(!starts && !may_start, "{name}: the pass starts a publish.yml that is not there");
            assert_eq!(config.ci.publish, None, "{name}");
            assert!(config.package.is_empty(), "{name}: nothing publishes the packages of release.toml");
            continue;
        };
        assert!(starts && may_start, "{name}: the pass does not start publish.yml");
        assert_eq!(config.ci.publish.as_deref(), Some("publish.yml"), "{name}");
        assert!(publish["on"]["push"].is_badvalue(), "{name}: publish.yml starts on a push as well");
        assert!(!publish["on"]["workflow_dispatch"]["inputs"]["tag"].is_badvalue(), "{name}");
        let jobs = jobs(&publish);
        let (_, wait) = jobs
            .iter()
            .find(|(id, _)| id == "release")
            .unwrap_or_else(|| panic!("{name}: publish.yml has no `release` job to wait with"));
        let script = scripts(wait);
        assert!(
            script.contains("--json isDraft") && script.contains("= false"),
            "{name}: the `release` job does not wait for the page"
        );
        for (id, job) in jobs.iter().filter(|(id, _)| id != "release") {
            assert!(
                needs(job).contains(&"release".to_string()),
                "{name}: the `{id}` job of publish.yml does not wait for the release"
            );
        }
        held += 1;
    }
    assert!(held >= 5, "only {held} publish workflows were looked at");
}

/// Every form's release page ends with the `Checked live` list: the notes are
/// the changelog's section and then .github/release-notes.md, and the list
/// has a box for how the release reaches a machine and one for running it by
/// hand.
#[test]
fn every_release_page_ends_with_the_checklist() {
    for (name, _dir, root) in &trees() {
        let ci = workflow(root, "ci.yml").unwrap();
        let script: String = jobs(&ci).iter().filter(|(id, _)| id == "publish").map(|(_, job)| scripts(job)).collect();
        assert!(
            script.contains("cat .github/release-notes.md >> release-notes.md"),
            "{name}: the notes do not end with .github/release-notes.md"
        );
        assert!(
            script.contains("--notes-file release-notes.md"),
            "{name}: the release is not written from the notes"
        );

        let notes = fs::read_to_string(root.join(".github/release-notes.md")).unwrap();
        assert!(notes.starts_with("### Checked live\n"), "{name}: {notes}");
        let boxes = notes.lines().filter(|l| l.starts_with("- [ ] ")).count();
        assert!(boxes >= 2, "{name}: the checklist has {boxes} boxes:\n{notes}");
        assert!(notes.contains("Run by hand"), "{name}: {notes}");
    }
}

/// The notes are cut out of CHANGELOG.md under the heading cliff.toml writes:
/// the two are files of one standard, and a heading the step does not know stops
/// a release after everything else has passed.
#[cfg(unix)]
#[test]
fn the_release_notes_are_found_under_the_heading_the_changelog_gets() {
    for (name, _dir, root) in &trees() {
        let cliff = fs::read_to_string(root.join("cliff.toml")).unwrap();
        let heading = cliff
            .lines()
            .map(str::trim)
            .find(|line| line.starts_with("## ") && line.contains("{{ version"))
            .unwrap_or_else(|| panic!("{name}: cliff.toml writes no heading for a version"));
        let heading = |version: &str| {
            let (before, rest) = heading.split_once("{{ version").unwrap();
            format!("{before}{version}{}", rest.split_once("}}").unwrap().1)
        };
        let changelog = format!(
            "# Changelog\n\n{}\n\n### Features\n\n- The next one\n\n{}\n\n### Features\n\n- This one\n\n{}\n\n- The one before\n",
            heading("9.9.90"),
            heading("9.9.9"),
            heading("9.9.8")
        );

        let ci = workflow(root, "ci.yml").unwrap();
        let publish = jobs(&ci).into_iter().find(|(id, _)| id == "publish").unwrap().1;
        let step = publish["steps"]
            .as_vec()
            .unwrap()
            .iter()
            .find(|step| step["name"].as_str() == Some("Write the release notes"))
            .unwrap_or_else(|| panic!("{name}: no step writes the release notes"));

        let work = tempfile::tempdir().unwrap();
        fs::write(work.path().join("CHANGELOG.md"), changelog).unwrap();
        fs::create_dir(work.path().join(".github")).unwrap();
        fs::write(work.path().join(".github/release-notes.md"), "### Checked live\n").unwrap();
        let out = Command::new("bash")
            .args(["-e", "-c", step["run"].as_str().unwrap()])
            .current_dir(work.path())
            .env("VERSION", "9.9.9")
            .output()
            .unwrap();
        assert!(out.status.success(), "{name}: {}", String::from_utf8_lossy(&out.stderr));
        let notes = fs::read_to_string(work.path().join("release-notes.md")).unwrap();
        assert!(notes.contains("- This one") && notes.ends_with("### Checked live\n"), "{name}: {notes}");
        assert!(!notes.contains("The next one") && !notes.contains("The one before"), "{name}: {notes}");
    }
}

/// What the pass packs is what release.toml says the page carries, and
/// `lyrn check` finds the two in agreement in every form.
#[test]
fn the_pass_and_release_toml_agree_in_every_form() {
    for form in forms() {
        let (_dir, root) = generate(form, &[]);
        commit(&root);
        let report = run(&root);
        let release = report
            .lines()
            .find(|l| l.split_whitespace().nth(1) == Some("release"))
            .unwrap_or_else(|| panic!("{form}: {report}"));
        assert!(
            release.starts_with('✓') && release.ends_with("; ci.yml puts it out in one pass"),
            "{form}: {report}"
        );
    }

    // `self-update` reads what each channel offers off the release page.
    let (_dir, root) = generate("cli", &["self-update"]);
    let ci = root.join(".github/workflows/ci.yml");
    let text = fs::read_to_string(&ci).unwrap();
    commit(&root);
    assert!(fs::read_to_string(root.join("release.toml")).unwrap().contains("\"channels.json\""));
    assert!(run(&root).contains("✓ release"), "{}", run(&root));
    let packed = "macOS) target=aarch64-apple-darwin;";
    assert!(text.contains(packed));
    fs::write(&ci, text.replace("aarch64-apple-darwin", "x86_64-apple-darwin")).unwrap();
    commit(&root);
    let report = run(&root);
    assert!(
        report.contains("release.toml promises an archive for aarch64-apple-darwin, and ci.yml names no such target"),
        "{report}"
    );
}

/// GitHub has few machines with macOS: a push is not one that waits for them.
#[test]
fn no_push_asks_for_macos() {
    for form in forms() {
        let (_dir, root) = generate(form, &[]);
        commit(&root);
        let out = common::lyrn().args(["ci", "--list"]).current_dir(&root).output().unwrap();
        let listed = String::from_utf8(out.stdout).unwrap();
        assert!(out.status.success(), "{form}: {}", String::from_utf8_lossy(&out.stderr));
        assert!(listed.contains("ci.yml") && !listed.contains("computed when"), "{form}: {listed}");
        // By the runner a job asks for: on a Mac every line says "run on macOS".
        let asks = ["macos-", "a macos job"].iter().any(|word| listed.to_lowercase().contains(word));
        assert!(!asks, "{form}: {listed}");
    }
}

/// What `lyrn check` says of the repository, without the build `commands`
/// reads the program's `--help` from: a stand-in newer than the sources
/// spares it. What the program says is not looked at here.
fn run(root: &Path) -> String {
    let program = root.join("target/debug").join(format!("demo-tool{}", std::env::consts::EXE_SUFFIX));
    fs::create_dir_all(program.parent().unwrap()).unwrap();
    fs::copy(env!("CARGO_BIN_EXE_lyrn"), &program).unwrap();
    fs::File::options()
        .write(true)
        .open(&program)
        .unwrap()
        .set_modified(std::time::SystemTime::now())
        .unwrap();
    let out = common::lyrn().arg("check").arg(root).env_remove("CARGO_TARGET_DIR").output().unwrap();
    String::from_utf8(out.stdout).unwrap()
}

/// The engine holds every target an installer asks for to the files the
/// release page will carry, and `lyrn check` reports it: kasl's installer
/// once asked for archives no release had ever built.
#[test]
fn the_installers_ask_for_what_the_release_page_carries() {
    let (_dir, root) = generate("cli", &[]);
    commit(&root);
    let report = run(&root);
    let installers = report.lines().find(|l| l.contains(" installers ")).unwrap_or_else(|| panic!("{report}"));
    assert!(
        installers.starts_with('✓') && installers.contains("for files the release page carries"),
        "{report}"
    );
    assert!(report.lines().any(|l| l.starts_with("✓ release ")), "{report}");

    let sh = fs::read_to_string(root.join("tools/install.sh")).unwrap();
    fs::write(
        root.join("tools/install.sh"),
        sh.replace("x86_64-unknown-linux-musl", "x86_64-unknown-linux-gnu"),
    )
    .unwrap();
    let report = run(&root);
    assert!(report.contains("✗ installers"), "{report}");
    assert!(report.contains("asks for x86_64-unknown-linux-gnu"), "{report}");
}

/// A build for Linux linked against the newest runner's C library asks every
/// machine for one as new: `lyrn check` says so where the installer brings
/// one, and has nothing to say about the static build the form makes, nor
/// about one built on an older runner on purpose.
#[test]
fn a_linux_build_that_only_new_machines_start_is_said() {
    let (_dir, root) = generate("cli", &[]);
    commit(&root);
    let said = |report: &str| report.contains("starts only where glibc is as new as on ubuntu-latest");
    let report = run(&root);
    assert!(!said(&report), "{report}");

    let workflow = root.join(".github/workflows/ci.yml");
    for file in [
        workflow.clone(),
        root.join("release.toml"),
        root.join("tools/install.sh"),
        root.join("npm/download.js"),
    ] {
        let text = fs::read_to_string(&file).unwrap();
        assert!(text.contains("x86_64-unknown-linux-musl"), "{}", file.display());
        fs::write(&file, text.replace("x86_64-unknown-linux-musl", "x86_64-unknown-linux-gnu")).unwrap();
    }
    let report = run(&root);
    assert!(said(&report) && report.contains(".github/workflows/ci.yml"), "{report}");
    assert!(!report.contains("✗ installers"), "a warning, not a failure:\n{report}");

    let text = fs::read_to_string(&workflow).unwrap();
    let older = text.replace("ubuntu-latest", "ubuntu-22.04");
    assert_ne!(older, text);
    fs::write(&workflow, older).unwrap();
    let report = run(&root);
    assert!(!said(&report), "{report}");
}

/// A program released for Windows alone is asked for no install.sh: nitid
/// kept one that only says so, because `[post.install]` wanted the file, and
/// `installers` then warned that it named no target. Neither the script nor
/// its absence is anything to look at.
#[test]
fn a_program_for_windows_alone_needs_no_install_sh() {
    let (_dir, root) = generate("cli", &[]);
    let release = fs::read_to_string(root.join("release.toml")).unwrap();
    let windows_only: String = release
        .lines()
        .filter(|l| !l.contains("-unknown-linux-musl.tar.gz") && !l.contains("-apple-darwin.tar.gz"))
        .map(|l| format!("{l}\n"))
        .collect();
    assert_ne!(windows_only, release, "the page lists archives for other systems to take out");
    fs::write(root.join("release.toml"), windows_only).unwrap();
    fs::write(
        root.join("tools/install.sh"),
        "#!/bin/sh\n# owner/demo-tool runs on Windows only: install it with tools/install.ps1.\necho 'Windows only' >&2\nexit 1\n",
    )
    .unwrap();
    commit(&root);
    // A stand-in for the program spares `commands` a build, as above.
    let program = root.join("target/debug").join(format!("demo-tool{}", std::env::consts::EXE_SUFFIX));
    fs::create_dir_all(program.parent().unwrap()).unwrap();
    fs::copy(env!("CARGO_BIN_EXE_lyrn"), &program).unwrap();
    fs::File::options()
        .write(true)
        .open(&program)
        .unwrap()
        .set_modified(std::time::SystemTime::now())
        .unwrap();
    let report = run(&root);
    assert!(report.lines().any(|l| l.starts_with("✓ installers ")), "{report}");
    assert!(!report.contains("names no target"), "{report}");
    assert!(report.lines().any(|l| l.starts_with("✓ release ")), "{report}");

    fs::remove_file(root.join("tools/install.sh")).unwrap();
    let out = Command::new("git")
        .args(["rm", "--quiet", "--cached", "tools/install.sh"])
        .current_dir(&root)
        .output()
        .unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let report = run(&root);
    assert!(report.lines().any(|l| l.starts_with("✓ installers ")), "{report}");
    assert!(report.lines().any(|l| l.starts_with("✓ release ")), "without install.sh too:\n{report}");
}

/// lyrn's own installers are the ones the cli form writes, rendered for lyrn:
/// the comments are lyrn's to word, and every line that runs is the form's.
/// So the form's own test that runs its installers against a release served
/// from the machine - on three systems, in the CI of the cli form - holds
/// lyrn's as well, and a fix made to one cannot miss the other.
#[test]
fn lyrn_installs_itself_with_the_cli_form_s_installers() {
    let code = |text: &str| -> Vec<String> {
        text.lines()
            .map(str::trim)
            .filter(|line| !line.is_empty() && !line.starts_with('#'))
            .map(str::to_string)
            .collect()
    };
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("lyrn");
    common::lyrn()
        .args(["new", "lyrn", "--yes", "--no-hooks", "--repo", "lacodda/lyrn", "--form", "cli", "--path"])
        .arg(&root)
        .assert()
        .success();
    let own = Path::new(env!("CARGO_MANIFEST_DIR"));
    for installer in ["tools/install.sh", "tools/install.ps1"] {
        let form = code(&fs::read_to_string(root.join(installer)).unwrap());
        let lyrn = code(&fs::read_to_string(own.join(installer)).unwrap().replace("\r\n", "\n"));
        assert_eq!(lyrn, form, "lyrn's {installer} runs other lines than the cli form's");
    }
}

/// The installers a form writes are scripts a shell accepts: the cli form's
/// install.sh shipped `${{{ env_prefix }}_VERSION:-}` unrendered, a bad
/// substitution sh refuses before it runs a line.
#[cfg(unix)]
#[test]
fn the_unix_installer_is_a_script_sh_accepts() {
    for form in ["cli", "workspace"] {
        let (_dir, root) = generate(form, &[]);
        let out = Command::new("sh").arg("-n").arg(root.join("tools/install.sh")).output().unwrap();
        assert!(out.status.success(), "{form}: sh refuses install.sh: {}", String::from_utf8_lossy(&out.stderr));
        let text = fs::read_to_string(root.join("tools/install.sh")).unwrap();
        assert!(text.contains("${DEMO_TOOL_VERSION:-}"), "{form}: the pinned version is not read:\n{text}");
    }
}

/// The summary job answers for every other one: a job added without being
/// named in its `needs` is one a release would never wait for. What waits for
/// the summary - the job that puts the release out - is not one of them.
fn assert_ci_answers_for_every_job(workflow: &Yaml, whose: &str) {
    let jobs = jobs(workflow);
    let (_, ci) = jobs.iter().find(|(id, _)| id == "ci").unwrap_or_else(|| panic!("{whose}: no `ci` job"));
    assert_eq!(ci["name"].as_str(), Some("ci"), "{whose}: the check is named `ci`");
    assert_eq!(ci["if"].as_str(), Some("always()"), "{whose}: a skipped summary would count as passed");
    let mut wanted: Vec<String> = jobs
        .iter()
        .filter(|(id, job)| id != "ci" && !needs(job).iter().any(|need| need == "ci"))
        .map(|(id, _)| id.clone())
        .collect();
    let mut named = needs(ci);
    wanted.sort();
    named.sort();
    assert_eq!(named, wanted, "{whose}: `ci` needs every other job");
}

/// One check for a release tag to wait for, in every form and in lyrn's own
/// CI: the ruleset names `ci`, and no matrix changing breaks the next tag.
#[test]
fn one_job_answers_for_the_whole_ci() {
    for form in forms() {
        for addons in common::combinations(form) {
            let (_dir, root) = generate(form, &addons);
            let ci = workflow(&root, "ci.yml").unwrap_or_else(|| panic!("{form}: no ci.yml"));
            assert_ci_answers_for_every_job(&ci, &format!("{form} {addons:?}"));
        }
    }
    let own = fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join(".github/workflows/ci.yml")).unwrap();
    assert_ci_answers_for_every_job(&YamlLoader::load_from_str(&own).unwrap()[0], "lyrn");
}
