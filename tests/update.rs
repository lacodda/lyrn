//! `lyrn update` against a release served from this machine: GitHub's
//! redirect to the newest tag, the installer of that tag read raw, and the
//! archive it downloads - with lyrn's own tools/install.ps1 and install.sh,
//! so the installers an update runs are the ones this commit ships.

use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::{Arc, Mutex};

/// A release newer than any lyrn.
const TAG: &str = "v99.0.0";

/// The target of the archive this machine's installer asks for; `None` where
/// lyrn releases no build.
fn this_target() -> Option<&'static str> {
    if cfg!(windows) {
        return Some("x86_64-pc-windows-msvc");
    }
    match (std::env::consts::OS, std::env::consts::ARCH) {
        ("linux", "x86_64") => Some("x86_64-unknown-linux-musl"),
        ("macos", "aarch64") => Some("aarch64-apple-darwin"),
        _ => None,
    }
}

fn exe() -> String {
    format!("lyrn{}", std::env::consts::EXE_SUFFIX)
}

/// The release archive for `target`, packed as release.yml packs it - a
/// directory named for the release with the program inside - by the system's
/// tar: a zip on Windows, a gzipped tarball elsewhere.
fn pack(dir: &Path, target: &str, program: &[u8]) -> (String, Vec<u8>) {
    let folder = format!("lyrn-{TAG}-{target}");
    fs_write_program(&dir.join(&folder).join(exe()), program);
    let (file, tar, compress) = if cfg!(windows) {
        let system = std::env::var_os("SystemRoot").expect("Windows says where it lives");
        (format!("{folder}.zip"), PathBuf::from(system).join("System32").join("tar.exe"), "-a")
    } else {
        (format!("{folder}.tar.gz"), PathBuf::from("tar"), "-z")
    };
    let status = Command::new(tar).current_dir(dir).args([compress, "-cf", &file, &folder]).status().unwrap();
    assert!(status.success(), "tar could not pack {file}");
    let bytes = std::fs::read(dir.join(&file)).unwrap();
    (file, bytes)
}

fn fs_write_program(path: &Path, program: &[u8]) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, program).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
}

/// GitHub as lyrn and its installers ask it: `/releases/latest` redirects to
/// the newest tag's page, the installers are read raw at a tag, and the
/// tag's archive downloads. Returns the address and every path asked for.
fn serve(newest: &'static str, archive: Option<(String, Vec<u8>)>) -> (String, Arc<Mutex<Vec<String>>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    let asked = Arc::new(Mutex::new(Vec::new()));
    let log = Arc::clone(&asked);
    let tools = Path::new(env!("CARGO_MANIFEST_DIR")).join("tools");
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { continue };
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut request = String::new();
            if reader.read_line(&mut request).is_err() {
                continue;
            }
            let mut header = String::new();
            while reader.read_line(&mut header).is_ok_and(|read| read > 2) {
                header.clear();
            }
            let mut words = request.split_whitespace();
            let method = words.next().unwrap_or_default().to_string();
            let path = words.next().unwrap_or_default().to_string();
            log.lock().unwrap().push(path.clone());
            let installer = path.strip_prefix(&format!("/lacodda/lyrn/{newest}/tools/")).map(|name| tools.join(name));
            let (status, location, body) = if path == "/lacodda/lyrn/releases/latest" {
                ("302 Found", Some(format!("/lacodda/lyrn/releases/tag/{newest}")), Vec::new())
            } else if let Some(file) = installer.filter(|f| f.is_file()) {
                ("200 OK", None, std::fs::read(file).unwrap())
            } else if let Some((_, bytes)) = archive
                .as_ref()
                .filter(|(name, _)| path == format!("/lacodda/lyrn/releases/download/{newest}/{name}"))
            {
                ("200 OK", None, bytes.clone())
            } else {
                ("404 Not Found", None, Vec::new())
            };
            let mut head = format!("HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n", body.len());
            if let Some(location) = location {
                head.push_str(&format!("Location: {location}\r\n"));
            }
            head.push_str("\r\n");
            let _ = stream.write_all(head.as_bytes());
            if method != "HEAD" {
                let _ = stream.write_all(&body);
            }
        }
    });
    (address, asked)
}

/// `program update` against the served GitHub. A program just written can be
/// refused on Linux with "Text file busy" while another test's fork still
/// holds it open: that flake, and only it, is tried again.
fn update(program: &Path, github: &str) -> Output {
    for _ in 0..5 {
        match Command::new(program)
            .arg("update")
            .env("LYRN_GITHUB_GIT", github)
            .env("LYRN_GITHUB_RAW", github)
            .env("LYRN_HOME", concat!(env!("CARGO_TARGET_TMPDIR"), "/empty-lyrn-home"))
            .env_remove("CARGO_HOME")
            .output()
        {
            Err(e) if e.to_string().contains("Text file busy") => std::thread::sleep(std::time::Duration::from_millis(200)),
            other => return other.unwrap(),
        }
    }
    panic!("{} stayed busy", program.display());
}

fn said(out: &Output) -> String {
    format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr))
}

/// This lyrn, copied to `dir` under `place`: somewhere that is not a build of
/// the source.
fn copy_of_lyrn(dir: &Path, place: &str) -> PathBuf {
    let program = dir.join(place).join(exe());
    fs_write_program(&program, &std::fs::read(env!("CARGO_BIN_EXE_lyrn")).unwrap());
    program
}

