//! The installers, held to what the line learned about them the hard way.
//!
//! They only ever run on somebody else's machine, after a release, so a
//! mistake in them arrives as a confused user rather than a failed build. Each
//! test here is a mistake one of the line's tools shipped once - and the last
//! one runs the installer for this machine against a release served from it.

use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex};

/// The repository's root: the nearest directory above this crate holding the
/// installers. A crate in a workspace sits two levels below it.
fn root() -> PathBuf {
    let crate_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    crate_dir
        .ancestors()
        .find(|dir| dir.join("tools").join("install.sh").is_file())
        .unwrap_or_else(|| panic!("no tools/install.sh in or above {}", crate_dir.display()))
        .to_path_buf()
}

fn read(installer: &str) -> String {
    let path = root().join("tools").join(installer);
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("cannot read {}: {e}", path.display()))
}

/// An installer without its comment lines: the comments explaining a rule
/// name what the rule forbids.
fn code(installer: &str) -> String {
    read(installer).lines().map(str::trim).filter(|line| !line.starts_with('#')).collect::<Vec<_>>().join("\n")
}

/// The prefix of the installers' environment: `DEMO_TOOL` for `demo-tool`.
fn env_prefix() -> String {
    env!("CARGO_PKG_NAME").to_ascii_uppercase().replace('-', "_")
}

/// Git Bash, MSYS2 and Cygwin all run a `sh` script on Windows. Without a case
/// of its own for them the script answers "no prebuilt binary for
/// MINGW64_NT-...", which reads as "there is no Windows build" - when there is
/// one, installed by the other script.
///
/// Run rather than read: a case that exists but sits below the catch-all
/// would satisfy a search of the text and never match. `uname` is replaced by
/// a shell function, so nothing executable is written for the test to run.
#[cfg(unix)]
#[test]
fn the_unix_installer_sends_windows_shells_to_powershell() {
    let installer = root().join("tools").join("install.sh");
    for system in ["MINGW64_NT-10.0-26200", "MSYS_NT-10.0-26200", "CYGWIN_NT-10.0-26200"] {
        let script = ["uname() { case \"$1\" in -s) echo ", system, " ;; *) echo x86_64 ;; esac; }; . \"$0\""].concat();
        let output =
            std::process::Command::new("sh").args(["-c", &script]).arg(&installer).output().expect("cannot run sh");
        let said = String::from_utf8_lossy(&output.stderr);
        assert!(!output.status.success(), "on {system}, install.sh went on as if it could install");
        assert!(said.contains("install.ps1"), "on {system}, install.sh does not send the user to install.ps1:\n{said}");
        assert!(!said.contains("No prebuilt binary"), "on {system}, install.sh says there is no build:\n{said}");
    }
}

/// The fallback an installer suggests has to work: `cargo install` with a
/// name that is not the crate's fails, and a suggestion that fails is worse
/// than none. kasl suggested `kasl` while publishing `kasl-cli`.
#[test]
fn the_installers_suggest_the_crate_that_is_published() {
    let name = env!("CARGO_PKG_NAME");
    for installer in ["install.sh", "install.ps1"] {
        for (number, line) in read(installer).lines().enumerate() {
            let Some(at) = line.find("cargo install ") else { continue };
            let named = line[at + "cargo install ".len()..]
                .split_whitespace()
                .next()
                .unwrap_or("")
                .trim_matches(|c: char| !c.is_ascii_alphanumeric() && c != '-' && c != '_');
            assert_eq!(
                named,
                name,
                "{installer} line {} suggests `cargo install {named}`, but the crate is `{name}`",
                number + 1
            );
        }
    }
}

/// The Windows installer adds itself to the user PATH, which is almost always
/// an expandable string: entries like `%JAVA_HOME%\bin` are stored unexpanded.
/// `[Environment]::SetEnvironmentVariable` writes it back as a plain string,
/// and every such entry becomes literal text - one installer of the line did.
/// Comments are left out of the search: the one explaining this names the call.
#[test]
fn the_windows_installer_keeps_the_path_expandable() {
    let code = code("install.ps1");
    assert!(
        !code.contains("SetEnvironmentVariable"),
        "install.ps1 calls SetEnvironmentVariable, which turns the PATH into a plain string"
    );
    assert!(
        code.contains("DoNotExpandEnvironmentNames") && code.contains("ExpandString"),
        "install.ps1 has to read the PATH unexpanded and write it back as an expandable string"
    );
}

