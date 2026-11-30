//! `lyrn deps`: when the stack was last brought up to date, and which
//! dependencies are behind.
//!
//! The line brings its whole stack up to date at the start of a version, at
//! most once a week, in one `chore(deps)` commit - majors included, with the
//! code fixed in the same commit. Whether the week has passed is read from the
//! history, by the fact. What to update is read from the lockfiles against the
//! registries: the version a build actually uses, beside the newest one there
//! is. A repository that carries templates pins what the projects it starts
//! will build with, and those pins are read the same way: nothing builds them
//! here, so no lockfile would say they fell behind.

use std::error::Error;
use std::path::PathBuf;
use std::process::Command as Process;

use regex::Regex;
use serde::Serialize;
use yaml_rust2::{Yaml, YamlLoader};

use crate::cli::ReportArgs;
use crate::commands::doctor::stack::{Stack, Standard};
use crate::commands::doctor::{Repo, is_test_material, stack_line};
use crate::commands::standing::StackFacts;
use crate::registries::{self, breaking, version_cmp};

/// A direct dependency, as the lockfile has it.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Locked {
    name: String,
    version: String,
}

/// The direct dependencies of one manifest, and the registry they come from.
struct Group {
    manifest: String,
    registry: Registry,
    locked: Vec<Locked>,
}

/// A registry's answer about one package: its newest version, or why there
/// is none.
type Answer = ((Registry, String), Result<Option<String>, String>);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Registry {
    Crates,
    Npm,
}

/// The stack's toolchain and the standard it is read against, as data.
#[derive(Serialize)]
struct Toolchain<'a> {
    edition: Option<&'a str>,
    msrv: Option<&'a str>,
    toolchain: Option<&'a str>,
    node: Option<u32>,
    pnpm: Option<&'a str>,
    actions_behind: Option<&'a [String]>,
    standard: StandardFacts<'a>,
}

#[derive(Serialize)]
struct StandardFacts<'a> {
    edition: &'a str,
    node: u32,
    pnpm: &'a str,
}

/// A dependency with a newer version out.
#[derive(Serialize)]
struct Behind {
    name: String,
    current: String,
    newest: String,
    /// Whether the newest is across a breaking version.
    breaking: bool,
}

/// A dependency whose registry could not be asked.
#[derive(Serialize)]
struct Unknown {
    name: String,
    current: String,
    error: String,
}

#[derive(Serialize)]
struct GroupReport {
    manifest: String,
    registry: &'static str,
    behind: Vec<Behind>,
    unknown: Vec<Unknown>,
    up_to_date: usize,
    #[serde(skip)]
    name_width: usize,
    #[serde(skip)]
    version_width: usize,
}

#[derive(Serialize)]
struct Summary {
    behind: usize,
    breaking: usize,
    unknown: usize,
}

#[derive(Serialize)]
struct Report<'a> {
    path: String,
    stack: Option<&'a StackFacts>,
    toolchain: Toolchain<'a>,
    rust: Option<&'a Rustup>,
    groups: &'a [GroupReport],
    summary: Summary,
}

