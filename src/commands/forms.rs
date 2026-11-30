//! `lyrn forms`: the forms a project can take, their add-ons, dowel's blocks,
//! and your own templates - and with `--consumers`, which product of the line
//! each form made.
//!
//! A form no product is made from is a template nobody holds to a real
//! product: its CI builds a scaffold, and the first time anyone finds out
//! what the scaffold lacks is the day a product is started on it. The list
//! says which ones those are, from the record and from each repository's own
//! `lyrn.toml` - the form it was made or adopted as - rather than from a
//! guess at what its files look like.
//!
//! The listing and the report are built as data first: the text is made from
//! that data, and `--json` prints it, so the two list the same things.

use std::collections::BTreeMap;
use std::error::Error;
use std::path::Path;

use serde::Serialize;

use crate::cli::FormsArgs;
use crate::commands::new::blocks;
use crate::host;
use crate::model::Form;
use crate::repo::Facts;
use crate::template;
use crate::templates::dowel::Catalogue;

pub fn run(args: FormsArgs) -> Result<(), Box<dyn Error>> {
    if args.consumers {
        let (repositories, _) = crate::rigger::line().map_err(|e| {
            if e.to_string().contains("not installed") {
                crate::fail::Recipe::boxed(
                    "`--consumers` reads the line's repositories from rigger's record, and rigger is not installed here",
                    crate::fail::install("rigger"),
                )
            } else {
                e
            }
        })?;
        let report = consumers(&repositories);
        if args.format.json {
            return crate::out::json(&report);
        }
        say_part!("{}", report.text());
        return Ok(());
    }
    let listing = listing();
    if args.format.json {
        return crate::out::json(&listing);
    }
    listing.print();
    Ok(())
}

/// A name and what it is, in one line.
#[derive(Serialize)]
struct Entry {
    name: String,
    summary: String,
}

/// dowel's blocks, as one more thing `--with` takes.
#[derive(Serialize)]
struct Blocks {
    /// What a block's name starts with after `--with`.
    prefix: &'static str,
    names: Vec<String>,
    /// The add-on that brings dowel, when the form has it only with one.
    addon: Option<String>,
}

#[derive(Serialize)]
struct HostFacts {
    name: &'static str,
    about: &'static str,
}

#[derive(Serialize)]
struct FormFacts {
    name: &'static str,
    summary: &'static str,
    /// The add-ons `--with` takes for this form.
    addons: Vec<Entry>,
    /// Null when the form's files do not draw with dowel.
    blocks: Option<Blocks>,
    /// The hosts `--host` takes; empty for a form that takes none.
    hosts: Vec<HostFacts>,
}

/// One of your templates, read the way `lyrn new` would read it.
#[derive(Serialize)]
struct Template {
    name: String,
    /// `lyrn`, `cargo_generate`, or `unusable`.
    kind: &'static str,
    /// The form a lyrn template makes.
    form: Option<String>,
    /// Whether it stands in for the built-in template of its form.
    replaces_builtin: bool,
    description: Option<String>,
    /// Why an unusable template cannot be used.
    error: Option<String>,
}

#[derive(Serialize)]
struct Templates {
    dir: String,
    items: Vec<Template>,
}

#[derive(Serialize)]
struct Listing {
    forms: Vec<FormFacts>,
    /// Null when there is no folder of your own templates, or it is empty.
    templates: Option<Templates>,
}

fn listing() -> Listing {
    let forms = Form::ALL
        .iter()
        .map(|form| FormFacts {
            name: form.as_str(),
            summary: form.summary(),
            addons: form
                .addons()
                .iter()
                .map(|addon| Entry {
                    name: addon.as_str().to_string(),
                    summary: addon.summary().to_string(),
                })
                .collect(),
            // Blocks sit under the form that draws with dowel: the form whose
            // files hold a components.json, or the add-on that brings it.
            blocks: draws_with_dowel(*form).map(|by| Blocks {
                prefix: blocks::PREFIX,
                names: block_names(),
                addon: by.map(|addon| addon.to_string()),
            }),
            // A form generated against a host is useless without knowing which
            // hosts exist: `--host` has no default worth guessing, and the
            // answer changes as the line's applications grow plugin hosts.
            hosts: if form.takes_a_host() {
                host::ALL
                    .iter()
                    .map(|host| HostFacts {
                        name: host.name,
                        about: host.about,
                    })
                    .collect()
            } else {
                Vec::new()
            },
        })
        .collect();
    Listing {
        forms,
        templates: local_templates(),
    }
}

