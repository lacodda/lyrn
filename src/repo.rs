//! What a repository already says about itself.
//!
//! `adopt` reads it to decide what to add, and `doctor` to decide what to
//! hold the repository to: its form, its name, its manifests, where it lives,
//! and which files of the standard it keeps under which names.

use std::error::Error;
use std::path::Path;
use std::process::Command as Process;

use crate::fail::Recipe;
use crate::host;
use crate::model::Form;

/// What a repository already says about itself.
#[derive(Debug, Default)]
pub struct Facts {
    pub name: Option<String>,
    pub description: Option<String>,
    pub accent: Option<String>,
    pub lyrn_form: Option<Form>,
    /// `[project] mark` in `lyrn.toml`: `placeholder` or `chosen`.
    pub mark: Option<String>,
    /// `[template] standard` in `lyrn.toml`: the revision of the standard the
    /// repository was generated or adopted at.
    pub standard: Option<String>,
    /// Whether there is a `lyrn.toml` at all.
    pub has_lyrn_toml: bool,
    pub cargo: Option<toml::Table>,
    pub package: Option<serde_json::Value>,
}

impl Facts {
    pub fn read(root: &Path) -> Result<Self, Box<dyn Error>> {
        let mut facts = Facts::default();

        // A manifest that exists and does not parse is reported, not skipped:
        // reading past it would adopt the repository as whatever the next
        // guess says it is.
        if let Some(text) = read(&root.join("Cargo.toml")) {
            facts.cargo = Some(toml::from_str(&text).map_err(|e| format!("Cargo.toml does not parse: {e}"))?);
        }
        if let Some(text) = read(&root.join("package.json")) {
            facts.package = Some(serde_json::from_str(&text).map_err(|e| format!("package.json does not parse: {e}"))?);
        }

        let cargo_package = facts.cargo.as_ref().and_then(|c| c.get("package")).and_then(|p| p.as_table());
        let cargo_string = |key: &str| cargo_package.and_then(|p| p.get(key)).and_then(|v| v.as_str()).map(str::to_string);
        let package_string = |key: &str| facts.package.as_ref().and_then(|p| p.get(key)).and_then(|v| v.as_str()).map(str::to_string);

        // An npm scope is where a package is published, not what it is called.
        facts.name = cargo_string("name").or_else(|| package_string("name").map(|n| n.rsplit('/').next().unwrap_or(&n).to_string()));
        facts.description = cargo_string("description")
            .or_else(|| package_string("description"))
            .filter(|d| !d.trim().is_empty());

        if let Some(text) = read(&root.join("lyrn.toml")) {
            facts.has_lyrn_toml = true;
            let lyrn: toml::Table = toml::from_str(&text).map_err(|e| format!("lyrn.toml does not parse: {e}"))?;
            let section = |name: &str| lyrn.get(name).and_then(|p| p.as_table());
            let field = |table: &str, key: &str| section(table).and_then(|p| p.get(key)).and_then(|v| v.as_str()).map(str::to_string);
            if let Some(form) = field("project", "form") {
                facts.lyrn_form = Some(form.parse().map_err(|e| format!("lyrn.toml: {e}"))?);
            }
            facts.name = field("project", "name").or(facts.name);
            facts.accent = field("project", "accent");
            facts.mark = field("project", "mark");
            facts.standard = field("template", "standard");
        }
        Ok(facts)
    }

    pub fn cargo_depends_on(&self, krate: &str) -> bool {
        let Some(cargo) = &self.cargo else { return false };
        // Platform-specific tables count too: a Windows-only dependency is
        // still what the crate is built on.
        let per_target = cargo
            .get("target")
            .and_then(|t| t.as_table())
            .into_iter()
            .flat_map(|targets| targets.values().filter_map(|t| t.as_table()));
        std::iter::once(cargo)
            .chain(per_target)
            .flat_map(|table| ["dependencies", "build-dependencies"].map(|key| table.get(key).and_then(|t| t.as_table())))
            .flatten()
            .any(|table| table.contains_key(krate))
    }

