//! `lyrn adopt`: an existing repository brought up to the line's standard.
//!
//! The line has repositories older than lyrn, and repositories started by
//! hand. `adopt` reads what one already is - its form, its name, its
//! description, where it lives - and adds the files of the standard it does
//! not have yet: licence, changelog, editor and git settings, the CI gate and
//! the audit, the security policy and the code of conduct, the issue and pull
//! request templates, the first ADRs, `llms.txt` for an agent to find its way
//! by, and `lyrn.toml`, which is what makes it a
//! lyrn project that `doctor` and `upgrade` can later read.
//!
//! It never replaces a file. Unlike a form added to a repository, it does not
//! refuse when some are present either: each file of the standard stands on
//! its own, so the ones already there are kept, the rest are added, and the
//! tree shown beforehand says which is which. A file under another common
//! name - `LICENSE.md` - counts as present, and so does `docs/adr/` as a whole
//! when the repository keeps decisions of its own.
//!
//! What it adds has to hold in this repository, not in the one the form would
//! have started. So the files are fitted before they are written: a decision
//! the audit points at gets the next free number where the log is the
//! repository's, the audit reads the workspace's manifest where there is one,
//! and every lockfile the form knows nothing of gets its own audit job. Nothing
//! adopt adds should send a reader to a file that is not there - a link in
//! llms.txt to a CONTRIBUTING.md the repository never had, a row of the index
//! for a decision only the form makes - or leave a lockfile for the doctor to
//! find the moment it is committed.
//!
//! What it adds is everything `lyrn new` writes but the form's own: its code,
//! and what works only against the layout the form starts with. The tests hold
//! the two to each other file by file, so a file the standard gains is either
//! adopted or named as the form's own - never forgotten.

use std::error::Error;
use std::io::IsTerminal;
use std::path::{Path, PathBuf};

use crate::cli::{AdoptArgs, IdentityArgs};
use crate::commands::assets;
use crate::commands::check::site::Site;
use crate::commands::doctor::{Repo, audit};
use crate::commands::init::name_of;
use crate::commands::new::{Wanted, build_context};
use crate::fail::Recipe;
use crate::generate::{self, Plan, PlannedFile};
use crate::model::Form;
use crate::repo::{self, Facts, already_there, decision_log, origin_repo};
use crate::template::{self, Kind};
use crate::templates::{self, community, docs, dowel};
use crate::{host, naming, systems};

pub fn run(args: AdoptArgs) -> Result<(), Box<dyn Error>> {
    let root = args.path.clone().unwrap_or_else(|| PathBuf::from("."));
    if !root.is_dir() {
        return Err(crate::fail::not_a_directory(&root, "adopt"));
    }

    let facts = Facts::read(&root)?;
    let repo = Repo::read(&root);
    let asked = Asked {
        form: args.form,
        name: args.name.clone(),
        host: args.host.clone(),
        identity: args.identity.clone(),
    };
    let interactive = !args.assume_yes && std::io::stdin().is_terminal();
    let Adoption {
        form,
        name,
        missing,
        notes,
        decision,
    } = plan(&root, &repo, &facts, &asked, interactive, |notice| step!("{notice}"))?;
    let kept = notes.iter().filter(|(_, note)| note.is_some()).count();

    if missing.files.is_empty() {
        say!("Nothing to add: `{}` already carries every file of the `{form}` standard.", root.display());
        return Ok(());
    }

    let tree = generate::draw_tree(notes.iter().map(|(path, note)| (path.as_path(), note.as_deref())));
    let heading = format!(
        "{} to `{}` as a `{form}` project; {kept} of its standard {} already there:",
        plural(missing.files.len()),
        root.display(),
        if kept == 1 { "is" } else { "are" }
    );

    if args.dry_run {
        say!("Would add {heading}\n");
        say!("{}", indent(&tree));
        return Ok(());
    }
    if interactive {
        say!("\nWill add {heading}\n");
        say!("{}\n", indent(&tree));
        if !confirm("Add them?")? {
            step!("Nothing was written.");
            return Ok(());
        }
    }

    generate::write(&missing, &root)?;
    step!("Added {} to `{}`.", plural(missing.files.len()), root.display());

    step!("\nNext:");
    step!("  git status    # what was added, before it is committed");
    step!("  lyrn doctor   # it reads what git tracks, so it sees these once they are committed");
    if let Some(decision) = decision.filter(|d| root.join(d.rsplit_once('/').map_or(".", |(dir, _)| dir)).join("README.md").is_file()) {
        step!("  list {decision} in the index beside it    # the index is the repository's own");
    }
    if Site::read(&repo).is_none() && !docs::FOREIGN_SITES.iter().any(|m| root.join(m).exists()) {
        step!("  lyrn new {name} --form docs    # it has no documentation site");
    }
    Ok(())
}

