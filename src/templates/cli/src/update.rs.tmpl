//! Finding out whether a newer release exists.
//!
//! There are two channels. The stable one is what everybody gets. The alpha is
//! early builds of the next major version - `2.0.0-alpha.3` - for whoever asked
//! for them, and a finished version when that is the newer one. Which of them
//! somebody follows is written down nowhere: an early build goes on with the
//! early builds, a finished version with the finished ones, and
//! `self-update --channel` is the way from one to the other.

use std::time::Duration;

use anyhow::{Context, Result};
use reqwest::{blocking::Client, redirect::Policy};
use semver::Version;

const REPO: &str = "{{ repo }}";
const TIMEOUT: Duration = Duration::from_secs(10);

/// Which releases to look among.
#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub enum Channel {
    /// Finished versions
    Stable,
    /// Early builds of the next major version as well, whichever is newer
    Alpha,
}

impl Channel {
    /// The channel a version came from.
    pub fn of(version: &Version) -> Channel {
        if version.pre.is_empty() { Channel::Stable } else { Channel::Alpha }
    }
}

/// Where the releases are; the installers read the same variable. Another
/// place is a mirror, or the test that serves a release of its own.
fn releases() -> String {
    std::env::var("{{ env_prefix }}_RELEASES_URL").unwrap_or_else(|_| format!("https://github.com/{REPO}/releases"))
}

fn client(redirects: Policy) -> Result<Client> {
    Client::builder()
        .redirect(redirects)
        .timeout(TIMEOUT)
        .user_agent(concat!(env!("CARGO_PKG_NAME"), "/", env!("CARGO_PKG_VERSION")))
        .build()
        .context("building the HTTP client")
}

/// The newest version `channel` offers; `None` when nobody answered, or nothing
/// was released yet. Being offline is not an error worth failing a command over.
pub fn newest(channel: Channel) -> Result<Option<Version>> {
    if channel == Channel::Alpha
        && let Some(version) = newest_of_any_kind()?
    {
        return Ok(Some(version));
    }
    newest_finished()
}

/// The version of the latest release, read from the redirect `/releases/latest`
/// performs.
///
/// Deliberately not the REST API: unauthenticated calls to api.github.com are
/// capped at 60 per hour per address, so a check that used it would start
/// failing for reasons of somebody else's making.
fn newest_finished() -> Result<Option<Version>> {
    let Ok(response) = client(Policy::none())?.get(format!("{}/latest", releases())).send() else {
        return Ok(None);
    };
    let location = response.headers().get(reqwest::header::LOCATION).and_then(|to| to.to_str().ok());
    // A repository with no releases redirects to the releases page itself.
    Ok(location.and_then(|to| to.rsplit('/').next()).and_then(version_of))
}

/// What the alpha channel offers, by the `channels.json` a release puts on the
/// page of the latest finished version: an early build is never "the latest",
/// so no redirect leads to one.
fn newest_of_any_kind() -> Result<Option<Version>> {
    let asked = client(Policy::default())?.get(format!("{}/latest/download/channels.json", releases())).send();
    let Ok(answer) = asked.and_then(|answer| answer.error_for_status()).and_then(|answer| answer.text()) else {
        return Ok(None);
    };
    Ok(offered(&answer))
}

fn offered(channels: &str) -> Option<Version> {
    let channels: serde_json::Value = serde_json::from_str(channels).ok()?;
    // A later shape of the file may mean something else by the same words.
    if channels["format"] != 1 {
        return None;
    }
    version_of(channels["channels"]["alpha"]["version"].as_str()?)
}

fn version_of(tag: &str) -> Option<Version> {
    Version::parse(tag.trim_start_matches('v')).ok()
}

/// Whether to go over to `newest`: when it is newer, and back to a finished
/// version, whose number is the lower one, for whoever leaves the early builds.
pub fn wanted(newest: &Version, channel: Channel, current: &Version) -> bool {
    newest > current || (channel == Channel::Stable && Channel::of(current) == Channel::Alpha)
}

/// What to run to install `version`.
///
/// The installers bring the latest finished version by themselves and an early
/// build by its name.
pub fn install_command(version: &Version) -> String {
    let scripts = format!("https://raw.githubusercontent.com/{REPO}/main/tools");
    let early = Channel::of(version) == Channel::Alpha;
    if early && cfg!(target_os = "macos") {
        // No early build is made for macOS.
        format!("cargo install --git https://github.com/{REPO} --tag v{version} {}", env!("CARGO_PKG_NAME"))
    } else if cfg!(windows) {
        let pin = if early { format!("$env:{{ env_prefix }}_VERSION='v{version}'; ") } else { String::new() };
        format!("{pin}irm {scripts}/install.ps1 | iex")
    } else {
        let pin = if early { format!("{{ env_prefix }}_VERSION=v{version} ") } else { String::new() };
        format!("curl -fsSL {scripts}/install.sh | {pin}sh")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(version: &str) -> Version {
        Version::parse(version).unwrap()
    }

    #[test]
    fn a_build_goes_on_with_the_channel_it_came_from() {
        assert_eq!(Channel::of(&v("1.4.0")), Channel::Stable);
        assert_eq!(Channel::of(&v("2.0.0-alpha.3")), Channel::Alpha);
    }

    #[test]
    fn the_newer_version_is_wanted_and_a_finished_one_when_the_alpha_is_left() {
        assert!(wanted(&v("1.5.0"), Channel::Stable, &v("1.4.0")));
        assert!(!wanted(&v("1.4.0"), Channel::Stable, &v("1.4.0")));
        // A build of the sources is ahead of what was released.
        assert!(!wanted(&v("1.4.0"), Channel::Stable, &v("1.5.0")));
        assert!(wanted(&v("2.0.0-alpha.1"), Channel::Alpha, &v("1.9.0")));
        assert!(wanted(&v("2.0.0"), Channel::Alpha, &v("2.0.0-alpha.9")));
        assert!(!wanted(&v("1.9.0"), Channel::Alpha, &v("2.0.0-alpha.1")));
        assert!(wanted(&v("1.9.0"), Channel::Stable, &v("2.0.0-alpha.1")));
    }

    #[test]
    fn the_alpha_is_read_from_the_list_of_channels() {
        let list = r#"{"format":1,"channels":{"stable":{"version":"1.9.0"},"alpha":{"version":"2.0.0-alpha.2"}}}"#;
        assert_eq!(offered(list), Some(v("2.0.0-alpha.2")));
        assert_eq!(offered(&list.replace(":1,", ":2,")), None);
        assert_eq!(offered("<html>"), None);
        assert_eq!(offered(r#"{"format":1,"channels":{}}"#), None);
    }

    #[test]
    fn an_early_build_is_installed_by_its_name() {
        let early = install_command(&v("2.0.0-alpha.2"));
        assert!(early.contains("v2.0.0-alpha.2"), "{early}");
        assert!(!install_command(&v("1.9.0")).contains("1.9.0"));
    }
}
