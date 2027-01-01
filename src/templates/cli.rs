//! The `cli` form: a Rust command-line tool on the line's stack.
//!
//! The four CLIs on the line agree on clap, anyhow and dialoguer and disagree
//! about everything else, so that trio is what the form writes by default.
//! Secrets in the keyring and a `self-update` command are add-ons: half the
//! line has each, and generating both every time would ship dead code and drag
//! in dependencies most projects never call.

use crate::generate::{Contents, SourceFile};
use crate::model::Addon;

/// The manifest text shipped with this form.
pub const MANIFEST: &str = include_str!("cli/template.toml");

/// Every file the `cli` form writes.
pub fn sources() -> Vec<SourceFile> {
    vec![
        SourceFile {
            path: "Cargo.toml",
            contents: Contents::Text(include_str!("cli/Cargo.toml.tmpl")),
            executable: false,
            addon: None,
        },
        SourceFile {
            path: "build.rs",
            contents: Contents::Text(include_str!("cli/build.rs.tmpl")),
            executable: false,
            addon: None,
        },
        SourceFile {
            path: "rustfmt.toml",
            contents: Contents::Text(include_str!("cli/rustfmt.toml.tmpl")),
            executable: false,
            addon: None,
        },
        SourceFile {
            path: "src/main.rs",
            contents: Contents::Text(include_str!("cli/src/main.rs.tmpl")),
            executable: false,
            addon: None,
        },
        SourceFile {
            path: "src/cli.rs",
            contents: Contents::Text(include_str!("cli/src/cli.rs.tmpl")),
            executable: false,
            addon: None,
        },
        SourceFile {
            path: "src/commands/mod.rs",
            contents: Contents::Text(include_str!("cli/src/commands_mod.rs.tmpl")),
            executable: false,
            addon: None,
        },
        SourceFile {
            path: "src/output.rs",
            contents: Contents::Text(include_str!("cli/src/output.rs.tmpl")),
            executable: false,
            addon: None,
        },
        SourceFile {
            path: "src/commands/hello.rs",
            contents: Contents::Text(include_str!("cli/src/hello.rs.tmpl")),
            executable: false,
            addon: None,
        },
        SourceFile {
            path: "src/commands/secret.rs",
            contents: Contents::Text(include_str!("cli/src/secret.rs.tmpl")),
            executable: false,
            addon: Some(Addon::Keyring),
        },
        SourceFile {
            path: "src/commands/self_update.rs",
            contents: Contents::Text(include_str!("cli/src/self_update.rs.tmpl")),
            executable: false,
            addon: Some(Addon::SelfUpdate),
        },
        SourceFile {
            path: "src/update.rs",
            contents: Contents::Text(include_str!("cli/src/update.rs.tmpl")),
            executable: false,
            addon: Some(Addon::SelfUpdate),
        },
        SourceFile {
            path: "tests/cli.rs",
            contents: Contents::Text(include_str!("cli/tests/cli.rs.tmpl")),
            executable: false,
            addon: None,
        },
        SourceFile {
            path: "tests/installers.rs",
            contents: Contents::Text(include_str!("cli/tests/installers.rs.tmpl")),
            executable: false,
            addon: None,
        },
        // The line's umbrella mark until the product has one of its own: the
        // same image the desktop form ships, the umbrella mark as
        // `lyrn assets` draws it. `build.rs` embeds it.
        SourceFile {
            path: "assets/icon.ico",
            contents: Contents::Binary(include_bytes!("desktop/icons/icon.ico")),
            executable: false,
            addon: None,
        },
        SourceFile {
            path: "README.md",
            contents: Contents::Text(include_str!("cli/README.md.tmpl")),
            executable: false,
            addon: None,
        },
        SourceFile {
            path: "LICENSE",
            contents: Contents::Text(include_str!("community/LICENSE.tmpl")),
            executable: false,
            addon: None,
        },
        SourceFile {
            path: "CHANGELOG.md",
            contents: Contents::Text(include_str!("community/CHANGELOG.md.tmpl")),
            executable: false,
            addon: None,
        },
        SourceFile {
            path: "cliff.toml",
            contents: Contents::Text(include_str!("community/cliff.toml.tmpl")),
            executable: false,
            addon: None,
        },
        SourceFile {
            path: ".gitignore",
            contents: Contents::Text(concat!(include_str!("cli/gitignore.tmpl"), include_str!("community/gitignore.tmpl"))),
            executable: false,
            addon: None,
        },
        SourceFile {
            path: ".editorconfig",
            contents: Contents::Text(include_str!("community/editorconfig.tmpl")),
            executable: false,
            addon: None,
        },
        SourceFile {
            path: ".gitattributes",
            contents: Contents::Text(include_str!("community/gitattributes.tmpl")),
            executable: false,
            addon: None,
        },
        SourceFile {
            path: ".github/workflows/ci.yml",
            contents: Contents::Text(include_str!("cli/github/ci.yml.tmpl")),
            executable: false,
            addon: None,
        },
                include_str!("community/release/winget.yml.tmpl"),
        SourceFile {
            path: ".github/workflows/release.yml",
            contents: Contents::Text(include_str!("cli/github/release.yml.tmpl")),
            executable: false,
            addon: None,
        },
        SourceFile {
            path: ".github/workflows/publish.yml",
            contents: Contents::Text(concat!(
                include_str!("community/release/publish-head.yml.tmpl"),
                include_str!("community/release/wait.yml.tmpl"),
                include_str!("cli/github/publish.yml.tmpl"),
            )),
            executable: false,
            addon: None,
        },
        SourceFile {
            path: "tools/install.sh",
            contents: Contents::Text(include_str!("cli/tools/install.sh.tmpl")),
            executable: true,
            addon: None,
        },
        SourceFile {
            path: "tools/install.ps1",
            contents: Contents::Text(include_str!("cli/tools/install.ps1.tmpl")),
            executable: false,
            addon: None,
        },
        SourceFile {
            path: "npm/package.json",
            contents: Contents::Text(include_str!("cli/npm/package.json.tmpl")),
            executable: false,
            addon: None,
        },
        SourceFile {
            path: "npm/download.js",
            contents: Contents::Text(include_str!("cli/npm/download.js.tmpl")),
            executable: false,
            addon: None,
        },
        SourceFile {
            path: "npm/install.js",
            contents: Contents::Text(include_str!("cli/npm/install.js.tmpl")),
            executable: false,
            addon: None,
        },
        SourceFile {
            path: "npm/run.js",
            contents: Contents::Text(include_str!("cli/npm/run.js.tmpl")),
            executable: true,
            addon: None,
        },
        SourceFile {
            path: "npm/prepack.js",
            contents: Contents::Text(include_str!("cli/npm/prepack.js.tmpl")),
            executable: false,
            addon: None,
        },
        SourceFile {
            path: "lyrn.toml",
            contents: Contents::Text(include_str!("community/lyrn.toml.tmpl")),
            executable: false,
            addon: None,
        },
    ]
}
