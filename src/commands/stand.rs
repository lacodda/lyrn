//! `lyrn stand`: the service's stand, through turnout.
//!
//! What the stand is - the port it answers on, what puts an upload to work,
//! how its health is asked, what builds its image and what fills it for a
//! demonstration - is the project's own, and lives in its `turnout.json`.
//! Which server it is on, who logs in and where the files land are the
//! machine's, in turnout's catalog. turnout reads the file itself, so `up`
//! gives the catalog only the route - the app by its path, a directory on
//! the server, a target joining them - and clears what older lyrns copied
//! out of the file, so the file is the one that speaks. turnout does the
//! rest - the build, the upload, the restart, the check, and the rollback of
//! a deploy that fails it.
//!
//! The stand builds its own image from the source it is sent, so a Pi builds
//! for arm64 on the Pi and nothing is cross-compiled. `image` proves that
//! build there without replacing what runs; `image --ci` proves it in CI on
//! both architectures, for a stand out of reach.

use std::collections::BTreeSet;
use std::error::Error;
use std::path::{Path, PathBuf};
use std::process::Command as Process;
use std::time::{Duration, Instant};

use serde_json::Value;

use crate::cli::StandCommand;
use crate::fail::Recipe;
use crate::turnout::{self, Described, Registered, Stand, Target, Trouble};

/// The workflow that builds and starts the image in CI.
const IMAGE_WORKFLOW: &str = "image.yml";

pub fn run(command: StandCommand) -> Result<(), Box<dyn Error>> {
    match command {
        StandCommand::Up { server, dir, path } => up(&root(path)?, server.as_deref(), dir.as_deref()),
        StandCommand::Seed { server, path } => seed(&root(path)?, server.as_deref()),
        StandCommand::Image { ci: true, path, .. } => image_in_ci(&root(path)?),
        StandCommand::Image { server, path, .. } => image(&root(path)?, server.as_deref()),
    }
}

fn root(path: Option<PathBuf>) -> Result<PathBuf, Box<dyn Error>> {
    let root = path.unwrap_or_else(|| PathBuf::from("."));
    if !root.is_dir() {
        return Err(crate::fail::not_a_directory(&root, "stand"));
    }
    Ok(root)
}

/// The project's description and its stand.
fn described(root: &Path) -> Result<(Described, Stand), Box<dyn Error>> {
    let described = Described::read(root)?.ok_or_else(|| {
        Recipe::boxed(
            format!(
                "no {} here: a stand is described in it - its port, what runs it, how its health is asked",
                turnout::FILE
            ),
            "write one, or start from the service form, which writes it: `lyrn new <name> --form service`",
        )
    })?;
    let stand = described.stand.clone().ok_or_else(|| {
        Recipe::boxed(
            format!("{} describes no stand", turnout::FILE),
            "add a `stand` that says the port and what runs it",
        )
    })?;
    Ok((described, stand))
}

/// turnout's refusal, with what to do when it is not there at all.
fn told(trouble: Trouble) -> Box<dyn Error> {
    match trouble {
        Trouble::Missing => Recipe::boxed("turnout is not installed here, and a stand goes up through it", crate::fail::install("turnout")),
        old @ Trouble::Old(_) => Recipe::boxed(old.to_string(), "`turnout self-update`"),
        Trouble::Refused(said) => said.into(),
    }
}

fn up(root: &Path, server: Option<&str>, dir: Option<&str>) -> Result<(), Box<dyn Error>> {
    let (described, stand) = described(root)?;
    let name = &described.name;
    match turnout::register(root, &described).map_err(told)? {
        Registered::Added => say("app", &format!("{name} is in turnout's catalog now, read from {}", turnout::FILE)),
        Registered::Adopted => say("app", &format!("{name} is read from {} now, not from the catalog", turnout::FILE)),
        Registered::Kept => say("app", &format!("{name}, as {} says", turnout::FILE)),
    }
    let target = route(&described, &stand, server, dir)?;
    bind(name, &target)?;
    make_secrets(&target, &stand)?;

    say("deploy", &format!("turnout deploy {}", target.name));
    let status = turnout::run(&["deploy", &target.name]).map_err(told)?;
    if !status.success() {
        return Err(format!(
            "`turnout deploy {}` did not finish - its checklist above says why; a stand that fails its check is put back as it was",
            target.name
        )
        .into());
    }
    let address = target.url.or(target.address).unwrap_or_default();
    step!("\n{name} is up on {}: {address}", target.server);
    Ok(())
}

