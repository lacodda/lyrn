use std::error::Error;
use std::io::IsTerminal;
use std::path::{Path, PathBuf};
use std::process::Command as Process;

use crate::cli::{IdentityArgs, NewArgs, ProjectArgs};
use crate::commands::assets;
use crate::fail::Recipe;
use crate::generate::{self, GenerateError, Plan};
use crate::host;
use crate::model::{Context, Form, Hook, Placement};
use crate::naming::{self, PLACEHOLDER_ACCENT};
use crate::template::cargo_generate::{Answers, Facts};
use crate::template::{self, Kind, Native, Origin, Template};
use crate::templates;
use crate::templates::dowel;

/// Everything a generation is asked for, whichever command asked.
pub struct Wanted<'a> {
    pub name: &'a str,
    pub form: Form,
    pub host: Option<&'a str>,
    pub with: &'a [String],
    pub identity: &'a IdentityArgs,
}

/// Build the context a generation runs with.
///
/// Everything can be given on the command line; the wizard only fills what is
/// still missing, and only when there is a terminal to ask into.
pub fn build_context(wanted: &Wanted, native: &Native, origin: &Origin, interactive: bool) -> Result<Context, Box<dyn Error>> {
    let args = wanted;
    let identity = wanted.identity;
    naming::validate_name(args.name)?;

    // An add-on this template does not have would otherwise be accepted and
    // write nothing: the command succeeds, and the thing that was asked for
    // is simply absent.
    for addon in args.with {
        if !native.addons.iter().any(|a| a.name == *addon) {
            let known = native.addons.iter().map(|a| a.name.as_str()).collect::<Vec<_>>();
            let offer = if known.is_empty() {
                "it has none".to_string()
            } else {
                format!("it has: {}", known.join(", "))
            };
            let whose = match origin {
                Origin::BuiltIn => format!("the `{}` form", args.form),
                _ => "the template".to_string(),
            };
            return Err(format!("{whose} has no `{addon}` add-on - {offer}").into());
        }
    }

    // `--host` given to a form that has no host would be accepted and ignored:
    // the generated project would be right about everything except the one
    // thing the flag was for.
    let host = match (args.host, args.form.takes_a_host()) {
        (Some(name), true) => Some(host::find(name)?),
        (Some(name), false) => {
            return Err(Recipe::boxed(
                format!("the `{}` form is not generated against a host, so `--host {name}` means nothing", args.form),
                "leave `--host` out",
            ));
        }
        (None, true) => {
            return Err(Recipe::boxed(
                "`--form plugin` needs the application the plugin extends",
                format!("pass `--host {}` (see `lyrn forms`)", host::ALL.first().map(|h| h.name).unwrap_or("HOST")),
            ));
        }
        (None, false) => None,
    };
    // The plugin form offers every add-on some host's protocol has; which of
    // them this host asks for is the host's to say. Generating `source` for a
    // host that never sends a request would write code nothing ever calls.
    if let Some(host) = host {
        for addon in args.with.iter().filter(|a| Form::Plugin.addons().iter().any(|o| o.as_str() == a.as_str())) {
            host.takes(addon)?;
        }
    }

    let asked = match &identity.accent {
        Some(value) => Some(value.clone()),
        None if interactive => Some(prompt_accent()?),
        None => None,
    };
    let accent = match &asked {
        Some(value) => naming::resolve_accent(value)?,
        None => PLACEHOLDER_ACCENT.to_string(),
    };

    // Whether this project still wears the line's placeholder rather than a
    // mark of its own. Written into `lyrn.toml` as a fact rather than left for
    // `lyrn doctor` to infer: the alternative is the doctor comparing icon
    // bytes against a copy of the placeholder it carries, which goes stale the
    // first time the placeholder is redrawn and then reports every project as
    // branded. The generator knows the answer, since it is what lays the
    // masters: a product of the line brings its mark, and a colour alone leaves
    // the umbrella mark on.
    let mark_chosen = asked.as_deref().is_some_and(|value| dowel::product_mark(value).is_some());

    // A documentation site describes a product that already exists, so its
    // default says that rather than calling the site "a docs".
    let default_description = match args.form {
        Form::Docs => format!("The documentation of {}.", naming::title_from_name(args.name)),
        form => format!("A {form} on the lacodda line's stack."),
    };
    let description = match &identity.description {
        Some(value) => value.clone(),
        None if interactive => prompt_line("What is it, in one line?", &default_description)?,
        None => default_description,
    };
    let description = naming::one_line(&description);

    let author = match &identity.author {
        Some(value) => value.clone(),
        None => git_identity("user.name").unwrap_or_else(|| "The author".to_string()),
    };
    let mailmap_owner = mailmap_owner(identity.author.clone().or_else(|| git_identity("user.name")), git_identity("user.email"));

    // Resolved once: the lookup can spawn `gh`, and it is asked for twice.
    let repo = repo(args.name, identity.repo.as_deref());
    let owner = repo.split('/').next().unwrap_or("OWNER").to_string();
    // A github.io project site is served under the repository's name, which
    // need not be the project's.
    let repo_name = repo.split('/').nth(1).unwrap_or(args.name).to_string();
    let title = naming::title_from_name(args.name);

    let mut context = Context::new();
    context
        .set("name", args.name)
        .set("title_json", naming::json_string(&title))
        .set("title", title)
        // The description is the one free text a template pastes in, and each
        // place it lands has its own quoting: JSON (which TOML and YAML also
        // read), a Rust literal, HTML and JSX text, a block comment. The bare
        // value is for prose - Markdown, a `///` line.
        .set("description_json", naming::json_string(&description))
        .set("description_rust", naming::rust_string(&description))
        .set("description_html", naming::html_text(&description))
        .set("description_comment", naming::comment_text(&description))
        // The workspace's library crate describes itself by the project's.
        .set(
            "core_description_json",
            naming::json_string(&format!("Core library for {}: {description}", args.name)),
        )
        .set("description", description)
        .set("repo_name", repo_name)
        .set("accent", accent)
        .set("mark", if mark_chosen { "chosen" } else { "placeholder" })
        .set("author", author)
        .set("mailmap_owner", mailmap_owner)
        .set("form", args.form.as_str())
        .set("year", current_year())
        .set("date", current_date())
        .set("registry", "https://lacodda.github.io/dowel/r")
        .set("lyrn_version", env!("CARGO_PKG_VERSION"))
        .set("standard", native.manifest.standard.clone())
        // Where the files came from and at which revision: `lyrn.toml` keeps
        // both, so the template a project was made from can be named again -
        // and `lyrn upgrade` can tell what changed since.
        .set("template_source", origin.source())
        .set("template_revision", origin.revision())
        // And with which add-ons: the files of the standard carry sections
        // of them, and `lyrn upgrade` renders the standard the same way.
        .set("with_list", args.with.iter().map(|a| format!("\"{a}\"")).collect::<Vec<_>>().join(", "))
        // The repository the generated project will live in. Guessed from the
        // git identity so the installers and the update check point somewhere
        // real; `--repo` overrides it.
        .set("repo", &repo)
        // The owner alone, for a bundle identifier like `com.owner.my_app`.
        .set("owner", owner)
        // A Rust crate name cannot contain a hyphen where it is used as an
        // identifier, which the Tauri shell does: `my_app::run()`.
        .set("lib_name", args.name.replace('-', "_"))
        // What the build leaves is called: the project's name, unless its form
        // says otherwise below.
        .set("bin_name", args.name)
        // Environment variables are shouted and hyphen-free: `MY_TOOL_VERSION`.
        .set("env_prefix", args.name.to_uppercase().replace('-', "_"))
        // Measured, not assumed: a number that is wrong is worse than absent,
        // because `cargo install` believes it.
        .set("msrv", msrv());

    // The port the service's stand answers on, written into turnout.json:
    // the first of the stands' range no stand this machine knows holds, so
    // two services on one server are never handed the same one.
    if args.form == Form::Service {
        context.set("stand_port", crate::turnout::free_stand_port(&crate::turnout::taken_stand_ports()).to_string());
    }

    // The Tauri plugin's Rust type, e.g. `WordCount`, and the single command
    // both halves agree on. Derived from the name rather than asked for: a
    // scaffold has exactly one command, and naming it separately would be a
    // second thing to keep in step with nothing gained.
    if args.form == Form::TauriPlugin {
        // `version` rather than `describe`: the command's name is imported
        // into the webview test beside vitest's own globals, and `describe` is
        // one of them - the generated test failed to parse at all. A scaffold
        // that does not build is worse than one that is dull.
        const COMMAND: &str = "version";

        context
            .set("type_name", naming::type_from_name(args.name))
            .set("command_key", COMMAND)
            .set("command_fn", COMMAND)
            .set("command_camel", naming::camel_from_key(COMMAND))
            .set("bin_name", format!("tauri-plugin-{}", args.name));
    }

    if let Some(host) = host {
        context
            .set("host", host.name)
            .set("prefix", host.prefix())
            .set("host_about", host.about)
            .set("host_lookup", host.lookup)
            .set("protocol_version", host.protocol_version.to_string())
            // The slug as it is: a product's casing - GitLab - cannot be read
            // from `gitlab`, and a plugin is known by its executable's name.
            .set("title", format!("{}{}", host.prefix(), args.name))
            .set("title_json", naming::json_string(&format!("{}{}", host.prefix(), args.name)))
            .set("bin_name", format!("{}{}", host.prefix(), args.name));
        match &host.shape {
            host::Shape::Command(commands) => {
                let target = commands.primary_target();
                context
                    .set("subject_about", commands.subject)
                    .set("meta_about", commands.meta)
                    .set("target", target.key)
                    .set("target_about", target.about)
                    // Every point the host offers, for the generated protocol
                    // test to hold a command against. Written out as the Rust
                    // literal the test reads, so the test needs no parsing.
                    .set("target_list", quoted(commands.targets))
                    .set("command_key", "run")
                    .set("command_label", format!("Run {}", args.name));
            }
            host::Shape::Transport(transport) => {
                context
                    .set("operation_list", quoted(transport.operations))
                    .set("request_about", transport.request)
                    // Where the generated transport keeps a copy, the way
                    // sefy's own sftp transport is told: an environment
                    // variable named after the host and the plugin.
                    .set(
                        "destination_env",
                        format!("{}_{}_DESTINATION", host.name.to_uppercase(), args.name.to_uppercase().replace('-', "_")),
                    );
            }
        }
    }

    Ok(context)
}

