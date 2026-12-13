//! `lyrn update`: the newest release of lyrn, put where this one is.
//!
//! Who installed lyrn decides how it moves on. The installers - the
//! repository's tools/install.ps1 and tools/install.sh - put it in a
//! directory and keep no record of having done so: such a lyrn is lyrn's to
//! update, and it does so with the installer of the newest release, run into
//! the directory this one runs from. The installer of the release is the one
//! that knows how that release is packed, and furca proves it on every
//! release by installing the owner's copy with it; a second way of unpacking
//! a release here would be a second truth that only an update ever runs.
//!
//! A package manager keeps a record of what it installed and at which
//! version. A lyrn swapped behind its back leaves npm, cargo, Homebrew, Scoop
//! or winget believing the old one is there, and their next update works
//! from that - the line learnt it with kasl (its ADR 0015). Under one of them
//! `lyrn update` names the manager's command and changes nothing. A build of
//! the source is the source's to move on.
//!
//! What the installer put in place is not taken on its word: the lyrn now in
//! the directory has to say it is the release asked for.

use std::error::Error;
use std::path::{Component, Path, PathBuf};
use std::process::{Command, Stdio};

use crate::fail::Recipe;
use crate::registries;

/// lyrn's repository: where its releases and installers are.
const REPO: &str = "lacodda/lyrn";

/// What keeps a lyrn installed, read from where it runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Keeper {
    /// tools/install.ps1 or tools/install.sh, or a release unpacked by hand:
    /// nothing keeps a record, so lyrn updates itself.
    Installer,
    Npm,
    Pnpm,
    /// `npx lyrn`: a copy in npx's cache, which `npx lyrn@latest` replaces.
    Npx,
    Cargo,
    Homebrew,
    Scoop,
    Winget,
    /// A build of lyrn's own source, in a `target` directory.
    Source,
}

impl Keeper {
    /// Who keeps the lyrn started as `started`, which resolves to `resolved`
    /// once its links are followed. Both are read: winget and Homebrew start
    /// a program through a link, and Windows and macOS report the link as
    /// the running program, not the file it points at.
    pub fn of(started: &Path, resolved: &Path, cargo_home: Option<&Path>) -> Keeper {
        let keepers = [started, resolved].map(|path| Self::of_path(path, cargo_home));
        keepers.into_iter().find(|k| *k != Keeper::Installer).unwrap_or(Keeper::Installer)
    }

    fn of_path(path: &Path, cargo_home: Option<&Path>) -> Keeper {
        let text = format!("/{}/", path.display().to_string().replace('\\', "/").to_ascii_lowercase().trim_matches('/'));
        let has = |part: &str| text.contains(part);
        if has("/_npx/") {
            Keeper::Npx
        } else if has("/node_modules/lyrn/") && (has("/.pnpm/") || has("/pnpm/")) {
            Keeper::Pnpm
        } else if has("/node_modules/lyrn/") {
            Keeper::Npm
        } else if has("/scoop/apps/lyrn/") || has("/scoop/shims/") {
            Keeper::Scoop
        } else if has("/microsoft/winget/packages/") || has("/microsoft/winget/links/") {
            Keeper::Winget
        } else if has("/cellar/lyrn/") || has("/homebrew/") || has("/linuxbrew/") {
            Keeper::Homebrew
        } else if has("/.cargo/bin/") || cargo_home.is_some_and(|home| path.parent() == Some(&home.join("bin"))) {
            Keeper::Cargo
        } else if built_from_source(path) {
            Keeper::Source
        } else {
            Keeper::Installer
        }
    }

    /// The keeper's own name for itself.
    fn name(self) -> &'static str {
        match self {
            Keeper::Installer => "lyrn's installer",
            Keeper::Npm => "npm",
            Keeper::Pnpm => "pnpm",
            Keeper::Npx => "npx",
            Keeper::Cargo => "cargo",
            Keeper::Homebrew => "Homebrew",
            Keeper::Scoop => "Scoop",
            Keeper::Winget => "winget",
            Keeper::Source => "a build of the source",
        }
    }

    /// The command that moves a package manager's lyrn on; `None` for the
    /// installer's, which lyrn moves on itself, and for a build of the
    /// source.
    pub fn command(self) -> Option<&'static str> {
        match self {
            Keeper::Npm => Some("npm install --global lyrn@latest"),
            Keeper::Pnpm => Some("pnpm add --global lyrn@latest"),
            Keeper::Npx => Some("npx lyrn@latest"),
            Keeper::Cargo => Some("cargo install lyrn --locked"),
            Keeper::Homebrew => Some("brew upgrade lyrn"),
            Keeper::Scoop => Some("scoop update lyrn"),
            Keeper::Winget => Some("winget upgrade lacodda.lyrn"),
            Keeper::Installer | Keeper::Source => None,
        }
    }
}