/// What an adoption is told; anything left out is read from the repository.
#[derive(Default)]
pub struct Asked {
    pub form: Option<Form>,
    pub name: Option<String>,
    pub host: Option<String>,
    pub identity: IdentityArgs,
}

/// What adopting a repository adds, and what it finds already there.
pub struct Adoption {
    pub form: Form,
    pub name: String,
    /// The files it adds, fitted to the repository.
    pub missing: Plan,
    /// Every file of the standard, with a note where the repository keeps it.
    pub notes: Vec<(PathBuf, Option<String>)>,
    /// The decision the audit points at, when one joins a log of the
    /// repository's own.
    pub decision: Option<String>,
}

/// What adopting `root` adds: the files of the standard it does not have,
/// fitted to it. The one reckoning `lyrn adopt` writes and `lyrn doctor`
/// repairs a missing file from, so the two never write it differently.
///
/// `notice` hears which template the standard comes from, when it is not
/// the built-in form; `interactive` lets it ask for an accent nothing says.
pub fn plan(root: &Path, repo: &Repo, facts: &Facts, asked: &Asked, interactive: bool, notice: impl FnOnce(&str)) -> Result<Adoption, Box<dyn Error>> {
    let (form, detected_host) = match asked.form {
        Some(form) => (form, None),
        None => facts.form(root)?,
    };
    if !form.adoptable() {
        return Err(Recipe::boxed(
            format!("a repository is not a `{form}`"),
            "a documentation site is added to one with `lyrn new <name> --form docs`",
        ));
    }

    let name = match asked.name.clone().or_else(|| facts.name.clone()) {
        Some(name) => {
            naming::validate_name(&name).map_err(|reason| {
                Recipe::boxed(
                    format!("the project is called `{name}`, which is not a project name: {reason}"),
                    "pass `--name`",
                )
            })?;
            name
        }
        None => name_of(root)?,
    };

    // What the repository already says about itself wins over a default, and
    // anything given on the command line wins over both.
    let identity = IdentityArgs {
        accent: asked
            .identity
            .accent
            .clone()
            .or_else(|| facts.accent.clone())
            .or_else(|| naming::product_accent(&name).map(str::to_string)),
        description: asked.identity.description.clone().or_else(|| facts.description.clone()),
        author: asked.identity.author.clone(),
        repo: asked.identity.repo.clone().or_else(|| origin_repo(root)),
    };
    // A plugin's lyrn.toml says it is one; its name says whose.
    let named_host = if form == Form::Plugin {
        host::ALL.iter().find(|h| name.starts_with(&h.prefix())).map(|h| h.name)
    } else {
        None
    };
    let host = asked.host.as_deref().or(detected_host).or(named_host);
    let wanted = Wanted {
        name: &name,
        form,
        host,
        with: &[],
        identity: &identity,
    };

    // Your template of the form, if you have one, is the standard you adopt
    // to: the same rule `lyrn new` follows.
    let template = template::for_form(form)?;
    if let Some(said) = template.origin.notice(Some(form)) {
        notice(&said);
    }
    let Kind::Lyrn(native) = &template.kind else {
        unreachable!("a form's template is a lyrn template; `for_form` refuses anything else")
    };
    let mut context = build_context(&wanted, native, &template.origin, interactive)?;
    // A repository with masters of its own wears them, whatever its accent.
    if std::fs::read(root.join(assets::L)).is_ok_and(|master| !dowel::is_umbrella_l(&master)) {
        context.set("mark", "chosen");
    }
    let standard = generate::plan_with(&templates::standard_files(&native.files), &native.manifest, &context, &[])?;

    let mut missing = Plan::default();
    let mut notes: Vec<(PathBuf, Option<String>)> = Vec::new();
    for file in standard.files {
        match already_there(root, &file.path) {
            Some(note) => notes.push((file.path.clone(), Some(note))),
            None => {
                notes.push((file.path.clone(), None));
                missing.files.push(file);
            }
        }
    }
    let decision = keep_the_decision_s_number(&mut missing, root, &native.files, &context, &native.manifest)?;
    audit_the_root_workspace(&mut missing, facts);
    audit_every_lockfile(&mut missing, root, repo);
    check_the_shopfronts_where_the_program_goes(&mut missing, root);
    repo::point_at_what_is_there(&mut missing, root);
    // What fitting added is shown as added, even under a path the log's rule
    // had set aside: the next free number can be the standard's own.
    for file in &missing.files {
        match notes.iter_mut().find(|(path, _)| *path == file.path) {
            Some((_, note)) => *note = None,
            None => notes.push((file.path.clone(), None)),
        }
    }
    Ok(Adoption {
        form,
        name,
        missing,
        notes,
        decision,
    })
}