/// `--with block:<x>`: one of dowel's screens, written with the primitives it
/// is made of.
///
/// Not an add-on of the form, though it is asked for beside them. An add-on
/// is the form's - its files, its sections in shared files - while a block is
/// dowel's, the same for every form that draws with dowel, and the product's
/// own the moment it lands: nothing in the form changes with it, so it is not
/// in `lyrn.toml`'s `with` either, which `lyrn upgrade` renders the standard
/// by. It is `lyrn add <x>-screen` at the moment the project is made, from the
/// copies the binary carries, so it needs no network and no install.
pub mod blocks {
    use std::error::Error;
    use std::path::Path;

    use crate::generate::{Plan, PlannedFile};
    use crate::model::Form;
    use crate::templates::dowel::{Catalogue, Kind, Places};

    /// How `--with` spells a block.
    pub const PREFIX: &str = "block:";

    /// The add-ons in `with`, and the blocks by their names in the registry -
    /// `block:login` is `login-screen`. A block the binary does not carry is
    /// refused here, with the ones it does.
    pub fn split(with: &[String]) -> Result<(Vec<String>, Vec<String>), Box<dyn Error>> {
        let catalogue = Catalogue::builtin();
        let mut addons = Vec::new();
        let mut blocks = Vec::new();
        for entry in with {
            let Some(short) = entry.strip_prefix(PREFIX) else {
                addons.push(entry.clone());
                continue;
            };
            let name = format!("{short}-screen");
            if catalogue.get(&name).is_none_or(|item| item.kind != Kind::Block) {
                let known: Vec<String> = catalogue.blocks().map(|b| format!("{PREFIX}{}", b.name.trim_end_matches("-screen"))).collect();
                return Err(format!("dowel-ui {} has no `{short}` block - it has: {}", catalogue.version, known.join(", ")).into());
            }
            if !blocks.contains(&name) {
                blocks.push(name);
            }
        }
        Ok((addons, blocks))
    }