/// The app bound to the stand's server when it is bound to none: a deploy
/// that names no target - the one a release makes after it publishes - goes
/// to the server the app is bound to.
fn bind(name: &str, target: &Target) -> Result<(), Box<dyn Error>> {
    let bound = turnout::apps().map_err(told)?.into_iter().find(|a| a.name == name).and_then(|a| a.server);
    match bound {
        Some(server) if server == target.server => say("binding", &format!("{name} uses {server}, where a release deploys it")),
        Some(server) => say("binding", &format!("{name} uses {server}: a release deploys there, not to {}", target.server)),
        None => {
            turnout::ask(&["use", name, &target.server]).map_err(told)?;
            say("binding", &format!("{name} uses {} now, where a release deploys it", target.server));
        }
    }
    Ok(())
}

/// One line of what was done or found, under its subject.
fn say(subject: &str, line: &str) {
    say!("✓ {subject:<9} {line}");
}

/// The target of the app's that `server` names - the only one when it names
/// none - or `None` when there is none to take.
fn pick(targets: &[Target], server: Option<&str>, name: &str) -> Result<Option<Target>, Box<dyn Error>> {
    let mine: Vec<&Target> = targets.iter().filter(|t| t.app == name && server.is_none_or(|s| t.server == s)).collect();
    match mine.as_slice() {
        [] => Ok(None),
        [one] => Ok(Some((*one).clone())),
        many => {
            let named: Vec<String> = many.iter().map(|t| format!("{} (on {})", t.name, t.server)).collect();
            let what = format!("turnout has {} targets for {name}: {}", many.len(), named.join(", "));
            if server.is_some() {
                Err(format!("{what} - turnout names it").into())
            } else {
                Err(Recipe::boxed(what, "name the server with `--server`"))
            }
        }
    }
}

/// The target the stand is deployed through: the one turnout has, or one
/// made now on `server`, with whatever older lyrns copied onto its path and
/// itself out of turnout.json cleared.
fn route(described: &Described, stand: &Stand, server: Option<&str>, dir: Option<&str>) -> Result<Target, Box<dyn Error>> {
    let name = &described.name;
    let targets = turnout::targets().map_err(told)?;
    let servers = turnout::servers().map_err(told)?;
    let found = pick(&targets, server, name)?;
    let (target, made) = match found {
        Some(target) => (target, false),
        None => {
            let Some(server) = server else {
                let known: Vec<&str> = servers.iter().map(|s| s.name.as_str()).collect();
                let (known, then) = if known.is_empty() {
                    (
                        "it knows none yet".to_string(),
                        "add a server with `turnout server add`, then make one with `lyrn stand up --server NAME`",
                    )
                } else {
                    (format!("it knows {}", known.join(", ")), "make one with `lyrn stand up --server NAME`")
                };
                return Err(Recipe::boxed(format!("turnout has no stand for {name} yet - {known}"), then));
            };
            (make_target(described, server, dir, &servers)?, true)
        }
    };
    if !made && dir.is_some_and(|d| d != target.dir) {
        return Err(Recipe::boxed(
            format!("the stand is in {} already; --dir only says where the first one goes", target.dir),
            format!("move it with `turnout path edit {}`", target.path),
        ));
    }
    let on = servers.iter().find(|s| s.name == target.server);
    if let Some(shell) = on.and_then(|s| s.shell.as_deref()).filter(|shell| *shell != "posix") {
        return Err(format!("{} runs a {shell} shell, and a stand's commands are POSIX shell", target.server).into());
    }
    let spoken = file_speaks(&target, stand, on)?;
    // Read again: the address and the check are the file's now.
    let target = turnout::targets()
        .map_err(told)?
        .into_iter()
        .find(|t| t.name == target.name)
        .ok_or_else(|| format!("turnout lost the target {} it was just given", target.name))?;
    if made {
        say("target", &format!("{} made: {} on {}, in {}", target.name, name, target.server, target.dir));
    } else {
        say("target", &format!("{}: {} on {}, in {}", target.name, name, target.server, target.dir));
    }
    for line in spoken {
        say("file", &line);
    }
    Ok(target)
}

