//! `lyrn upgrade`: a repository caught up with the newest version of the
//! line's standard.
//!
//! The standard moves on - a workflow gains a step, `cliff.toml` a group - and
//! the repositories it was written into stay where they were. `lyrn.toml` says
//! which version each one has; `upgrade` carries it to the version this lyrn
//! writes, file by file, as a three-way merge: the standard as it was written
//! then, kept in [`crate::standard`]'s archive, the file as the repository has
//! it now, and the standard as it is written today - the first and the last
//! rendered with the repository's own name, description and accent.
//!
//! A project made from a template on GitHub carries the template's standard,
//! so the template is what it catches up with: the base is the template at
//! the commit `lyrn.toml` records, and the new version is the newest tag
//! after it whose CI passed.
//!
//! What the repository changed in a file is kept, and what the standard
//! changed is brought in. Where both changed the same lines the file gets the
//! markers git uses, and the run ends non-zero until a person has decided. The
//! README is never merged: it is the product's words, and the standard's
//! README was only ever their first draft.
//!
//! A clean upgrade is committed as `chore(standard): ...`. That commit is the
//! changelog's line saying which version the repository caught up with: the
//! changelog is git-cliff's, written from the commits at release time, and a
//! line typed into it by hand would land under the wrong release, or be
//! written over.

use std::error::Error;
use std::io::IsTerminal;
use std::path::{Path, PathBuf};
use std::process::Command as Process;

use crate::cli::{IdentityArgs, UpgradeArgs};
use crate::commands::check::pass;
use crate::commands::doctor::changelog::is_release;
use crate::commands::doctor::{Finding, Repo, summary};
use crate::commands::new::{Wanted, build_context};
use crate::fail::Recipe;
use crate::generate::{self, Plan};
use crate::host;
use crate::model::Form;
use crate::out;
use crate::prepare;
use crate::repo::{Facts, already_there, origin_repo, point_at_what_is_there};
use crate::standard::{self, Revision};
use crate::systems;
use crate::template::{self, Kind, Origin, Spec, github};
use crate::templates;

/// The files of the standard an upgrade leaves to the repository.
const NEVER_MERGED: &[&str] = &["README.md"];

/// The files of the standard an upgrade brings where there are none, and
/// leaves to the repository where there are.
const ITS_OWN_ONCE_THERE: &[&str] = &[".mailmap", "llms.txt"];

pub fn run(args: UpgradeArgs) -> Result<bool, Box<dyn Error>> {
    let root = args.path.clone().unwrap_or_else(|| PathBuf::from("."));
    let facts = Facts::read(&root)?;
    if !facts.has_lyrn_toml {
        return Err(Recipe::boxed(
            format!("`{}` has no lyrn.toml, so nothing says which standard it is on", root.display()),
            "`lyrn adopt` makes it a lyrn project first",
        ));
    }
    let stamp = Stamp::read(&root)?;
    let sides = if stamp.source == "lyrn" {
        builtin_sides(&root, &facts, &stamp)?
    } else {
        match template::parse_spec(&stamp.source) {
            Ok(Spec::GitHub { owner, repo, tag }) => template_sides(&root, &facts, &stamp, &owner, &repo, &tag)?,
            _ => {
                return Err(format!(
                    "its files came from the template `{}`, which keeps no revision to upgrade from: only lyrn's own forms and a template from GitHub at a tag are followed",
                    stamp.source
                )
                .into());
            }
        }
    };
    let Some(sides) = sides else { return Ok(true) };

    let steps = plan(&root, &sides.old, &sides.new, &sides.from, &sides.to)?;
    // What a dry run was asked for is what the upgrade would do; a real run
    // says it as it goes, and `--quiet` keeps only a place left for a hand.
    let kind = if args.dry_run { out::Kind::Answer } else { out::Kind::Step };
    let tell = |text: &dyn std::fmt::Display| out::line(kind, text);
    tell(&format_args!("{}\n", sides.heading));
    for line in &sides.before {
        tell(line);
    }
    if !sides.crossed.is_empty() {
        tell(&"What the standard changed since:");
        for revision in &sides.crossed {
            tell(&format_args!("  {}", revision.version));
            for change in &revision.changes {
                tell(&format_args!("    - {change}"));
            }
        }
        tell(&"");
    }

    let touched: Vec<&Step> = steps.iter().filter(|s| s.writes()).collect();
    out::part(kind, &summary(&steps));

    let in_git = inside_a_work_tree(&root);
    if in_git {
        let dirty = uncommitted(&root, &touched)?;
        if !dirty.is_empty() {
            return Err(Recipe::boxed(
                format!(
                    "nothing was written: the upgrade changes files with changes of your own not yet committed:\n  {}",
                    dirty.join("\n  ")
                ),
                "commit or stash them first, then run it again",
            ));
        }
    }

    let interactive = !args.assume_yes && std::io::stdin().is_terminal();
    if args.dry_run || interactive {
        for step in &touched {
            out::part(kind, &format_args!("\n{}", step.diff()));
        }
    }
    if args.dry_run {
        say!("\nNothing was written.");
        return Ok(true);
    }
    if interactive && !touched.is_empty() && !confirm("Write them?")? {
        step!("Nothing was written.");
        return Ok(true);
    }

    for step in &touched {
        step.write(&root)?;
    }

    let left = left_to_move(&root, &touched, &sides.new);
    let conflicted: Vec<&&Step> = touched.iter().filter(|s| matches!(s.action, Action::Conflict(_))).collect();
    let subject = &sides.subject;
    let paths: Vec<String> = touched.iter().map(|s| posix(&s.path)).collect();
    if !conflicted.is_empty() {
        let places: usize = conflicted.iter().map(|s| if let Action::Conflict(n) = s.action { n } else { 0 }).sum();
        say!(
            "\n{} {} a hand: {places} {} marked `<<<<<<< yours` ... `>>>>>>> {}`, where the repository and {} both changed the same lines.",
            conflicted.len(),
            if conflicted.len() == 1 { "file needs" } else { "files need" },
            if places == 1 { "place is" } else { "places are" },
            sides.to,
            sides.whose,
        );
        say_what_to_move(&left);
        say!("Resolve them, then commit the upgrade:");
        say!("  git add {}", paths.join(" "));
        say!("  git commit -m \"{subject}\"");
        return Ok(false);
    }
    if !left.is_empty() {
        say_what_to_move(&left);
        say!("Then commit the upgrade:");
        say!("  git add {}", paths.join(" "));
        say!("  git commit -m \"{subject}\"");
        return Ok(false);
    }
    if !in_git {
        step!(
            "\nWrote {}; `{}` is not a git repository, so nothing was committed.",
            plural(touched.len()),
            root.display()
        );
        return Ok(true);
    }
    commit(&root, &paths, subject, &sides.body)?;
    step!("\nCommitted: {subject}");
    step!("  git show --stat    # what the upgrade changed");
    Ok(true)
}