    /// Puts the blocks into the plan, under the frontend whose
    /// `components.json` the plan writes, with every part they are made of
    /// that the plan does not already hold.
    pub fn add(plan: &mut Plan, blocks: &[String], form: Form) -> Result<(), Box<dyn Error>> {
        if blocks.is_empty() {
            return Ok(());
        }
        let config = plan
            .files
            .iter()
            .filter(|f| f.path.file_name().is_some_and(|n| n == "components.json"))
            .min_by_key(|f| f.path.components().count())
            .ok_or_else(|| match form {
                Form::Service => crate::fail::Recipe::boxed("the `service` form draws with dowel only with its `spa` add-on", "add `--with spa`"),
                form => format!("the `{form}` form draws nothing of dowel's, so a block has nowhere to go").into(),
            })?;
        let frontend = config.path.parent().unwrap_or(Path::new("")).to_path_buf();
        let places = Places::read(&String::from_utf8_lossy(&config.contents))?;
        let catalogue = Catalogue::builtin();
        for item in catalogue.closure(blocks)? {
            let (Some(place), Some((_, text))) = (places.of(item)?, &item.file) else {
                continue;
            };
            let path = frontend.join(place);
            match plan.files.iter().find(|f| f.path == path) {
                Some(planned) if planned.contents == text.as_bytes() => continue,
                Some(_) => {
                    return Err(format!(
                        "the `{form}` form writes a file of its own at {}, where dowel's `{}` goes",
                        path.display(),
                        item.name
                    )
                    .into());
                }
                None => plan.files.push(PlannedFile {
                    path,
                    contents: text.as_bytes().to_vec(),
                    executable: false,
                }),
            }
        }
        plan.files.sort_by(|a, b| a.path.cmp(&b.path));
        Ok(())
    }
}

/// The keys of a host's targets or operations as the items of a Rust array.
fn quoted(targets: &[host::Target]) -> String {
    targets.iter().map(|t| format!("\"{}\"", t.key)).collect::<Vec<_>>().join(", ")
}

/// The template a project is generated from: the one `--template` names, or
/// the form's - yours under ~/.lyrn/templates if you have one.
pub fn template_for(project: &ProjectArgs) -> Result<Template, Box<dyn Error>> {
    match &project.template {
        Some(spec) => template::resolve(spec),
        // A host this lyrn does not know is refused with its reason when the
        // context is built; the template is the form's own until then.
        None => template::for_host(
            project.form.unwrap_or(Form::Spa),
            project.host.as_deref().and_then(|name| host::find(name).ok()),
        ),
    }
}

/// Where a template's files go when nothing says otherwise.
pub fn placement_of(template: &Template) -> Placement {
    match &template.kind {
        Kind::Lyrn(native) => native.form.placement(),
        Kind::CargoGenerate(_) => Placement::NewDirectory,
    }
}

pub fn run(args: NewArgs) -> Result<(), Box<dyn Error>> {
    let template = template_for(&args.project)?;
    // A new project gets a directory named after it; a form that adds to a
    // repository adds to the one it is run in.
    let placement = placement_of(&template);
    let root = args.path.clone().unwrap_or_else(|| match placement {
        Placement::NewDirectory => PathBuf::from(&args.name),
        Placement::IntoExisting => PathBuf::from("."),
    });
    generate_project(&args.name, &template, &args.project, &root, placement)
}

/// What a generation is about to do, whichever kind of template planned it.
struct Planned {
    plan: Plan,
    hooks: Vec<Hook>,
    /// The form, for a lyrn template; a cargo-generate one has none.
    form: Option<Form>,
}