/// A target for the app on `server`, through a path of its own. Neither
/// says a restart, an address or a check: turnout takes them from
/// turnout.json at every deploy.
fn make_target(described: &Described, server: &str, dir: Option<&str>, servers: &[turnout::Server]) -> Result<Target, Box<dyn Error>> {
    let name = &described.name;
    if !servers.iter().any(|s| s.name == server) {
        let known: Vec<&str> = servers.iter().map(|s| s.name.as_str()).collect();
        return Err(Recipe::boxed(
            format!(
                "turnout has no server `{server}` - it knows {}",
                if known.is_empty() { "none".to_string() } else { known.join(", ") }
            ),
            format!("add it with `turnout server add {server}`"),
        ));
    }
    let dir = dir.map(str::to_string).unwrap_or_else(|| format!("/srv/{name}"));
    if !dir.starts_with('/') || dir.contains('\'') {
        return Err(format!("`{dir}` is not a directory a stand can live in: it has to be absolute, and without a quote").into());
    }
    let place = format!("{name}-stand");
    let places = turnout::places().map_err(told)?;
    match places.iter().find(|p| p.name == place) {
        Some(existing) if existing.dir != dir => {
            return Err(Recipe::boxed(
                format!("turnout has a path `{place}` in {} already", existing.dir),
                format!("pass `--dir {}` to deploy there", existing.dir),
            ));
        }
        Some(_) => {}
        None => {
            turnout::ask(&["path", "add", &place, "--dir", &dir]).map_err(told)?;
        }
    }
    let target_name = format!("{name}-{server}");
    turnout::ask(&["target", "add", &target_name, "--app", name, "--server", server, "--path", &place]).map_err(told)?;
    // turnout gives a taken name a suffix rather than overwriting; the
    // target is the app's on that server and path, whatever it was called.
    turnout::targets()
        .map_err(told)?
        .into_iter()
        .find(|t| t.app == *name && t.server == server && t.path == place)
        .ok_or_else(|| format!("turnout made no target for {name} on {server}").into())
}

/// Clear the restart, the address and the check lyrn 2.21 to 2.26 copied
/// out of turnout.json onto the path and the target, so turnout takes them
/// from the file and a change there is the stand's at the next deploy. What
/// somebody chose by hand - a restart of their own, a proxy's host name, a
/// check by command or with a wait of its own - wins over the file, and
/// stays; the lines say which is which.
fn file_speaks(target: &Target, stand: &Stand, server: Option<&turnout::Server>) -> Result<Vec<String>, Box<dyn Error>> {
    let mut said = Vec::new();
    let places = turnout::places().map_err(told)?;
    if let Some(place) = places.iter().find(|p| p.name == target.path)
        && let Some(restart) = place.restart.as_deref()
    {
        if turnout::lyrn_wrote_restart(restart, stand) {
            turnout::ask(&["path", "edit", &place.name, "--restart", ""]).map_err(told)?;
            said.push(format!("{} runs the restart turnout.json says, no copy of its own", place.name));
        } else {
            said.push(format!("{} runs a restart of its own, `{restart}`, rather than the file's", place.name));
        }
    }

    if let Some(url) = target.url.as_deref() {
        if server.is_some_and(|server| turnout::lyrn_wrote_address(url, server)) {
            turnout::ask(&["target", "edit", &target.name, "--url", ""]).map_err(told)?;
            said.push(format!("{} answers where turnout.json says, on port {}", target.name, stand.port));
        } else {
            said.push(format!("{} answers at an address of its own, {url}", target.name));
        }
    }

    if turnout::lyrn_wrote_check(target, stand) {
        turnout::ask(&["target", "edit", &target.name, "--health", ""]).map_err(told)?;
        let path = stand.health.as_deref().unwrap_or_default();
        said.push(format!("{} is asked {path} as turnout.json says, no copy of its own", target.name));
    } else if target.stand.as_ref().is_some_and(|file| !file.health)
        && let Some(check) = &target.health
    {
        let what = check.command.as_deref().or(check.url.as_deref()).unwrap_or_default();
        said.push(format!("{} keeps a check of its own, `{what}`, rather than the file's", target.name));
    }
    Ok(said)
}