/// What the upgrade changed the meaning of in files it does not merge. A
/// release's own files - `release.toml`, `publish.yml`, the `release.yml` older
/// standards wrote - are the repository's; the `ci.yml` of the standard is not,
/// and once it puts the release out they have to agree with it. A repository
/// left between the two would release twice, or publish nothing.
fn left_to_move(root: &Path, touched: &[&Step], new: &Plan) -> Vec<Finding> {
    let ci = Path::new(summary::FILE);
    if !touched.iter().any(|step| step.path == ci) {
        return Vec::new();
    }
    // The standard's own text: the merged one may be waiting for a hand.
    let written = new
        .files
        .iter()
        .find(|f| f.path == ci)
        .map(|f| String::from_utf8_lossy(&f.contents).into_owned());
    let files = Repo::on_disk(root).files;
    pass::findings(root, &files, &|file| {
        if file == summary::FILE {
            written.clone()
        } else {
            std::fs::read_to_string(root.join(file)).ok()
        }
    })
}

fn say_what_to_move(left: &[Finding]) {
    if left.is_empty() {
        return;
    }
    say!("\nci.yml now puts a release out by itself, and these are yours to bring in line with it:");
    for finding in left {
        say!("  - {}", finding.what);
        if let Some(fix) = &finding.fix {
            say!("    {fix}");
        }
    }
    say!("How a repository moves, step by step: https://lyrn.lacodda.com/concepts/one-pass-release/\n");
}

/// The two versions an upgrade merges between, rendered for the repository,
/// and the words it says them in.
struct Sides {
    /// The files as they were written: the base of the merge.
    old: Plan,
    /// The files as they are written now.
    new: Plan,
    /// What the conflict markers name each side by: `standard 2026.10`,
    /// `owner/template-cli@v1.1.0`.
    from: String,
    to: String,
    /// Who changed the lines the repository changed too: `the standard`.
    whose: String,
    /// The first line the run prints.
    heading: String,
    /// Lines said before the standard's changes: tags passed over.
    before: Vec<String>,
    /// The versions of the standard crossed, as this lyrn keeps them.
    crossed: Vec<Revision>,
    subject: String,
    body: String,
}

/// A built-in form, from the standard the repository records to the one this
/// lyrn writes; `None` when there is nothing to do.
fn builtin_sides(root: &Path, facts: &Facts, stamp: &Stamp) -> Result<Option<Sides>, Box<dyn Error>> {
    let to = standard::current();
    match standard::order(&stamp.standard, &to) {
        std::cmp::Ordering::Equal => {
            step!("`{}` is on the standard {to}, the newest this lyrn writes: nothing to do.", root.display());
            return Ok(None);
        }
        std::cmp::Ordering::Greater => {
            return Err(Recipe::boxed(
                format!("lyrn.toml says the standard {}, newer than {to}, which this lyrn writes", stamp.standard),
                "update lyrn first: the installer, `cargo install lyrn` or `npm install -g lyrn`",
            ));
        }
        std::cmp::Ordering::Less => {}
    }
    let Some(from) = standard::find(&stamp.standard) else {
        let oldest = standard::revisions().first().map(|r| r.version.clone()).unwrap_or_default();
        return Err(format!(
            "lyrn.toml says the standard {}, which this lyrn keeps no record of - the oldest it upgrades from is {oldest}",
            stamp.standard
        )
        .into());
    };
    let (old, new) = render(root, facts, stamp, &from)?;
    let crossed = standard::between(&from.version, &to);
    Ok(Some(Sides {
        old,
        new,
        from: format!("standard {}", from.version),
        to: format!("standard {to}"),
        whose: "the standard".to_string(),
        heading: format!(
            "lyrn upgrade: `{}`, a {} project, from the standard {} to {to}",
            root.display(),
            stamp.form,
            from.version
        ),
        before: Vec::new(),
        body: message_body(&format!("Brought from the standard {} by lyrn upgrade.\n", from.version), &crossed),
        crossed,
        subject: format!("chore(standard): take the line's standard {to}"),
    }))
}

/// A template from GitHub, from the commit the repository was generated from
/// to the newest tag after it whose CI passed; `None` when there is none.
///
/// The template is the standard's source here: the base is its files at the
/// recorded commit, not lyrn's archive, so what the template changed in a
/// file of the standard is what comes in - and the rest of what it writes is
/// the project's once generated, as it is for a built-in form.
fn template_sides(root: &Path, facts: &Facts, stamp: &Stamp, owner: &str, repo: &str, tag: &str) -> Result<Option<Sides>, Box<dyn Error>> {
    let name = format!("{owner}/{repo}");
    if stamp.revision.is_empty() {
        return Err(Recipe::boxed(
            format!("lyrn.toml names the template {name}@{tag} and no `[template] revision`, so nothing says which commit to merge from"),
            "write the commit the project was generated from as `revision` under `[template]` in lyrn.toml",
        ));
    }
    let newest = github::newest_green_after(owner, repo, tag)?;
    let passed_over: Vec<String> = newest.passed_over.iter().map(|p| format!("  {} passed over: {}", p.tag, p.why)).collect();
    let Some(next) = newest.tag else {
        step!("`{}` is on {name}@{tag}; no newer tag of it passed its CI: nothing to do.", root.display());
        for line in &passed_over {
            step!("{line}");
        }
        return Ok(None);
    };

    let read = github::read_at(
        owner,
        repo,
        &[
            github::Revision {
                commit: &stamp.revision,
                tag,
                held: false,
            },
            github::Revision {
                commit: &next.commit,
                tag: &next.name,
                held: true,
            },
        ],
    )?;
    let [then, now] = <[template::Template; 2]>::try_from(read).map_err(|_| "the template was not read at both revisions")?;
    let native = |template: template::Template, at: &str| -> Result<(template::Native, Origin), Box<dyn Error>> {
        match template.kind {
            Kind::Lyrn(native) if native.form == stamp.form => Ok((native, template.origin)),
            Kind::Lyrn(native) => Err(format!("{name}@{at} is a template of the {} form, and the project is a {} one", native.form, stamp.form).into()),
            Kind::CargoGenerate(_) => Err(format!("{name}@{at} is a cargo-generate template, which keeps no standard to follow").into()),
        }
    };
    let (old_native, _) = native(then, tag)?;
    let (new_native, new_origin) = native(now, &next.name)?;

    let identity = IdentityArgs {
        accent: facts.accent.clone(),
        description: facts.description.clone(),
        author: None,
        repo: origin_repo(root),
    };
    let wanted = Wanted {
        name: &stamp.name,
        form: stamp.form,
        host: host_of(stamp)?,
        with: &stamp.with,
        identity: &identity,
    };
    let current = build_context(&wanted, &new_native, &new_origin, false)?;
    let mut was = current.clone();
    was.set("standard", &old_native.manifest.standard)
        .set("template_source", &stamp.source)
        .set("template_revision", &stamp.revision)
        .set("lyrn_version", &stamp.version);
    let old = generate::plan_with(&templates::standard_files(&old_native.files), &old_native.manifest, &was, &stamp.with)?;
    let mut new = generate::plan_with(&templates::standard_files(&new_native.files), &new_native.manifest, &current, &stamp.with)?;
    point_at_what_is_there(&mut new, root);

    let (from_standard, to_standard) = (&old_native.manifest.standard, &new_native.manifest.standard);
    let crossed = if from_standard != to_standard && standard::find(from_standard).is_some() {
        standard::between(from_standard, to_standard)
    } else {
        Vec::new()
    };
    let standards = if from_standard == to_standard {
        format!("on the standard {to_standard}")
    } else {
        format!("the standard {from_standard} to {to_standard}")
    };
    let mut body = format!(
        "Brought from {name}@{tag} ({}) to {} ({}), the newest tag whose CI passed, by lyrn upgrade: {standards}.\n",
        github::short(&stamp.revision),
        next.name,
        github::short(&next.commit)
    );
    for passed in &newest.passed_over {
        body.push_str(&wrapped(&format!("{} passed over: {}", passed.tag, passed.why), 72));
    }
    let mut before = passed_over;
    if !before.is_empty() {
        before.push(String::new());
    }
    Ok(Some(Sides {
        old,
        new,
        from: format!("{name}@{tag}"),
        to: format!("{name}@{}", next.name),
        whose: "the template".to_string(),
        heading: format!(
            "lyrn upgrade: `{}`, a {} project, from the template {name}@{tag} to {}, {standards}",
            root.display(),
            stamp.form,
            next.name
        ),
        before,
        body: message_body(&body, &crossed),
        crossed,
        subject: format!("chore(standard): take the template {name}@{}", next.name),
    }))
}

