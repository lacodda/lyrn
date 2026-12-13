//! turnout, the line's switchyard: the apps a machine works on, the servers
//! they deploy to, and the deploy itself - built, uploaded, restarted and
//! checked, rolled back when the check fails.
//!
//! What a project says about itself to turnout lives in its `turnout.json`:
//! its commands, the directory a deploy uploads, and its stand - the port it
//! answers on, how it is put to work there, how its health is asked. turnout
//! reads that file itself, every time it reads its catalog (turnout 1.5.0), so
//! lyrn says none of it again: it registers the project by its path, makes a
//! target with nothing but its route, and leaves the rest to the file. Which
//! server the stand is on, who logs in and where the files land are the
//! machine's, and stay in turnout's catalog. lyrn asks turnout through its
//! command line, the way rigger is asked, and keeps no copy of what it is told.

use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::fmt;
use std::path::{Path, PathBuf};
use std::process::{Command as Process, ExitStatus, Stdio};

use serde::Deserialize;

/// The file a project describes itself to turnout in.
pub const FILE: &str = "turnout.json";

/// Where turnout publishes the schema of [`FILE`]: what an editor checks the
/// file against, and what a project's file names as its `$schema`.
pub const SCHEMA_URL: &str = "https://lacodda.github.io/turnout/turnout.schema.json";

/// turnout's schema of [`FILE`], as published at [`SCHEMA_URL`]: lyrn's one
/// copy of which keys the file has. `lyrn doctor` holds a project's file to
/// it, and the Audit workflow to the published one.
pub const SCHEMA: &str = include_str!("turnout.schema.json");

/// The first turnout that reads [`FILE`] itself: an older one would take
/// lyrn's silence for "no restart, no address, no check".
pub const READS_ITS_FILE: &str = "1.5.0";

/// Where a new project's stand answers: the first port of this range no
/// stand of the machine is known to hold. Above turnout's own ranges (the
/// gateway's 7100-7199, the dev servers' 5100-5199), and clear of the 8080s
/// a stand set up by hand tends to take.
pub const STAND_PORTS: std::ops::RangeInclusive<u16> = 8100..=8199;

/// The variable turnout gives every command on a stand its port in.
pub const PORT_VARIABLE: &str = "STAND_PORT";

/// What lyrn reads of a project's turnout.json: the app's name and its
/// stand. The other keys - the commands, what a build leaves, the gateway's
/// variable, the dev port - are turnout's, which reads them itself. A key
/// turnout's schema does not have is not refused here but named by
/// `lyrn doctor`, against the schema: lyrn reading a file strictly would
/// refuse one a newer turnout writes and reads.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
pub struct Described {
    /// The app's name in turnout's catalog.
    pub name: String,
    /// The stand the project runs on, when it has one.
    #[serde(default)]
    pub stand: Option<Stand>,
}

/// A stand: what runs it, on whichever server turnout puts it.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Stand {
    /// The port it answers on. turnout gives every command on the stand it
    /// as `STAND_PORT`, which is what the compose file publishes.
    pub port: u16,
    /// What puts an upload to work, run in the directory it landed in.
    pub restart: String,
    /// The path that says the stand works, under its address.
    #[serde(default)]
    pub health: Option<String>,
    /// What builds the stand's image there without replacing what runs.
    #[serde(default)]
    pub image: Option<String>,
    /// What fills the stand with made-up data for a demonstration.
    #[serde(default)]
    pub seed: Option<String>,
    /// Files of the stand's own, by path in the deploy directory, and the
    /// variables each has to hold: made there once, never uploaded.
    #[serde(default)]
    pub secrets: BTreeMap<String, Vec<String>>,
}

impl Described {
    /// The `turnout.json` at `root`, if the project has one.
    pub fn read(root: &Path) -> Result<Option<Described>, String> {
        let path = root.join(FILE);
        let text = match std::fs::read_to_string(&path) {
            Ok(text) => text,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(format!("{FILE} could not be read: {e}")),
        };
        let described: Described = serde_json::from_str(&text).map_err(|e| format!("{FILE} does not say what turnout reads: {e}"))?;
        if described.name.trim().is_empty() {
            return Err(format!("{FILE} names no app: `name` is empty"));
        }
        Ok(Some(described))
    }
}