/// The stand's own files - a database password - made on the stand the first
/// time, and never sent from here: a secret that never leaves the stand is
/// one no upload, log or repository can carry off.
fn make_secrets(target: &Target, stand: &Stand) -> Result<(), Box<dyn Error>> {
    if stand.secrets.is_empty() {
        return Ok(());
    }
    let mut script = format!("set -e; mkdir -p '{}'; cd '{}'", target.dir, target.dir);
    for (file, variables) in &stand.secrets {
        if file.contains('\'') || file.starts_with('/') || file.split('/').any(|part| part == "..") {
            return Err(format!("{} names a secret file `{file}` outside the stand's directory", turnout::FILE).into());
        }
        script.push_str(&format!("; mkdir -p \"$(dirname '{file}')\"; touch '{file}'; chmod 600 '{file}'"));
        for variable in variables {
            if !variable.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
                return Err(format!("{} names a secret `{variable}` that is not a variable's name", turnout::FILE).into());
            }
            script.push_str(&format!(
                "; grep -q '^{variable}=' '{file}' || {{ printf '{variable}=%s\\n' \"$(od -An -N24 -tx1 /dev/urandom | tr -d ' \\n')\" >> '{file}'; echo 'made {variable} in {file}'; }}"
            ));
        }
    }
    // turnout repeats the command it ran before what went wrong; the script
    // is lyrn's, and the last line is the answer.
    let said = turnout::ask(&["exec", &target.name, "--dir", "/", "--", &script]).map_err(|trouble| match trouble {
        Trouble::Refused(said) => {
            let last = said.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or_default();
            let last = last.trim().strip_prefix("error: ").unwrap_or(last.trim());
            format!("the stand's own files could not be made on {}: {last}", target.server).into()
        }
        missing => told(missing),
    })?;
    let made: BTreeSet<&str> = said.lines().filter_map(|l| l.trim().strip_prefix("made ")).collect();
    for (file, variables) in &stand.secrets {
        let fresh: Vec<&str> = variables
            .iter()
            .map(String::as_str)
            .filter(|v| made.contains(format!("{v} in {file}").as_str()))
            .collect();
        let line = if fresh.is_empty() {
            format!("{file} on the stand holds {}", variables.join(", "))
        } else {
            format!("{file} on the stand holds {}, made there just now", variables.join(", "))
        };
        say("secrets", &line);
    }
    Ok(())
}

/// The target the stand already has: `seed` and `image` work on a stand
/// that is up, and do not make one.
fn standing(name: &str, server: Option<&str>) -> Result<Target, Box<dyn Error>> {
    let targets = turnout::targets().map_err(told)?;
    pick(&targets, server, name)?.ok_or_else(|| {
        let on = server.map(|s| format!(" on {s}")).unwrap_or_default();
        Recipe::boxed(format!("{name} has no stand{on} yet"), "put it up with `lyrn stand up --server NAME`")
    })
}

fn seed(root: &Path, server: Option<&str>) -> Result<(), Box<dyn Error>> {
    let (described, stand) = described(root)?;
    let seed = stand.seed.clone().ok_or_else(|| {
        Recipe::boxed(
            format!("{} gives the stand no seed", turnout::FILE),
            "write one, or start a service with `--with demo`, whose rows say they are a demonstration",
        )
    })?;
    let target = standing(&described.name, server)?;
    // turnout hands the command the stand's port as STAND_PORT itself.
    say("seed", &format!("{seed}, on {}", target.server));
    let status = turnout::run(&["exec", &target.name, "--", &seed]).map_err(told)?;
    if !status.success() {
        return Err(format!("the seed did not run on {}: what it printed above says why", target.server).into());
    }
    let Some(health) = &stand.health else {
        step!("\nSeeded; {} gives no health to ask whether it took.", turnout::FILE);
        return Ok(());
    };
    let address = target
        .url
        .clone()
        .or(target.address.clone())
        .ok_or("turnout knows no address for the stand to ask")?;
    let url = format!("{}{health}", address.trim_end_matches('/'));
    let body = ask_until_it_answers(&url, Duration::from_secs(90))?;
    let demo = serde_json::from_str::<Value>(&body).ok().and_then(|v| v.get("demo").and_then(Value::as_bool));
    match demo {
        Some(true) => say("health", &format!("{url} answers, and says it is a demonstration")),
        _ => say("health", &format!("{url} answers, without saying it is a demonstration")),
    }
    Ok(())
}