impl Listing {
    fn print(&self) {
        // Measured, not assumed: a column wide enough for the longest name
        // today is one character too narrow for whatever is added next, and
        // the only sign is a listing whose second column no longer lines up.
        let form_column = self.forms.iter().map(|f| f.name.len()).max().unwrap_or(0) + 2;
        let addon_column = self.forms.iter().flat_map(|f| &f.addons).map(|a| a.name.len()).max().unwrap_or(0) + 2;

        for form in &self.forms {
            say!("{:<form_column$} {}", form.name, form.summary);
            // Add-ons are listed under the form that understands them,
            // because `--with keyring` means nothing without knowing which
            // forms take it.
            for addon in &form.addons {
                say!("  --with {:<addon_column$} {}", addon.name, addon.summary);
            }
            if let Some(blocks) = &form.blocks {
                let label = format!("{}<name>", blocks.prefix);
                match &blocks.addon {
                    None => say!(
                        "  --with {label:<addon_column$} A screen of dowel's with its parts: {}",
                        blocks.names.join(", ")
                    ),
                    Some(addon) => say!("  --with {label:<addon_column$} With {addon}: a screen of dowel's, as the spa form lists them"),
                }
            }
            for host in &form.hosts {
                say!("  --host {:<addon_column$} {}", host.name, host.about);
            }
        }
        if let Some(templates) = &self.templates {
            let column = templates.items.iter().map(|t| t.name.len()).max().unwrap_or(0) + 2;
            say!("\nYour templates, in {}:", templates.dir);
            for item in &templates.items {
                say!("  {:<column$} {}", item.name, item.about());
            }
        }
    }
}

impl Template {
    fn about(&self) -> String {
        match (self.kind, &self.form) {
            ("lyrn", Some(form)) => {
                let instead = if self.replaces_builtin { ", in place of the built-in one" } else { "" };
                let summary = self.description.as_ref().map_or(String::new(), |d| format!(": {d}"));
                format!("the {form} form{instead}{summary}")
            }
            ("cargo_generate", _) => "a cargo-generate template".to_string(),
            _ => format!("cannot be used - {}", self.error.as_deref().unwrap_or_default()),
        }
    }
}

/// Whether a form's files draw with dowel - hold a `components.json` - and
/// with which add-on, when only an add-on brings it.
fn draws_with_dowel(form: Form) -> Option<Option<crate::model::Addon>> {
    crate::templates::sources_for(form)
        .into_iter()
        .filter(|s| s.path.ends_with("components.json"))
        .map(|s| s.addon)
        .min()
}

/// The blocks the binary carries, by the name `block:` takes.
fn block_names() -> Vec<String> {
    Catalogue::builtin().blocks().map(|b| b.name.trim_end_matches("-screen").to_string()).collect()
}

/// Your templates under ~/.lyrn/templates, each read the way `lyrn new`
/// would read it - one that cannot be used says why here, not on the day it
/// is needed.
fn local_templates() -> Option<Templates> {
    let dir = template::local_templates_dir().filter(|d| d.is_dir())?;
    let entries = std::fs::read_dir(&dir).ok()?;
    let mut names: Vec<String> = entries
        .filter_map(Result::ok)
        .filter(|e| e.path().is_dir())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    if names.is_empty() {
        return None;
    }
    names.sort();

    let items = names
        .into_iter()
        .map(|name| {
            let path = dir.join(&name);
            let origin = template::Origin::Local {
                name: name.clone(),
                dir: path.clone(),
            };
            let mut item = Template {
                name: name.clone(),
                kind: "unusable",
                form: None,
                replaces_builtin: false,
                description: None,
                error: None,
            };
            match template::load_dir(&path, origin) {
                Ok(found) => match found.kind {
                    template::Kind::Lyrn(native) => {
                        item.kind = "lyrn";
                        item.form = Some(native.form.to_string());
                        item.replaces_builtin = name == native.form.as_str();
                        item.description = Some(native.manifest.description.clone()).filter(|d| !d.is_empty());
                    }
                    template::Kind::CargoGenerate(_) => item.kind = "cargo_generate",
                },
                Err(e) => item.error = Some(e.to_string().lines().next().unwrap_or_default().to_string()),
            }
            item
        })
        .collect();
    Some(Templates {
        dir: dir.display().to_string(),
        items,
    })
}

/// What a repository of the line was made as.
#[derive(Debug, PartialEq, Eq)]
enum Made {
    /// The form its `lyrn.toml` names.
    Form(Form),
    /// No `lyrn.toml`: neither made nor adopted by lyrn.
    Unheld,
    /// A `lyrn.toml` that names no form, or one this lyrn does not know.
    Unreadable(String),
}

fn made(root: &Path) -> Made {
    match Facts::read(root) {
        Ok(facts) if !facts.has_lyrn_toml => Made::Unheld,
        Ok(facts) => match facts.lyrn_form {
            Some(form) => Made::Form(form),
            None => Made::Unreadable("its lyrn.toml names no form".to_string()),
        },
        Err(reason) => Made::Unreadable(reason.to_string()),
    }
}

/// A documentation site is added to a repository rather than being one, so
/// what it was made from is the site under `docs/`.
fn has_a_site(root: &Path) -> bool {
    root.join("docs").join("astro.config.mjs").is_file()
}

#[derive(Serialize)]
struct FormMade {
    form: &'static str,
    /// The products made from the form; empty when none is.
    products: Vec<String>,
}