/// `<APP>_NO_PATH` leaves the PATH alone. The release check that proves an
/// installer works installs into a scratch directory, and an installer that
/// edits the PATH anyway leaves that directory on the user's PATH for good.
/// The flag has to be read before the first edit, not after it.
#[test]
fn the_installers_leave_the_path_alone_when_asked() {
    let flag = format!("{}_NO_PATH", env_prefix());

    let ps1 = code("install.ps1");
    let read_at = ps1.find(&format!("$env:{flag}")).unwrap_or_else(|| panic!("install.ps1 never reads {flag}"));
    let edit_at = ps1.find("OpenSubKey(\"Environment\"").expect("install.ps1 edits the user PATH");
    assert!(read_at < edit_at, "install.ps1 reads {flag} only after it has edited the PATH");

    let sh = code("install.sh");
    let read_at = sh.find(&flag).unwrap_or_else(|| panic!("install.sh never reads {flag}"));
    let note_at = sh.find("to your PATH").expect("install.sh says where the program went");
    assert!(read_at < note_at, "install.sh reads {flag} only after it has talked about the PATH");
}

/// Windows will not overwrite a program that is running, but it will rename
/// it. An installer that writes over the old exe fails exactly when it is
/// needed most: updating a program from inside itself, or while it serves.
#[test]
fn the_windows_installer_moves_a_running_program_aside() {
    let ps1 = code("install.ps1");
    let aside = ps1.find("Move-Item $target").expect("install.ps1 never moves the installed program aside");
    let into_place = ps1.find("Move-Item $new $target").expect("install.ps1 never moves the new program into place");
    assert!(aside < into_place, "install.ps1 moves the old program aside only after writing over it");
    assert!(ps1.contains(".exe.old-*"), "install.ps1 never cleans up the programs it moved aside");
}

/// The release served here: one tag, whose page answers and whose one file is
/// the archive the installer for this machine asks for.
const TAG: &str = "v1.2.3";

/// The target of the archive the installer for this machine downloads, or
/// `None` where no build is released - which the installer has to say too.
/// Windows takes the x86_64 build whatever the processor: it runs under
/// emulation on Arm.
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

/// The release archive for `target`, packed the way the release workflow
/// packs it - a directory named for the release, the program inside - by the
/// tar of the system: a zip on Windows, a gzipped tarball elsewhere.
fn pack(dir: &Path, name: &str, target: &str, program: &[u8]) -> (String, Vec<u8>) {
    let folder = format!("{name}-{TAG}-{target}");
    let exe = if cfg!(windows) { format!("{name}.exe") } else { name.to_string() };
    std::fs::create_dir_all(dir.join(&folder)).unwrap();
    std::fs::write(dir.join(&folder).join(exe), program).unwrap();
    let (file, tar, compress) = if cfg!(windows) {
        let system = std::env::var_os("SystemRoot").expect("Windows says where it lives");
        (format!("{folder}.zip"), PathBuf::from(system).join("System32").join("tar.exe"), "-a")
    } else {
        (format!("{folder}.tar.gz"), PathBuf::from("tar"), "-z")
    };
    let status =
        Command::new(tar).current_dir(dir).args([compress, "-cf", file.as_str(), folder.as_str()]).status().unwrap();
    assert!(status.success(), "tar could not pack {file}");
    let bytes = std::fs::read(dir.join(&file)).unwrap();
    (file, bytes)
}