/// Plan a project, check the destination, show or write it, and run its
/// hooks. `placement` is where the files go this time: `init` puts any form
/// into a directory that already exists.
pub fn generate_project(name: &str, template: &Template, project: &ProjectArgs, root: &Path, placement: Placement) -> Result<(), Box<dyn Error>> {
    let interactive = !project.assume_yes && std::io::stdin().is_terminal();
    let form = match &template.kind {
        Kind::Lyrn(native) => Some(native.form),
        Kind::CargoGenerate(_) => None,
    };
    if let Some(notice) = template.origin.notice(form) {
        step!("{notice}");
    }

    let planned = match &template.kind {
        Kind::Lyrn(native) => {
            if !project.define.is_empty() {
                return Err(Recipe::boxed(
                    "`--define` answers a cargo-generate template's placeholders; this is a lyrn template",
                    "drop `--define`: a lyrn template asks with its own flags, listed by `lyrn new --help`",
                ));
            }
            let (addons, blocks) = blocks::split(&project.with)?;
            // A site added to a repository describes the product already
            // there, in the words its manifest uses: the shopfronts say one
            // thing, and `lyrn check` holds them to it.
            let mut identity = project.identity.clone();
            if native.form == Form::Docs && identity.description.is_none() {
                identity.description = crate::repo::Facts::read(root).ok().and_then(|facts| facts.description);
            }
            let wanted = Wanted {
                name,
                form: native.form,
                host: project.host.as_deref(),
                with: &addons,
                identity: &identity,
            };
            let context = build_context(&wanted, native, &template.origin, interactive)?;
            let mut plan = generate::plan_with(&native.files, &native.manifest, &context, &addons)?;
            blocks::add(&mut plan, &blocks, native.form)?;
            Planned {
                plan,
                // A hook of an add-on installs what only the add-on brings.
                hooks: native
                    .manifest
                    .hooks
                    .iter()
                    .filter(|h| h.addon.as_ref().is_none_or(|a| addons.contains(a)))
                    .cloned()
                    .collect(),
                form: Some(native.form),
            }
        }
        Kind::CargoGenerate(cargo) => {
            refuse_what_cargo_generate_ignores(project)?;
            naming::validate_name(name)?;
            let username = project.identity.author.clone().or_else(|| git_identity("user.name")).unwrap_or_default();
            let authors = match (project.identity.author.is_some(), git_identity("user.email")) {
                (false, Some(email)) if !username.is_empty() => format!("{username} <{email}>"),
                _ => username.clone(),
            };
            let facts = Facts {
                authors,
                username,
                is_init: placement == Placement::IntoExisting,
                within_cargo_project: root.ancestors().skip(1).any(|a| a.join("Cargo.toml").is_file()),
            };
            let defines = parse_defines(&project.define)?;
            Planned {
                plan: cargo.plan(
                    name,
                    &facts,
                    &Answers {
                        defines: &defines,
                        interactive,
                    },
                )?,
                hooks: cargo.hooks(),
                form: None,
            }
        }
    };
    let plan = &planned.plan;

    // Checked before a dry run too: a dry run that promises files the real
    // run would refuse to write is a promise the tool then breaks.
    match placement {
        Placement::NewDirectory => generate::check_destination(root)?,
        Placement::IntoExisting => {
            let foreign = planned.form.map(templates::foreign_sites_for).unwrap_or(&[]);
            generate::check_additions(plan, root, foreign).map_err(|e| with_the_other_way(e, planned.form))?
        }
    }

    // The words follow what the form is, not where it goes: a project started
    // in place is still created, and a documentation site is still added.
    let adds = planned.form.is_some_and(|f| f.placement() == Placement::IntoExisting);
    let verb = if adds { "add" } else { "create" };
    if project.dry_run {
        say!("Would {verb} {} in `{}`:\n", plural(plan.files.len()), root.display());
        say!("{}", indent(&plan.tree()));
        if !adds && let Some(product) = project.identity.accent.as_deref().filter(|a| dowel::product_mark(a).is_some()) {
            say!("\nWearing the mark of {product}: `lyrn assets` draws its rasters beside these.");
        }
        return Ok(());
    }

    // With someone at the terminal, the tree is shown before anything is
    // written, and nothing is written until they say so: a form or an add-on
    // that brings more (or less) than was expected is cheapest to notice
    // here, before it is files on disk and a first commit.
    if interactive {
        say!("\nWill {verb} {} in `{}`:\n", plural(plan.files.len()), root.display());
        say!("{}\n", indent(&plan.tree()));
        // A template from outside says what it will run as well as what it
        // will write: its commands are the part a tree does not show.
        if template.origin != Origin::BuiltIn && !project.no_hooks && !planned.hooks.is_empty() {
            let commands: Vec<String> = planned.hooks.iter().map(|h| h.run.join(" ")).collect();
            say!("Then it runs: {}\n", commands.join(" · "));
        }
        if !confirm(&format!("{} them?", capitalise(verb)))? {
            step!("Nothing was written.");
            return Ok(());
        }
    }

    // Asked before the files land: `git init` is one of the hooks, and after
    // it every destination would look like a repository.
    let in_a_repository = inside_a_repository(root);

    generate::write(plan, root)?;
    let done = if adds { "Added" } else { "Created" };
    step!("{done} {} in `{}`.", plural(plan.files.len()), root.display());

    // A product of the line brings its mark: the masters and what is drawn from
    // them replace the umbrella mark, before the first commit. A documentation
    // site added to a repository draws from that repository's masters instead.
    if adds {
        assets::draw_the_site_s_copies(root, "docs")?;
    } else if let Some(product) = project.identity.accent.as_deref().filter(|a| dowel::product_mark(a).is_some()) {
        assets::wear_product_mark(root, product)?;
        step!("Wearing the mark of {product}, every raster drawn from it.");
    }

    if !project.no_hooks {
        run_hooks(&planned.hooks, root, in_a_repository)?;
        if adds {
            write_command_pages(root);
        }
        register_with_turnout(plan, root);
        if let Some(form) = planned.form.filter(|f| f.placement() == Placement::NewDirectory) {
            record_in_rigger(name, form.shape(&project.with), root);
        }
    }

    let uncommitted = in_a_repository && planned.hooks.iter().any(|h| h.starts_repository);
    match planned.form {
        Some(form) => print_next_steps(name, form, project, root, uncommitted),
        None => print_cargo_next_steps(plan, root, uncommitted),
    }
    Ok(())
}

/// A site added to a repository that builds a command-line program has a page
/// for every command from the start, written from the program's own `--help`
/// as `lyrn docs ref` writes it, so the site passes `lyrn check` and `lyrn
/// docs check` as it lands, rather than failing both until someone writes
/// the reference by hand. Not a step the generation stands or falls by: a
/// program that does not build yet gets its pages from `lyrn docs ref` once
/// it does.
fn write_command_pages(root: &Path) {
    if !builds_a_program(root) {
        return;
    }
    step!("Writing a page for every command, from the program's own --help:");
    if let Err(reason) = crate::commands::docs::reference(None, Some(root.to_path_buf())) {
        step!("Not written: {reason}. `lyrn docs ref` writes them once the program builds.");
    }
}

/// Whether the repository builds a command-line program whose `--help` the
/// reference can be written from.
fn builds_a_program(root: &Path) -> bool {
    let repo = crate::commands::doctor::Repo::on_disk(root);
    !crate::commands::check::product::Product::read(&repo).programs().is_empty()
}