#[derive(Serialize)]
struct NotRead {
    name: String,
    reason: String,
}

/// Which product of the line each form made.
#[derive(Serialize)]
struct Consumers {
    /// How many repositories rigger's record holds.
    repositories: usize,
    forms: Vec<FormMade>,
    /// Products with no `lyrn.toml`, so made from no form.
    unheld: Vec<String>,
    unreadable: Vec<NotRead>,
    /// The forms no product is made from.
    unmade: Vec<&'static str>,
}

/// The report's data: each form and the products made from it, then the
/// products held to no form, then the forms nobody makes.
fn consumers(repositories: &[(String, std::path::PathBuf)]) -> Consumers {
    let mut by_form: BTreeMap<Form, Vec<&str>> = BTreeMap::new();
    let mut unheld = Vec::new();
    let mut unreadable = Vec::new();
    for (name, root) in repositories {
        match made(root) {
            Made::Form(form) => by_form.entry(form).or_default().push(name),
            Made::Unheld => unheld.push(name.clone()),
            Made::Unreadable(reason) => unreadable.push(NotRead { name: name.clone(), reason }),
        }
        if has_a_site(root) {
            by_form.entry(Form::Docs).or_default().push(name);
        }
    }
    Consumers {
        repositories: repositories.len(),
        forms: Form::ALL
            .iter()
            .map(|form| FormMade {
                form: form.as_str(),
                products: by_form.get(form).map(|names| names.iter().map(|n| n.to_string()).collect()).unwrap_or_default(),
            })
            .collect(),
        unheld,
        unreadable,
        unmade: Form::ALL.iter().filter(|f| !by_form.contains_key(f)).map(|f| f.as_str()).collect(),
    }
}

impl Consumers {
    fn text(&self) -> String {
        let column = self.forms.iter().map(|f| f.form.len()).max().unwrap_or(0) + 2;
        let mut out = format!("Which product of the line each form made, from rigger's record of {}:\n\n", self.repositories);
        for form in &self.forms {
            let made = if form.products.is_empty() {
                "none".to_string()
            } else {
                form.products.join(", ")
            };
            out.push_str(&format!("{:<column$} {made}\n", form.form));
        }
        if !self.unheld.is_empty() {
            out.push_str(&format!("\nNo lyrn.toml, so made from no form: {}\n", self.unheld.join(", ")));
        }
        if !self.unreadable.is_empty() {
            let not_read: Vec<String> = self.unreadable.iter().map(|n| format!("{} ({})", n.name, n.reason)).collect();
            out.push_str(&format!("\nNot read: {}\n", not_read.join(", ")));
        }
        match self.unmade.len() {
            0 => out.push_str("\nEvery form has a product made from it.\n"),
            1 => out.push_str(&format!(
                "\n1 form no product is made from: {} - a template nobody makes is one only its own CI has built.\n",
                self.unmade[0]
            )),
            n => out.push_str(&format!(
                "\n{n} forms no product is made from: {} - a template nobody makes is one only its own CI has built.\n",
                self.unmade.join(", ")
            )),
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn repository(files: &[(&str, &str)]) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        for (path, text) in files {
            let path = dir.path().join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        }
        dir
    }

    #[test]
    fn each_form_names_the_products_made_from_it_and_the_forms_nobody_makes() {
        let kasl = repository(&[("lyrn.toml", "[project]\nname = \"kasl\"\nform = \"cli\"\n"), ("docs/astro.config.mjs", "")]);
        let turnout = repository(&[("lyrn.toml", "[project]\nname = \"turnout\"\nform = \"cli\"\n")]);
        let furca = repository(&[("lyrn.toml", "[project]\nname = \"furca\"\nform = \"desktop\"\n")]);
        let dowel = repository(&[("package.json", "{\"name\": \"dowel-ui\"}")]);
        let odd = repository(&[("lyrn.toml", "[project]\nname = \"odd\"\n")]);
        let repositories = [
            ("dowel".to_string(), dowel.path().to_path_buf()),
            ("furca".to_string(), furca.path().to_path_buf()),
            ("kasl".to_string(), kasl.path().to_path_buf()),
            ("odd".to_string(), odd.path().to_path_buf()),
            ("turnout".to_string(), turnout.path().to_path_buf()),
        ];
        let report = consumers(&repositories).text();
        // The column is as wide as `tauri-plugin` and two more.
        let row = |form: &str, made: &str| format!("\n{form:<14} {made}\n");
        for line in [
            "from rigger's record of 5:".to_string(),
            row("cli", "kasl, turnout"),
            row("desktop", "furca"),
            row("docs", "kasl"),
            row("spa", "none"),
            "No lyrn.toml, so made from no form: dowel\n".to_string(),
            "Not read: odd (its lyrn.toml names no form)\n".to_string(),
            "6 forms no product is made from: spa, service, workspace, mono, plugin, tauri-plugin".to_string(),
        ] {
            assert!(report.contains(&line), "no `{line}` in:\n{report}");
        }
    }
}