/// Serves a release the way GitHub does, from this machine: `/latest`
/// redirects to the tag's page, and the tag's one file downloads. Returns the
/// address of the releases and every path asked for, in order.
fn serve(file: String, archive: Vec<u8>) -> (String, Arc<Mutex<Vec<String>>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let releases = format!("http://{}/releases", listener.local_addr().unwrap());
    let asked = Arc::new(Mutex::new(Vec::new()));
    let log = Arc::clone(&asked);
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { continue };
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut request = String::new();
            if reader.read_line(&mut request).is_err() {
                continue;
            }
            // The headers, up to the blank line; nothing here sends a body.
            let mut header = String::new();
            while reader.read_line(&mut header).is_ok_and(|read| read > 2) {
                header.clear();
            }
            let mut words = request.split_whitespace();
            let method = words.next().unwrap_or_default().to_string();
            let path = words.next().unwrap_or_default().to_string();
            log.lock().unwrap().push(path.clone());
            let (status, location, body) = if path == "/releases/latest" {
                ("302 Found", Some(format!("/releases/tag/{TAG}")), Vec::new())
            } else if path == format!("/releases/tag/{TAG}") {
                ("200 OK", None, b"the page of the release".to_vec())
            } else if path == format!("/releases/download/{TAG}/{file}") {
                ("200 OK", None, archive.clone())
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
    (releases, asked)
}

/// This machine's installer, run against a release that carries `program`:
/// what it left in `installed`, what it said and whether it went well, and
/// every path it asked for.
fn install(program: &[u8], target: &str, installed: &Path) -> (bool, String, Vec<String>) {
    let name = env!("CARGO_PKG_NAME");
    let prefix = env_prefix();
    let dir = tempfile::tempdir().unwrap();
    let (file, archive) = pack(dir.path(), name, target, program);
    let (releases, asked) = serve(file, archive);
    let mut installer = if cfg!(windows) {
        // Windows PowerShell, which every Windows has: the oldest shell a
        // stranger pastes the line into.
        let mut command = Command::new("powershell");
        command.args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-File"]);
        command.arg(root().join("tools").join("install.ps1"));
        command
    } else {
        let mut command = Command::new("sh");
        command.arg(root().join("tools").join("install.sh"));
        command
    };
    let out = installer
        .env(format!("{prefix}_RELEASES_URL"), &releases)
        .env(format!("{prefix}_INSTALL_DIR"), installed)
        .env(format!("{prefix}_NO_PATH"), "1")
        .env_remove(format!("{prefix}_VERSION"))
        .output()
        .expect("cannot run the installer");
    let said = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    let asked = asked.lock().unwrap().clone();
    (out.status.success(), said, asked)
}

/// Where the installer puts the program.
fn exe_in(installed: &Path) -> PathBuf {
    let name = env!("CARGO_PKG_NAME");
    installed.join(if cfg!(windows) { format!("{name}.exe") } else { name.to_string() })
}

/// The installer for this machine, run against a release served from it: it
/// reads the newest tag from the redirect, downloads that tag's archive,
/// unpacks it and puts the program where it was told to. Reading a script
/// proves what it says; only running it proves that a quoting slip, a changed
/// URL or an unpacker that fails on this system is not in it - here, on every
/// system the release builds for, rather than on a stranger's after a release.
#[test]
fn the_installer_installs_the_release_it_is_pointed_at() {
    let Some(target) = this_target() else {
        // No build is released for this machine: the installer says so, and
        // points at a way that works, rather than downloading nothing.
        let out = Command::new("sh").arg(root().join("tools").join("install.sh")).output().expect("cannot run sh");
        let said = String::from_utf8_lossy(&out.stderr);
        assert!(!out.status.success() && said.contains("cargo install"), "{said}");
        return;
    };
    let dir = tempfile::tempdir().unwrap();
    // The program itself: the installer starts what it brought.
    let program = std::fs::read(env!(concat!("CARGO_BIN_EXE_", env!("CARGO_PKG_NAME")))).unwrap();
    let (well, said, asked) = install(&program, target, dir.path());
    assert!(well, "the installer failed:\n{said}");

    let exe = exe_in(dir.path());
    let got = std::fs::read(&exe).unwrap_or_default();
    assert!(got == program, "{} is not the program the release carries:\n{said}", exe.display());
    assert!(said.contains(TAG), "the installer never named the release it installed:\n{said}");
    assert_eq!(
        asked.first().map(String::as_str),
        Some("/releases/latest"),
        "the newest tag was not read from the redirect of /releases/latest: {asked:?}"
    );
}

/// A release that does not start on this machine - built against a newer C
/// library, for another processor - is told as that, and the program that was
/// there goes on working. "Installed" and a program that does not run is the
/// worst first minute there is.
#[test]
fn a_program_that_does_not_start_takes_nothing_s_place() {
    let Some(target) = this_target() else { return };
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(exe_in(dir.path()), "the program that was there").unwrap();
    let (well, said, _) = install(b"#!/bin/sh\nexit 1\n", target, dir.path());
    assert!(!well && said.contains("does not start on this system"), "{said}");
    assert!(!said.contains("Installed"), "{said}");
    let left: Vec<PathBuf> = std::fs::read_dir(dir.path()).unwrap().map(|entry| entry.unwrap().path()).collect();
    assert_eq!(left, [exe_in(dir.path())], "{said}");
    assert_eq!(std::fs::read_to_string(&left[0]).unwrap(), "the program that was there");
}
