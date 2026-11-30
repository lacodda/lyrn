//! `lyrn versions`: where the version is written, and where it went.
//!
//! One screen for the question every release ends with - did it all move? -
//! asked of the files and of the places the release goes: the manifests and
//! the wrapper's pin, Cargo.lock and the changelog, the tag, GitHub's latest
//! release, crates.io and npm. It says; it does not hold anything to a rule.
//! `lyrn check versions` is the gate.

use std::error::Error;
use std::path::PathBuf;

use serde::Serialize;

use crate::cli::ReportArgs;
use crate::commands::check::changelog;
use crate::commands::check::product::{Kind, Product};
use crate::commands::doctor::Repo;
use crate::commands::standing::Standing;
use crate::registries;

pub fn run(args: ReportArgs) -> Result<(), Box<dyn Error>> {
    let path = args.path.unwrap_or_else(|| PathBuf::from("."));
    if !path.is_dir() {
        return Err(crate::fail::not_a_directory(&path, "versions"));
    }
    let repo = Repo::read(&path);
    let product = Product::read(&repo);
    let mut written: Vec<Written> = Vec::new();

    for (manifest, version) in product.versioned() {
        written.push(Written {
            version: version.to_string(),
            place: manifest.path.clone(),
        });
    }
    for manifest in product.manifests.iter().filter(|m| m.kind == Kind::Package) {
        for (key, pin) in &manifest.binary_pins {
            written.push(Written {
                version: pin.clone(),
                place: format!("{} ({key})", manifest.path),
            });
        }
    }
    for lock in repo.files_named("Cargo.lock").filter(|l| !crate::commands::doctor::is_test_material(l)) {
        let Some(table) = repo.read_text(lock).and_then(|t| toml::from_str::<toml::Table>(&t).ok()) else {
            continue;
        };
        for package in table.get("package").and_then(|p| p.as_array()).into_iter().flatten() {
            if package.get("source").is_some() {
                continue;
            }
            let (Some(name), Some(version)) = (package.get("name").and_then(|n| n.as_str()), package.get("version").and_then(|v| v.as_str())) else {
                continue;
            };
            if product.owns(name) || name == product.name {
                written.push(Written {
                    version: version.to_string(),
                    place: format!("{lock} ({name})"),
                });
            }
        }
    }
    if let Some((version, rest)) = repo.read_text("CHANGELOG.md").and_then(|text| changelog::headings(&text).into_iter().next()) {
        let when = if rest.is_empty() { String::new() } else { format!(", {rest}") };
        written.push(Written {
            version,
            place: format!("CHANGELOG.md, the newest section{when}"),
        });
    }

    let version = product.version().map(|(_, version)| version.to_string());

    let mut released: Vec<Released> = Vec::new();
    if let Some(git) = &repo.git {
        released.push(match Standing::read(git).release {
            Some(release) => Released {
                source: Source::Tag,
                name: None,
                version: Some(release.tag.clone()),
                error: None,
                day: Some(release.day.clone()),
                commit: Some(release.commit.clone()),
                commits_since: Some(release.since.len()),
            },
            None => Released::of(Source::Tag, None, Ok(None)),
        });
    }
    if let Some(slug) = &product.github {
        released.push(Released::of(Source::Github, Some(slug.clone()), registries::github_latest(slug)));
    }
    let mut asked: Vec<(Kind, String)> = Vec::new();
    for manifest in &product.manifests {
        let Some(name) = manifest.name.as_deref() else { continue };
        if !manifest.publishable || !product.owns(name) || matches!(manifest.kind, Kind::Tauri) {
            continue;
        }
        if !asked.iter().any(|(k, n)| *k == manifest.kind && n == name) {
            asked.push((manifest.kind, name.to_string()));
        }
    }
    let answers: Vec<Released> = std::thread::scope(|scope| {
        let handles: Vec<_> = asked
            .iter()
            .map(|(kind, name)| {
                scope.spawn(move || match kind {
                    Kind::Cargo => Released::of(Source::Crates, Some(name.clone()), registries::newest_crate(name)),
                    _ => Released::of(Source::Npm, Some(name.clone()), registries::npm_latest(name)),
                })
            })
            .collect();
        handles.into_iter().map(|h| h.join().expect("asking a registry does not panic")).collect()
    });
    released.extend(answers);

    let mut distinct: Vec<String> = written.iter().map(|w| w.version.trim_start_matches('v').to_string()).collect();
    distinct.sort();
    distinct.dedup();
    let report = Report {
        path: repo.root.display().to_string(),
        name: &product.name,
        version: version.as_deref(),
        files_agree: (!distinct.is_empty()).then_some(distinct.len() == 1),
        written: &written,
        released: &released,
        distinct,
    };
    if args.format.json {
        return crate::out::json(&report);
    }

    let heading = match &report.version {
        Some(version) => format!("{} {version}", product.name),
        None => product.name.clone(),
    };
    say!("lyrn versions: {}, {heading}\n", repo.root.display());
    say!("Written");
    let rows: Vec<(String, String)> = written.iter().map(|w| (w.version.clone(), w.place.clone())).collect();
    print_rows(&rows);
    say!("\nReleased");
    let rows: Vec<(String, String)> = released.iter().map(Released::row).collect();
    print_rows(&rows);

    say!();
    match report.distinct.as_slice() {
        [] => say!("No file writes a version."),
        [one] => say!("Every file says {one}."),
        many => say!("The files disagree: {} - `lyrn check versions` says which to change.", many.join(", ")),
    }
    Ok(())
}