/// The decision the audit points at, in a repository that keeps a log of its
/// own: `docs/adr/` was left alone as a whole, and audit.yml and deny.toml
/// would otherwise send the reader to a 0002 that is another decision, or none.
///
/// One it already keeps is used under its own number. Otherwise the decision
/// joins the log at the next free one, and that is what the two files name.
/// The path of the decision, when one was added.
fn keep_the_decision_s_number(
    missing: &mut Plan,
    root: &Path,
    files: &[generate::TemplateFile],
    context: &crate::model::Context,
    manifest: &crate::model::TemplateManifest,
) -> Result<Option<String>, Box<dyn Error>> {
    const STANDARD: &str = "docs/adr/0002-dependabot-is-off.md";
    const NAME: &str = "dependabot-is-off.md";
    if root.join(STANDARD).exists() || missing.files.iter().any(|f| f.path == Path::new(STANDARD)) {
        return Ok(None);
    }
    // Nothing the plan adds names it: both are the repository's already.
    if !missing.files.iter().any(|f| String::from_utf8_lossy(&f.contents).contains(STANDARD)) {
        return Ok(None);
    }
    let Some(log) = decision_log(root) else {
        return Ok(None);
    };
    let dir = log.dir;
    let (path, added) = match log.decisions.iter().find(|name| name.ends_with(&format!("-{NAME}"))) {
        Some(found) => (format!("{dir}/{found}"), None),
        None => {
            let number = format!("{:04}", log.next_number());
            let path = format!("{dir}/{number}-{NAME}");
            let source = files
                .iter()
                .find(|f| f.path == STANDARD)
                .ok_or("the standard has no decision about Dependabot")?;
            let rendered = generate::plan(std::slice::from_ref(source), manifest, context)?;
            let body = String::from_utf8_lossy(&rendered.files[0].contents).replace("# ADR 0002:", &format!("# ADR {number}:"));
            (path.clone(), Some((path, body)))
        }
    };
    for file in &mut missing.files {
        let text = String::from_utf8_lossy(&file.contents);
        if text.contains(STANDARD) {
            file.contents = text.replace(STANDARD, &path).into_bytes();
        }
    }
    let Some((added, body)) = added else { return Ok(None) };
    missing.files.push(PlannedFile {
        path: PathBuf::from(&added),
        contents: body.into_bytes(),
        executable: false,
    });
    Ok(Some(added))
}

