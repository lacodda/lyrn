//! `self-update`, run against releases served from this machine: which version
//! each channel offers, and what the command says to run.

use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;

use assert_cmd::Command;
use predicates::prelude::*;

/// Serves a project whose latest finished version is 90.0.0, with `channels`
/// as the `channels.json` on its page, and gives the address of its releases.
fn releases(channels: Option<&'static str>) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}/releases", listener.local_addr().unwrap());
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
            let (status, body) = match (request.split_whitespace().nth(1), channels) {
                (Some("/releases/latest"), _) => ("302 Found\r\nLocation: /releases/tag/v90.0.0", ""),
                // GitHub sends whoever asks for a file to where it lies.
                (Some("/releases/latest/download/channels.json"), Some(_)) => ("302 Found\r\nLocation: /file", ""),
                (Some("/file"), Some(channels)) => ("200 OK", channels),
                _ => ("404 Not Found", ""),
            };
            let length = body.len();
            let _ = write!(stream, "HTTP/1.1 {status}\r\nContent-Length: {length}\r\nConnection: close\r\n\r\n{body}");
        }
    });
    address
}

const CHANNELS: &str =
    r#"{"format":1,"channels":{"stable":{"version":"90.0.0"},"alpha":{"version":"91.0.0-alpha.2"}}}"#;

fn self_update(releases: &str, args: &[&str]) -> assert_cmd::assert::Assert {
    Command::cargo_bin(env!("CARGO_PKG_NAME"))
        .unwrap()
        .arg("self-update")
        .args(args)
        .env("{{ env_prefix }}_RELEASES_URL", releases)
        .env("NO_PROXY", "127.0.0.1")
        .assert()
        .success()
}

#[test]
fn a_finished_version_is_offered_finished_ones() {
    let said = self_update(&releases(Some(CHANNELS)), &[]);
    let newest = predicate::str::contains("A newer release is available: v90.0.0");
    said.stdout(newest.and(predicate::str::contains("alpha").not()).and(predicate::str::contains("tools/install.")));
}

/// An early build is installed by its name: the installers bring the latest
/// finished version by themselves.
#[test]
fn whoever_asks_for_the_alpha_is_offered_it_by_name() {
    let said = self_update(&releases(Some(CHANNELS)), &["--channel", "alpha"]);
    let newest = predicate::str::contains("A newer release is available: v91.0.0-alpha.2");
    said.stdout(newest.and(predicate::str::is_match("(?m)^  .*v91\\.0\\.0-alpha\\.2").unwrap()));
}

/// A project without early builds may have no list of channels at all.
#[test]
fn without_a_list_the_alpha_offers_the_finished_version() {
    self_update(&releases(None), &["--channel", "alpha"]).stdout(predicate::str::contains("v90.0.0"));
}

#[test]
fn being_offline_is_no_failure() {
    // A port nobody listens on: bound, read and let go.
    let gone = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap();
    let said = self_update(&format!("http://{gone}/releases"), &["--channel", "alpha"]);
    said.stdout(predicate::str::contains("Cannot tell what the latest release is"));
}