pub fn run(args: ReportArgs) -> Result<(), Box<dyn Error>> {
    let path = args.path.unwrap_or_else(|| PathBuf::from("."));
    if !path.is_dir() {
        return Err(crate::fail::not_a_directory(&path, "deps"));
    }
    let repo = Repo::read(&path);
    let now = jiff::Timestamp::now();
    let stack = Stack::read(&repo, now);
    let standard = Standard::read();
    let facts = stack
        .updated
        .as_ref()
        .map(|updated| StackFacts::read(updated, now.to_zoned_datetime(jiff::tz::TimeZone::UTC).date()));
    let rust = if repo.has_file("Cargo.toml") { rustup_check() } else { None };

    let groups: Vec<Group> = cargo_groups(&repo)
        .into_iter()
        .chain(npm_groups(&repo))
        .chain(template_groups(&repo))
        .filter(|g| !g.locked.is_empty())
        .collect();
    let reports = ask_about(&groups);
    let summary = Summary {
        behind: reports.iter().map(|g| g.behind.len()).sum(),
        breaking: reports.iter().flat_map(|g| &g.behind).filter(|b| b.breaking).count(),
        unknown: reports.iter().map(|g| g.unknown.len()).sum(),
    };

    if args.format.json {
        let report = Report {
            path: repo.root.display().to_string(),
            stack: facts.as_ref(),
            toolchain: Toolchain {
                edition: stack.edition.as_deref(),
                msrv: stack.msrv.as_deref(),
                toolchain: stack.toolchain.as_deref(),
                node: stack.node,
                pnpm: stack.pnpm.as_deref(),
                actions_behind: stack.actions_behind.as_deref(),
                standard: StandardFacts {
                    edition: &standard.edition,
                    node: standard.node,
                    pnpm: &standard.pnpm,
                },
            },
            rust: rust.as_ref(),
            groups: &reports,
            summary,
        };
        return crate::out::json(&report);
    }

    say!("lyrn deps: {}\n", repo.root.display());
    if let Some(facts) = &facts {
        say!("stack     {}", facts.text());
        if facts.due {
            say!("          the next stage starts with one `chore(deps)` commit: majors too, the code fixed in it");
        }
        if let Some(tag) = &facts.skipped_by {
            say!("          {tag} began on a stack a week old or more and shipped without updating it");
        }
    }
    if let Some(line) = stack_line(&stack, &standard) {
        // The update has a line of its own above.
        let cells: Vec<&str> = line.split(" · ").filter(|c| !c.starts_with("updated")).collect();
        if !cells.is_empty() {
            say!("on        {}", cells.join(" · "));
        }
    }
    if let Some(rust) = &rust {
        say!("rust      {}", rust.text());
    }
    if reports.is_empty() {
        say!("\nNo lockfile to read dependencies from.");
        return Ok(());
    }
    for group in &reports {
        say!("\n{} - {}", group.manifest, group.registry);
        // Behind and unknown rows interleave by name, as the lockfile lists
        // them.
        let mut rows: Vec<(&str, &str, String)> = Vec::new();
        for behind in &group.behind {
            let note = if behind.breaking { "  a breaking version" } else { "" };
            rows.push((behind.name.as_str(), behind.current.as_str(), format!("→ {}{note}", behind.newest)));
        }
        for unknown in &group.unknown {
            rows.push((
                unknown.name.as_str(),
                unknown.current.as_str(),
                format!("? could not ask {} - {}", group.registry, unknown.error),
            ));
        }
        rows.sort_by(|a, b| a.0.cmp(b.0));
        let (width, version_width) = (group.name_width, group.version_width);
        for (name, current, what) in rows {
            say!("  {name:<width$}{current:<version_width$}{what}");
        }
        if group.up_to_date > 0 {
            say!("  ({} up to date)", group.up_to_date);
        }
    }
    say!();
    let mut line = match summary.behind {
        0 => "Every dependency is on its newest version".to_string(),
        1 => "1 dependency behind".to_string(),
        n => format!("{n} dependencies behind"),
    };
    if summary.breaking > 0 {
        line.push_str(&format!(", {} of them across a breaking version", summary.breaking));
    }
    if summary.unknown > 0 {
        line.push_str(&format!("; {} could not be asked about", summary.unknown));
    }
    say!("{line}.");
    Ok(())
}

/// Asks the registries about every dependency of every group, and sorts each
/// into behind, unknown or up to date.
fn ask_about(groups: &[Group]) -> Vec<GroupReport> {
    // Every name once, asked side by side: the registries have nothing to
    // wait for between questions.
    let mut names: Vec<(Registry, String)> = groups.iter().flat_map(|g| g.locked.iter().map(|l| (g.registry, l.name.clone()))).collect();
    names.sort_by(|a, b| (a.0 as u8, &a.1).cmp(&(b.0 as u8, &b.1)));
    names.dedup();
    let newest: Vec<Answer> = std::thread::scope(|scope| {
        names
            .chunks(8)
            .flat_map(|chunk| {
                let handles: Vec<_> = chunk
                    .iter()
                    .map(|(registry, name)| {
                        scope.spawn(move || {
                            let answer = match registry {
                                Registry::Crates => registries::newest_crate(name),
                                Registry::Npm => registries::npm_latest(name),
                            };
                            ((*registry, name.clone()), answer)
                        })
                    })
                    .collect();
                handles
                    .into_iter()
                    .map(|h| h.join().expect("asking a registry does not panic"))
                    .collect::<Vec<_>>()
            })
            .collect()
    });
    let lookup = |registry: Registry, name: &str| newest.iter().find(|((r, n), _)| *r == registry && n == name).map(|(_, a)| a);

    let mut reports = Vec::new();
    for group in groups {
        let registry = match group.registry {
            Registry::Crates => "crates.io",
            Registry::Npm => "npm",
        };
        let mut report = GroupReport {
            manifest: group.manifest.clone(),
            registry,
            behind: Vec::new(),
            unknown: Vec::new(),
            up_to_date: 0,
            name_width: group.locked.iter().map(|l| l.name.len()).max().unwrap_or(4) + 2,
            version_width: group.locked.iter().map(|l| l.version.len()).max().unwrap_or(5) + 2,
        };
        for locked in &group.locked {
            match lookup(group.registry, &locked.name) {
                Some(Ok(Some(newest))) if behind_by(&locked.version, newest) => report.behind.push(Behind {
                    name: locked.name.clone(),
                    current: locked.version.clone(),
                    newest: newest.clone(),
                    breaking: breaking(&locked.version, newest),
                }),
                Some(Ok(_)) => report.up_to_date += 1,
                Some(Err(reason)) => report.unknown.push(Unknown {
                    name: locked.name.clone(),
                    current: locked.version.clone(),
                    error: reason.clone(),
                }),
                None => {}
            }
        }
        reports.push(report);
    }
    reports
}