/// Why turnout gave no answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Trouble {
    /// There is no turnout on this machine.
    Missing,
    /// The turnout here, by its version, reads no turnout.json of its own.
    Old(String),
    /// turnout ran and refused, in its own words.
    Refused(String),
}

impl fmt::Display for Trouble {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Trouble::Missing => write!(f, "turnout is not installed here"),
            Trouble::Old(found) => write!(
                f,
                "turnout {found} does not read {FILE} itself, and lyrn leaves the file to it: lyrn needs turnout {READS_ITS_FILE} or newer"
            ),
            Trouble::Refused(said) => write!(f, "{said}"),
        }
    }
}

impl std::error::Error for Trouble {}

/// The program asked: `turnout`, unless `LYRN_TURNOUT` names another - which
/// only the tests should, to stand a catalog of their own in for yours.
fn program() -> OsString {
    std::env::var_os("LYRN_TURNOUT").filter(|v| !v.is_empty()).unwrap_or_else(|| "turnout".into())
}

/// `turnout <args>`; its standard output, or why there is none.
pub fn ask(args: &[&str]) -> Result<String, Trouble> {
    let out = Process::new(program())
        .args(args)
        .stdin(Stdio::null())
        .output()
        .map_err(|error| match error.kind() {
            std::io::ErrorKind::NotFound => Trouble::Missing,
            _ => Trouble::Refused(format!("turnout could not be run: {error}")),
        })?;
    if !out.status.success() {
        let said = String::from_utf8_lossy(&out.stderr);
        let said = said.trim().strip_prefix("error: ").unwrap_or(said.trim());
        return Err(Trouble::Refused(format!("`turnout {}`: {said}", shown(args))));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

/// `turnout <args>` in this terminal: its output is the person's to read -
/// a deploy's checklist, a command's answer on the stand.
pub fn run(args: &[&str]) -> Result<ExitStatus, Trouble> {
    Process::new(program()).args(args).status().map_err(|error| match error.kind() {
        std::io::ErrorKind::NotFound => Trouble::Missing,
        _ => Trouble::Refused(format!("turnout could not be run: {error}")),
    })
}

/// The arguments as a person would type them.
fn shown(args: &[&str]) -> String {
    args.iter()
        .map(|a| {
            if a.contains(' ') || a.is_empty() {
                format!("\"{a}\"")
            } else {
                (*a).to_string()
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Whether the turnout here reads turnout.json itself: lyrn says nothing the
/// file says, and an older turnout would hear no restart, no address and no
/// check in that silence.
pub fn reads_its_file() -> Result<(), Trouble> {
    let said = ask(&["--version"])?;
    let found = version_in(&said).ok_or_else(|| Trouble::Refused(format!("`turnout --version` said `{}`, which names no version", said.trim())))?;
    if crate::registries::version_cmp(found, READS_ITS_FILE).is_lt() {
        return Err(Trouble::Old(found.to_string()));
    }
    Ok(())
}

/// The version in what `--version` prints: `turnout 1.8.0` is `1.8.0`.
fn version_in(said: &str) -> Option<&str> {
    let word = said.split_whitespace().last()?;
    let version = word.strip_prefix('v').unwrap_or(word);
    let core = version.split(['-', '+']).next()?;
    (core.split('.').count() == 3 && core.split('.').all(|p| p.parse::<u64>().is_ok())).then_some(version)
}

/// An app in turnout's catalog.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct App {
    pub name: String,
    pub path: PathBuf,
    /// turnout reads the app from its project's turnout.json.
    #[serde(default)]
    pub described: bool,
    /// The server the app is bound to: where a deploy with no target goes.
    #[serde(default)]
    pub server: Option<String>,
}

/// A deploy route: an app, the server it goes to, the path it lands in.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Target {
    pub name: String,
    pub app: String,
    pub server: String,
    pub path: String,
    pub dir: String,
    /// The address the target names of its own.
    #[serde(default)]
    pub url: Option<String>,
    /// Where the stand answers: the target's own address, else the stand's.
    #[serde(default)]
    pub address: Option<String>,
    /// The check a deploy ends with: the target's own, else the stand's.
    #[serde(default)]
    pub health: Option<Health>,
    /// What turnout takes from the app's turnout.json for this target.
    #[serde(default)]
    pub stand: Option<FromTheFile>,
}

/// What a target takes from its app's turnout.json rather than holds itself.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct FromTheFile {
    /// The address is the stand's, not the target's own.
    #[serde(default)]
    pub address: bool,
    /// The check is the stand's, not the target's own.
    #[serde(default)]
    pub health: bool,
}

/// How a target's stand is asked whether it works.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Health {
    #[serde(default)]
    pub url: Option<String>,
    #[serde(default)]
    pub command: Option<String>,
    #[serde(default)]
    pub wait: Option<u64>,
}

/// How long turnout keeps asking a check that names no wait of its own.
pub const DEFAULT_HEALTH_WAIT: u64 = 60;

/// A server turnout deploys on.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Server {
    pub name: String,
    #[serde(default)]
    pub url: Option<String>,
    #[serde(default)]
    pub ssh_host: Option<String>,
    /// `posix` or `windows`: what the server's commands run in.
    #[serde(default)]
    pub shell: Option<String>,
}

impl Server {
    /// The host the server's stands are reached at: its URL's, or failing
    /// that the one SSH goes to.
    pub fn host(&self) -> Option<String> {
        self.url
            .as_deref()
            .and_then(|url| authority(url).map(|(host, _)| host))
            .or_else(|| self.ssh_host.clone())
    }
}

/// A named directory on a server, with what runs after a deploy writes it.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Place {
    pub name: String,
    pub dir: String,
    #[serde(default)]
    pub restart: Option<String>,
}