/// GET `url` until it answers below 400, or the wait is over; its body.
fn ask_until_it_answers(url: &str, wait: Duration) -> Result<String, Box<dyn Error>> {
    let client = reqwest::blocking::Client::builder().timeout(Duration::from_secs(10)).build()?;
    let start = Instant::now();
    let mut last = String::from("no answer");
    while start.elapsed() < wait {
        match client.get(url).send() {
            Ok(response) if response.status().as_u16() < 400 => return Ok(response.text().unwrap_or_default()),
            Ok(response) => last = format!("it answered {}", response.status().as_u16()),
            Err(e) => last = e.to_string().lines().next().unwrap_or_default().to_string(),
        }
        std::thread::sleep(Duration::from_secs(2));
    }
    Err(format!("{url} did not answer in {}s: {last}", wait.as_secs()).into())
}

fn image(root: &Path, server: Option<&str>) -> Result<(), Box<dyn Error>> {
    let (described, stand) = described(root)?;
    let image = stand.image.clone().ok_or_else(|| {
        Recipe::boxed(
            format!("{} says nothing builds the stand's image", turnout::FILE),
            "set `stand.image` to the command that builds it",
        )
    })?;
    let target = standing(&described.name, server)?;
    // A directory beside the stand's: the build gets the same machine and
    // the same image cache, and the stand keeps running what it runs.
    let place = format!("{}-image", described.name);
    let dir = format!("{}-image", target.dir.trim_end_matches('/'));
    let places = turnout::places().map_err(told)?;
    match places.iter().find(|p| p.name == place) {
        Some(existing) if existing.restart.as_deref() == Some(image.as_str()) && existing.dir == dir => {}
        Some(_) => {
            turnout::ask(&["path", "edit", &place, "--dir", &dir, "--restart", &image]).map_err(told)?;
        }
        None => {
            turnout::ask(&["path", "add", &place, "--dir", &dir, "--restart", &image]).map_err(told)?;
        }
    }
    say("image", &format!("built on {} in {dir}, beside the stand", target.server));
    let status = turnout::run(&["deploy", &target.name, "--path", &place]).map_err(told)?;
    if !status.success() {
        return Err(format!(
            "the image did not build on {}: turnout's checklist above says why, and the stand runs what it ran",
            target.server
        )
        .into());
    }
    step!("\nThe image of HEAD builds on {}; the stand still runs what it ran.", target.server);
    Ok(())
}

/// What `git` prints in `root`, trimmed; `None` when it fails.
fn git(root: &Path, args: &[&str]) -> Option<String> {
    let out = Process::new("git").args(args).current_dir(root).output().ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
}

/// A run of the image workflow, as GitHub lists it.
struct Run {
    id: u64,
    status: String,
    conclusion: String,
    url: String,
}