/// A project that describes itself to turnout is put into its catalog: the
/// stand it describes is one `lyrn stand up` away. Not a step the generation
/// stands or falls by - the files are written either way, and `stand up`
/// registers what is not registered yet.
fn register_with_turnout(plan: &Plan, root: &Path) {
    if !plan.files.iter().any(|f| f.path == Path::new(crate::turnout::FILE)) {
        return;
    }
    let described = match crate::turnout::Described::read(root) {
        Ok(Some(described)) => described,
        Ok(None) => return,
        Err(reason) => {
            step!("Not registered with turnout: {reason}");
            return;
        }
    };
    let port = described.stand.as_ref().map(|s| format!(", its stand on port {}", s.port)).unwrap_or_default();
    match crate::turnout::register(root, &described) {
        Ok(crate::turnout::Registered::Added) => step!("Registered with turnout as {}{port}.", described.name),
        Ok(crate::turnout::Registered::Adopted | crate::turnout::Registered::Kept) => {
            step!("turnout knows {} here already{port}.", described.name)
        }
        Err(crate::turnout::Trouble::Missing) => {
            step!("turnout is not installed here: `lyrn stand up` registers {} once it is.", described.name)
        }
        Err(old @ crate::turnout::Trouble::Old(_)) => {
            step!("Not registered with turnout: {old}. `turnout self-update`, then `lyrn stand up` registers it.")
        }
        Err(crate::turnout::Trouble::Refused(said)) => step!("Not registered with turnout: {said}"),
    }
}

/// A repository made where the line keeps its repositories joins the
/// record with its hub and a row in the skill, so the project is one the next sitting
/// can be started on - rather than a directory someone has to remember to
/// `rigger project add`. Where it is made decides, not a flag: rigger's
/// profile names the directories the line's repositories sit in, and a
/// project made in a scratch directory to try something is not the line's.
/// Like turnout, not a step the generation stands or falls by.
fn record_in_rigger(name: &str, shape: Option<&str>, root: &Path) {
    let profile = match crate::rigger::profile() {
        Ok(profile) => profile,
        Err(reason) if reason.contains("not installed") => return,
        Err(reason) => return step!("Not recorded in rigger: {reason}"),
    };
    if !root.join(".git").exists() {
        // Inside somebody's checkout: a directory of their repository, not
        // a repository of its own.
        return;
    }
    if !profile.holds(root) {
        let roots: Vec<String> = profile.roots.iter().map(|r| r.display().to_string()).collect();
        let at = if roots.is_empty() { "no directory".to_string() } else { roots.join(", ") };
        return step!(
            "Not recorded in rigger: the line's repositories are in {at}, and this one is not - `rigger project add {}` records it.",
            root.display()
        );
    }
    if let Ok(Some(known)) = crate::rigger::project_for(root) {
        return step!("rigger knows it as {known} already.");
    }
    match crate::rigger::record(root, name, shape, &profile) {
        Ok(recorded) => {
            let hub = recorded.hub.map(|h| format!(", its hub at {}", h.display())).unwrap_or_default();
            step!("Recorded in rigger as {name}{hub}.");
            for missed in recorded.missed {
                step!("  Not written - {missed}");
            }
        }
        Err(reason) => step!("Not recorded in rigger: {reason}"),
    }
}

/// The flags that describe a project of the line mean nothing to a
/// cargo-generate template, and would be accepted and ignored.
fn refuse_what_cargo_generate_ignores(project: &ProjectArgs) -> Result<(), Box<dyn Error>> {
    let identity = &project.identity;
    let given = [
        ("--accent", identity.accent.is_some()),
        ("--description", identity.description.is_some()),
        ("--repo", identity.repo.is_some()),
        ("--host", project.host.is_some()),
        ("--with", !project.with.is_empty()),
    ];
    let named: Vec<&str> = given.iter().filter(|(_, is)| *is).map(|(flag, _)| *flag).collect();
    if named.is_empty() {
        return Ok(());
    }
    Err(Recipe::boxed(
        format!(
            "{} {} nothing to a cargo-generate template, which asks with its own placeholders",
            named.join(", "),
            if named.len() == 1 { "means" } else { "mean" }
        ),
        "answer them with `--define key=value`",
    ))
}

/// `--define key=value`, each split once at the first `=`.
fn parse_defines(defines: &[String]) -> Result<Vec<(String, String)>, Box<dyn Error>> {
    defines
        .iter()
        .map(|d| match d.split_once('=') {
            Some((key, value)) if !key.trim().is_empty() => Ok((key.trim().to_string(), value.to_string())),
            _ => Err(Recipe::boxed(format!("`--define {d}` is not `key=value`"), "write it as `--define key=value`")),
        })
        .collect()
}

/// A refusal to overwrite, with the way round it for a project being started
/// in place: most often the files in the way are the README, LICENSE and
/// .gitignore a hosting service puts in a new repository.
fn with_the_other_way(error: GenerateError, form: Option<Form>) -> GenerateError {
    match error {
        GenerateError::WouldOverwrite { root, paths, .. } if form != Some(Form::Docs) => {
            let one = paths.len() == 1;
            let hint = match (form.is_some(), one) {
                (true, true) => "move it aside and run again, or `lyrn adopt` to add only the standard files that are missing",
                (true, false) => "move them aside and run again, or `lyrn adopt` to add only the standard files that are missing",
                (false, true) => "move it aside and run again",
                (false, false) => "move them aside and run again",
            };
            GenerateError::WouldOverwrite { root, paths, hint: Some(hint) }
        }
        other => other,
    }
}

/// Whether `dir` is inside a git work tree already - its own repository, or
/// one it is a directory of.
pub fn inside_a_repository(dir: &Path) -> bool {
    // A directory that does not exist yet is in whatever its nearest existing
    // parent is in: `lyrn new` inside a checkout creates a directory of it.
    let existing = dir.ancestors().find(|a| a.as_os_str().is_empty() || a.is_dir());
    let at = match existing {
        Some(a) if !a.as_os_str().is_empty() => a,
        _ => Path::new("."),
    };
    Process::new("git")
        .args(["rev-parse", "--is-inside-work-tree"])
        .current_dir(at)
        .output()
        .is_ok_and(|out| out.status.success() && String::from_utf8_lossy(&out.stdout).trim() == "true")
}