/// Whether a version is behind the newest. A pin of fewer than three numbers
/// asks Cargo for the newest compatible one, so only a breaking version can
/// leave it behind.
fn behind_by(version: &str, newest: &str) -> bool {
    if version.split('.').count() < 3 {
        breaking(version, newest)
    } else {
        version_cmp(version, newest).is_lt()
    }
}

/// What `rustup check` says about the stable toolchain.
#[derive(Serialize, Debug, PartialEq, Eq)]
struct Rustup {
    /// The stable toolchain installed here.
    installed: String,
    /// The newest stable there is.
    newest: String,
    up_to_date: bool,
}

impl Rustup {
    fn text(&self) -> String {
        if self.up_to_date {
            format!("stable {}, the newest", self.installed)
        } else {
            format!("stable {} here, {} is out - `rustup update stable`", self.installed, self.newest)
        }
    }
}

/// What `rustup check` says, when rustup is here.
fn rustup_check() -> Option<Rustup> {
    let out = Process::new("rustup").arg("check").output().ok()?;
    parse_rustup_check(&String::from_utf8_lossy(&out.stdout))
}

/// `stable-<host> - up to date: 1.99.1 (…)`, or `- update available: 1.98.0
/// (…) -> 1.99.1 (…)`; rustup has written both with and without capitals.
fn parse_rustup_check(text: &str) -> Option<Rustup> {
    let line = text.lines().find(|l| l.starts_with("stable-"))?;
    let (_, state) = line.split_once(" - ")?;
    let (status, versions) = state.split_once(':')?;
    let version = |s: &str| s.split_whitespace().next().unwrap_or_default().to_string();
    if status.trim().eq_ignore_ascii_case("update available") {
        let (from, to) = versions.split_once("->")?;
        Some(Rustup {
            installed: version(from),
            newest: version(to),
            up_to_date: false,
        })
    } else {
        Some(Rustup {
            installed: version(versions),
            newest: version(versions),
            up_to_date: true,
        })
    }
}