/// The host a plugin is named after, which is how its host finds it.
fn host_of(stamp: &Stamp) -> Result<Option<&'static str>, Box<dyn Error>> {
    if stamp.form != Form::Plugin {
        return Ok(None);
    }
    host::ALL
        .iter()
        .find(|h| stamp.name.starts_with(&h.prefix()))
        .map(|h| Some(h.name))
        .ok_or_else(|| format!("`{}` is a plugin, and its name starts with the prefix of no host lyrn knows", stamp.name).into())
}

/// What `lyrn.toml` says the repository is, and which standard it carries.
struct Stamp {
    name: String,
    form: Form,
    source: String,
    revision: String,
    version: String,
    standard: String,
    with: Vec<String>,
}

impl Stamp {
    fn read(root: &Path) -> Result<Self, Box<dyn Error>> {
        let text = std::fs::read_to_string(root.join("lyrn.toml"))?;
        let table: toml::Table = toml::from_str(&text).map_err(|e| format!("lyrn.toml does not parse: {e}"))?;
        let field = |section: &str, key: &str| table.get(section).and_then(|s| s.get(key)).and_then(|v| v.as_str()).map(str::to_string);
        let name = field("project", "name").ok_or("lyrn.toml has no `[project] name`")?;
        let form = field("project", "form")
            .ok_or("lyrn.toml has no `[project] form`")?
            .parse()
            .map_err(|e| format!("lyrn.toml: {e}"))?;
        let standard = field("template", "standard").ok_or("lyrn.toml has no `[template] standard`, so nothing says which standard it is on")?;
        let revision = field("template", "revision").unwrap_or_default();
        Ok(Self {
            name,
            form,
            source: field("template", "source").unwrap_or_else(|| "lyrn".to_string()),
            version: field("template", "version").unwrap_or_else(|| revision.clone()),
            revision,
            standard,
            // A repository adopted, or generated before lyrn recorded them,
            // has no add-ons: adopt writes the standard without any.
            with: table
                .get("template")
                .and_then(|t| t.get("with"))
                .and_then(|w| w.as_array())
                .map(|items| items.iter().filter_map(|i| i.as_str().map(str::to_string)).collect())
                .unwrap_or_default(),
        })
    }
}

/// The standard's files as the repository's version wrote them, and as this
/// lyrn writes them, both rendered with what the repository says it is.
fn render(root: &Path, facts: &Facts, stamp: &Stamp, from: &Revision) -> Result<(Plan, Plan), Box<dyn Error>> {
    let template = template::builtin(stamp.form);
    let Kind::Lyrn(native) = &template.kind else {
        unreachable!("a built-in form is a lyrn template")
    };
    let Some(then) = from.files(stamp.form) else {
        return Err(format!("the standard {} had no `{}` form", from.version, stamp.form).into());
    };

    let identity = IdentityArgs {
        accent: facts.accent.clone(),
        description: facts.description.clone(),
        author: None,
        repo: origin_repo(root),
    };
    let wanted = Wanted {
        name: &stamp.name,
        form: stamp.form,
        host: host_of(stamp)?,
        with: &stamp.with,
        identity: &identity,
    };
    let now = build_context(&wanted, native, &Origin::BuiltIn, false)?;
    // The version the repository is on is rendered with what it was written
    // with, so the lines that say the version are lines the upgrade changes.
    let mut was = now.clone();
    was.set("standard", &from.version)
        .set("template_source", &stamp.source)
        .set("template_revision", &stamp.revision)
        .set("lyrn_version", &stamp.version);

    let old = generate::plan_with(&then, &from.manifest(), &was, &stamp.with)?;
    let mut new = generate::plan_with(&templates::standard_files(&native.files), &native.manifest, &now, &stamp.with)?;
    // Today's standard links only to what the repository will have: an index
    // of decisions adopted without the form's own loses that row.
    point_at_what_is_there(&mut new, root);
    Ok((old, new))
}

/// What happens to one file.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Action {
    /// The repository did not have it.
    Add,
    /// The standard's change, into a file the repository had not changed.
    Update,
    /// The standard's change, beside the repository's own.
    Merge,
    /// The changelog: the standard's header put above the repository's releases.
    Header,
    /// The repository and the standard changed the same lines, in this many
    /// places: marked for a person.
    Conflict(usize),
    /// The standard no longer writes it, and the repository had not changed it.
    Remove,
    /// The hook's action, holding what the jobs prepared by hand - and what.
    Hook(String),
    /// Left as it is, and why.
    Keep(String),
}

#[derive(Debug)]
struct Step {
    path: PathBuf,
    action: Action,
    /// The file as the repository has it, with `\n` line ends.
    before: String,
    /// The file as the upgrade leaves it; `None` when it goes.
    after: Option<String>,
    /// Whether the repository keeps it with `\r\n`, as it is written back.
    crlf: bool,
}

impl Step {
    fn writes(&self) -> bool {
        !matches!(self.action, Action::Keep(_))
    }