fn list<T: for<'de> Deserialize<'de>>(what: &str) -> Result<Vec<T>, Trouble> {
    let json = ask(&[what, "list", "--json"])?;
    serde_json::from_str(&json).map_err(|e| Trouble::Refused(format!("turnout's {what} list is not what lyrn reads: {e}")))
}

pub fn apps() -> Result<Vec<App>, Trouble> {
    list("app")
}

pub fn targets() -> Result<Vec<Target>, Trouble> {
    list("target")
}

pub fn servers() -> Result<Vec<Server>, Trouble> {
    list("server")
}

pub fn places() -> Result<Vec<Place>, Trouble> {
    list("path")
}

/// The host and port of a URL: `http://pi:8082/x` is `pi` and `8082`.
pub fn authority(url: &str) -> Option<(String, Option<u16>)> {
    let rest = url.split_once("://").map_or(url, |(_, rest)| rest);
    let authority = rest.split(['/', '?', '#']).next()?;
    let authority = authority.rsplit_once('@').map_or(authority, |(_, a)| a);
    if authority.is_empty() {
        return None;
    }
    if let Some(bracketed) = authority.strip_prefix('[') {
        let (host, after) = bracketed.split_once(']')?;
        return Some((host.to_string(), after.strip_prefix(':').and_then(|p| p.parse().ok())));
    }
    match authority.rsplit_once(':') {
        Some((host, port)) => Some((host.to_string(), port.parse().ok())),
        None => Some((authority.to_string(), None)),
    }
}

/// The ports the stands this machine knows answer on: every address turnout
/// holds, and every port the line's projects have already been given.
pub fn taken_stand_ports() -> BTreeSet<u16> {
    let mut taken = BTreeSet::new();
    if let Ok(targets) = targets() {
        let addresses = targets.into_iter().flat_map(|t| [t.address, t.url]).flatten();
        taken.extend(addresses.filter_map(|a| authority(&a)?.1));
    }
    if let Ok(servers) = servers() {
        taken.extend(servers.into_iter().filter_map(|s| authority(s.url.as_deref()?)?.1));
    }
    // A project made but not yet stood up has its port only in its file.
    if let Ok((repositories, _)) = crate::rigger::line() {
        for (_, path) in repositories {
            if let Ok(Some(described)) = Described::read(&path) {
                taken.extend(described.stand.map(|s| s.port));
            }
        }
    }
    taken
}

/// The first stand port none of `taken` holds.
pub fn free_stand_port(taken: &BTreeSet<u16>) -> u16 {
    STAND_PORTS.clone().find(|p| !taken.contains(p)).unwrap_or(*STAND_PORTS.start())
}

/// What registering a project with turnout came to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Registered {
    /// Added to the catalog just now.
    Added,
    /// The catalog had it at this path, set down by hand or by an older lyrn,
    /// and reads it from its file now.
    Adopted,
    /// The catalog had it at this path, read from its file already.
    Kept,
}