/// Whether `path` is a program cargo built in a `target` directory:
/// `target/debug/lyrn`, `target/release/lyrn`, or the same under a target
/// triple. A `target/tmp` or a directory merely called target is not.
fn built_from_source(path: &Path) -> bool {
    let parts: Vec<String> = path
        .components()
        .filter_map(|c| match c {
            Component::Normal(part) => Some(part.to_string_lossy().to_ascii_lowercase()),
            _ => None,
        })
        .collect();
    let profile = |at: usize| parts.get(at).is_some_and(|p| p == "debug" || p == "release");
    parts.iter().enumerate().any(|(i, part)| part == "target" && (profile(i + 1) || profile(i + 2)))
}

pub fn run() -> Result<(), Box<dyn Error>> {
    let current = env!("CARGO_PKG_VERSION");
    let started = std::env::current_exe().map_err(|e| format!("cannot tell where this lyrn is: {e}"))?;
    let resolved = std::fs::canonicalize(&started).unwrap_or_else(|_| started.clone());
    let cargo_home = std::env::var_os("CARGO_HOME").map(PathBuf::from);
    let keeper = Keeper::of(&started, &resolved, cargo_home.as_deref());

    let tag = registries::github_latest(REPO)
        .map_err(|e| {
            Recipe::boxed(
                format!("could not ask GitHub for lyrn's newest release: {e}"),
                format!("try again once github.com answers; the releases: https://github.com/{REPO}/releases"),
            )
        })?
        .ok_or_else(|| format!("{REPO} has no release to update to"))?;
    let newest = tag.trim_start_matches('v');
    if registries::version_cmp(newest, current) != std::cmp::Ordering::Greater {
        say!("lyrn {current} is the newest release.");
        return Ok(());
    }

    if let Some(command) = keeper.command() {
        return Err(Recipe::boxed(
            format!(
                "lyrn {newest} is out, and this lyrn {current} was installed by {}: it keeps a record of what it installed, and a lyrn swapped behind its back would leave that record wrong",
                keeper.name()
            ),
            format!("update it the way it was installed: `{command}`"),
        ));
    }
    if keeper == Keeper::Source {
        return Err(Recipe::boxed(
            format!(
                "lyrn {newest} is out, and this lyrn {current} is a build of its source, at {}",
                started.display()
            ),
            "pull the source and build it again, or install a release: https://lyrn.lacodda.com/getting-started/",
        ));
    }

    let dir = started.parent().ok_or("this lyrn runs from no directory")?;
    step!("lyrn {newest} is out; this is {current}, in {}.", dir.display());
    install(&tag, dir)?;
    let program = dir.join(format!("lyrn{}", std::env::consts::EXE_SUFFIX));
    let says = version_of(&program)?;
    if says != format!("lyrn {newest}") {
        return Err(Recipe::boxed(
            format!("the installer of {tag} left a lyrn in {} that says `{says}`", dir.display()),
            format!("install it by hand: https://github.com/{REPO}/releases/tag/{tag}"),
        ));
    }
    say!("Updated lyrn {current} to {newest}, in {}.", dir.display());
    Ok(())
}

/// The installer of `tag` for this system, run into `dir`.
fn install(tag: &str, dir: &Path) -> Result<(), Box<dyn Error>> {
    let (file, shell): (&str, &[&str]) = if cfg!(windows) {
        ("install.ps1", &["powershell", "-NoProfile", "-ExecutionPolicy", "Bypass", "-File"])
    } else {
        ("install.sh", &["sh"])
    };
    let path = format!("tools/{file}");
    let script = registries::raw_file(REPO, tag, &path)
        .map_err(|e| format!("could not read the installer of {tag}: {e}"))?
        .ok_or_else(|| format!("{REPO} has no {path} at {tag}"))?;
    let scratch = tempfile::tempdir().map_err(|e| format!("no temporary directory for the installer: {e}"))?;
    let saved = scratch.path().join(file);
    std::fs::write(&saved, script).map_err(|e| format!("could not save the installer: {e}"))?;

    let mut command = Command::new(shell[0]);
    command
        .args(&shell[1..])
        .arg(&saved)
        .env("LYRN_VERSION", tag)
        .env("LYRN_INSTALL_DIR", dir)
        .env("LYRN_RELEASES_URL", registries::releases_of(REPO))
        // The PATH already finds this directory, or the person ran lyrn by
        // its path: either way the update has nothing to add to it.
        .env("LYRN_NO_PATH", "1");
    if cfg!(windows) {
        // Started from PowerShell 7, Windows PowerShell would carry its
        // module path and load modules written for another .NET: without the
        // variable it makes its own, as pwsh does when it starts powershell.
        command.env_remove("PSModulePath");
    }
    // The installer's own lines are beside the answer, on stderr: a reader
    // of stdout gets what lyrn says, and `--quiet` keeps them out.
    command.stdout(if crate::out::quiet() { Stdio::null() } else { Stdio::from(std::io::stderr()) });
    let status = command.status().map_err(|e| crate::fail::could_not_start(shell[0], e))?;
    if status.success() {
        Ok(())
    } else {
        Err(Recipe::boxed(
            format!(
                "the installer of {tag} stopped ({}); this lyrn is left as it was",
                status.code().map_or("killed by a signal".to_string(), |c| format!("exit {c}"))
            ),
            format!("what it said is above; or install by hand: https://github.com/{REPO}/releases/tag/{tag}"),
        ))
    }
}