fn run_hooks(hooks: &[Hook], root: &Path, in_a_repository: bool) -> Result<(), Box<dyn Error>> {
    for hook in hooks {
        // A repository that already exists belongs to someone: its history,
        // its staging area and the moment of its next commit are theirs, and
        // a nested `git init` inside it would split it in two.
        if hook.starts_repository && in_a_repository {
            continue;
        }
        let Some((program, rest)) = hook.run.split_first() else { continue };
        step_part!("{}... ", hook.name);

        // A hook's own chatter would land in the middle of the line this
        // function is writing; what matters here is whether it worked.
        let dir = hook.dir.as_deref().map_or_else(|| root.to_path_buf(), |d| root.join(d));
        let outcome = Process::new(program).args(rest).current_dir(dir).output();
        match outcome {
            Ok(out) if out.status.success() => step!("done"),
            Ok(out) => {
                step!("failed");
                if !hook.optional {
                    let stderr = String::from_utf8_lossy(&out.stderr);
                    return Err(format!("`{}` failed: {}", hook.run.join(" "), stderr.trim()).into());
                }
            }
            Err(e) if hook.optional => {
                // A missing tool is not a failed generation: the files are
                // already on disk and the step is one command away.
                step!("skipped ({e})");
            }
            Err(e) => return Err(crate::fail::could_not_start(program, e)),
        }
    }
    Ok(())
}

fn print_next_steps(name: &str, form: Form, project: &ProjectArgs, root: &Path, uncommitted: bool) {
    step!("\nNext:");
    // The site is a project inside the repository; its commands run there.
    let workdir = if form == Form::Docs { root.join("docs") } else { root.to_path_buf() };
    // `Path::join` keeps a leading `./`, which reads as noise here.
    let workdir = workdir.strip_prefix(".").map(Path::to_path_buf).unwrap_or(workdir);
    if !workdir.as_os_str().is_empty() {
        step!("  cd {}", workdir.display().to_string().replace('\\', "/"));
    }
    if uncommitted {
        // Started inside a repository lyrn did not start, so nothing was
        // staged or committed - the first commit is the owner's to make.
        step!("  git add . && git commit -m \"feat: scaffold the project with lyrn\"");
    }
    let args = project;
    match form {
        Form::Docs => {
            if args.no_hooks {
                step!("  pnpm install");
                // Written as a step of the generation, which --no-hooks left
                // out with the install: the program has to be built first.
                if builds_a_program(root) {
                    step!("  lyrn docs ref    # a page for every command, from its --help");
                }
            }
            step!("  pnpm dev");
            // Pages is off in a new repository, and the workflow's deploy job
            // fails until it is on; saying so here saves the first red run.
            step!("\nTo publish: `lyrn repo` has GitHub build Pages from the site's workflow, then push to main.");
        }
        Form::Spa => {
            if args.no_hooks {
                step!("  pnpm install");
            }
            step!("  pnpm dev");
        }
        Form::Cli => {
            step!("  cargo run -- hello");
        }
        Form::Mono => {
            if args.no_hooks {
                step!("  pnpm install");
            }
            // The package is what ships, so building it is the first thing
            // worth seeing; the stand has nothing to render until it exists.
            step!("  pnpm build");
            if args.with.iter().any(|a| a == "stand") {
                step!("  pnpm stand");
            }
        }
        Form::Workspace => {
            // Named, because a workspace has more than one binary target the
            // moment anyone adds a second crate, and `cargo run` then refuses.
            step!("  cargo run --package {name} -- hello");
        }
        Form::Desktop => {
            if args.no_hooks {
                step!("  pnpm install");
            }
            step!("  pnpm tauri dev");
        }
        Form::Service => {
            step!("  docker compose -f deploy/compose.yml up -d db");
            step!("  cargo run");
        }
        Form::Plugin => {
            // The protocol test is what says the plugin is one, so it is the
            // first thing worth running - before the binary is put anywhere.
            step!("  cargo test");
            if let Some(host) = &args.host {
                step!("  cargo run -- --manifest    # what {host} will read");
            }
        }
        Form::TauriPlugin => {
            if args.no_hooks {
                step!("  pnpm install");
            }
            // Both halves, because a plugin whose halves disagree passes
            // either gate alone.
            step!("  cargo test");
            step!("  pnpm test");
        }
    }
    // A block is the product's from the moment it lands, and nothing renders
    // it yet: saying where it is beats leaving it to be found.
    if args.with.iter().any(|w| w.starts_with(blocks::PREFIX)) {
        step!("\nThe blocks are in components/blocks, the product's own from here: render them where they belong. `lyrn add` takes more of dowel's registry.");
    }
    // A documentation site is added to a repository that is already there;
    // anything else is new, and GitHub has not heard of it.
    if form != Form::Docs {
        step!("\nThen `lyrn repo` puts it on GitHub, kept the way the project says.");
    }
    // The stand is described already; which server it goes on is the
    // machine's to say, once.
    if form == Form::Service {
        step!("Its stand goes up through turnout with `lyrn stand up --server NAME`.");
    }
    // A program goes out through the owner's tap and bucket as well, and
    // they list it only when told to: the README's `brew install` finds
    // nothing until then.
    if matches!(form, Form::Cli | Form::Workspace) {
        let github = crate::commands::check::product::Product::read(&crate::commands::doctor::Repo::on_disk(root)).github;
        let owner = github.as_deref().and_then(|g| g.split('/').next()).unwrap_or("OWNER");
        step!("Homebrew and Scoop install it once {owner}/homebrew-tap and {owner}/scoop-bucket list it in packages.json.");
    }
}