/// Put the project at `root` into turnout's catalog, read from its
/// turnout.json: `turnout app add --path` and nothing the file says.
/// turnout adds it, takes an entry made before the file into the file's
/// hands, or refuses a name another directory holds, in its own words.
///
/// No gateway port: turnout gives one only to an app whose file names the
/// variable that carries it, and a project that talks to its own stand
/// names none.
pub fn register(root: &Path, described: &Described) -> Result<Registered, Trouble> {
    reads_its_file()?;
    let root = std::fs::canonicalize(root).unwrap_or_else(|_| root.to_path_buf());
    let root = strip_verbatim(&root);
    let known = apps()?;
    let had = known.iter().find(|a| a.name == described.name);
    if had.is_some_and(|app| app.described && same_place(&app.path, &root)) {
        return Ok(Registered::Kept);
    }
    ask(&["app", "add", "--path", &root.display().to_string()])?;
    Ok(if had.is_some() { Registered::Adopted } else { Registered::Added })
}

/// `\\?\C:\x` is `C:\x` to everyone but the Windows API.
fn strip_verbatim(path: &Path) -> PathBuf {
    let text = path.display().to_string();
    match text.strip_prefix(r"\\?\") {
        Some(rest) if !rest.starts_with("UNC") => PathBuf::from(rest),
        _ => path.to_path_buf(),
    }
}

/// Whether two paths are one directory: by their components once resolved,
/// and on Windows regardless of case.
fn same_place(a: &Path, b: &Path) -> bool {
    let resolve = |p: &Path| strip_verbatim(&std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf()));
    let parts = |p: &Path| -> Vec<String> {
        p.components()
            .map(|c| {
                let part = c.as_os_str().to_string_lossy().into_owned();
                if cfg!(windows) { part.to_lowercase() } else { part }
            })
            .collect()
    };
    parts(&resolve(a)) == parts(&resolve(b))
}

/// Whether a path's restart is one lyrn 2.21 to 2.26 wrote: the file's own,
/// or any restart behind the `STAND_PORT=N ` those lyrns put before it, which
/// turnout hands every command on a stand by itself. Another is somebody's,
/// and stays.
pub fn lyrn_wrote_restart(restart: &str, stand: &Stand) -> bool {
    if restart.trim() == stand.restart.trim() {
        return true;
    }
    restart
        .strip_prefix(PORT_VARIABLE)
        .and_then(|rest| rest.strip_prefix('='))
        .and_then(|rest| rest.split_once(' '))
        .is_some_and(|(port, command)| port.parse::<u16>().is_ok() && !command.trim().is_empty())
}

/// Whether a target's own address is one lyrn 2.21 to 2.26 wrote: the
/// server's host on a port and nothing after it. A proxy's name, or a path
/// under the host, is somebody's, and stays.
pub fn lyrn_wrote_address(url: &str, server: &Server) -> bool {
    let Some(rest) = url.strip_prefix("http://") else {
        return false;
    };
    if !rest.trim_end_matches('/').chars().all(|c| c != '/' && c != '?' && c != '#') {
        return false;
    }
    match (authority(url), server.host()) {
        (Some((host, Some(_))), Some(server)) => host.eq_ignore_ascii_case(&server),
        _ => false,
    }
}