/// What `program --version` prints, trimmed.
fn version_of(program: &Path) -> Result<String, Box<dyn Error>> {
    let output = Command::new(program)
        .arg("--version")
        .output()
        .map_err(|e| crate::fail::could_not_start(program, e))?;
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keeper(path: &str) -> Keeper {
        Keeper::of(Path::new(path), Path::new(path), None)
    }

    #[test]
    fn each_keeper_is_read_from_where_lyrn_runs() {
        for (path, expected) in [
            (r"C:\Users\me\AppData\Local\Programs\lyrn\lyrn.exe", Keeper::Installer),
            ("/home/me/.local/bin/lyrn", Keeper::Installer),
            (r"C:\Users\me\AppData\Roaming\npm\node_modules\lyrn\lyrn.exe", Keeper::Npm),
            ("/usr/local/lib/node_modules/lyrn/lyrn", Keeper::Npm),
            ("/home/me/.local/share/pnpm/global/5/.pnpm/lyrn@2.25.0/node_modules/lyrn/lyrn", Keeper::Pnpm),
            (r"C:\Users\me\AppData\Local\npm-cache\_npx\4f2a\node_modules\lyrn\lyrn.exe", Keeper::Npx),
            ("/home/me/.cargo/bin/lyrn", Keeper::Cargo),
            ("/opt/homebrew/Cellar/lyrn/2.25.0/bin/lyrn", Keeper::Homebrew),
            ("/opt/homebrew/bin/lyrn", Keeper::Homebrew),
            ("/home/linuxbrew/.linuxbrew/bin/lyrn", Keeper::Homebrew),
            (r"C:\Users\me\scoop\apps\lyrn\current\lyrn.exe", Keeper::Scoop),
            (
                r"C:\Users\me\AppData\Local\Microsoft\WinGet\Packages\lacodda.lyrn_Microsoft.Winget.Source_8wekyb3d8bbwe\lyrn.exe",
                Keeper::Winget,
            ),
            (r"C:\Users\me\AppData\Local\Microsoft\WinGet\Links\lyrn.exe", Keeper::Winget),
            (r"C:\Projects\lyrn\target\debug\lyrn.exe", Keeper::Source),
            ("/src/lyrn/target/x86_64-unknown-linux-gnu/release/lyrn", Keeper::Source),
            // A directory called target is not a build of the source.
            ("/srv/target/bin/lyrn", Keeper::Installer),
            ("/src/lyrn/target/tmp/bin/lyrn", Keeper::Installer),
        ] {
            assert_eq!(keeper(path), expected, "{path}");
        }
    }

    #[test]
    fn a_link_is_followed_to_the_keeper_behind_it() {
        // winget starts lyrn through a link in a directory of its own; the
        // file behind a Homebrew link is in the Cellar.
        let started = Path::new("/usr/local/bin/lyrn");
        let resolved = Path::new("/usr/local/Cellar/lyrn/2.25.0/bin/lyrn");
        assert_eq!(Keeper::of(started, resolved, None), Keeper::Homebrew);
        assert_eq!(Keeper::of(started, started, None), Keeper::Installer);
    }

    #[test]
    fn cargo_s_own_home_is_cargo_s() {
        let home = Path::new("/opt/cargo");
        assert_eq!(
            Keeper::of(Path::new("/opt/cargo/bin/lyrn"), Path::new("/opt/cargo/bin/lyrn"), Some(home)),
            Keeper::Cargo
        );
        assert_eq!(
            Keeper::of(Path::new("/opt/other/bin/lyrn"), Path::new("/opt/other/bin/lyrn"), Some(home)),
            Keeper::Installer
        );
    }

    #[test]
    fn every_manager_has_a_command_and_lyrn_s_own_have_none() {
        for keeper in [
            Keeper::Npm,
            Keeper::Pnpm,
            Keeper::Npx,
            Keeper::Cargo,
            Keeper::Homebrew,
            Keeper::Scoop,
            Keeper::Winget,
        ] {
            assert!(keeper.command().is_some_and(|c| c.contains("lyrn")), "{keeper:?}");
        }
        assert_eq!(Keeper::Installer.command(), None);
        assert_eq!(Keeper::Source.command(), None);
    }
}