/// What to do next with a project from a cargo-generate template: go there,
/// and build it if it is a Cargo project - which is all lyrn knows about it.
fn print_cargo_next_steps(plan: &Plan, root: &Path, uncommitted: bool) {
    step!("\nNext:");
    let workdir = root.strip_prefix(".").map(Path::to_path_buf).unwrap_or_else(|_| root.to_path_buf());
    if !workdir.as_os_str().is_empty() {
        step!("  cd {}", workdir.display().to_string().replace('\\', "/"));
    }
    if uncommitted {
        step!("  git add . && git commit -m \"feat: scaffold the project with lyrn\"");
    }
    if plan.files.iter().any(|f| f.path == Path::new("Cargo.toml")) {
        step!("  cargo build");
    }
}

fn plural(count: usize) -> String {
    if count == 1 { "1 file".to_string() } else { format!("{count} files") }
}

fn indent(text: &str) -> String {
    text.lines().map(|line| format!("  {line}")).collect::<Vec<_>>().join("\n")
}

/// Where the generated project will live: `owner/name`.
///
/// The owner is looked up rather than derived: a GitHub account name is not a
/// person's name, and turning "Jane Smith" into `jane-smith` produces a URL
/// that looks right and resolves to nobody. `git config github.user` first,
/// then the authenticated `gh` account, and failing both an obvious
/// placeholder - a name that is visibly a blank is safer than a plausible one.
pub fn repo(name: &str, explicit: Option<&str>) -> String {
    if let Some(explicit) = explicit {
        return explicit.to_string();
    }
    let owner = git_config("github.user").or_else(gh_login).unwrap_or_else(|| "OWNER".to_string());
    format!("{owner}/{name}")
}

/// The GitHub account `gh` is logged in as, if it is installed and logged in.
fn gh_login() -> Option<String> {
    let output = Process::new("gh").args(["api", "user", "--jq", ".login"]).output().ok()?;
    if !output.status.success() {
        return None;
    }
    let login = String::from_utf8(output.stdout).ok()?.trim().to_string();
    if login.is_empty() { None } else { Some(login) }
}

/// The Rust version the generated project declares as its minimum.
///
/// Read from the toolchain that is generating it: the edition the template
/// uses already sets a floor, and claiming a lower number than the compiler in
/// the room would be a promise nobody has tested. The CI job the template
/// ships reads this back out of the manifest and builds against it, so a wrong
/// number fails rather than rots.
fn msrv() -> String {
    // `rustc 1.98.0 (88d9e12ae 2026-08-18)` - the second word is the version.
    let output = Process::new("rustc").arg("--version").output().ok();
    let measured = output
        .filter(|o| o.status.success())
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .and_then(|line| line.split_whitespace().nth(1).map(str::to_string))
        .and_then(|v| {
            let mut parts = v.split('.');
            match (parts.next(), parts.next()) {
                (Some(major), Some(minor)) => Some(format!("{major}.{minor}")),
                _ => None,
            }
        });
    // Edition 2024 needs 1.85, and the cli form's test of a closed pipe needs
    // `std::io::pipe`, which came in 1.87; without a toolchain to ask, say
    // the floor rather than inventing a number.
    measured.unwrap_or_else(|| "1.87".to_string())
}

/// The line of `.mailmap` that names the person the repository starts with:
/// the history is held to it on CI, where a runner has no identity of its
/// own and `lyrn doctor` reads the file as the whole list. Without both a
/// name and an address there is nobody to name, and the line says so rather
/// than inventing an address.
fn mailmap_owner(name: Option<String>, email: Option<String>) -> String {
    match (name, email) {
        (Some(name), Some(email)) => format!("{name} <{email}>"),
        _ => "# Nobody yet: no git identity was set where lyrn wrote this file - put yours here.".to_string(),
    }
}

pub fn git_config(key: &str) -> Option<String> {
    read_git_config(&["config", "--get", key])
}

/// Who the author is: the global git identity, and nothing else.
///
/// Not `git config` where the command happens to run: inside a repository
/// with an identity of its own, that would stamp somebody else's name - or an
/// old alias - into the new project's LICENSE and manifests, which is exactly
/// what `lyrn doctor`'s identity rule warns about. `--includes` keeps the
/// files a global config pulls in, which is where many keep the identity.
pub fn git_identity(key: &str) -> Option<String> {
    read_git_config(&["config", "--global", "--includes", "--get", key])
}

fn read_git_config(args: &[&str]) -> Option<String> {
    let output = Process::new("git").args(args).output().ok()?;
    if !output.status.success() {
        return None;
    }
    let value = String::from_utf8(output.stdout).ok()?.trim().to_string();
    if value.is_empty() { None } else { Some(value) }
}

fn prompt_accent() -> Result<String, Box<dyn Error>> {
    use dialoguer::{Input, theme::ColorfulTheme};
    let raw: String = Input::with_theme(&ColorfulTheme::default())
        .with_prompt("Accent (a product of the line, or #rrggbb)")
        .default(PLACEHOLDER_ACCENT.to_string())
        .interact_text()?;
    Ok(raw)
}

fn confirm(prompt: &str) -> Result<bool, Box<dyn Error>> {
    use dialoguer::{Confirm, theme::ColorfulTheme};
    Ok(Confirm::with_theme(&ColorfulTheme::default()).with_prompt(prompt).default(true).interact()?)
}

fn capitalise(word: &str) -> String {
    let mut chars = word.chars();
    chars.next().map(|first| first.to_uppercase().chain(chars).collect()).unwrap_or_default()
}

fn prompt_line(prompt: &str, default: &str) -> Result<String, Box<dyn Error>> {
    use dialoguer::{Input, theme::ColorfulTheme};
    let value: String = Input::with_theme(&ColorfulTheme::default())
        .with_prompt(prompt)
        .default(default.to_string())
        .interact_text()?;
    Ok(value)
}

fn current_year() -> String {
    jiff::ZonedDateTime::now().strftime("%Y").to_string()
}