/// Whether a target's own check is the one lyrn 2.21 to 2.26 wrote: a GET of
/// the stand's health path, kept as long as turnout keeps one by default. A
/// command, another path or a wait chosen by hand is somebody's, and stays.
pub fn lyrn_wrote_check(target: &Target, stand: &Stand) -> bool {
    let own = target.stand.as_ref().is_some_and(|file| !file.health);
    match (&target.health, &stand.health) {
        (Some(check), Some(path)) if own => {
            check.command.is_none() && check.url.as_deref() == Some(path.as_str()) && check.wait.is_none_or(|wait| wait == DEFAULT_HEALTH_WAIT)
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_url_s_host_and_port_are_its_authority() {
        assert_eq!(authority("http://pi:8082"), Some(("pi".into(), Some(8082))));
        assert_eq!(authority("http://pi:8082/api/health?x=1"), Some(("pi".into(), Some(8082))));
        assert_eq!(authority("https://efema.pi"), Some(("efema.pi".into(), None)));
        assert_eq!(authority("https://me@host.example:22/"), Some(("host.example".into(), Some(22))));
        assert_eq!(authority("http://[::1]:8100/"), Some(("::1".into(), Some(8100))));
        assert_eq!(authority("http://"), None);
    }

    #[test]
    fn the_first_port_nothing_holds_is_the_stand_s() {
        assert_eq!(free_stand_port(&BTreeSet::new()), 8100);
        assert_eq!(free_stand_port(&[8080, 8100, 8101, 8103].into()), 8102);
        let every: BTreeSet<u16> = STAND_PORTS.collect();
        assert_eq!(free_stand_port(&every), 8100, "a full range still names a port rather than none");
    }

    fn stand() -> Stand {
        Stand {
            port: 8100,
            restart: "docker compose -f deploy/compose.yml up -d --build".into(),
            health: Some("/api/health".into()),
            image: None,
            seed: None,
            secrets: BTreeMap::new(),
        }
    }

    #[test]
    fn a_description_reads_what_the_service_form_writes() {
        let text = r#"{
            "$schema": "https://lacodda.github.io/turnout/turnout.schema.json",
            "name": "demo-svc",
            "commands": {"build": "sh tools/stand/stage.sh target/stand", "dev": "cargo run"},
            "dist": "target/stand",
            "stand": {
                "port": 8100,
                "restart": "docker compose -f deploy/compose.yml up -d --build",
                "health": "/api/health",
                "secrets": {"deploy/.env": ["POSTGRES_PASSWORD"]}
            }
        }"#;
        let described: Described = serde_json::from_str(text).unwrap();
        let stand = described.stand.as_ref().unwrap();
        assert_eq!(stand.port, 8100);
        assert_eq!(stand.secrets["deploy/.env"], ["POSTGRES_PASSWORD"]);
    }

    /// A key lyrn does not read is turnout's, or a newer turnout's: reading
    /// it is `lyrn doctor`'s, against the schema, and no reason to refuse.
    #[test]
    fn a_key_lyrn_does_not_read_is_left_to_turnout() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join(FILE),
            r#"{"name": "x", "dev_port": 5173, "later": true, "stand": {"port": 8100, "restart": "up", "wait": 90}}"#,
        )
        .unwrap();
        let described = Described::read(dir.path()).unwrap().unwrap();
        assert_eq!(described.stand.unwrap().restart, "up");
        assert_eq!(Described::read(&dir.path().join("missing")).unwrap(), None);

        std::fs::write(dir.path().join(FILE), r#"{"name": "x", "stand": {"port": "eighty"}}"#).unwrap();
        let error = Described::read(dir.path()).unwrap_err();
        assert!(error.contains("does not say what turnout reads"), "{error}");
    }

    /// Every key lyrn reads is one turnout's schema has, at both levels, and
    /// the schema refuses the rest: lyrn cannot come to read a key turnout
    /// does not, and the copy is the one turnout publishes.
    #[test]
    fn every_key_lyrn_reads_is_in_turnout_s_schema() {
        let schema: serde_json::Value = serde_json::from_str(SCHEMA).unwrap();
        assert_eq!(schema["$id"], SCHEMA_URL);
        assert_eq!(schema["additionalProperties"], false);
        assert_eq!(schema["properties"]["stand"]["additionalProperties"], false);
        let has = |at: &serde_json::Value, key: &str| at["properties"].get(key).is_some();
        for key in ["$schema", "name", "stand"] {
            assert!(has(&schema, key), "{key}");
        }
        for key in ["port", "restart", "health", "image", "seed", "secrets"] {
            assert!(has(&schema["properties"]["stand"], key), "stand.{key}");
        }
    }

    #[test]
    fn a_version_is_read_from_what_turnout_says() {
        assert_eq!(version_in("turnout 1.8.0\n"), Some("1.8.0"));
        assert_eq!(version_in("turnout v1.5.0"), Some("1.5.0"));
        assert_eq!(version_in("turnout 1.5.0-rc.1"), Some("1.5.0-rc.1"));
        assert_eq!(version_in("turnout"), None);
        assert_eq!(version_in(""), None);
        assert!(crate::registries::version_cmp("1.4.9", READS_ITS_FILE).is_lt());
        assert!(!crate::registries::version_cmp("1.5.0", READS_ITS_FILE).is_lt());
        assert!(!crate::registries::version_cmp("1.10.0", READS_ITS_FILE).is_lt());
        let old = Trouble::Old("1.4.2".into()).to_string();
        assert!(old.contains("turnout 1.4.2") && old.contains("1.5.0 or newer"), "{old}");
    }

    /// What lyrn 2.21 to 2.26 put on a path is cleared; a restart somebody
    /// wrote is not.
    #[test]
    fn a_restart_lyrn_wrote_is_told_from_somebody_s() {
        let stand = stand();
        assert!(lyrn_wrote_restart("STAND_PORT=8100 docker compose -f deploy/compose.yml up -d --build", &stand));
        // From before the port or the command changed in the file.
        assert!(lyrn_wrote_restart("STAND_PORT=8099 docker compose up -d", &stand));
        assert!(lyrn_wrote_restart("docker compose -f deploy/compose.yml up -d --build", &stand));
        assert!(!lyrn_wrote_restart("systemctl restart demo", &stand));
        assert!(!lyrn_wrote_restart("STAND_PORT=x docker compose up -d", &stand));
        assert!(!lyrn_wrote_restart("STAND_PORT=8100 ", &stand));
        assert!(!lyrn_wrote_restart("STAND_PORTS=8100 up", &stand));
    }

    #[test]
    fn an_address_lyrn_wrote_is_the_server_s_host_on_a_port() {
        let pi = Server {
            name: "pi".into(),
            url: Some("http://pi:8082".into()),
            ssh_host: None,
            shell: Some("posix".into()),
        };
        assert!(lyrn_wrote_address("http://pi:8100", &pi));
        assert!(lyrn_wrote_address("http://PI:8090/", &pi));
        assert!(!lyrn_wrote_address("https://demo.example.com", &pi), "a proxy's name");
        assert!(!lyrn_wrote_address("http://pi:8100/app", &pi), "a path under the host");
        assert!(!lyrn_wrote_address("http://pi", &pi), "no port");
        assert!(!lyrn_wrote_address("http://other:8100", &pi));
        let bare = Server { url: None, ..pi };
        assert!(!lyrn_wrote_address("http://pi:8100", &bare), "a server with no host says nothing");
    }

    fn target(health: Option<Health>, from_the_file: bool) -> Target {
        Target {
            name: "demo-svc-pi".into(),
            app: "demo-svc".into(),
            server: "pi".into(),
            path: "demo-svc-stand".into(),
            dir: "/srv/demo-svc".into(),
            url: None,
            address: None,
            health,
            stand: Some(FromTheFile {
                address: true,
                health: from_the_file,
            }),
        }
    }

    #[test]
    fn a_check_lyrn_wrote_is_a_get_of_the_stand_s_path() {
        let stand = stand();
        let get = |url: &str, wait: Option<u64>| {
            Some(Health {
                url: Some(url.into()),
                command: None,
                wait,
            })
        };
        assert!(lyrn_wrote_check(&target(get("/api/health", Some(60)), false), &stand));
        assert!(lyrn_wrote_check(&target(get("/api/health", None), false), &stand));
        assert!(!lyrn_wrote_check(&target(get("/api/health", Some(60)), true), &stand), "the file's already");
        assert!(
            !lyrn_wrote_check(&target(get("/api/health", Some(180)), false), &stand),
            "a wait chosen by hand"
        );
        assert!(!lyrn_wrote_check(&target(get("/ready", None), false), &stand), "another path");
        let command = Some(Health {
            url: None,
            command: Some("curl -f localhost:8100".into()),
            wait: Some(60),
        });
        assert!(!lyrn_wrote_check(&target(command, false), &stand));
        assert!(!lyrn_wrote_check(&target(None, false), &stand));
    }

    #[test]
    fn a_server_s_stands_are_reached_at_its_url_s_host() {
        let server = |url: Option<&str>, ssh: Option<&str>| Server {
            name: "pi".into(),
            url: url.map(str::to_string),
            ssh_host: ssh.map(str::to_string),
            shell: Some("posix".into()),
        };
        assert_eq!(server(Some("http://pi:8082"), Some("10.0.0.2")).host().as_deref(), Some("pi"));
        assert_eq!(server(None, Some("10.0.0.2")).host().as_deref(), Some("10.0.0.2"));
        assert_eq!(server(None, None).host(), None);
    }
}
