//! Errors that say what to do about them.
//!
//! An error lyrn ends a run with is two things: what went wrong, and the
//! recipe - the command to run or the thing to change that gets past it. The
//! two are kept apart, so the report can set the recipe on a line of its own
//! under the error, marked the way a report marks a fix:
//!
//! ```text
//! error: `~/app` already exists and is not empty
//!   → give the project another name, or `--path` another directory; `lyrn init` starts one in a directory that has files
//! ```
//!
//! A recipe is attached where the error is made, with [`Recipe::boxed`], or
//! comes with the error's type ([`recipe_of`] knows them). Some errors have none: a file that does not parse says where, and
//! the place is the recipe.

use std::error::Error;
use std::fmt;
use std::path::Path;

/// An error and what to do about it.
pub struct Recipe {
    error: Box<dyn Error>,
    then: String,
}

impl Recipe {
    /// `what` went wrong; `then` is what gets past it, said as an instruction:
    /// "pass `--name`", "run `lyrn adopt` first".
    pub fn boxed(what: impl Into<Box<dyn Error>>, then: impl Into<String>) -> Box<dyn Error> {
        Box::new(Recipe {
            error: what.into(),
            then: then.into(),
        })
    }
}

impl fmt::Debug for Recipe {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?} (then: {})", self.error, self.then)
    }
}

impl fmt::Display for Recipe {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.error)
    }
}

impl Error for Recipe {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        self.error.source()
    }
}

/// What to do about an error: the recipe nearest the top of its chain, one
/// attached where it was made or one its type carries.
pub fn recipe_of(error: &(dyn Error + 'static)) -> Option<String> {
    let mut at = Some(error);
    while let Some(error) = at {
        if let Some(recipe) = error.downcast_ref::<Recipe>() {
            return Some(recipe.then.clone());
        }
        if let Some(recipe) = error.downcast_ref::<crate::generate::GenerateError>().and_then(|e| e.recipe()) {
            return Some(recipe);
        }
        if let Some(recipe) = error.downcast_ref::<crate::naming::NameError>().map(|e| e.recipe()) {
            return Some(recipe);
        }
        at = error.source();
    }
    None
}

/// An error as the run ends with it: what went wrong, and the recipe under
/// it. For tests that hold a message and its recipe together.
#[cfg(test)]
pub fn said(error: &(dyn Error + 'static)) -> String {
    match recipe_of(error) {
        Some(recipe) => format!("{error}\n  → {recipe}"),
        None => error.to_string(),
    }
}

/// A path a command that reads a repository was given, and is not a
/// directory.
pub fn not_a_directory(path: &Path, command: &str) -> Box<dyn Error> {
    Recipe::boxed(
        format!("`{}` is not a directory", path.display()),
        // Named by the command, not by its syntax: some take the path as an
        // argument and some as `--path`, and `--help` says which.
        format!("run `lyrn {command}` inside the repository, or give it the repository's directory"),
    )
}

/// A directory that is not in a git repository, given to a command that
/// reads one.
pub fn not_in_a_repository(path: &Path, command: &str) -> Box<dyn Error> {
    Recipe::boxed(
        format!("`{}` is not in a git repository", path.display()),
        format!("run `lyrn {command}` inside a repository's clone, or `git init` this one first"),
    )
}

/// A program lyrn starts that could not be started: not installed, most
/// often, and then the recipe says where it comes from.
pub fn could_not_start(program: impl AsRef<Path>, error: std::io::Error) -> Box<dyn Error> {
    let program = program.as_ref().display().to_string();
    let program = program.as_str();
    if error.kind() != std::io::ErrorKind::NotFound {
        return format!("`{program}` could not be started: {error}").into();
    }
    Recipe::boxed(format!("`{program}` is not installed here, or not on PATH"), install(program))
}

/// Where a program lyrn starts comes from.
pub fn install(program: &str) -> String {
    // Either separator, whatever the platform: a Windows path is read on
    // Linux too, in what a repository's files say.
    let file = program.rsplit(['/', '\\']).next().unwrap_or(program);
    let name = file.split('.').next().unwrap_or(file).to_ascii_lowercase();
    match name.as_str() {
        "git" => "install Git: https://git-scm.com/downloads".to_string(),
        "gh" => "install the GitHub CLI from https://cli.github.com, then `gh auth login`".to_string(),
        "pnpm" => "install pnpm: `corepack enable pnpm`, or https://pnpm.io/installation".to_string(),
        "node" | "npm" | "npx" | "corepack" => "install Node.js 22 or later: https://nodejs.org".to_string(),
        "cargo" | "rustc" | "rustup" => "install Rust with rustup: https://rustup.rs".to_string(),
        "rigger" => "install rigger: https://github.com/lacodda/rigger".to_string(),
        "turnout" => "install turnout: https://lacodda.github.io/turnout/".to_string(),
        "docker" => "install Docker: https://docs.docker.com/get-started/get-docker/".to_string(),
        "bash" | "sh" => "install Git for Windows, which brings bash: https://git-scm.com/downloads".to_string(),
        "pwsh" => "install PowerShell 7: https://aka.ms/install-powershell".to_string(),
        _ => format!("install `{program}` and put it on PATH"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_recipe_is_found_under_the_error_it_was_attached_to() {
        let error = Recipe::boxed("no lyrn.toml", "run `lyrn adopt` first");
        assert_eq!(error.to_string(), "no lyrn.toml", "the recipe is not part of what went wrong");
        assert_eq!(recipe_of(error.as_ref()).as_deref(), Some("run `lyrn adopt` first"));
        let plain: Box<dyn Error> = "nothing to do".into();
        assert_eq!(recipe_of(plain.as_ref()), None);
    }

    #[test]
    fn a_missing_program_says_where_it_comes_from() {
        let error = could_not_start("pnpm", std::io::Error::from(std::io::ErrorKind::NotFound));
        assert_eq!(error.to_string(), "`pnpm` is not installed here, or not on PATH");
        assert!(recipe_of(error.as_ref()).is_some_and(|r| r.contains("corepack enable pnpm")));
        assert!(
            install("C:\\Tools\\GH.EXE").contains("cli.github.com"),
            "a path and an extension name the same program"
        );
        let refused = could_not_start("git", std::io::Error::from(std::io::ErrorKind::PermissionDenied));
        assert_eq!(recipe_of(refused.as_ref()), None, "only a missing program is an install away");
    }
}