    pub fn package_depends_on(&self, name: &str) -> bool {
        let Some(package) = &self.package else { return false };
        ["dependencies", "devDependencies"]
            .iter()
            .filter_map(|key| package.get(*key).and_then(|d| d.as_object()))
            .any(|deps| deps.contains_key(name))
    }

    /// The form the repository says it has, or the one read from what is in
    /// it - and the host, when it is a plugin known by its name.
    pub fn form(&self, root: &Path) -> Result<(Form, Option<&'static str>), Box<dyn Error>> {
        match self.lyrn_form {
            Some(form) => Ok((form, None)),
            None => detect(root, self),
        }
    }
}

/// The form a repository has, read from what is in it.
///
/// Most specific first: a Tauri app is also a Cargo project and a Vite app,
/// and a service is also a binary crate. A plugin is known by its name, which
/// is how its host finds it too.
pub fn detect(root: &Path, facts: &Facts) -> Result<(Form, Option<&'static str>), Box<dyn Error>> {
    if root.join("src-tauri").join("tauri.conf.json").is_file() {
        return Ok((Form::Desktop, None));
    }
    if let Some(cargo) = &facts.cargo {
        if cargo.contains_key("workspace") {
            return Ok((Form::Workspace, None));
        }
        if facts.cargo_depends_on("tauri-plugin") {
            return Ok((Form::TauriPlugin, None));
        }
        if facts.cargo_depends_on("axum") {
            return Ok((Form::Service, None));
        }
        let name = facts.name.as_deref().unwrap_or_default();
        if let Some(host) = host::ALL.iter().find(|h| name.starts_with(&h.prefix())) {
            return Ok((Form::Plugin, Some(host.name)));
        }
        // Cargo finds binaries in `src/main.rs` and in `src/bin/`, or is told
        // of them in `[[bin]]`; the tool may be a window rather than a
        // terminal program, and the standard it needs is the same.
        if root.join("src").join("main.rs").is_file() || root.join("src").join("bin").is_dir() || cargo.contains_key("bin") {
            return Ok((Form::Cli, None));
        }
        return Err(Recipe::boxed(
            "this is a library crate, and lyrn has no form for one on its own",
            "pass `--form` if it is one of `lyrn forms`",
        ));
    }
    if facts.package.is_some() {
        if root.join("pnpm-workspace.yaml").is_file() && root.join("packages").is_dir() {
            return Ok((Form::Mono, None));
        }
        if facts.package_depends_on("vite") {
            return Ok((Form::Spa, None));
        }
    }
    Err(Recipe::boxed(
        format!("cannot tell what `{}` is - no lyrn.toml, Cargo.toml, or package.json on Vite", root.display()),
        format!(
            "pass `--form` (one of: {})",
            Form::ALL.iter().filter(|f| f.adoptable()).map(|f| f.as_str()).collect::<Vec<_>>().join(", ")
        ),
    ))
}

/// Whether the repository has the file of the standard at `path`, under that
/// name or another it is commonly kept under. The note says which.
pub fn already_there(root: &Path, path: &Path) -> Option<String> {
    kept_as(root, path).map(|kept| kept.note())
}