/// The direct dependencies of every package the repository builds, at the
/// versions Cargo.lock resolves them to.
fn cargo_groups(repo: &Repo) -> Vec<Group> {
    let mut groups = Vec::new();
    for lock in repo.files_named("Cargo.lock").filter(|l| !is_test_material(l)) {
        let dir = lock.strip_suffix("Cargo.lock").unwrap_or_default();
        let Some(table) = repo.read_text(lock).and_then(|t| toml::from_str::<toml::Table>(&t).ok()) else {
            continue;
        };
        let packages: Vec<&toml::Table> = table
            .get("package")
            .and_then(|p| p.as_array())
            .into_iter()
            .flatten()
            .filter_map(|p| p.as_table())
            .collect();
        let field = |p: &toml::Table, key: &str| p.get(key).and_then(|v| v.as_str()).map(str::to_string);
        let version_of = |name: &str, pinned: Option<&str>| -> Option<String> {
            if let Some(pinned) = pinned {
                return Some(pinned.to_string());
            }
            let found: Vec<String> = packages
                .iter()
                .filter(|p| field(p, "name").as_deref() == Some(name))
                .filter_map(|p| field(p, "version"))
                .collect();
            (found.len() == 1).then(|| found[0].clone())
        };
        // The packages built here have no source; each lists what it uses.
        for package in packages.iter().filter(|p| p.get("source").is_none()) {
            let Some(name) = field(package, "name") else { continue };
            let manifest = repo
                .files_named("Cargo.toml")
                .filter(|m| m.starts_with(dir) && !is_test_material(m))
                .find(|m| {
                    repo.read_text(m)
                        .and_then(|t| toml::from_str::<toml::Table>(&t).ok())
                        .and_then(|t| t.get("package")?.get("name")?.as_str().map(|n| n == name))
                        .unwrap_or(false)
                })
                .map(str::to_string)
                .unwrap_or_else(|| format!("{dir}Cargo.toml ({name})"));
            let mut locked = Vec::new();
            for dependency in package
                .get("dependencies")
                .and_then(|d| d.as_array())
                .into_iter()
                .flatten()
                .filter_map(|d| d.as_str())
            {
                let mut words = dependency.split_whitespace();
                let Some(dep) = words.next() else { continue };
                // A sibling built here is not on crates.io.
                if packages.iter().any(|p| p.get("source").is_none() && field(p, "name").as_deref() == Some(dep)) {
                    continue;
                }
                if let Some(version) = version_of(dep, words.next()) {
                    locked.push(Locked {
                        name: dep.to_string(),
                        version,
                    });
                }
            }
            locked.sort_by(|a, b| a.name.cmp(&b.name));
            groups.push(Group {
                manifest,
                registry: Registry::Crates,
                locked,
            });
        }
    }
    groups
}

/// The direct dependencies of every package.json beside a pnpm lockfile, at
/// the versions the lockfile resolves them to.
fn npm_groups(repo: &Repo) -> Vec<Group> {
    let mut groups = Vec::new();
    for lock in repo.files_named("pnpm-lock.yaml").filter(|l| !is_test_material(l)) {
        let dir = lock.strip_suffix("pnpm-lock.yaml").unwrap_or_default();
        let Some(doc) = repo
            .read_text(lock)
            .and_then(|t| YamlLoader::load_from_str(&t).ok())
            .and_then(|mut d| (!d.is_empty()).then(|| d.swap_remove(0)))
        else {
            continue;
        };
        let Some(importers) = doc["importers"].as_hash() else { continue };
        for (importer, sections) in importers {
            let Some(importer) = importer.as_str() else { continue };
            let manifest = if importer == "." {
                format!("{dir}package.json")
            } else {
                format!("{dir}{importer}/package.json")
            };
            let mut locked = Vec::new();
            for section in ["dependencies", "devDependencies", "optionalDependencies"] {
                let Some(entries) = sections[section].as_hash() else { continue };
                for (name, entry) in entries {
                    let (Some(name), Some(version)) = (name.as_str(), entry["version"].as_str()) else {
                        continue;
                    };
                    // A link or a workspace sibling is not on the registry.
                    if version.starts_with("link:")
                        || version.starts_with("file:")
                        || matches!(entry["specifier"], Yaml::String(ref s) if s.starts_with("workspace:"))
                    {
                        continue;
                    }
                    let version = version.split('(').next().unwrap_or(version);
                    locked.push(Locked {
                        name: name.to_string(),
                        version: version.to_string(),
                    });
                }
            }
            locked.sort_by(|a, b| a.name.cmp(&b.name));
            groups.push(Group {
                manifest,
                registry: Registry::Npm,
                locked,
            });
        }
    }
    groups
}

/// The dependencies a repository's templates pin: every `package.json.tmpl`
/// and `Cargo.toml.tmpl`, and the dowel-ui its copies were taken from.
fn template_groups(repo: &Repo) -> Vec<Group> {
    let mut groups = Vec::new();
    for file in repo.files.iter().filter(|f| !is_test_material(f)) {
        let (registry, locked) = match file.rsplit('/').next() {
            Some("package.json.tmpl") => (Registry::Npm, repo.read_text(file).map(|t| npm_pins(&t))),
            Some("Cargo.toml.tmpl") => (Registry::Crates, repo.read_text(file).map(|t| cargo_pins(&t))),
            Some("VERSION") if file.ends_with("templates/dowel/VERSION") => (
                Registry::Npm,
                repo.read_text(file).map(|t| {
                    vec![Locked {
                        name: "dowel-ui".to_string(),
                        version: t.trim().to_string(),
                    }]
                }),
            ),
            _ => continue,
        };
        groups.push(Group {
            manifest: file.clone(),
            registry,
            locked: locked.unwrap_or_default(),
        });
    }
    groups
}