/// A desktop app inside a workspace has its Cargo.lock at the top, and the
/// crates beside the window are in it. Told `src-tauri/Cargo.toml`, the audit
/// reads the window alone and leaves that lockfile to nobody.
fn audit_the_root_workspace(missing: &mut Plan, facts: &Facts) {
    if !facts.cargo.as_ref().is_some_and(|c| c.contains_key("workspace")) {
        return;
    }
    let told = "      - uses: EmbarkStudios/cargo-deny-action@v2\n        with:\n          manifest-path: src-tauri/Cargo.toml\n";
    if let Some(audit) = missing.files.iter_mut().find(|f| f.path == Path::new(".github/workflows/audit.yml")) {
        let text = String::from_utf8_lossy(&audit.contents).replace(told, "      - uses: EmbarkStudios/cargo-deny-action@v2\n");
        audit.contents = text.into_bytes();
    }
}

/// A job for every pnpm lockfile the audit it is adding would leave out: the
/// form's audit reads where the form keeps its packages, and a repository older
/// than lyrn keeps them where it likes. Only when the audit is being added: one
/// that is already there is the repository's, and the doctor says what it misses.
fn audit_every_lockfile(missing: &mut Plan, root: &Path, repo: &Repo) {
    let workflow = Path::new(".github/workflows/audit.yml");
    let Some(at) = missing.files.iter().position(|f| f.path == workflow) else {
        return;
    };
    let added = String::from_utf8_lossy(&missing.files[at].contents).into_owned();
    let form_reads_the_top = added.contains("name: Packages\n") && !added.contains("working-directory: frontend");
    let mut jobs = String::new();
    let mut site: Option<String> = None;
    for dir in audit::unaudited_pnpm(repo) {
        if dir == "." && form_reads_the_top {
            continue;
        }
        if dir == "docs" || dir.starts_with("docs/") {
            // The first one the tree lists is the site's; one under it is not.
            if site.is_none() {
                site = Some(dir);
                continue;
            }
        }
        jobs.push_str(&community::packages_job(&dir));
        let tool = PathBuf::from(&dir).join("tools/check-licenses.mjs");
        if already_there(root, &tool).is_none() {
            missing.files.push(PlannedFile {
                path: tool,
                contents: include_str!("../templates/community/check-licenses.mjs.tmpl").as_bytes().to_vec(),
                executable: false,
            });
        }
    }
    missing.files[at].contents = format!("{added}{jobs}").into_bytes();
    let site_workflow = Path::new(".github/workflows/docs-audit.yml");
    if let Some(dir) = site
        && already_there(root, site_workflow).is_none()
    {
        missing.files.push(PlannedFile {
            path: site_workflow.to_path_buf(),
            contents: community::site_audit(&dir).into_bytes(),
            executable: false,
        });
    }
}

/// The shopfronts build the program on the system it goes out for, by the
/// repository's release.toml: a program for Windows alone is checked on
/// Windows from its first push.
fn check_the_shopfronts_where_the_program_goes(missing: &mut Plan, root: &Path) {
    let Some(file) = missing.files.iter_mut().find(|f| f.path == Path::new(systems::SHOPFRONTS)) else {
        return;
    };
    let text = String::from_utf8_lossy(&file.contents).into_owned();
    file.contents = systems::with_runner(&text, systems::shopfronts_runner(root)).into_bytes();
}

fn plural(count: usize) -> String {
    if count == 1 { "1 file".to_string() } else { format!("{count} files") }
}

fn indent(text: &str) -> String {
    text.lines().map(|line| format!("  {line}")).collect::<Vec<_>>().join("\n")
}

