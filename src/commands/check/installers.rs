//! `installers`: the installers fetch this repository's releases, ask for the
//! newest one the way that never runs out, and suggest the crate it publishes.
//!
//! An installer is a shopfront too - the line the README tells a stranger to
//! paste. One copied from a sibling and left pointing at the sibling installs
//! the wrong program; one asking `api.github.com` for the newest tag works
//! until sixty anonymous questions an hour are spent on a shared address; one
//! suggesting `cargo install` of a name the repository does not publish
//! suggests a command that fails (kasl suggested `kasl` while publishing
//! `kasl-cli`). One asking for an archive the release never builds fails on
//! that machine only - kasl's asked for `unknown-linux-musl` while releases
//! were `unknown-linux-gnu` - so with a `release.toml` furca's engine holds
//! every target the installers ask for to the files of the release page.

use regex::Regex;

use super::product::{Kind, Product};
use crate::commands::doctor::{Finding, Outcome, Repo, plural};

const INSTALLERS: &[&str] = &["tools/install.sh", "tools/install.ps1", "install.sh", "install.ps1"];

pub fn check(repo: &Repo, product: &Product) -> Outcome {
    let present: Vec<&str> = INSTALLERS.iter().copied().filter(|i| repo.has_file(i)).collect();
    if present.is_empty() {
        return Outcome::Skip("no installers".to_string());
    }
    let crates: Vec<&str> = product
        .manifests
        .iter()
        .filter(|m| m.kind == Kind::Cargo)
        .filter_map(|m| m.name.as_deref())
        .collect();
    let cargo_install = Regex::new(r"cargo\s+install\s+(?:--locked\s+|--force\s+|-f\s+)*([A-Za-z0-9_-]+)").expect("a valid pattern");
    let mut findings = Vec::new();
    for installer in &present {
        let text = repo.read_text(installer).unwrap_or_default();
        match &product.github {
            Some(slug) if !text.contains(slug.as_str()) => findings.push(
                Finding::fail(format!("{installer} does not name {slug}, the repository its releases come from"))
                    .fix(format!("fetch from https://github.com/{slug}/releases")),
            ),
            _ => {}
        }
        if text.contains("api.github.com") {
            findings.push(Finding::fail(format!("{installer} asks api.github.com for the newest tag")).fix(
                "read it from the redirect of https://github.com/<owner>/<name>/releases/latest: the API answers sixty anonymous questions an hour per address",
            ));
        }
        if installer.ends_with(".ps1") {
            findings.extend(unpacking(installer, &text));
        }
        for captures in cargo_install.captures_iter(&text) {
            let name = &captures[1];
            if !name.starts_with('-') && !crates.contains(&name) {
                findings.push(
                    Finding::fail(format!("{installer} suggests `cargo install {name}`, and no crate here is called that")).fix(match crates.first() {
                        Some(first) => format!("suggest the crate the repository publishes, such as `{first}`"),
                        None => "suggest a way of installing that exists".to_string(),
                    }),
                );
            }
        }
    }
    // The engine's own reading: every target an installer asks for is a file
    // the release page will carry, by release.toml's `[page] assets`.
    let held = super::release::installers(repo);
    let to_the_page = held.as_ref().is_some_and(Vec::is_empty);
    findings.extend(held.unwrap_or_default());
    let slug = product.github.as_deref().map_or(String::new(), |s| format!(" from {s}"));
    Outcome::from_findings(findings, || {
        let page = if to_the_page { ", for files the release page carries" } else { "" };
        format!(
            "{} fetch releases{slug} by the redirect{page}",
            plural(present.len(), "installer", "installers")
        )
    })
}

/// How a Windows installer unpacks the release: with tar by its full path,
/// and looking at whether it worked.
///
/// `Expand-Archive` is the obvious way, and it stopped a release: Windows
/// PowerShell started from PowerShell 7 inherits its module path, loads that
/// Archive module, and the cmdlet fails on an overload .NET Framework lacks.
/// Windows has carried bsdtar, which reads a zip, since 10 1803 - but a bare
/// `tar` is whichever one comes first on the PATH, Git's included, and that
/// one does not. A tar that failed and went unnoticed leaves the installer
/// copying a program that is not there.
fn unpacking(installer: &str, text: &str) -> Vec<Finding> {
    let code: Vec<&str> = text.lines().map(str::trim).filter(|l| !l.starts_with('#')).collect();
    let full_path = Regex::new(r"(?i)system32[\\/]+tar\.exe").expect("a valid pattern");
    let by_name = Regex::new(r"(?i)(?:^|[\s&|;(])tar(?:\.exe)?\s+-").expect("a valid pattern");
    let recipe = r#"unpack with tar by its full path and stop when it fails: `& (Join-Path $env:SystemRoot "System32\tar.exe") -xf $zip -C $dir` and then `if ($LASTEXITCODE -ne 0) { throw "tar could not unpack $zip" }`"#;
    let mut findings = Vec::new();
    if code.iter().any(|l| l.to_ascii_lowercase().contains("expand-archive")) {
        findings.push(
            Finding::fail(format!(
                "{installer} unpacks with Expand-Archive, which fails in Windows PowerShell started from PowerShell 7"
            ))
            .fix(recipe),
        );
    }
    if code.iter().any(|l| by_name.is_match(l) && !full_path.is_match(l)) {
        findings.push(Finding::fail(format!("{installer} runs `tar` by name, which is whichever tar comes first on the PATH")).fix(recipe));
    }
    if let Some(at) = code.iter().position(|l| full_path.is_match(l))
        && !code[at..].iter().any(|l| l.contains("$LASTEXITCODE"))
    {
        findings.push(
            Finding::fail(format!(
                "{installer} never looks at tar's exit code, so a failed unpack goes on to install nothing"
            ))
            .fix(recipe),
        );
    }
    findings
}

#[cfg(test)]
mod tests {
    use super::*;

    fn said(text: &str) -> Vec<String> {
        unpacking("tools/install.ps1", text).into_iter().map(|f| f.what).collect()
    }

    #[test]
    fn tar_by_its_full_path_with_its_exit_code_looked_at_passes() {
        let text = "# not Expand-Archive: it fails under PowerShell 7\n& (Join-Path $env:SystemRoot \"System32\\tar.exe\") -xf $zip -C $tmp\nif ($LASTEXITCODE -ne 0) { throw \"no\" }\n";
        assert!(said(text).is_empty(), "{:?}", said(text));
    }

    #[test]
    fn each_way_of_getting_it_wrong_is_named() {
        assert!(said("Expand-Archive $zip -DestinationPath $tmp\n")[0].contains("Expand-Archive"));
        assert!(said("tar -xf $zip -C $tmp\nif ($LASTEXITCODE) { throw }\n")[0].contains("by name"));
        assert!(said("& tar.exe -xf $zip\n")[0].contains("by name"));
        assert!(said("& \"$env:SystemRoot\\System32\\tar.exe\" -xf $zip -C $tmp\n")[0].contains("exit code"));
    }

    #[test]
    fn an_installer_that_unpacks_nothing_has_nothing_to_say() {
        assert!(said("Invoke-WebRequest $url -OutFile $exe\n").is_empty());
    }
}
