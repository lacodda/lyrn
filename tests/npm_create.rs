//! create-lyrn, the package `npm create lyrn` runs, laid out the way npm
//! installs it: beside the lyrn package it depends on, whose launcher it runs
//! with `new` in front of what it was given.

use std::path::{Path, PathBuf};
use std::process::Command;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn json(path: &str) -> serde_json::Value {
    serde_json::from_str(&std::fs::read_to_string(repo_root().join(path)).unwrap()).unwrap()
}

/// create-lyrn is released with lyrn: the same number, an exact pin on the
/// wrapper of that number, the same words on its npm page, and npm asked for
/// it once the release is out.
///
/// The pin is written `npm:lyrn@X.Y.Z` rather than `X.Y.Z`: the release moves
/// a manifest's own `version` and every `lyrn@X.Y.Z` in a text, but not a
/// bare number under `dependencies`, which it leaves as someone else's. npm
/// installs the alias as `node_modules/lyrn` all the same.
#[test]
fn create_lyrn_moves_with_the_wrapper_it_runs() {
    let create = json("npm/create/package.json");
    let wrapper = json("npm/package.json");
    let version = env!("CARGO_PKG_VERSION");
    assert_eq!(create["name"], "create-lyrn");
    assert_eq!(create["version"], version, "npm/create/package.json");
    assert_eq!(
        create["dependencies"]["lyrn"],
        format!("npm:lyrn@{version}"),
        "create-lyrn runs a lyrn of another version, or names it so the release cannot move it"
    );
    assert_eq!(create["description"], wrapper["description"]);
    assert_eq!(create["bin"]["create-lyrn"], "index.js");

    let release: toml::Table = toml::from_str(&std::fs::read_to_string(repo_root().join("release.toml")).unwrap()).unwrap();
    let moved = release["project"]["manifests"].as_array().unwrap();
    assert!(
        moved.iter().any(|m| m.as_str() == Some("npm/create/package.json")),
        "release.toml does not move create-lyrn's version"
    );
    let checked = release["package"].as_array().unwrap();
    assert!(
        checked
            .iter()
            .any(|p| p["registry"].as_str() == Some("npm") && p["name"].as_str() == Some("create-lyrn")),
        "release.toml does not ask npm for create-lyrn after a release"
    );
}

fn copy(from: &Path, to: &Path) {
    std::fs::create_dir_all(to.parent().unwrap()).unwrap();
    std::fs::copy(from, to).unwrap();
}

/// `npm create lyrn@latest -- --help` is `lyrn new --help`: the arguments
/// reach lyrn behind `new`, through the lyrn package's own launcher.
#[test]
fn create_lyrn_is_lyrn_new() {
    if Command::new("node").arg("--version").output().is_err() {
        panic!("node is not installed; create-lyrn cannot be tested without it");
    }
    let dir = tempfile::tempdir().unwrap();
    let modules = dir.path().join("node_modules");
    let npm = repo_root().join("npm");
    for file in ["package.json", "run.js", "download.js"] {
        copy(&npm.join(file), &modules.join("lyrn").join(file));
    }
    // Where the launcher looks for the binary it would otherwise download.
    let exe = format!("lyrn{}", std::env::consts::EXE_SUFFIX);
    copy(Path::new(env!("CARGO_BIN_EXE_lyrn")), &modules.join("lyrn").join(&exe));
    for file in ["package.json", "index.js"] {
        copy(&npm.join("create").join(file), &modules.join("create-lyrn").join(file));
    }

    // The binary was just written: on Linux, another test's fork may still
    // hold it open, and starting it then fails with ETXTBSY. That flake, and
    // only it, is tried again.
    let (out, said) = (0..5)
        .map(|_| {
            let out = Command::new("node")
                .arg(modules.join("create-lyrn").join("index.js"))
                .arg("--help")
                .env("LYRN_HOME", concat!(env!("CARGO_TARGET_TMPDIR"), "/empty-lyrn-home"))
                .output()
                .unwrap();
            let said = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
            (out, said)
        })
        .find(|(_, said)| {
            let busy = said.contains("ETXTBSY");
            if busy {
                std::thread::sleep(std::time::Duration::from_millis(200));
            }
            !busy
        })
        .expect("the binary stayed busy");
    assert!(out.status.success(), "{said}");
    assert!(said.contains("Create a new project in a directory of its own"), "not lyrn new's help:\n{said}");
    assert!(said.contains(" new "), "{said}");
}