/// How a repository keeps a file of the standard it has.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Kept {
    /// Under the standard's own path.
    Itself,
    /// Under another name it is commonly kept under: `LICENSE.md` for `LICENSE`.
    Named(&'static str),
    /// In a log of decisions of the repository's own: where, and its first one.
    Log { dir: &'static str, first: String },
}

impl Kept {
    /// What the tree of an adoption says beside the file.
    pub fn note(&self) -> String {
        match self {
            Kept::Itself => "already there".to_string(),
            Kept::Named(other) => format!("`{other}` is there"),
            Kept::Log { dir, first } => format!("`{dir}/` keeps its own, from `{first}`"),
        }
    }
}

/// How the repository keeps the file of the standard at `path`, if it does.
pub fn kept_as(root: &Path, path: &Path) -> Option<Kept> {
    if root.join(path).exists() {
        return Some(Kept::Itself);
    }
    let posix = path.display().to_string().replace('\\', "/");
    let others: &[&'static str] = match posix.as_str() {
        "README.md" => &["README", "README.txt", "README.rst", "readme.md"],
        "LICENSE" => &["LICENSE.md", "LICENSE.txt", "LICENSE-MIT", "LICENCE", "COPYING"],
        "CHANGELOG.md" => &["CHANGELOG", "CHANGES.md", "HISTORY.md"],
        ".github/workflows/ci.yml" => &[".github/workflows/ci.yaml"],
        ".github/workflows/audit.yml" => &[".github/workflows/audit.yaml"],
        _ => &[],
    };
    if let Some(other) = others.iter().find(|o| root.join(o).exists()) {
        return Some(Kept::Named(other));
    }
    // The decisions are one sequence, so they are adopted as one: into a
    // repository that keeps none, all of them; into one that keeps its own,
    // none. Numbering is what an ADR is found by - a second 0002 beside the
    // one already there would make "ADR 2" mean two things - and an index
    // written for the standard's sequence would list somebody else's wrongly.
    if posix.starts_with("docs/adr/") {
        for dir in ["docs/adr", "doc/adr"] {
            let Ok(entries) = std::fs::read_dir(root.join(dir)) else { continue };
            let mut kept: Vec<String> = entries
                .filter_map(Result::ok)
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .filter(|n| n.ends_with(".md"))
                .collect();
            kept.sort();
            if let Some(first) = kept.into_iter().next() {
                return Some(Kept::Log { dir, first });
            }
        }
    }
    None
}

/// The files of a plan made to point only at files the repository will have.
///
/// A file of the standard is written for the repository a form starts, and
/// links to what that one holds: llms.txt to CONTRIBUTING.md, a form's index of
/// decisions to the form's own decision. Written into a repository without such
/// a file, the link sends its reader nowhere. So a list item or a table row
/// linking to a file that is neither there nor in the plan is taken out, with a
/// heading left with nothing under it, and a link to a file the repository keeps
/// under another name - `LICENSE.md` for `LICENSE` - is sent there. A link in a
/// line of prose is left as it is: cutting the line would cut the sentence.
pub fn point_at_what_is_there(plan: &mut crate::generate::Plan, root: &Path) {
    let planned: Vec<String> = plan.files.iter().map(|f| posix(&f.path)).collect();
    for file in &mut plan.files {
        let path = posix(&file.path);
        if !(path.ends_with(".md") || path == "llms.txt") {
            continue;
        }
        let Ok(text) = std::str::from_utf8(&file.contents) else { continue };
        let dir = path.rsplit_once('/').map_or("", |(dir, _)| dir);
        if let Some(fitted) = fit_links(text, |target| resolve(root, &planned, dir, target)) {
            file.contents = fitted.into_bytes();
        }
    }
}

/// Where a link in a file of the standard leads, in the repository.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Lead {
    /// To a file it has, or one the plan adds.
    There,
    /// To a file it keeps under this name, relative to the linking file.
    Elsewhere(String),
    /// Nowhere.
    Gone,
}

fn resolve(root: &Path, planned: &[String], dir: &str, target: &str) -> Lead {
    let path = target.split('#').next().unwrap_or(target);
    let Some(full) = joined(dir, path) else { return Lead::There };
    match kept_as(root, Path::new(&full)) {
        Some(Kept::Itself) => Lead::There,
        Some(Kept::Named(other)) => Lead::Elsewhere(relative(dir, other)),
        // The index of a log the repository keeps is its own index, or the
        // log itself when it has none.
        Some(Kept::Log { dir: log, .. }) if full.ends_with("/README.md") => {
            let index = format!("{log}/README.md");
            let to = if root.join(&index).is_file() { index } else { format!("{log}/") };
            Lead::Elsewhere(relative(dir, &to))
        }
        Some(Kept::Log { .. }) | None if planned.contains(&full) => Lead::There,
        Some(Kept::Log { .. }) | None => Lead::Gone,
    }
}