fn image_in_ci(root: &Path) -> Result<(), Box<dyn Error>> {
    let workflow = root.join(".github").join("workflows").join(IMAGE_WORKFLOW);
    if !workflow.is_file() {
        return Err(Recipe::boxed(
            format!("no .github/workflows/{IMAGE_WORKFLOW} here: it is the build in CI"),
            "take it from the service form, which writes it",
        ));
    }
    let repo = crate::commands::check::product::Product::read(&crate::commands::doctor::Repo::on_disk(root))
        .github
        .ok_or_else(|| {
            Recipe::boxed(
                "no GitHub repository is named here: `origin` points at none",
                "add the remote with `git remote add origin <url>`",
            )
        })?;
    let head = git(root, &["rev-parse", "HEAD"]).ok_or_else(|| Recipe::boxed("this is not a repository with a commit", "commit first"))?;
    let branch = git(root, &["rev-parse", "--abbrev-ref", "HEAD"])
        .filter(|b| b != "HEAD")
        .ok_or_else(|| Recipe::boxed("HEAD is on no branch: the run is asked for a branch", "check out a branch"))?;
    let pushed = git(root, &["rev-parse", "@{upstream}"]);
    if pushed.as_deref() != Some(head.as_str()) {
        return Err(Recipe::boxed(
            format!("{branch} on GitHub is not HEAD"),
            "push first: the run builds what the branch is there",
        ));
    }

    let api = crate::github::Api::new()?;
    if !api.signed_in() {
        return Err(Recipe::boxed("no GitHub token at hand", "set GH_TOKEN, or run `gh auth login`"));
    }
    let runs = |api: &crate::github::Api| -> Result<Vec<Run>, Box<dyn Error>> {
        let found = api.get(&format!(
            "repos/{repo}/actions/workflows/{IMAGE_WORKFLOW}/runs?event=workflow_dispatch&head_sha={head}&per_page=20"
        ))?;
        Ok(found
            .get("workflow_runs")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|run| {
                let text = |key: &str| run.get(key).and_then(Value::as_str).unwrap_or_default().to_string();
                Some(Run {
                    id: run.get("id")?.as_u64()?,
                    status: text("status"),
                    conclusion: text("conclusion"),
                    url: text("html_url"),
                })
            })
            .collect())
    };
    let before: BTreeSet<u64> = runs(&api)?.into_iter().map(|run| run.id).collect();
    api.send(
        "POST",
        &format!("repos/{repo}/actions/workflows/{IMAGE_WORKFLOW}/dispatches"),
        Some(&serde_json::json!({ "ref": branch })),
    )?;
    let short = &head[..head.len().min(7)];
    say("image", &format!("{IMAGE_WORKFLOW} asked to build {short} on {branch}"));

    let start = Instant::now();
    let mut announced = false;
    loop {
        if start.elapsed() > Duration::from_secs(90 * 60) {
            return Err(format!("{IMAGE_WORKFLOW} did not finish in 90 minutes").into());
        }
        std::thread::sleep(Duration::from_secs(if announced { 20 } else { 3 }));
        let Some(Run { status, conclusion, url, .. }) = runs(&api)?.into_iter().find(|run| !before.contains(&run.id)) else {
            if start.elapsed() > Duration::from_secs(120) {
                return Err(format!("GitHub started no run of {IMAGE_WORKFLOW} for {short} in two minutes").into());
            }
            continue;
        };
        if !announced {
            say("run", &url);
            announced = true;
        }
        if status != "completed" {
            continue;
        }
        return if conclusion == "success" {
            step!("\nThe image of {short} builds and starts on both architectures: {url}");
            Ok(())
        } else {
            Err(format!("{IMAGE_WORKFLOW} ended {conclusion} for {short}: {url}").into())
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn target(name: &str, server: &str) -> Target {
        Target {
            name: name.into(),
            app: "demo-svc".into(),
            server: server.into(),
            path: "demo-svc-stand".into(),
            dir: "/srv/demo-svc".into(),
            url: None,
            address: None,
            health: None,
            stand: None,
        }
    }

    #[test]
    fn the_only_target_is_taken_and_several_need_a_server() {
        let one = [target("demo-svc-pi", "pi")];
        assert_eq!(pick(&one, None, "demo-svc").unwrap().unwrap().name, "demo-svc-pi");
        assert_eq!(pick(&one, Some("vps"), "demo-svc").unwrap(), None);
        assert_eq!(pick(&one, None, "other").unwrap(), None);

        let two = [target("demo-svc-pi", "pi"), target("demo-svc-vps", "vps")];
        let error = crate::fail::said(pick(&two, None, "demo-svc").unwrap_err().as_ref());
        assert!(
            error.contains("demo-svc-pi (on pi), demo-svc-vps (on vps)") && error.contains("--server"),
            "{error}"
        );
        assert_eq!(pick(&two, Some("vps"), "demo-svc").unwrap().unwrap().name, "demo-svc-vps");
    }
}
