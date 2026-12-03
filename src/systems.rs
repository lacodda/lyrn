//! The systems a program goes out for, and where its shopfronts are checked.
//!
//! release.toml's `[page] assets` names every archive a release attaches,
//! each built for a target - `nitid-{tag}-x86_64-pc-windows-msvc.zip`. That
//! list is the fact: a program whose archives are all for Windows is a
//! Windows program, whatever else the repository says, and nothing needs to
//! repeat it.
//!
//! Two things follow from it. The shopfronts' check reads the commands from
//! the program's own `--help`, so it builds the program - and a program for
//! Windows alone is built there: on Linux it may not build at all (nitid's
//! AVIF wants NASM), and the commands a Linux build lists are not the ones
//! its documentation is held to. So the `check` job of shopfronts.yml runs on
//! the system the fact names, set by `lyrn upgrade` and `lyrn adopt` and held
//! by `lyrn doctor`, never edited by hand. And a tap has nothing to install
//! for such a program: Homebrew is for macOS and Linux, so a `brew install`
//! in its shopfronts is a promise nobody can keep.

use std::path::Path;

/// A system a target is built for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum System {
    Windows,
    Linux,
    Mac,
    /// A target lyrn does not name: wasm, a BSD.
    Other,
}

/// The workflow whose check job builds the program.
pub const SHOPFRONTS: &str = ".github/workflows/shopfronts.yml";

/// Its job that builds and checks.
const CHECK_JOB: &str = "check";

/// The system each archive of the release page is built for, in the order
/// release.toml lists them; empty when it attaches none.
pub fn released_for(root: &Path) -> Vec<System> {
    let Ok(text) = std::fs::read_to_string(root.join("release.toml")) else {
        return Vec::new();
    };
    let Ok(table) = toml::from_str::<toml::Table>(&text) else {
        return Vec::new();
    };
    table
        .get("page")
        .and_then(|p| p.get("assets"))
        .and_then(|a| a.as_array())
        .into_iter()
        .flatten()
        .filter_map(|asset| asset.as_str())
        // An archive is named for its release and target; `update.txt` and a
        // checksum file are no system's.
        .filter_map(|asset| asset.split_once("-{tag}-").map(|(_, target)| system_of(target)))
        .collect()
}

fn system_of(target: &str) -> System {
    if target.contains("windows") {
        System::Windows
    } else if target.contains("linux") {
        System::Linux
    } else if target.contains("apple") || target.contains("darwin") {
        System::Mac
    } else {
        System::Other
    }
}

/// Whether the program goes out for Windows and nothing else.
pub fn windows_only(root: &Path) -> bool {
    let systems = released_for(root);
    !systems.is_empty() && systems.iter().all(|s| *s == System::Windows)
}

/// The runner the shopfronts' check builds the program on.
pub fn shopfronts_runner(root: &Path) -> &'static str {
    if windows_only(root) { "windows-latest" } else { "ubuntu-latest" }
}

/// The system a runner label stands for.
pub fn of_label(label: &str) -> System {
    let label = label.to_ascii_lowercase();
    if label.contains("windows") {
        System::Windows
    } else if label.contains("macos") {
        System::Mac
    } else if label.contains("ubuntu") || label.contains("linux") {
        System::Linux
    } else {
        System::Other
    }
}

/// The `runs-on` of the shopfronts' check job, as written; `None` when the
/// file has no such job or says it with an expression, which is the
/// repository's own way.
pub fn runner_of(text: &str) -> Option<String> {
    let (at, _) = runs_on_line(text)?;
    let line = text.split_inclusive('\n').nth(at)?;
    let value = line.split_once("runs-on:")?.1.trim();
    let value = value.split(" #").next().unwrap_or(value).trim().trim_matches(['"', '\'']);
    (!value.is_empty() && !value.contains("${{") && !value.starts_with('[')).then(|| value.to_string())
}

/// The text with the check job running on `runner`, nothing else touched. A
/// text whose check job says no plain `runs-on` comes back as it was.
pub fn with_runner(text: &str, runner: &str) -> String {
    if runner_of(text).is_none_or(|now| now == runner) {
        return text.to_string();
    }
    let Some((at, indent)) = runs_on_line(text) else {
        return text.to_string();
    };
    text.split_inclusive('\n')
        .enumerate()
        .map(|(i, line)| {
            if i == at {
                let end = if line.ends_with("\r\n") {
                    "\r\n"
                } else if line.ends_with('\n') {
                    "\n"
                } else {
                    ""
                };
                format!("{}runs-on: {runner}{end}", " ".repeat(indent))
            } else {
                line.to_string()
            }
        })
        .collect()
}