/// `target` read from a file in `dir`, as a path from the top of the
/// repository; `None` for one that leaves it.
fn joined(dir: &str, target: &str) -> Option<String> {
    let mut parts: Vec<&str> = dir.split('/').filter(|p| !p.is_empty()).collect();
    for part in target.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            part => parts.push(part),
        }
    }
    Some(parts.join("/"))
}

/// `path`, from the top of the repository, as a link from a file in `dir`.
fn relative(dir: &str, path: &str) -> String {
    let from: Vec<&str> = dir.split('/').filter(|p| !p.is_empty()).collect();
    let to: Vec<&str> = path.split('/').collect();
    let common = from.iter().zip(&to).take_while(|(a, b)| a == b).count();
    let mut out = "../".repeat(from.len() - common);
    out.push_str(&to[common..].join("/"));
    out
}

/// The links of a Markdown line that lead into the repository: no address, no
/// anchor alone, no placeholder.
fn relative_links(line: &str) -> Vec<&str> {
    let mut links = Vec::new();
    let mut rest = line;
    while let Some(at) = rest.find("](") {
        rest = &rest[at + 2..];
        let Some(end) = rest.find(')') else { break };
        let target = &rest[..end];
        if !(target.is_empty() || target.contains(':') || target.starts_with('#') || target.starts_with('<') || target.contains("{{")) {
            links.push(target);
        }
        rest = &rest[end..];
    }
    links
}

/// `text` with every link sent where `lead` says; `None` when nothing changed.
fn fit_links(text: &str, lead: impl Fn(&str) -> Lead) -> Option<String> {
    let mut changed = false;
    let mut lines: Vec<String> = Vec::new();
    for line in text.lines() {
        let trimmed = line.trim_start();
        let item = ["- ", "* ", "| "].iter().any(|p| trimmed.starts_with(p));
        let mut fitted = line.to_string();
        let mut gone = false;
        for target in relative_links(line) {
            match lead(target) {
                Lead::There => {}
                Lead::Elsewhere(other) => {
                    fitted = fitted.replace(&format!("]({target})"), &format!("]({other})"));
                    changed = true;
                }
                Lead::Gone if item => gone = true,
                Lead::Gone => {}
            }
        }
        if gone {
            changed = true;
        } else {
            lines.push(fitted);
        }
    }
    if !changed {
        return None;
    }
    // A heading whose section lost every line goes, with the blank line after it.
    let level = |line: &str| line.chars().take_while(|c| *c == '#').count();
    let mut kept: Vec<String> = Vec::new();
    let mut at = 0;
    while at < lines.len() {
        let line = &lines[at];
        if level(line) > 0 {
            let next = lines[at + 1..].iter().find(|l| !l.trim().is_empty());
            if next.is_none_or(|n| (1..=level(line)).contains(&level(n))) {
                at += 1;
                if lines.get(at).is_some_and(|l| l.trim().is_empty()) {
                    at += 1;
                }
                continue;
            }
        }
        kept.push(line.clone());
        at += 1;
    }
    while kept.last().is_some_and(|l| l.trim().is_empty()) {
        kept.pop();
    }
    let mut out = kept.join("\n");
    if text.ends_with('\n') {
        out.push('\n');
    }
    Some(out)
}

fn posix(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

/// A log of decisions a repository keeps: where it is, and its decisions' file
/// names, its index aside.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecisionLog {
    pub dir: &'static str,
    pub decisions: Vec<String>,
}

impl DecisionLog {
    /// The number after the highest one taken. Read from the names, so a gap
    /// stays a gap rather than being handed out again: a decision that was
    /// deleted was still that number once.
    pub fn next_number(&self) -> u32 {
        self.decisions
            .iter()
            .filter_map(|name| name.split('-').next()?.parse::<u32>().ok())
            .max()
            .map_or(1, |n| n + 1)
    }
}