/// A version some file writes, and where.
#[derive(Serialize)]
struct Written {
    version: String,
    place: String,
}

#[derive(Serialize, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
enum Source {
    Tag,
    Github,
    Crates,
    Npm,
}

/// A place the release went, and the version found there.
#[derive(Serialize)]
struct Released {
    source: Source,
    /// The repository, crate or package asked about.
    name: Option<String>,
    /// The version there; null when there is none, or it could not be asked.
    version: Option<String>,
    /// Why the place could not be asked.
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<String>,
    /// The tag's day, for a tag.
    #[serde(skip_serializing_if = "Option::is_none")]
    day: Option<String>,
    /// The tag's commit, in full.
    #[serde(skip_serializing_if = "Option::is_none")]
    commit: Option<String>,
    /// Commits made after the tag.
    #[serde(skip_serializing_if = "Option::is_none")]
    commits_since: Option<usize>,
}

#[derive(Serialize)]
struct Report<'a> {
    path: String,
    name: &'a str,
    version: Option<&'a str>,
    written: &'a [Written],
    released: &'a [Released],
    /// The versions the files write, without a leading `v`, each once.
    distinct: Vec<String>,
    /// Whether the files agree; null when none writes a version.
    files_agree: Option<bool>,
}

impl Released {
    /// A registry's answer: the version, nothing there yet, or why not.
    fn of(source: Source, name: Option<String>, result: Result<Option<String>, String>) -> Released {
        let (version, error) = match result {
            Ok(version) => (version, None),
            Err(reason) => (None, Some(reason)),
        };
        Released {
            source,
            name,
            version,
            error,
            day: None,
            commit: None,
            commits_since: None,
        }
    }

    /// The row of the report: the version, or a dash and why not.
    fn row(&self) -> (String, String) {
        let name = self.name.as_deref().unwrap_or_default();
        let place = match self.source {
            Source::Tag => String::new(),
            Source::Github => format!("GitHub's latest release of {name}"),
            Source::Crates => format!("crates.io: {name}"),
            Source::Npm => format!("npm: {name}"),
        };
        if self.source == Source::Tag {
            return match (&self.version, &self.commit, self.commits_since) {
                (Some(tag), Some(commit), Some(n)) => {
                    let since = match n {
                        0 => "nothing committed since".to_string(),
                        1 => "1 commit since".to_string(),
                        n => format!("{n} commits since"),
                    };
                    let commit = &commit[..commit.len().min(7)];
                    (tag.clone(), format!("tagged {} on {commit}, {since}", self.day.as_deref().unwrap_or_default()))
                }
                _ => ("-".to_string(), "no version tag behind this commit".to_string()),
            };
        }
        match (&self.version, &self.error) {
            (Some(version), _) => (version.clone(), place),
            (None, Some(reason)) => ("?".to_string(), format!("{place}, could not ask - {reason}")),
            (None, None) => ("-".to_string(), format!("{place}, nothing there yet")),
        }
    }
}

fn print_rows(rows: &[(String, String)]) {
    let width = rows.iter().map(|(v, _)| v.chars().count()).max().unwrap_or(1) + 2;
    for (version, place) in rows {
        say!("  {version:<width$}{place}");
    }
}