/// The versions a `package.json` template pins. Read line by line: the
/// sections an add-on switches leave it no longer JSON.
fn npm_pins(text: &str) -> Vec<Locked> {
    let opens = Regex::new(r#"^\s*"(dependencies|devDependencies|optionalDependencies)":\s*\{"#).expect("a valid pattern");
    let pin = Regex::new(r#"^\s*"([^"]+)":\s*"[\^~]?(\d[^"]*)""#).expect("a valid pattern");
    let mut inside = false;
    let mut pins = Vec::new();
    for line in text.lines() {
        if opens.is_match(line) {
            inside = true;
        } else if inside && line.trim_start().starts_with('}') {
            inside = false;
        } else if inside && let Some(found) = pin.captures(line) {
            pins.push(Locked {
                name: found[1].to_string(),
                version: found[2].to_string(),
            });
        }
    }
    pins.sort_by(|a, b| a.name.cmp(&b.name));
    pins.dedup();
    pins
}

/// The versions a `Cargo.toml` template pins, by line for the same reason. A
/// path dependency is a sibling, whatever version it names.
fn cargo_pins(text: &str) -> Vec<Locked> {
    let pin = Regex::new(r#"^([A-Za-z0-9_-]+)\s*=\s*(?:"([^"]+)"|\{.*\bversion\s*=\s*"([^"]+)")"#).expect("a valid pattern");
    let mut inside = false;
    let mut pins = Vec::new();
    for line in text.lines() {
        if line.starts_with('[') {
            inside = line.trim_end().trim_end_matches(']').ends_with("dependencies");
        } else if inside
            && !line.contains("path =")
            && let Some(found) = pin.captures(line)
        {
            let version = found.get(2).or_else(|| found.get(3)).map_or("", |m| m.as_str());
            if version.starts_with(|c: char| c.is_ascii_digit()) {
                pins.push(Locked {
                    name: found[1].to_string(),
                    version: version.to_string(),
                });
            }
        }
    }
    pins.sort_by(|a, b| a.name.cmp(&b.name));
    pins.dedup();
    pins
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
        let repo = Repo::read(dir.path());
        (dir, repo)
    }

    #[test]
    fn rustup_says_whether_stable_is_the_newest() {
        let current = "stable-x86_64-pc-windows-msvc - up to date: 1.99.1 (58cf8f9c3 2026-10-13)
rustup - up to date : 1.29.1
";
        assert_eq!(parse_rustup_check(current).map(|r| r.text()).as_deref(), Some("stable 1.99.1, the newest"));
        let behind = "stable-x86_64-unknown-linux-gnu - Update available : 1.98.0 (aaa 2026-09-01) -> 1.99.1 (bbb 2026-10-13)
";
        assert_eq!(
            parse_rustup_check(behind).map(|r| r.text()).as_deref(),
            Some("stable 1.98.0 here, 1.99.1 is out - `rustup update stable`")
        );
    }

    #[test]
    fn a_crate_s_dependencies_are_the_versions_its_lock_resolves() {
        let lock = "version = 4\n\n[[package]]\nname = \"demo\"\nversion = \"1.0.0\"\ndependencies = [\n \"demo-core\",\n \"serde\",\n \"toml 1.1.8\",\n]\n\n[[package]]\nname = \"demo-core\"\nversion = \"1.0.0\"\n\n[[package]]\nname = \"serde\"\nversion = \"1.0.229\"\nsource = \"registry+https://github.com/rust-lang/crates.io-index\"\n\n[[package]]\nname = \"toml\"\nversion = \"0.9.0\"\nsource = \"registry+https://github.com/rust-lang/crates.io-index\"\n\n[[package]]\nname = \"toml\"\nversion = \"1.1.8\"\nsource = \"registry+https://github.com/rust-lang/crates.io-index\"\n";
        let (_dir, repo) = repo_with(&[("Cargo.lock", lock), ("Cargo.toml", "[package]\nname = \"demo\"\n")]);
        let groups = cargo_groups(&repo);
        let demo = groups.iter().find(|g| g.manifest == "Cargo.toml").expect("the top package is read");
        assert_eq!(
            demo.locked,
            [
                Locked {
                    name: "serde".into(),
                    version: "1.0.229".into()
                },
                Locked {
                    name: "toml".into(),
                    version: "1.1.8".into()
                }
            ]
        );
    }

    #[test]
    fn a_package_s_dependencies_are_the_versions_pnpm_resolved() {
        let lock = "lockfileVersion: '9.0'\n\nimporters:\n\n  .:\n    dependencies:\n      astro:\n        specifier: ^7.3.8\n        version: 7.3.8(@types/node@24.19.1)\n      shared:\n        specifier: workspace:*\n        version: link:../shared\n    devDependencies:\n      '@types/node':\n        specifier: ^24\n        version: 24.19.1\n";
        let (_dir, repo) = repo_with(&[("docs/pnpm-lock.yaml", lock), ("docs/package.json", "{}")]);
        let groups = npm_groups(&repo);
        assert_eq!(groups.len(), 1);
        assert_eq!(groups[0].manifest, "docs/package.json");
        let names: Vec<(&str, &str)> = groups[0].locked.iter().map(|l| (l.name.as_str(), l.version.as_str())).collect();
        assert_eq!(names, [("@types/node", "24.19.1"), ("astro", "7.3.8")]);
    }

    #[test]
    fn a_template_s_pins_are_read_with_its_sections_still_in() {
        let package = r#"{
  "name": "{{ name }}",
  "version": "0.1.0",
  "dependencies": {
    "@base-ui/react": "^1.9.0",
{{#router}}
    "react-router": "^8.5.0",
{{/router}}
    "shared": "workspace:*"
  },
  "peerDependencies": {
    "react": ">=18"
  },
  "devDependencies": {
    "vite": "~8.3.5"
  }
}
"#;
        let cargo = r#"[package]
name = "{{ name }}"
version = "0.1.0"

[target.'cfg(windows)'.build-dependencies]
winresource = "0.1"

[dependencies]
anyhow = "1"
clap = { version = "4", features = ["derive"] }
{{#keyring}}
keyring = { version = "4" }
{{/keyring}}
sibling = { path = "../sibling", version = "0.1.0" }
shared = { workspace = true }

[profile.release]
lto = true
"#;
        let (_dir, repo) = repo_with(&[
            ("src/templates/spa/package.json.tmpl", package),
            ("src/templates/cli/Cargo.toml.tmpl", cargo),
            ("src/templates/dowel/VERSION", "0.40.0\n"),
            ("src/templates/spa/index.html.tmpl", "<html></html>\n"),
        ]);
        let groups = template_groups(&repo);
        let pins = |file: &str| -> Vec<(String, String)> {
            let group = groups.iter().find(|g| g.manifest == file).unwrap_or_else(|| panic!("{file} was not read"));
            group.locked.iter().map(|l| (l.name.clone(), l.version.clone())).collect()
        };
        let pairs = |list: &[(&str, &str)]| -> Vec<(String, String)> { list.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect() };

        assert_eq!(groups.len(), 3, "only the manifests and dowel's VERSION are pins");
        assert_eq!(
            pins("src/templates/spa/package.json.tmpl"),
            pairs(&[("@base-ui/react", "1.9.0"), ("react-router", "8.5.0"), ("vite", "8.3.5")])
        );
        assert_eq!(
            pins("src/templates/cli/Cargo.toml.tmpl"),
            pairs(&[("anyhow", "1"), ("clap", "4"), ("keyring", "4"), ("winresource", "0.1")])
        );
        assert_eq!(pins("src/templates/dowel/VERSION"), pairs(&[("dowel-ui", "0.40.0")]));
    }

    #[test]
    fn a_pin_of_two_numbers_falls_behind_only_at_a_breaking_version() {
        // Cargo takes the newest compatible one for "4": 4.6 is not behind it.
        assert!(!behind_by("4", "4.6.7"));
        assert!(!behind_by("0.12", "0.12.3"));
        assert!(behind_by("4", "5.0.0"));
        assert!(behind_by("0.12", "0.13.0"));
        // A pin of three numbers says what it was last moved to.
        assert!(behind_by("19.3.1", "19.3.2"));
        assert!(!behind_by("19.3.2", "19.3.2"));
    }
}
