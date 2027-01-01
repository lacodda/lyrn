//! The forms lyrn carries built in.
//!
//! A form is a directory of template files plus a manifest, both embedded in
//! the binary so that `lyrn new` works offline.

pub mod cli;
pub mod community;
pub mod desktop;
pub mod docs;
pub mod dowel;
pub mod mono;
pub mod plugin;
pub mod service;
pub mod spa;
pub mod tauri_plugin;
pub mod workspace;

use crate::generate::{SourceFile, TemplateFile};
use crate::model::Form;

/// The manifest text for a form.
pub fn manifest_for(form: Form) -> &'static str {
    match form {
        Form::Spa => spa::MANIFEST,
        Form::Cli => cli::MANIFEST,
        Form::Desktop => desktop::MANIFEST,
        Form::Service => service::MANIFEST,
        Form::Workspace => workspace::MANIFEST,
        Form::Mono => mono::MANIFEST,
        Form::Plugin => plugin::MANIFEST,
        Form::TauriPlugin => tauri_plugin::MANIFEST,
        Form::Docs => docs::MANIFEST,
    }
}

/// The files a form writes: its own, and what every repository of the line
/// carries beside them.
pub fn sources_for(form: Form) -> Vec<SourceFile> {
    sources_for_host(form, None)
}

/// Every file a form writes, for a plugin of `host` where the form has one.
///
/// A plugin is a different program for a host that runs commands and for one
/// that hands it a file to carry, so the plugin form writes the files of the
/// host's shape. With no host - a check of the templates, the files of the
/// standard - it is the command plugin, the shape most hosts have.
pub fn sources_for_host(form: Form, host: Option<&crate::host::Host>) -> Vec<SourceFile> {
    let mut files = match form {
        Form::Spa => spa::sources(),
        Form::Cli => cli::sources(),
        Form::Desktop => desktop::sources(),
        Form::Service => service::sources(),
        Form::Workspace => workspace::sources(),
        Form::Mono => mono::sources(),
        Form::Plugin => match host.map(|h| &h.shape) {
            Some(crate::host::Shape::Transport(_)) => plugin::transport_sources(),
            _ => plugin::sources(),
        },
        Form::TauriPlugin => tauri_plugin::sources(),
        Form::Docs => docs::sources(),
    };
    files.extend(community::sources(form));
    files
}

/// The files every repository of the line carries whatever its code does:
/// what `lyrn adopt` brings to one that lacks them.
///
/// Hygiene and the gate, and nothing that depends on how the code is laid
/// out. `ci.yml` is the pass that releases, and asks nothing of a release
/// where no `release.toml` says there are any. The rest of the contour -
/// `release.toml`, `publish.yml`, the npm wrapper, the installers - is part of
/// the standard too, but its files only work together and against a particular
/// package layout; adding them one by one beside an unknown build would add a
/// workflow that fails on its first release.
/// Everything else a form writes and this list leaves out is named, with why,
/// in `commands::adopt`'s tests: a file is adopted or the form's own, never
/// forgotten.
pub const STANDARD: &[&str] = &[
    "README.md",
    "LICENSE",
    "CHANGELOG.md",
    "cliff.toml",
    ".editorconfig",
    ".gitattributes",
    ".gitignore",
    ".mailmap",
    ".github/workflows/ci.yml",
    ".github/workflows/rerun.yml",
    ".github/workflows/audit.yml",
    ".github/workflows/shopfronts.yml",
    ".github/ISSUE_TEMPLATE/bug_report.yml",
    ".github/ISSUE_TEMPLATE/feature_request.yml",
    ".github/ISSUE_TEMPLATE/config.yml",
    ".github/pull_request_template.md",
    "SECURITY.md",
    "CODE_OF_CONDUCT.md",
    // The map for an agent: its links are fitted to what the repository holds.
    "llms.txt",
    "docs/adr/0001-record-architecture-decisions.md",
    "docs/adr/0002-dependabot-is-off.md",
    "docs/adr/README.md",
    "lyrn.toml",
    // Only the Rust forms write these.
    "rustfmt.toml",
    "deny.toml",
    // Only the forms whose audit runs it at the top of the repository.
    "tools/check-licenses.mjs",
];

/// The files of the standard among a template's, as the template writes them.
pub fn standard_files(files: &[TemplateFile]) -> Vec<TemplateFile> {
    files
        .iter()
        .filter(|f| f.addon.is_none() && STANDARD.contains(&f.path.as_str()))
        .cloned()
        .collect()
}

/// Files whose presence means a form must not add to a repository: it already
/// has what the form would bring.
pub fn foreign_sites_for(form: Form) -> &'static [&'static str] {
    match form {
        Form::Docs => docs::FOREIGN_SITES,
        _ => &[],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::TemplateManifest;

    // Variables, sections, verbatim entries and hooks of every form are held
    // by `template::problems` - the same check `lyrn template check` runs on a
    // template from outside - in `template::tests`.

    /// The files of the standard only some forms write.
    const NOT_EVERY_FORM: &[&str] = &["rustfmt.toml", "deny.toml", "tools/check-licenses.mjs"];

    /// `adopt` promises the whole standard, so every form it can adopt has to
    /// write all of it - a form that dropped `cliff.toml` would silently
    /// adopt repositories without one.
    #[test]
    fn every_adoptable_form_writes_the_whole_standard() {
        for form in Form::ALL.iter().filter(|f| f.adoptable()) {
            let files: Vec<TemplateFile> = sources_for(*form).into_iter().map(TemplateFile::from).collect();
            let paths: Vec<String> = standard_files(&files).into_iter().map(|f| f.path).collect();
            for entry in STANDARD.iter().filter(|e| !NOT_EVERY_FORM.contains(e)) {
                assert!(paths.iter().any(|p| p == entry), "{form} does not write `{entry}`, which `lyrn adopt` promises");
            }
        }
    }

    /// The templates are compiled in from the checkout, so a checkout that
    /// turned LF into CRLF would ship CRLF - in the verbatim files most of all,
    /// which nothing rewrites on the way out. `.gitattributes` prevents it;
    /// this says whether it did.
    #[test]
    fn no_template_text_carries_a_carriage_return() {
        for form in Form::ALL {
            for source in sources_for(*form) {
                if let crate::generate::Contents::Text(text) = source.contents {
                    assert!(!text.contains('\r'), "{form}: `{}` has CRLF line endings", source.path);
                }
            }
        }
    }

    #[test]
    fn every_form_has_a_manifest_that_parses() {
        for form in Form::ALL {
            let manifest: TemplateManifest = toml::from_str(manifest_for(*form)).unwrap();
            assert!(!manifest.standard.is_empty(), "{form} declares no standard version");
            // A built-in form knows its own form and add-ons in code; saying
            // them again in the manifest would be a second truth.
            assert!(
                manifest.form.is_none() && manifest.addons.is_empty(),
                "{form} repeats in its manifest what the code says"
            );
        }
    }
}