/// The log of decisions in a repository, if it keeps one: a directory that holds
/// at least its index or one decision, as they stand on disk.
pub fn decision_log(root: &Path) -> Option<DecisionLog> {
    for dir in ["docs/adr", "doc/adr"] {
        let Ok(entries) = std::fs::read_dir(root.join(dir)) else { continue };
        let names: Vec<String> = entries
            .filter_map(Result::ok)
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .filter(|name| name.ends_with(".md"))
            .collect();
        if names.is_empty() {
            continue;
        }
        let mut decisions: Vec<String> = names.into_iter().filter(|name| !name.eq_ignore_ascii_case("README.md")).collect();
        decisions.sort();
        return Some(DecisionLog { dir, decisions });
    }
    None
}

/// `owner/name` of the GitHub repository `origin` points at.
pub fn origin_repo(root: &Path) -> Option<String> {
    let out = Process::new("git").args(["remote", "get-url", "origin"]).current_dir(root).output().ok()?;
    if !out.status.success() {
        return None;
    }
    github_repo(String::from_utf8_lossy(&out.stdout).trim())
}

/// `owner/name` out of a GitHub remote, over HTTPS or SSH.
pub fn github_repo(url: &str) -> Option<String> {
    let rest = url
        .strip_prefix("https://github.com/")
        .or_else(|| url.strip_prefix("http://github.com/"))
        .or_else(|| url.strip_prefix("git@github.com:"))
        .or_else(|| url.strip_prefix("ssh://git@github.com/"))?;
    let rest = rest.trim_end_matches('/');
    let rest = rest.strip_suffix(".git").unwrap_or(rest);
    let (owner, name) = rest.split_once('/')?;
    (!owner.is_empty() && !name.is_empty() && !name.contains('/')).then(|| format!("{owner}/{name}"))
}