/// The line of the check job's `runs-on`, and its indentation.
fn runs_on_line(text: &str) -> Option<(usize, usize)> {
    let lines: Vec<&str> = text.split_inclusive('\n').collect();
    let indent = |l: &str| l.len() - l.trim_start_matches(' ').len();
    let blank = |l: &str| l.trim().is_empty() || l.trim_start().starts_with('#');
    let jobs = lines.iter().position(|l| l.trim_end() == "jobs:" && indent(l) == 0)?;
    let job_indent = lines[jobs + 1..].iter().find(|l| !blank(l)).map(|l| indent(l))?;
    let header = format!("{CHECK_JOB}:");
    let start = jobs + 1 + lines[jobs + 1..].iter().position(|l| indent(l) == job_indent && l.trim() == header)?;
    let end = lines[start + 1..]
        .iter()
        .position(|l| !blank(l) && indent(l) <= job_indent)
        .map_or(lines.len(), |at| start + 1 + at);
    let key_indent = lines[start + 1..end].iter().find(|l| !blank(l)).map(|l| indent(l))?;
    (start + 1..end)
        .find(|&i| indent(lines[i]) == key_indent && lines[i].trim_start().starts_with("runs-on:"))
        .map(|i| (i, key_indent))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn root_with(release: &str) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("release.toml"), release).unwrap();
        dir
    }

    #[test]
    fn the_release_page_says_which_systems_a_program_is_for() {
        let nitid = root_with("[page]\nassets = [\n    \"nitid-{tag}-x86_64-pc-windows-msvc.zip\",\n    \"update.txt\",\n]\n");
        assert_eq!(released_for(nitid.path()), [System::Windows]);
        assert!(windows_only(nitid.path()));
        assert_eq!(shopfronts_runner(nitid.path()), "windows-latest");

        let kasl = root_with(
            "[page]\nassets = [\"kasl-{tag}-x86_64-pc-windows-msvc.zip\", \"kasl-{tag}-x86_64-unknown-linux-gnu.tar.gz\", \"kasl-{tag}-aarch64-apple-darwin.tar.gz\"]\n",
        );
        assert_eq!(released_for(kasl.path()), [System::Windows, System::Linux, System::Mac]);
        assert!(!windows_only(kasl.path()));
        assert_eq!(shopfronts_runner(kasl.path()), "ubuntu-latest");

        // No archives - a site, a package - is no system in particular.
        let site = root_with("[page]\nassets = []\n");
        assert!(!windows_only(site.path()));
        assert!(!windows_only(tempfile::tempdir().unwrap().path()));
    }

    const SHOPFRONTS_YML: &str = "\
name: Shopfronts
on:
  push:
    branches: [main]
jobs:
  check:
    name: lyrn check
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v7
  other:
    runs-on: macos-latest
    steps: []
";

    #[test]
    fn the_check_job_runs_where_the_fact_says_and_nothing_else_moves() {
        assert_eq!(runner_of(SHOPFRONTS_YML).as_deref(), Some("ubuntu-latest"));
        let windows = with_runner(SHOPFRONTS_YML, "windows-latest");
        assert_eq!(runner_of(&windows).as_deref(), Some("windows-latest"));
        assert_eq!(
            windows.replace("runs-on: windows-latest", "runs-on: ubuntu-latest"),
            SHOPFRONTS_YML,
            "only the check job's line changed"
        );
        assert!(windows.contains("runs-on: macos-latest"));
        assert_eq!(with_runner(&windows, "windows-latest"), windows);
        assert_eq!(
            with_runner(&windows.replace('\n', "\r\n"), "ubuntu-latest"),
            SHOPFRONTS_YML.replace('\n', "\r\n")
        );

        // An expression is the repository's own way of choosing: left alone.
        let chosen = SHOPFRONTS_YML.replace("runs-on: ubuntu-latest", "runs-on: ${{ needs.plan.outputs.os }}");
        assert_eq!(runner_of(&chosen), None);
        assert_eq!(with_runner(&chosen, "windows-latest"), chosen);
        assert_eq!(runner_of("jobs:\n  build:\n    runs-on: x\n"), None);
    }
}