    fn diff(&self) -> String {
        let name = posix(&self.path);
        let before = if self.action == Action::Add { String::new() } else { self.before.clone() };
        let after = self.after.clone().unwrap_or_default();
        let mut options = diffy::DiffOptions::new();
        options.set_original_filename(format!("a/{name}")).set_modified_filename(format!("b/{name}"));
        options.create_patch(&before, &after).to_string()
    }

    fn write(&self, root: &Path) -> Result<(), Box<dyn Error>> {
        let target = root.join(&self.path);
        match &self.after {
            None => std::fs::remove_file(&target)?,
            Some(text) => {
                if let Some(parent) = target.parent() {
                    std::fs::create_dir_all(parent)?;
                }
                let text = if self.crlf { text.replace('\n', "\r\n") } else { text.clone() };
                std::fs::write(&target, text)?;
            }
        }
        Ok(())
    }
}

/// Each file of either version of the standard, against the repository.
fn plan(root: &Path, old: &Plan, new: &Plan, from: &str, to: &str) -> Result<Vec<Step>, Box<dyn Error>> {
    let text = |plan: &Plan, path: &Path| {
        plan.files
            .iter()
            .find(|f| f.path == path)
            .map(|f| String::from_utf8_lossy(&f.contents).into_owned())
    };
    let mut paths: Vec<PathBuf> = old.files.iter().chain(&new.files).map(|f| f.path.clone()).collect();
    paths.sort();
    paths.dedup();

    let mut steps = Vec::new();
    let standard = prepare::Standard::read();
    let mut prepared: Vec<prepare::Hand> = Vec::new();
    for path in paths {
        if NEVER_MERGED.iter().any(|p| Path::new(p) == path) {
            continue;
        }
        let ours = match std::fs::read(root.join(&path)) {
            Ok(bytes) => Some(String::from_utf8(bytes).map_err(|_| format!("`{}` is not text", posix(&path)))?),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
            Err(e) => return Err(format!("cannot read `{}`: {e}", posix(&path)).into()),
        };
        let crlf = ours.as_deref().is_some_and(|t| t.contains("\r\n"));
        let ours = ours.map(|t| t.replace("\r\n", "\n"));
        let step = |action, before: &str, after: Option<String>| Step {
            path: path.clone(),
            action,
            before: before.to_string(),
            after,
            crlf,
        };

        let (base, theirs) = (text(old, &path), text(new, &path));
        match (base, ours, theirs) {
            (_, None, None) => {}
            (base, None, Some(theirs)) => match already_there(root, &path) {
                // Kept under another name, or a decision log of its own: worth
                // a word only when the standard changed what it keeps instead.
                Some(note) if base.as_deref() != Some(theirs.as_str()) => steps.push(step(Action::Keep(note), "", None)),
                Some(_) => {}
                // The shopfronts go where the program does from the first.
                None if path == Path::new(systems::SHOPFRONTS) => {
                    steps.push(step(Action::Add, "", Some(systems::with_runner(&theirs, systems::shopfronts_runner(root)))))
                }
                None => steps.push(step(Action::Add, "", Some(theirs))),
            },
            // Who is who in the history, and the map an agent reads, are the
            // repository's own once they are there: the standard brings the
            // file where there is none, and never merges its first draft into
            // one that already says the repository's own.
            (_, Some(_), Some(_)) if ITS_OWN_ONCE_THERE.iter().any(|p| Path::new(p) == path) => {}
            (base, Some(ours), Some(theirs)) if path == Path::new(CHANGELOG) => {
                if keeps_its_own_header(root, &ours, base.as_deref(), text(old, Path::new(CLIFF)).as_deref()) {
                    continue;
                }
                let after = under_the_standard_s_header(&ours, &theirs);
                if after != ours {
                    let action = if ours.lines().any(is_release) { Action::Header } else { Action::Update };
                    steps.push(step(action, &ours, Some(after)));
                }
            }
            (Some(base), Some(ours), None) => {
                if ours == base {
                    steps.push(step(Action::Remove, &ours, None));
                } else {
                    steps.push(step(
                        Action::Keep("the standard no longer writes it, and the repository changed it: it is the repository's own now".to_string()),
                        &ours,
                        None,
                    ));
                }
            }
            (None, Some(_), None) => {}
            (base, Some(ours), Some(theirs)) => {
                if base.as_deref() == Some(theirs.as_str()) {
                    // The standard did not change it.
                    continue;
                }
                let base = base.unwrap_or_default();
                // What a job prepared its build with by hand, where the
                // standard now gives that job the hook, goes into the hook's
                // action first: the merge then meets the standard's own lines
                // there, and the action runs the steps where they were.
                let hooked = prepare::hooked_jobs(&theirs);
                let mine = match prepare::take_out(&ours, &|job| hooked.iter().any(|j| j == job), &standard) {
                    Some((kept, hands)) => {
                        prepare::gather(&mut prepared, hands);
                        kept
                    }
                    None => ours.clone(),
                };
                let mut merged = merge(&base, &mine, &theirs, from, to);
                // The standard's list of the jobs a tag waits for names the
                // standard's jobs; the repository's own came through the
                // merge beside them, and the list has to name them too.
                if merged.conflicts == 0 && path == Path::new(summary::FILE) {
                    merged.text = summary::wait_for_every_job(&merged.text);
                }
                // The shopfronts build the program where it goes out: a fact
                // of release.toml, not a line of the standard's.
                if merged.conflicts == 0 && path == Path::new(systems::SHOPFRONTS) {
                    merged.text = systems::with_runner(&merged.text, systems::shopfronts_runner(root));
                }
                if merged.conflicts > 0 {
                    steps.push(step(Action::Conflict(merged.conflicts), &ours, Some(merged.text)));
                } else if merged.text == ours {
                    // The repository already says it.
                } else if ours == base {
                    steps.push(step(Action::Update, &ours, Some(merged.text)));
                } else {
                    steps.push(step(Action::Merge, &ours, Some(merged.text)));
                }
            }
        }
    }
    if !prepared.is_empty() {
        let path = PathBuf::from(prepare::ACTION);
        let existing = std::fs::read_to_string(root.join(&path)).ok().map(|t| t.replace("\r\n", "\n"));
        let after = match &existing {
            Some(text) => prepare::add_to(text, &prepared),
            None => prepare::action(&prepared),
        };
        if existing.as_deref() != Some(after.as_str()) {
            let mut jobs: Vec<&String> = prepared.iter().flat_map(|h| &h.jobs).collect();
            jobs.sort();
            jobs.dedup();
            let what: Vec<&str> = prepared.iter().map(|h| h.what.as_str()).collect();
            steps.push(Step {
                path,
                action: Action::Hook(format!(
                    "the build's preparation, from {} that set it up by hand: {}",
                    if jobs.len() == 1 {
                        "1 job".to_string()
                    } else {
                        format!("{} jobs", jobs.len())
                    },
                    what.join(", ")
                )),
                crlf: existing.as_deref().is_some_and(|t| t.contains("\r\n")),
                before: existing.unwrap_or_default(),
                after: Some(after),
            });
        }
    }
    Ok(steps)
}