fn current_date() -> String {
    jiff::ZonedDateTime::now().strftime("%Y-%m-%d").to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::TemplateManifest;

    fn git(dir: &Path, args: &[&str]) {
        let status = Process::new("git").args(args).current_dir(dir).output().unwrap().status;
        assert!(status.success(), "git {args:?} failed in {}", dir.display());
    }

    fn git_init_hook() -> Vec<Hook> {
        vec![Hook {
            name: "Starting the repository".to_string(),
            run: vec!["git".to_string(), "init".to_string(), "--initial-branch=main".to_string()],
            optional: false,
            dir: None,
            starts_repository: true,
            addon: None,
        }]
    }

    #[test]
    fn a_directory_of_a_checkout_is_inside_a_repository() {
        let outer = tempfile::tempdir().unwrap();
        assert!(!inside_a_repository(outer.path()));
        git(outer.path(), &["init", "--quiet"]);
        std::fs::create_dir(outer.path().join("sub")).unwrap();
        assert!(inside_a_repository(&outer.path().join("sub")));
        // Not created yet: judged by the nearest directory that exists.
        assert!(inside_a_repository(&outer.path().join("sub").join("new-project")));
    }

    /// `lyrn new` or `init` inside somebody's checkout must not start a
    /// second repository inside the first.
    #[test]
    fn a_repository_that_exists_is_not_started_again() {
        let outer = tempfile::tempdir().unwrap();
        git(outer.path(), &["init", "--quiet"]);
        let project = outer.path().join("demo-app");
        std::fs::create_dir(&project).unwrap();

        run_hooks(&git_init_hook(), &project, true).unwrap();
        assert!(!project.join(".git").exists(), "a nested repository was started");

        run_hooks(&git_init_hook(), &project, false).unwrap();
        assert!(project.join(".git").exists(), "outside a repository the hook must run");
    }

    /// What a test asks for: a name and an identity, the rest fixed.
    struct Args {
        name: String,
        identity: IdentityArgs,
    }

    impl Args {
        fn wanted(&self) -> Wanted<'_> {
            Wanted {
                name: &self.name,
                form: Form::Spa,
                host: None,
                with: &[],
                identity: &self.identity,
            }
        }
    }

    /// The built-in spa form, with its manifest swapped for `manifest`.
    fn spa_with(manifest: TemplateManifest) -> Native {
        let Kind::Lyrn(mut native) = template::builtin(Form::Spa).kind else {
            unreachable!()
        };
        native.manifest = manifest;
        native
    }

    fn context(args: &Args, manifest: TemplateManifest) -> Result<Context, Box<dyn Error>> {
        build_context(&args.wanted(), &spa_with(manifest), &Origin::BuiltIn, false)
    }

    fn args(name: &str) -> Args {
        Args {
            name: name.to_string(),
            identity: IdentityArgs {
                author: Some("Tester".to_string()),
                repo: Some("tester/demo-app".to_string()),
                ..IdentityArgs::default()
            },
        }
    }

    #[test]
    fn a_non_interactive_run_needs_no_answers() {
        let manifest = TemplateManifest::default();
        let context = context(&args("demo-app"), manifest.clone()).unwrap();
        assert_eq!(context.get("name"), Some("demo-app"));
        assert_eq!(context.get("title"), Some("Demo App"));
        assert_eq!(context.get("accent"), Some(PLACEHOLDER_ACCENT));
    }

    #[test]
    fn a_bad_name_is_refused_before_anything_is_written() {
        let manifest = TemplateManifest::default();
        assert!(context(&args("Demo App"), manifest.clone()).is_err());
    }

    #[test]
    fn an_accent_names_a_product_of_the_line() {
        let manifest = TemplateManifest::default();
        let mut a = args("demo-app");
        a.identity.accent = Some("kilna".to_string());
        let context = context(&a, manifest.clone()).unwrap();
        assert_eq!(context.get("accent"), Some("#D9569E"));
    }

    /// A project generated without an accent still wears the umbrella mark,
    /// and `lyrn.toml` says so. The doctor reads this rather than comparing
    /// the icon against a copy of the placeholder it would have to carry.
    #[test]
    fn a_project_without_an_accent_is_recorded_as_unmarked() {
        let manifest = TemplateManifest::default();
        let context = context(&args("demo-app"), manifest.clone()).unwrap();
        assert_eq!(context.get("mark"), Some("placeholder"));
    }

    /// `mark` says what is in `assets/`: a product of the line brings its mark,
    /// and a colour alone leaves the umbrella mark on, whatever it colours.
    #[test]
    fn the_mark_is_what_the_project_wears() {
        let manifest = TemplateManifest::default();
        let mut a = args("demo-app");
        a.identity.accent = Some("kilna".to_string());
        assert_eq!(context(&a, manifest.clone()).unwrap().get("mark"), Some("chosen"));

        let mut b = args("demo-app");
        b.identity.accent = Some("#123456".to_string());
        assert_eq!(context(&b, manifest.clone()).unwrap().get("mark"), Some("placeholder"));
    }

    /// The placeholder's own hex, given explicitly, is still the placeholder.
    /// Otherwise `--accent '#6E7079'` would silently promote an unmarked
    /// project to a marked one, and the doctor would stop asking.
    #[test]
    fn spelling_out_the_placeholder_colour_is_not_choosing_a_mark() {
        let manifest = TemplateManifest::default();
        let mut a = args("demo-app");
        a.identity.accent = Some(PLACEHOLDER_ACCENT.to_string());
        assert_eq!(context(&a, manifest.clone()).unwrap().get("mark"), Some("placeholder"));
    }

    #[test]
    fn an_unknown_accent_is_refused() {
        let manifest = TemplateManifest::default();
        let mut a = args("demo-app");
        a.identity.accent = Some("chartreuse".to_string());
        assert!(context(&a, manifest.clone()).is_err());
    }

    #[test]
    fn the_standard_comes_from_the_manifest() {
        let manifest = TemplateManifest {
            standard: "2026.09".to_string(),
            ..Default::default()
        };
        let context = context(&args("demo-app"), manifest.clone()).unwrap();
        assert_eq!(context.get("standard"), Some("2026.09"));
    }
}