fn confirm(prompt: &str) -> Result<bool, Box<dyn Error>> {
    use dialoguer::{Confirm, theme::ColorfulTheme};
    Ok(Confirm::with_theme(&ColorfulTheme::default()).with_prompt(prompt).default(true).interact()?)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;
    use crate::commands::doctor::Repo;

    /// What `lyrn new` writes and `lyrn adopt` leaves to the repository - by
    /// path, or by the directory or prefix it starts with - each with why. A
    /// file a form gains is either in `templates::STANDARD` or here: the test
    /// below fails on one in neither, so the next file of the standard cannot
    /// be forgotten in adopt the way llms.txt was.
    const THE_FORM_S_OWN: &[(&[&str], &str)] = &[
        (
            &[
                "src/",
                "src-tauri/",
                "crates/",
                "packages/",
                "guest-js/",
                "permissions/",
                "migrations/",
                "tests/",
                "public/",
                "deploy/",
                "build.rs",
                "index.html",
                "Dockerfile",
            ],
            "the form's code: an adopted repository has its own",
        ),
        (
            &[
                "Cargo.toml",
                "package.json",
                "pnpm-workspace.yaml",
                "tsconfig.json",
                "tsconfig.base.json",
                "components.json",
                "eslint.config.js",
                "vite.config.ts",
                "vitest.config.ts",
                "turnout.json",
            ],
            "the form's manifests and tool settings, written for the layout it starts with",
        ),
        (
            &["tools/check-registry.mjs", "tools/copy-readme.mjs", "tools/stand/"],
            "the form's own tools, run by its own scripts",
        ),
        (
            &[
                "release.toml",
                ".github/release-notes.md",
                ".github/workflows/release.yml",
                ".github/workflows/publish.yml",
                ".github/workflows/image.yml",
                "npm/",
                "tools/install.ps1",
                "tools/install.sh",
            ],
            "the release contour: its files only work together, against the form's package layout",
        ),
        (&["CONTRIBUTING.md"], "the form's gate and layout, which an adopted repository says in its own"),
        (&["assets/"], "the mark: `lyrn assets` takes in the product's own"),
        (&["docs/adr/0003-"], "the form's own decision, about the layout it starts with"),
    ];

    fn the_form_s_own(path: &str) -> Option<&'static str> {
        THE_FORM_S_OWN.iter().find_map(|(paths, why)| {
            paths
                .iter()
                .any(|p| {
                    if p.ends_with('/') || p.ends_with('-') {
                        path.starts_with(p)
                    } else {
                        path == *p
                    }
                })
                .then_some(*why)
        })
    }

    fn name_of(form: Form) -> &'static str {
        if form == Form::Plugin { "kilna-plugin-demo" } else { "demo-app" }
    }

    fn asked(form: Form) -> Asked {
        Asked {
            form: Some(form),
            name: Some(name_of(form).to_string()),
            host: (form == Form::Plugin).then(|| "kilna".to_string()),
            identity: IdentityArgs {
                accent: Some("#336699".to_string()),
                description: Some("A demo of the line's standard.".to_string()),
                author: Some("Ada Lovelace".to_string()),
                repo: Some(format!("acme/{}", name_of(form))),
            },
        }
    }

    fn adopt(root: &Path, form: Form) -> Adoption {
        let facts = Facts::read(root).unwrap();
        plan(root, &Repo::read(root), &facts, &asked(form), false, |_| {}).unwrap()
    }

    /// Every file the form's template writes, as `lyrn new` writes it with no
    /// add-on, for the same project.
    fn written_by_new(form: Form) -> BTreeSet<String> {
        let template = template::for_form(form).unwrap();
        let Kind::Lyrn(native) = &template.kind else { unreachable!() };
        let asked = asked(form);
        let wanted = Wanted {
            name: name_of(form),
            form,
            host: asked.host.as_deref(),
            with: &[],
            identity: &asked.identity,
        };
        let context = build_context(&wanted, native, &template.origin, false).unwrap();
        let plan = generate::plan_with(&native.files, &native.manifest, &context, &[]).unwrap();
        plan.files.iter().map(|f| posix(&f.path)).collect()
    }

    fn posix(path: &Path) -> String {
        path.to_string_lossy().replace('\\', "/")
    }

    /// Adopting an empty repository adds exactly what `lyrn new` writes for
    /// the form, but the form's own; and nothing it calls the form's own.
    #[test]
    fn adopt_adds_what_new_writes_but_the_form_s_own() {
        let mut named = BTreeSet::new();
        for form in Form::ALL.iter().copied().filter(|f| f.adoptable()) {
            let dir = tempfile::tempdir().unwrap();
            let added: BTreeSet<String> = adopt(dir.path(), form).missing.files.iter().map(|f| posix(&f.path)).collect();
            let written = written_by_new(form);
            for path in &added {
                assert!(written.contains(path), "{form}: `lyrn adopt` adds `{path}`, which `lyrn new` does not write");
                assert!(
                    the_form_s_own(path).is_none(),
                    "{form}: `lyrn adopt` adds `{path}`, which the test calls the form's own"
                );
            }
            for path in written.difference(&added) {
                let why = the_form_s_own(path).unwrap_or_else(|| {
                    panic!(
                        "{form}: `lyrn new` writes `{path}` and `lyrn adopt` does not - add it to templates::STANDARD, \
                         or name it among the form's own here, with why"
                    )
                });
                named.insert(why);
            }
            assert!(added.contains("llms.txt"), "{form}: adopt does not write llms.txt");
        }
        for (_, why) in THE_FORM_S_OWN {
            assert!(named.contains(why), "no form writes anything that is \"{why}\" - the entry is stale");
        }
    }

    /// The links in Markdown links of an adopted file, from the top.
    fn links(path: &str, text: &str) -> Vec<String> {
        let dir = path.rsplit_once('/').map_or("", |(dir, _)| dir);
        let mut found = Vec::new();
        for piece in text.split("](").skip(1) {
            let Some(target) = piece.split(')').next() else { continue };
            let target = target.split('#').next().unwrap_or_default();
            if target.is_empty() || target.contains(':') || target.contains("{{") || target.starts_with('<') {
                continue;
            }
            let mut parts: Vec<&str> = dir.split('/').filter(|p| !p.is_empty()).collect();
            for part in target.split('/') {
                match part {
                    "" | "." => {}
                    ".." => {
                        parts.pop();
                    }
                    part => parts.push(part),
                }
            }
            found.push(parts.join("/"));
        }
        found
    }

    /// Nothing adopt adds sends its reader to a file that is not there: not
    /// llms.txt to a CONTRIBUTING.md, not the index to the form's own decision.
    #[test]
    fn what_adopt_adds_links_only_to_what_is_there() {
        for form in Form::ALL.iter().copied().filter(|f| f.adoptable()) {
            let dir = tempfile::tempdir().unwrap();
            let adoption = adopt(dir.path(), form);
            let added: BTreeSet<String> = adoption.missing.files.iter().map(|f| posix(&f.path)).collect();
            for file in &adoption.missing.files {
                let path = posix(&file.path);
                if !(path.ends_with(".md") || path == "llms.txt") {
                    continue;
                }
                for target in links(&path, &String::from_utf8_lossy(&file.contents)) {
                    assert!(added.contains(&target), "{form}: `{path}` links to `{target}`, which adopt does not add");
                }
            }
            let llms = adoption.missing.files.iter().find(|f| f.path == Path::new("llms.txt")).unwrap();
            let llms = String::from_utf8_lossy(&llms.contents);
            assert!(!llms.contains("CONTRIBUTING.md"), "{form}:\n{llms}");
            assert!(llms.contains("[Architecture decisions](docs/adr/README.md)"), "{form}:\n{llms}");
        }
    }

    /// Into a repository that has them, the links lead to its own: its
    /// CONTRIBUTING.md, its licence under the name it keeps it, its own log.
    #[test]
    fn llms_txt_leads_to_the_repository_s_own_files() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        for (path, text) in [
            ("CONTRIBUTING.md", "# Contributing\n"),
            ("LICENSE.md", "MIT\n"),
            ("doc/adr/0001-use-rust.md", "# ADR 1\n"),
        ] {
            std::fs::create_dir_all(root.join(path).parent().unwrap()).unwrap();
            std::fs::write(root.join(path), text).unwrap();
        }
        let adoption = adopt(root, Form::Cli);
        let llms = adoption.missing.files.iter().find(|f| f.path == Path::new("llms.txt")).unwrap();
        let llms = String::from_utf8_lossy(&llms.contents);
        assert!(llms.contains("- [Contributing](CONTRIBUTING.md)"), "{llms}");
        assert!(llms.contains("- [License](LICENSE.md): MIT"), "{llms}");
        assert!(llms.contains("- [Architecture decisions](doc/adr/): "), "{llms}");
    }
}