#[test]
fn the_newest_release_is_left_as_it_is() {
    let current: &'static str = concat!("v", env!("CARGO_PKG_VERSION"));
    let (github, asked) = serve(current, None);
    let out = update(Path::new(env!("CARGO_BIN_EXE_lyrn")), &github);
    assert!(out.status.success(), "{}", said(&out));
    assert!(
        said(&out).contains(&format!("lyrn {} is the newest release", env!("CARGO_PKG_VERSION"))),
        "{}",
        said(&out)
    );
    assert_eq!(
        *asked.lock().unwrap(),
        ["/lacodda/lyrn/releases/latest"],
        "it asked for more than the newest tag"
    );
}

#[test]
fn a_build_of_the_source_is_the_source_s_to_move_on() {
    let (github, asked) = serve(TAG, None);
    let out = update(Path::new(env!("CARGO_BIN_EXE_lyrn")), &github);
    assert!(!out.status.success(), "{}", said(&out));
    assert!(said(&out).contains("a build of its source"), "{}", said(&out));
    assert_eq!(asked.lock().unwrap().len(), 1, "it went on to install over a build");
}

#[test]
fn a_package_manager_s_lyrn_is_left_to_the_package_manager() {
    let dir = tempfile::tempdir().unwrap();
    let program = copy_of_lyrn(dir.path(), "scoop/apps/lyrn/current");
    let before = std::fs::read(&program).unwrap();
    let (github, asked) = serve(TAG, None);
    let out = update(&program, &github);
    assert!(!out.status.success(), "{}", said(&out));
    assert!(said(&out).contains("`scoop update lyrn`"), "{}", said(&out));
    assert_eq!(std::fs::read(&program).unwrap(), before, "the lyrn Scoop installed was changed");
    assert_eq!(asked.lock().unwrap().len(), 1, "it went on to install behind Scoop's back");
}

/// The installer of the newest tag runs into the directory lyrn runs from,
/// and what it put there has to say it is that release: here it is the same
/// lyrn again, which says the version it was built as, and the update says so
/// rather than reporting success.
#[test]
fn the_installer_s_lyrn_is_updated_by_the_installer_of_the_newest_release() {
    let Some(target) = this_target() else { return };
    let dir = tempfile::tempdir().unwrap();
    let program = copy_of_lyrn(dir.path(), "bin");
    let release = tempfile::tempdir().unwrap();
    let archive = pack(release.path(), target, &std::fs::read(env!("CARGO_BIN_EXE_lyrn")).unwrap());
    let file = archive.0.clone();
    let (github, asked) = serve(TAG, Some(archive));
    let out = update(&program, &github);
    let text = said(&out);
    assert!(!out.status.success(), "{text}");
    assert!(
        text.contains(&format!("says `lyrn {}`", env!("CARGO_PKG_VERSION"))),
        "the update took the installer's word:\n{text}"
    );
    let asked = asked.lock().unwrap().clone();
    let installer = if cfg!(windows) { "install.ps1" } else { "install.sh" };
    assert!(asked.contains(&format!("/lacodda/lyrn/{TAG}/tools/{installer}")), "{asked:?}");
    assert!(asked.contains(&format!("/lacodda/lyrn/releases/download/{TAG}/{file}")), "{asked:?}\n{text}");
    assert!(dir.path().join("bin").join(exe()).is_file(), "{text}");
}

/// A release that does not start on this machine is told as that, and the
/// lyrn that was there stays: `Installed` about a program that does not run
/// is what lyrn's own Linux build said on Ubuntu 22.04.
#[test]
fn a_release_that_does_not_start_leaves_the_lyrn_that_was_there() {
    let Some(target) = this_target() else { return };
    let dir = tempfile::tempdir().unwrap();
    let program = copy_of_lyrn(dir.path(), "bin");
    let release = tempfile::tempdir().unwrap();
    let archive = pack(release.path(), target, b"#!/bin/sh\nexit 1\n");
    let (github, _) = serve(TAG, Some(archive));
    let out = update(&program, &github);
    let text = said(&out);
    assert!(!out.status.success(), "{text}");
    assert!(text.contains("does not start on this system"), "{text}");
    let left: Vec<_> = std::fs::read_dir(dir.path().join("bin")).unwrap().map(|e| e.unwrap().file_name()).collect();
    assert_eq!(left, [std::ffi::OsString::from(exe())], "{text}");
    assert_eq!(std::fs::read(&program).unwrap(), std::fs::read(env!("CARGO_BIN_EXE_lyrn")).unwrap());
}

/// Where a script can stand in for the program, the whole way: the release
/// installed, and the lyrn now in the directory saying it is the newest.
#[cfg(unix)]
#[test]
fn an_update_ends_with_the_newest_lyrn_in_place() {
    let Some(target) = this_target() else { return };
    let dir = tempfile::tempdir().unwrap();
    let program = copy_of_lyrn(dir.path(), "bin");
    let release = tempfile::tempdir().unwrap();
    let archive = pack(release.path(), target, b"#!/bin/sh\necho 'lyrn 99.0.0'\n");
    let (github, _) = serve(TAG, Some(archive));
    let out = update(&program, &github);
    let text = said(&out);
    assert!(out.status.success(), "{text}");
    assert!(text.contains(&format!("Updated lyrn {} to 99.0.0", env!("CARGO_PKG_VERSION"))), "{text}");
    let installed = std::fs::read_to_string(dir.path().join("bin/lyrn")).unwrap();
    assert!(installed.contains("lyrn 99.0.0"), "{installed}");
}