fn read(path: &Path) -> Option<String> {
    std::fs::read_to_string(path).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_github_remote_names_its_repository() {
        for url in [
            "https://github.com/lacodda/lyrn.git",
            "https://github.com/lacodda/lyrn",
            "git@github.com:lacodda/lyrn.git",
            "ssh://git@github.com/lacodda/lyrn.git",
        ] {
            assert_eq!(github_repo(url).as_deref(), Some("lacodda/lyrn"), "{url}");
        }
    }

    /// A remote elsewhere is not guessed into a GitHub one: the installers
    /// would then point at a repository that does not exist.
    #[test]
    fn a_remote_that_is_not_github_names_nothing() {
        assert_eq!(github_repo("https://gitlab.com/lacodda/lyrn.git"), None);
        assert_eq!(github_repo("https://github.com/lacodda"), None);
    }

    #[test]
    fn a_log_says_its_next_number_and_keeps_its_gaps() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(decision_log(dir.path()), None);
        let log = dir.path().join("docs/adr");
        std::fs::create_dir_all(&log).unwrap();
        assert_eq!(decision_log(dir.path()), None, "an empty directory keeps nothing");
        std::fs::write(log.join("README.md"), "# Decisions").unwrap();
        assert_eq!(decision_log(dir.path()).unwrap().next_number(), 1);
        std::fs::write(log.join("0001-a.md"), "").unwrap();
        std::fs::write(log.join("0009-b.md"), "").unwrap();
        std::fs::write(log.join("notes.md"), "").unwrap();
        let found = decision_log(dir.path()).unwrap();
        assert_eq!(found.dir, "docs/adr");
        assert_eq!(found.decisions, ["0001-a.md", "0009-b.md", "notes.md"]);
        assert_eq!(found.next_number(), 10);
    }

    #[test]
    fn a_licence_under_another_name_counts() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("LICENSE.md"), "MIT").unwrap();
        assert_eq!(already_there(dir.path(), Path::new("LICENSE")).as_deref(), Some("`LICENSE.md` is there"));
        assert_eq!(already_there(dir.path(), Path::new("CHANGELOG.md")), None);
    }

    #[test]
    fn decisions_of_its_own_count_for_the_whole_sequence() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join("docs/adr")).unwrap();
        std::fs::write(dir.path().join("docs/adr/0001-use-rust.md"), "# Use Rust").unwrap();
        // Every file of the standard's sequence - a decision, the one after
        // it, and the index of both - is answered by the repository's own.
        for standard in ["0001-record-architecture-decisions.md", "0002-dependabot-is-off.md", "README.md"] {
            assert_eq!(
                already_there(dir.path(), &Path::new("docs/adr").join(standard)).as_deref(),
                Some("`docs/adr/` keeps its own, from `0001-use-rust.md`"),
                "{standard}"
            );
        }
        // Anything outside the decisions is decided on its own.
        assert_eq!(already_there(dir.path(), Path::new("SECURITY.md")), None);
    }

    #[test]
    fn a_repository_without_decisions_gets_them() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(already_there(dir.path(), Path::new("docs/adr/0002-dependabot-is-off.md")), None);
        // An empty directory keeps nothing.
        std::fs::create_dir_all(dir.path().join("docs/adr")).unwrap();
        assert_eq!(already_there(dir.path(), Path::new("docs/adr/README.md")), None);
    }

    #[test]
    fn lyrn_toml_says_the_mark_and_the_standard() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("lyrn.toml"),
            "[project]\nname = \"demo\"\nform = \"cli\"\nmark = \"placeholder\"\n\n[template]\nstandard = \"2026.10\"\n",
        )
        .unwrap();
        let facts = Facts::read(dir.path()).unwrap();
        assert!(facts.has_lyrn_toml);
        assert_eq!(facts.lyrn_form, Some(Form::Cli));
        assert_eq!(facts.mark.as_deref(), Some("placeholder"));
        assert_eq!(facts.standard.as_deref(), Some("2026.10"));
    }

    /// A list item or a row linking nowhere goes, a heading left empty goes
    /// with it, a link to a file kept under another name is sent there, and
    /// prose is left alone.
    #[test]
    fn links_lead_only_where_the_repository_has_a_file() {
        let text = "# Demo\n\nSee [the guide](GUIDE.md) for more.\n\n## Docs\n\n- [README](README.md): it\n- [Contributing](CONTRIBUTING.md): how\n\n## Optional\n\n- [License](LICENSE): MIT\n- [Gone](GONE.md): nothing\n\n## Last\n\n| [0003](0003-x.md) | form's own |\n";
        let lead = |target: &str| match target {
            "README.md" => Lead::There,
            "LICENSE" => Lead::Elsewhere("LICENSE.md".to_string()),
            _ => Lead::Gone,
        };
        assert_eq!(
            fit_links(text, lead).unwrap(),
            "# Demo\n\nSee [the guide](GUIDE.md) for more.\n\n## Docs\n\n- [README](README.md): it\n\n## Optional\n\n- [License](LICENSE.md): MIT\n"
        );
        assert_eq!(fit_links("- [README](README.md)\n", |_| Lead::There), None, "nothing to fit is no change");
    }

    #[test]
    fn a_link_is_read_from_the_file_s_own_directory() {
        assert_eq!(joined("docs/adr", "0003-x.md").as_deref(), Some("docs/adr/0003-x.md"));
        assert_eq!(joined("docs/adr", "../../LICENSE").as_deref(), Some("LICENSE"));
        assert_eq!(joined("", "../outside"), None);
        assert_eq!(relative("", "doc/adr/"), "doc/adr/");
        assert_eq!(relative("docs/adr", "LICENSE.md"), "../../LICENSE.md");
        assert_eq!(relative("docs/adr", "docs/adr/README.md"), "README.md");
        assert_eq!(
            relative_links("- [a](A.md) and [b](https://x.y/B.md) and [c](#c) [d](D.md#part)"),
            ["A.md", "D.md#part"]
        );
    }
}