/// The changelog: its header is the standard's, its releases the
/// repository's.
const CHANGELOG: &str = "CHANGELOG.md";
const CLIFF: &str = "cliff.toml";

/// What a changelog says above its first release.
fn header_of(changelog: &str) -> &str {
    let mut at = 0;
    for line in changelog.split_inclusive('\n') {
        if is_release(line.trim_end_matches(['\n', '\r'])) {
            return changelog[..at].trim();
        }
        at += line.len();
    }
    changelog.trim()
}

/// The header a cliff.toml names, as a changelog would show it.
fn header_named_by(cliff: &str) -> Option<String> {
    let table = toml::from_str::<toml::Table>(cliff).ok()?;
    Some(table.get("changelog")?.get("header")?.as_str()?.trim().to_string())
}

/// Whether the changelog's header is the repository's on purpose: it is the one
/// its own cliff.toml names, and neither is what the standard gave it. That pair
/// is what `git cliff --prepend` needs, and replacing one half would send the
/// next release out with the two disagreeing.
fn keeps_its_own_header(root: &Path, ours: &str, base: Option<&str>, base_cliff: Option<&str>) -> bool {
    let header = header_of(ours);
    if header.is_empty() || base.is_some_and(|b| header_of(b) == header) {
        return false;
    }
    let Some(named) = std::fs::read_to_string(root.join(CLIFF)).ok().and_then(|t| header_named_by(&t)) else {
        return false;
    };
    named == header && base_cliff.and_then(header_named_by).as_deref() != Some(header)
}

/// The repository's releases under the standard's header.
///
/// The header is the text git-cliff writes above the releases, and
/// `--prepend` keeps it on top only while it is exactly the header cliff.toml
/// names. A repository whose changelog was once written with `--output` lost
/// the header the standard gave it, and a merge would read that as an edit; one
/// whose cliff.toml names the header it has keeps it, by the check above.
fn under_the_standard_s_header(ours: &str, header: &str) -> String {
    let mut at = 0;
    for line in ours.split_inclusive('\n') {
        if is_release(line.trim_end_matches(['\n', '\r'])) {
            return format!("{}\n\n{}", header.trim_end_matches('\n'), &ours[at..]);
        }
        at += line.len();
    }
    header.to_string()
}

/// A three-way merge, and how many places in it were left for a person.
struct Merged {
    text: String,
    conflicts: usize,
}

/// Merge the standard's change into the repository's file.
///
/// The markers name the three sides by what they are: the repository's
/// version, and the two versions of the standard - `standard 2026.10`, or the
/// template's tags.
fn merge(base: &str, ours: &str, theirs: &str, from: &str, to: &str) -> Merged {
    let mut options = diffy::MergeOptions::new();
    options
        .set_conflict_style(diffy::ConflictStyle::Diff3)
        .set_incomplete_hunk_style(diffy::IncompleteHunkStyle::Git);
    match options.merge(base, ours, theirs) {
        Ok(text) => Merged { text, conflicts: 0 },
        Err(text) => {
            let mut conflicts = 0;
            let relabelled: String = text
                .split_inclusive('\n')
                .map(|line| match line.trim_end_matches('\n') {
                    "<<<<<<< ours" => {
                        conflicts += 1;
                        "<<<<<<< yours\n".to_string()
                    }
                    "||||||| original" => format!("||||||| {from}\n"),
                    ">>>>>>> theirs" => format!(">>>>>>> {to}\n"),
                    _ => line.to_string(),
                })
                .collect();
            Merged { text: relabelled, conflicts }
        }
    }
}

fn summary(steps: &[Step]) -> String {
    let width = steps.iter().map(|s| posix(&s.path).chars().count()).max().unwrap_or(0);
    let mut out = String::new();
    for step in steps {
        let what = match &step.action {
            Action::Add => "added".to_string(),
            Action::Update => "updated".to_string(),
            Action::Merge => "merged: the standard's change, beside the repository's own".to_string(),
            Action::Header => "the standard's header above the repository's releases".to_string(),
            Action::Conflict(1) => "needs a hand: both changed the same lines in 1 place".to_string(),
            Action::Conflict(n) => format!("needs a hand: both changed the same lines in {n} places"),
            Action::Remove => "removed: the standard no longer writes it".to_string(),
            Action::Keep(why) => format!("kept: {why}"),
            Action::Hook(what) => what.clone(),
        };
        out.push_str(&format!("  {:width$}  {what}\n", posix(&step.path)));
    }
    out
}

/// The commit's body: where it was brought from, then what each version of
/// the standard crossed changed.
fn message_body(from: &str, crossed: &[Revision]) -> String {
    let mut body = from.to_string();
    for revision in crossed {
        body.push_str(&format!("\n{}:\n", revision.version));
        for change in &revision.changes {
            body.push_str(&wrapped(change, 72));
        }
    }
    body
}

/// A change as a list item of a commit message: lines of at most `width`
/// columns, as git log and every terminal show them best.
fn wrapped(change: &str, width: usize) -> String {
    let mut out = String::new();
    let mut line = String::from("-");
    for word in change.split_whitespace() {
        if line.chars().count() + 1 + word.chars().count() > width && line.trim() != "-" {
            out.push_str(&line);
            out.push('\n');
            line = String::from(" ");
        }
        line.push(' ');
        line.push_str(word);
    }
    out.push_str(&line);
    out.push('\n');
    out
}

fn inside_a_work_tree(root: &Path) -> bool {
    git(root, &["rev-parse", "--is-inside-work-tree"]).is_ok_and(|out| out.trim() == "true")
}

/// The files among those the upgrade writes that differ from the last
/// commit: the merge reads them as the repository's version, and a commit of
/// the upgrade would carry the person's changes under the standard's name.
fn uncommitted(root: &Path, steps: &[&Step]) -> Result<Vec<String>, Box<dyn Error>> {
    if steps.is_empty() {
        return Ok(Vec::new());
    }
    let mut args = vec!["status".to_string(), "--porcelain".to_string(), "--".to_string()];
    args.extend(steps.iter().map(|s| posix(&s.path)));
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let out = git(root, &args)?;
    Ok(out.lines().map(|line| line.get(3..).unwrap_or(line).to_string()).collect())
}

fn commit(root: &Path, paths: &[String], subject: &str, body: &str) -> Result<(), Box<dyn Error>> {
    let mut add = vec!["add", "--"];
    add.extend(paths.iter().map(String::as_str));
    git(root, &add)?;
    // Only the upgrade's files: whatever else is staged stays staged.
    let mut commit = vec!["commit", "--quiet", "-m", subject, "-m", body, "--"];
    commit.extend(paths.iter().map(String::as_str));
    git(root, &commit).map_err(|e| format!("the files are written, but the commit failed: {e}"))?;
    Ok(())
}

fn git(root: &Path, args: &[&str]) -> Result<String, String> {
    let out = Process::new("git")
        .args(args)
        .current_dir(root)
        .output()
        .map_err(|e| format!("cannot run git: {e}"))?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
    }
}

fn posix(path: &Path) -> String {
    path.display().to_string().replace('\\', "/")
}

fn plural(count: usize) -> String {
    if count == 1 { "1 file".to_string() } else { format!("{count} files") }
}

fn confirm(prompt: &str) -> Result<bool, Box<dyn Error>> {
    use dialoguer::{Confirm, theme::ColorfulTheme};
    Ok(Confirm::with_theme(&ColorfulTheme::default()).with_prompt(prompt).default(true).interact()?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::generate::PlannedFile;

    const OLDEST: &str = "2026.10";

    /// A repository of `form` as the oldest standard in the archive wrote it,
    /// and both versions of the standard rendered for it.
    fn on_the_oldest(form: Form) -> (tempfile::TempDir, Plan, Plan) {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let name = if form == Form::Plugin { "kilna-plugin-demo" } else { "demo-app" };
        for args in [
            vec!["init", "--quiet"],
            vec!["remote", "add", "origin", &format!("https://github.com/acme/{name}.git")],
        ] {
            assert!(Process::new("git").args(&args).current_dir(root).status().unwrap().success());
        }
        let stamp = Stamp {
            name: name.to_string(),
            form,
            source: "lyrn".to_string(),
            revision: "2.10.0".to_string(),
            version: "2.10.0".to_string(),
            standard: OLDEST.to_string(),
            with: Vec::new(),
        };
        let facts = Facts {
            accent: Some("#6D7BF2".to_string()),
            description: Some("A demo of the line's standard.".to_string()),
            ..Facts::default()
        };
        let (old, new) = render(root, &facts, &stamp, &standard::find(OLDEST).unwrap()).unwrap();
        // The old version is rendered as it was written: with the version of
        // the standard and of lyrn the repository records, not today's.
        let stamp_then = text(old.files.iter().find(|f| f.path == Path::new("lyrn.toml")).unwrap());
        assert!(
            stamp_then.contains(&format!("standard = \"{OLDEST}\"")) && stamp_then.contains("version = \"2.10.0\""),
            "{stamp_then}"
        );
        generate::write(&old, root).unwrap();
        (dir, old, new)
    }

    fn read(root: &Path, path: &Path) -> Option<String> {
        std::fs::read_to_string(root.join(path)).ok()
    }

    fn text(file: &PlannedFile) -> String {
        String::from_utf8(file.contents.clone()).unwrap()
    }

    /// The whole promise in one: a repository that kept the standard's files
    /// as they were written comes out holding exactly what this lyrn writes.
    #[test]
    fn an_untouched_repository_becomes_what_the_standard_writes_now() {
        let to = standard::current();
        for form in Form::ALL.iter().copied().filter(|f| f.adoptable()) {
            let (dir, old, new) = on_the_oldest(form);
            let root = dir.path();
            let steps = plan(root, &old, &new, &format!("standard {OLDEST}"), &format!("standard {to}")).unwrap();
            // The standard changed the README between the two versions; it is
            // the product's all the same.
            assert!(steps.iter().all(|s| s.path != Path::new("README.md")), "{form}: the README was merged");
            for step in &steps {
                assert!(
                    matches!(step.action, Action::Add | Action::Update | Action::Remove),
                    "{form}: `{}` is {:?}, in a repository that changed nothing",
                    posix(&step.path),
                    step.action
                );
                step.write(root).unwrap();
            }
            for file in &new.files {
                if NEVER_MERGED.iter().any(|p| Path::new(p) == file.path) {
                    continue;
                }
                assert_eq!(read(root, &file.path), Some(text(file)), "{form}: `{}`", posix(&file.path));
            }
            for file in old.files.iter().filter(|f| !new.files.iter().any(|n| n.path == f.path)) {
                assert!(!root.join(&file.path).exists(), "{form}: `{}` outlived the standard", posix(&file.path));
            }
            assert!(
                read(root, Path::new("lyrn.toml")).unwrap().contains(&format!("standard = \"{to}\"")),
                "{form}: lyrn.toml does not say the standard it now carries"
            );
        }
    }

    /// austeris' case and nitid's at once. protoc set up by hand after the
    /// cache, in the jobs the standard now gives the hook, goes into the hook's
    /// action rather than into a conflict, the job's token as an action reads
    /// it; and a program released for Windows alone has its shopfronts
    /// checked on Windows.
    #[test]
    fn hand_preparation_becomes_the_hook_and_the_shopfronts_go_where_the_program_does() {
        let to = standard::current();
        let (dir, old, new) = on_the_oldest(Form::Cli);
        let root = dir.path();
        let ci = Path::new(summary::FILE);
        let protoc = "      - uses: arduino/setup-protoc@v3\n        with:\n          repo-token: ${{ secrets.GITHUB_TOKEN }}\n";
        let by_hand = read(root, ci).unwrap().replace(
            "      - uses: Swatinem/rust-cache@v2\n",
            &format!("      - uses: Swatinem/rust-cache@v2\n{protoc}"),
        );
        let jobs = by_hand.matches("setup-protoc").count();
        assert!(jobs >= 2, "{by_hand}");
        std::fs::write(root.join(ci), &by_hand).unwrap();
        std::fs::write(root.join("release.toml"), "[page]\nassets = [\"demo-app-{tag}-x86_64-pc-windows-msvc.zip\"]\n").unwrap();

        let steps = plan(root, &old, &new, &format!("standard {OLDEST}"), &format!("standard {to}")).unwrap();
        let step = |path: &str| steps.iter().find(|s| s.path == Path::new(path)).unwrap_or_else(|| panic!("no step for {path}"));
        let merged = step(summary::FILE);
        assert!(!matches!(merged.action, Action::Conflict(_)), "{:?}", merged.after);
        let after = merged.after.as_deref().unwrap();
        assert!(!after.contains("setup-protoc"), "{after}");
        assert_eq!(
            Some(after.to_string()),
            new.files.iter().find(|f| f.path == ci).map(text),
            "the merge met nothing but the standard's lines"
        );
        let hook = step(prepare::ACTION);
        assert!(
            matches!(&hook.action, Action::Hook(what) if what.contains("arduino/setup-protoc") && what.contains(&format!("{jobs} jobs"))),
            "{:?}",
            hook.action
        );
        let action = hook.after.as_deref().unwrap();
        assert_eq!(action.matches("setup-protoc").count(), 1, "{action}");
        assert!(action.contains("repo-token: ${{ github.token }}"), "{action}");
        let shopfronts = step(systems::SHOPFRONTS).after.as_deref().unwrap();
        assert_eq!(systems::runner_of(shopfronts).as_deref(), Some("windows-latest"), "{shopfronts}");
    }

    /// The repository's own line, on top of each file the standard changes,
    /// is still there afterwards, with the standard's change below it.
    #[test]
    fn what_the_repository_added_is_kept() {
        let to = standard::current();
        let (dir, old, new) = on_the_oldest(Form::Cli);
        let root = dir.path();
        // The changelog's header is the standard's, and is held on its own.
        let changed: Vec<PathBuf> = plan(root, &old, &new, &format!("standard {OLDEST}"), &format!("standard {to}"))
            .unwrap()
            .into_iter()
            .filter(|s| s.action == Action::Update && s.path != Path::new(CHANGELOG))
            .map(|s| s.path)
            .collect();
        assert!(!changed.is_empty(), "the standard changed nothing the cli form writes");
        let own = |path: &Path| {
            if path.extension().is_some_and(|e| e == "md") {
                "<!-- the repository's own -->\n"
            } else {
                "# the repository's own\n"
            }
        };
        for path in &changed {
            let before = read(root, path).unwrap();
            std::fs::write(root.join(path), format!("{}{before}", own(path))).unwrap();
        }
        for step in plan(root, &old, &new, &format!("standard {OLDEST}"), &format!("standard {to}"))
            .unwrap()
            .into_iter()
            .filter(|s| changed.contains(&s.path))
        {
            assert_eq!(step.action, Action::Merge, "`{}`", posix(&step.path));
            let theirs = text(new.files.iter().find(|f| f.path == step.path).unwrap());
            assert_eq!(
                step.after.as_deref(),
                Some(format!("{}{theirs}", own(&step.path)).as_str()),
                "`{}`",
                posix(&step.path)
            );
        }
    }

    /// A changelog written once with `--output` lost the header the standard
    /// gave it; its releases are the repository's and stay, under the header
    /// the standard writes now, with nothing for a person to resolve.
    #[test]
    fn the_changelog_keeps_its_releases_under_the_standard_s_header() {
        let to = standard::current();
        let (dir, old, new) = on_the_oldest(Form::Cli);
        let root = dir.path();
        let releases = "## 🎉 [0.2.0] - 2026-10-12\n\n### ✨ Features\n\n- Two\n\n## 🎉 [0.1.0] - 2026-10-01\n\n- One\n";
        std::fs::write(root.join(CHANGELOG), format!("# Changelog\n\n{releases}")).unwrap();

        let step = plan(root, &old, &new, &format!("standard {OLDEST}"), &format!("standard {to}"))
            .unwrap()
            .into_iter()
            .find(|s| s.path == Path::new(CHANGELOG))
            .unwrap();
        assert_eq!(step.action, Action::Header);
        let header = text(new.files.iter().find(|f| f.path == Path::new(CHANGELOG)).unwrap());
        assert_eq!(step.after.unwrap(), format!("{}\n\n{releases}", header.trim_end()));
    }

    /// A header of the repository's own, the same one its cliff.toml names, is
    /// the pair `git cliff --prepend` needs: replacing the changelog's half
    /// would leave the next release disagreeing with the file above it.
    #[test]
    fn a_header_the_repository_s_cliff_toml_names_is_left_alone() {
        let to = standard::current();
        let (dir, old, new) = on_the_oldest(Form::Cli);
        let root = dir.path();
        let own = "# Changelog\n\nThe protocol keeps a version of its own.\n";
        std::fs::write(root.join(CHANGELOG), format!("{own}\n\n## 🎉 [0.1.0] - 2026-10-01\n\n- One\n")).unwrap();
        std::fs::write(root.join("cliff.toml"), format!("[changelog]\nheader = \"\"\"\n{own}\"\"\"\n")).unwrap();

        let steps = plan(root, &old, &new, &format!("standard {OLDEST}"), &format!("standard {to}")).unwrap();
        assert!(steps.iter().all(|s| s.path != Path::new(CHANGELOG)), "the changelog was touched");

        // The header alone, without its cliff.toml, is the case above: a
        // changelog that lost the standard's header.
        std::fs::write(root.join("cliff.toml"), "[changelog]\nheader = \"# Something else\"\n").unwrap();
        let steps = plan(root, &old, &new, &format!("standard {OLDEST}"), &format!("standard {to}")).unwrap();
        assert!(
            steps.iter().any(|s| s.path == Path::new(CHANGELOG)),
            "the changelog was left under a header cliff.toml does not name"
        );
    }

    /// Where the repository changed the very lines the standard changed, the
    /// file is marked for a person and the step says how many places.
    #[test]
    fn lines_both_changed_are_left_to_a_person() {
        let to = standard::current();
        let (dir, old, new) = on_the_oldest(Form::Cli);
        let root = dir.path();
        // A file where the standard changed a line, rather than only added some.
        let changed_at = |path: &Path| {
            let base = text(old.files.iter().find(|f| f.path == path).unwrap());
            let theirs = text(new.files.iter().find(|f| f.path == path).unwrap());
            base.lines().zip(theirs.lines()).position(|(b, t)| b != t)
        };
        let path = plan(root, &old, &new, &format!("standard {OLDEST}"), &format!("standard {to}"))
            .unwrap()
            .into_iter()
            .find(|s| s.action == Action::Update && s.path != Path::new(CHANGELOG) && changed_at(&s.path).is_some())
            .map(|s| s.path)
            .unwrap();
        let base = text(old.files.iter().find(|f| f.path == path).unwrap());
        let at = changed_at(&path).unwrap();
        let ours: Vec<String> = base
            .lines()
            .enumerate()
            .map(|(i, l)| if i == at { "the repository's own".to_string() } else { l.to_string() })
            .collect();
        std::fs::write(root.join(&path), ours.join("\n") + "\n").unwrap();

        let step = plan(root, &old, &new, &format!("standard {OLDEST}"), &format!("standard {to}"))
            .unwrap()
            .into_iter()
            .find(|s| s.path == path)
            .unwrap();
        assert!(matches!(step.action, Action::Conflict(n) if n >= 1), "{:?}", step.action);
        let after = step.after.unwrap();
        for marker in ["<<<<<<< yours", &format!("||||||| standard {OLDEST}"), &format!(">>>>>>> standard {to}")] {
            assert!(after.lines().any(|l| l == marker), "no `{marker}` in:\n{after}");
        }
        assert!(after.contains("the repository's own"));
    }

    fn planned(files: &[(&str, &str)]) -> Plan {
        Plan {
            files: files
                .iter()
                .map(|(path, text)| PlannedFile {
                    path: PathBuf::from(path),
                    contents: text.as_bytes().to_vec(),
                    executable: false,
                })
                .collect(),
        }
    }

    /// kasl-server's case: the standard's summary job names the standard's
    /// jobs, the repository added `frontend`, and the merged file has to wait
    /// for it too - else the tag's one check passes with the frontend red.
    #[test]
    fn the_summary_job_waits_for_the_repository_s_own_jobs_too() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let job = |id: &str| format!("  {id}:\n    runs-on: ubuntu-latest\n    steps: []\n");
        let base = format!("on: push\njobs:\n{}{}", job("check"), job("msrv"));
        let theirs = format!("{base}  ci:\n    if: always()\n    needs:\n      - check\n      - msrv\n    runs-on: ubuntu-latest\n");
        let ours = format!("on: push\njobs:\n{}{}{}", job("check"), job("frontend"), job("msrv"));
        std::fs::create_dir_all(root.join(".github/workflows")).unwrap();
        std::fs::write(root.join(summary::FILE), &ours).unwrap();

        let steps = plan(root, &planned(&[(summary::FILE, &base)]), &planned(&[(summary::FILE, &theirs)]), "a", "b").unwrap();
        let step = steps.iter().find(|s| s.path == Path::new(summary::FILE)).unwrap();
        assert_eq!(step.action, Action::Merge);
        let after = step.after.as_deref().unwrap();
        assert!(after.contains("  frontend:\n"), "the repository's job is kept:\n{after}");
        assert_eq!(summary::unwaited(after), Some(Vec::new()), "the summary waits for every job:\n{after}");
    }

    /// An index of decisions adopted before lists the form's own third
    /// decision, which adoption never wrote: the upgrade takes that row out.
    /// The map an agent reads is the repository's once it is there.
    #[test]
    fn an_adopted_index_loses_the_row_of_a_decision_it_never_had() {
        let (dir, old, _) = on_the_oldest(Form::Workspace);
        let root = dir.path();
        let index = Path::new("docs/adr/README.md");
        assert!(read(root, index).unwrap().contains("[0003]"), "the oldest index listed the form's own decision");
        assert!(!root.join("docs/adr/0003-the-logic-lives-in-a-library-crate.md").exists());
        std::fs::write(root.join("llms.txt"), "# demo-app\n\nIts own map.\n").unwrap();

        // Today's standard, as upgrade renders it for this repository now.
        let facts = Facts {
            accent: Some("#6D7BF2".to_string()),
            description: Some("A demo of the line's standard.".to_string()),
            ..Facts::default()
        };
        let stamp = Stamp {
            name: "demo-app".to_string(),
            form: Form::Workspace,
            source: "lyrn".to_string(),
            revision: "2.10.0".to_string(),
            version: "2.10.0".to_string(),
            standard: OLDEST.to_string(),
            with: Vec::new(),
        };
        let (_, new) = render(root, &facts, &stamp, &standard::find(OLDEST).unwrap()).unwrap();
        let steps = plan(root, &old, &new, "a", "b").unwrap();
        let step = steps.iter().find(|s| s.path == index).expect("the index is brought up to date");
        let after = step.after.as_deref().unwrap();
        assert!(!after.contains("[0003]") && after.contains("[0002]"), "{after}");
        assert!(
            steps.iter().all(|s| s.path != Path::new("llms.txt")),
            "the repository's own llms.txt was touched"
        );
    }

    #[test]
    fn a_file_the_standard_dropped_goes_only_if_the_repository_left_it_alone() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let old = planned(&[("gone.txt", "as written\n"), ("kept.txt", "as written\n")]);
        let new = planned(&[]);
        std::fs::write(root.join("gone.txt"), "as written\n").unwrap();
        std::fs::write(root.join("kept.txt"), "changed here\n").unwrap();
        let steps = plan(root, &old, &new, "a", "b").unwrap();
        assert_eq!(steps[0].action, Action::Remove);
        assert!(matches!(&steps[1].action, Action::Keep(why) if why.contains("repository's own")));
    }

    /// A checkout with CRLF line ends is merged on its lines, not as one
    /// changed line per line, and written back as it was kept.
    #[test]
    fn a_crlf_checkout_is_merged_and_written_back_with_crlf() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        std::fs::write(root.join("f.yml"), "one\r\ntwo\r\n").unwrap();
        let steps = plan(root, &planned(&[("f.yml", "one\ntwo\n")]), &planned(&[("f.yml", "one\n2\n")]), "a", "b").unwrap();
        assert_eq!(steps[0].action, Action::Update);
        steps[0].write(root).unwrap();
        assert_eq!(std::fs::read_to_string(root.join("f.yml")).unwrap(), "one\r\n2\r\n");
    }

    #[test]
    fn a_licence_kept_under_another_name_is_left_alone() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        std::fs::write(root.join("LICENSE.md"), "MIT\n").unwrap();
        let steps = plan(root, &planned(&[("LICENSE", "MIT\n")]), &planned(&[("LICENSE", "MIT, 2026\n")]), "a", "b").unwrap();
        assert!(matches!(&steps[0].action, Action::Keep(why) if why.contains("LICENSE.md")));
        // A file the standard did not change is no news, under any name.
        assert!(
            plan(root, &planned(&[("LICENSE", "MIT\n")]), &planned(&[("LICENSE", "MIT\n")]), "a", "b")
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn a_change_is_a_list_item_of_short_lines() {
        let change = "cliff.toml keeps the changelog's explanation in its header, so `git cliff --prepend` writes each release under it";
        let item = wrapped(change, 72);
        assert!(item.starts_with("- cliff.toml") && item.ends_with("under it\n"), "{item}");
        assert!(item.lines().all(|l| l.chars().count() <= 72), "{item}");
        assert!(item.lines().skip(1).all(|l| l.starts_with("  ") && !l.starts_with("   ")), "{item}");
        assert_eq!(item.split_whitespace().filter(|w| *w != "-").collect::<Vec<_>>().join(" "), change);
    }

    #[test]
    fn a_change_of_the_standard_lands_beside_the_repository_s_own() {
        let base = "one\ntwo\nthree\n";
        let ours = "one\ntwo\nthree\nfour, the repository's\n";
        let theirs = "one\n2, the standard's\nthree\n";
        let merged = merge(base, ours, theirs, "standard 2026.10", "standard 2026.11");
        assert_eq!(merged.conflicts, 0);
        assert_eq!(merged.text, "one\n2, the standard's\nthree\nfour, the repository's\n");
    }

    #[test]
    fn the_same_lines_changed_twice_are_marked_with_the_versions() {
        let merged = merge("a\nb\nc\n", "a\nmine\nc\n", "a\nstandard\nc\n", "standard 2026.10", "standard 2026.11");
        assert_eq!(merged.conflicts, 1);
        assert_eq!(
            merged.text,
            "a\n<<<<<<< yours\nmine\n||||||| standard 2026.10\nb\n=======\nstandard\n>>>>>>> standard 2026.11\nc\n"
        );
    }
}
