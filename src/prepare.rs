//! The standard's hook for what a build needs besides Rust.
//!
//! protoc for austeris' service contracts, NASM for nitid's AVIF: a crate's
//! build may need a program the runner does not have. A repository says so
//! once, in its own composite action at [`ACTION`], and every job of the
//! standard that builds takes it right after its Rust cache, by a step that
//! runs only where the file is there:
//!
//! ```yaml
//! - if: hashFiles('.github/actions/prepare/action.yml') != ''
//!   uses: ./.github/actions/prepare
//! ```
//!
//! Before the hook, such steps were written into each job by hand - austeris
//! set up protoc in six jobs, nitid NASM in its shopfronts - and every one of
//! them was a line the standard's next change collided with. They are what
//! the hook is for, not a departure from the standard: `lyrn upgrade` moves
//! them into the action before it merges, and `lyrn doctor` finds any written
//! beside the hook since. Both by the one rule here: a preparation step is a
//! step among a job's first ones, before any of the project's own commands,
//! that sets up a program - an action the standard itself never uses, or a
//! system package manager's install.
//!
//! A step of a job and a step of an action are not written alike. A job has a
//! shell for the steps that name none; an action has not, and GitHub refuses
//! the whole of one with a script and no `shell:`. A job runs on the systems it
//! names; the action runs in every job that builds, so `apt-get` has to say it
//! is for Linux. A step that moves is told both.

use std::collections::{BTreeMap, BTreeSet};

use regex::Regex;
use yaml_rust2::{Yaml, YamlLoader};

use crate::generate::Contents;
use crate::model::Form;

/// The repository's action that prepares a build.
pub const ACTION: &str = ".github/actions/prepare/action.yml";

/// How a step names it.
pub const USES: &str = "./.github/actions/prepare";

/// A step that prepares the machine, as a job wrote it by hand.
#[derive(Debug, Clone)]
pub struct Hand {
    /// Its lines - the comments right above it, then the step - at the
    /// indentation of a list's items, as an action's steps take it.
    text: Vec<String>,
    /// What it does, which is how two jobs' copies are the same.
    work: Work,
    /// What it sets up, for a finding: the action, or the script's first line.
    pub what: String,
    /// The jobs that wrote it, by id.
    pub jobs: Vec<String>,
}

/// A list of steps as written: a job's, or a composite action's.
struct List {
    job: Option<String>,
    item_indent: usize,
    /// Each step: the first of the comment lines above it, its `- ` line, and
    /// the line after its last.
    items: Vec<(usize, usize, usize)>,
    /// The line after the list's last step.
    end: usize,
}

fn indent(line: &str) -> usize {
    line.len() - line.trim_start_matches(' ').len()
}

/// Nothing a structure is read from: an empty line, or a comment.
fn blank(line: &str) -> bool {
    let trimmed = line.trim();
    trimmed.is_empty() || trimmed.starts_with('#')
}

/// Every `steps:` list of a workflow or an action, in the order written.
fn lists(lines: &[&str]) -> Vec<List> {
    let jobs_at = lines.iter().position(|l| l.trim_end() == "jobs:" && indent(l) == 0);
    let job_indent = jobs_at.and_then(|at| lines[at + 1..].iter().find(|l| !blank(l)).map(|l| indent(l)));
    let mut out = Vec::new();
    for (at, line) in lines.iter().enumerate() {
        if line.trim() != "steps:" {
            continue;
        }
        let key_indent = indent(line);
        let job = match (jobs_at, job_indent) {
            (Some(jobs), Some(job_indent)) if at > jobs => lines[jobs + 1..at]
                .iter()
                .rev()
                .find(|l| !blank(l) && indent(l) == job_indent)
                .map(|l| l.trim().trim_end_matches(':').to_string()),
            _ => None,
        };
        let Some(first) = (at + 1..lines.len()).find(|&i| !blank(lines[i])) else {
            continue;
        };
        if !lines[first].trim_start().starts_with("- ") || indent(lines[first]) < key_indent {
            continue;
        }
        let item_indent = indent(lines[first]);
        // The list runs until a line that is not one of its items or inside one.
        let mut stop = lines.len();
        for (i, line) in lines.iter().enumerate().skip(first) {
            if blank(line) {
                continue;
            }
            let at_items = indent(line) == item_indent && line.trim_start().starts_with("- ");
            if indent(line) < item_indent || (indent(line) == item_indent && !at_items) {
                stop = i;
                break;
            }
        }
        // What stands between the last step and the next key - an empty line,
        // the comment above the next job - is not the step's.
        let mut end = stop;
        while end > first && (lines[end - 1].trim().is_empty() || (blank(lines[end - 1]) && indent(lines[end - 1]) <= item_indent)) {
            end -= 1;
        }
        let starts: Vec<usize> = (first..end)
            .filter(|&i| indent(lines[i]) == item_indent && lines[i].trim_start().starts_with("- "))
            .collect();
        let mut items = Vec::new();
        for (n, &start) in starts.iter().enumerate() {
            let mut lead = start;
            while lead > first.min(start) && lines[lead - 1].trim_start().starts_with('#') && indent(lines[lead - 1]) == item_indent {
                lead -= 1;
            }
            // The comments of the first step sit above the list's first line.
            if n == 0 {
                while lead > at + 1 && lines[lead - 1].trim_start().starts_with('#') && indent(lines[lead - 1]) == item_indent {
                    lead -= 1;
                }
            }
            let next = starts.get(n + 1).copied().unwrap_or(end);
            let mut last = next;
            if n + 1 < starts.len() {
                // The next step's comments are the next step's.
                while last > start && lines[last - 1].trim_start().starts_with('#') && indent(lines[last - 1]) == item_indent {
                    last -= 1;
                }
            }
            items.push((lead, start, last));
        }
        out.push(List { job, item_indent, items, end });
    }
    out
}

/// What the standard's own workflows say: every action they use, by name,
/// and every line they hold. What every form writes is the standard, and a
/// step outside it is the repository's - the desktop form's own
/// `apt-get install` of WebKit is no hand's work.
pub struct Standard {
    actions: BTreeSet<String>,
    lines: BTreeSet<String>,
}

impl Standard {
    pub fn read() -> Standard {
        let uses = Regex::new(r"(?m)^\s*(?:-\s+)?uses:\s*([^\s@#]+)").expect("a valid pattern");
        let mut actions = BTreeSet::new();
        let mut lines = BTreeSet::new();
        for form in Form::ALL {
            for file in crate::templates::sources_for(*form) {
                let Contents::Text(text) = file.contents else { continue };
                if file.path.starts_with(".github/") && file.path.ends_with(".yml") {
                    actions.extend(uses.captures_iter(text).map(|c| c[1].to_ascii_lowercase()));
                    for line in text.lines().map(str::trim).filter(|l| !l.is_empty()) {
                        // A one-line script is said on its key's line.
                        if let Some(script) = line.trim_start_matches("- ").strip_prefix("run:") {
                            lines.insert(script.trim().to_string());
                        }
                        lines.insert(line.to_string());
                    }
                }
            }
        }
        Standard { actions, lines }
    }

    /// Whether the standard uses the action `name`.
    fn uses(&self, name: &str) -> bool {
        self.actions.contains(&name.to_ascii_lowercase())
    }

    /// Whether a script is one of the standard's: every line of it is.
    fn wrote(&self, script: &str) -> bool {
        script.lines().map(str::trim).filter(|l| !l.is_empty()).all(|l| self.lines.contains(l))
    }
}

/// The systems whose package managers a script installs with, as
/// `runner.os` names them.
fn installs_on(script: &str) -> Vec<&'static str> {
    [
        (
            "Linux",
            r"(?m)^\s*(?:sudo\s+)?(?:apt-get|apt|dnf|yum|snap|apk|pacman)\s+(?:-\S+\s+)*(?:install|add|-S)\b",
        ),
        ("macOS", r"\bbrew\s+install\b"),
        ("Windows", r"\b(?:choco|winget|scoop)\s+install\b"),
    ]
    .into_iter()
    .filter(|(_, install)| Regex::new(install).expect("a valid pattern").is_match(script))
    .map(|(system, _)| system)
    .collect()
}

/// Whether a script installs system packages.
fn installs_packages(script: &str) -> bool {
    !installs_on(script).is_empty()
}

/// Whether a step says what only a job's step can: a secret other than the
/// job's own token, a variable of the repository, what another job answered -
/// they reach an action only as its inputs - or a time limit, which no step of
/// an action has.
fn is_the_job_s_alone(text: &str) -> bool {
    let secret = Regex::new(r"secrets\.([A-Za-z_][A-Za-z0-9_]*)").expect("a valid pattern");
    let others = Regex::new(r"\$\{\{[^}]*\b(?:vars|needs)\.|(?m)^(?:- )?\s*timeout-minutes:").expect("a valid pattern");
    secret.captures_iter(text).any(|c| &c[1] != "GITHUB_TOKEN") || others.is_match(text)
}

/// The condition that keeps a step on the one system its package manager is
/// of; none for a script that chooses between several itself.
fn system_condition(script: &str) -> Option<String> {
    match installs_on(script).as_slice() {
        [system] => Some(format!("runner.os == '{system}'")),
        _ => None,
    }
}

/// The shell a script gets where nothing names one: GitHub's own choice for
/// the system the step is for.
fn shell_for(step: &Yaml, runs_on: Option<&str>) -> &'static str {
    let script = step["run"].as_str().unwrap_or_default();
    let condition = step["if"].as_str().unwrap_or_default();
    let windows = installs_on(script) == ["Windows"]
        || condition.contains("runner.os == 'Windows'")
        || runs_on.is_some_and(|label| label.to_ascii_lowercase().starts_with("windows"));
    if windows { "pwsh" } else { "bash" }
}

/// What a step does, by its keys: not what it is called, and with what an
/// action's step has to say filled in where it does not.
type Work = BTreeMap<String, Yaml>;

fn work(step: &Yaml) -> Work {
    let mut out = Work::new();
    for (key, value) in step.as_hash().into_iter().flatten() {
        let Some(key) = key.as_str().filter(|k| *k != "name") else { continue };
        let value = match (key, value.as_str()) {
            ("if", Some(condition)) => {
                let bare = condition.trim();
                let bare = bare.strip_prefix("${{").and_then(|c| c.strip_suffix("}}")).unwrap_or(bare);
                Yaml::String(bare.trim().to_string())
            }
            ("run", Some(script)) => Yaml::String(script.trim().to_string()),
            _ => value.clone(),
        };
        out.insert(key.to_string(), value);
    }
    if let Some(script) = step["run"].as_str() {
        out.entry("shell".to_string())
            .or_insert_with(|| Yaml::String(shell_for(step, None).to_string()));
        if let Some(condition) = system_condition(script) {
            out.entry("if".to_string()).or_insert(Yaml::String(condition));
        }
    }
    out
}

/// A step's line as a list indented by `column` holds it: an empty one stays
/// empty.
fn listed(line: &str, column: usize) -> String {
    if line.is_empty() {
        String::new()
    } else {
        format!("{}{line}", " ".repeat(column))
    }
}

/// The line of a step that opens its `run`, and the column its keys stand in.
fn run_line(text: &[String]) -> Option<(usize, usize)> {
    let first = text.iter().position(|l| l.starts_with("- "))?;
    let column = text[first].len() - text[first][1..].trim_start().len();
    let at = (first..text.len()).find(|&i| (i == first || indent(&text[i]) == column) && text[i].get(column..).is_some_and(|l| l.starts_with("run:")))?;
    Some((at, column))
}

/// `keys` said right above a step's `run`.
fn say_above_run(text: &mut Vec<String>, keys: &[String]) {
    let (Some((at, column)), false) = (run_line(text), keys.is_empty()) else {
        return;
    };
    let pad = " ".repeat(column);
    let mut said: Vec<String> = keys.iter().map(|k| format!("{pad}{k}")).collect();
    if text[at].starts_with("- ") {
        // `run` was the step's first key: the dash goes to what is first now.
        said[0] = format!("-{}{}", &pad[1..], keys[0]);
        text[at] = format!("{pad}{}", &text[at][column..]);
    }
    text.splice(at..at, said);
}

/// A step as one item of a list, its lines at no indentation.
fn item_text(lines: &[&str], (lead, _, last): (usize, usize, usize), item_indent: usize) -> Vec<String> {
    lines[lead..last]
        .iter()
        .map(|l| {
            let l = l.trim_end_matches(['\n', '\r']);
            if l.len() >= item_indent && l[..item_indent].trim().is_empty() {
                l[item_indent..].to_string()
            } else {
                l.trim_start().to_string()
            }
        })
        .collect()
}

/// A list item read back as the step it is.
fn item_doc(text: &[String]) -> Option<Yaml> {
    let docs = YamlLoader::load_from_str(&text.join("\n")).ok()?;
    docs.first()?.as_vec()?.first().cloned()
}

/// The preparation steps a workflow's jobs wrote by hand, and the workflow
/// without them - in the jobs `hooked` says take the hook, and only there,
/// since elsewhere nothing would run them in their place. `None` when there
/// are none.
pub fn take_out(text: &str, hooked: &dyn Fn(&str) -> bool, standard: &Standard) -> Option<(String, Vec<Hand>)> {
    let doc = YamlLoader::load_from_str(text).ok()?.into_iter().next()?;
    let lines: Vec<&str> = text.split_inclusive('\n').collect();
    let mut hands: Vec<Hand> = Vec::new();
    let mut cut: Vec<(usize, usize)> = Vec::new();
    for list in lists(&lines) {
        let Some(job) = list.job.as_deref().filter(|job| hooked(job)) else { continue };
        let Some(steps) = doc["jobs"][job]["steps"].as_vec() else { continue };
        // The shell a script of this job gets when it names none.
        let default = [&doc["jobs"][job], &doc].into_iter().find_map(|d| d["defaults"]["run"]["shell"].as_str());
        let runs_on = doc["jobs"][job]["runs-on"].as_str();
        // Read as text and as YAML, the two have to agree step for step.
        if steps.len() != list.items.len() {
            continue;
        }
        for (step, item) in steps.iter().zip(&list.items) {
            let uses = step["uses"].as_str();
            let run = step["run"].as_str();
            let installs = run.is_some_and(installs_packages);
            if uses.is_none() && !installs {
                // A script of the standard's own - msrv reads rust-version
                // before its toolchain - is part of the setup; the project's
                // own commands start at the first one that is not, and the
                // setup ends there.
                if run.is_some_and(|r| standard.wrote(r)) {
                    continue;
                }
                break;
            }
            let name = uses.map(|u| u.split('@').next().unwrap_or(u).to_ascii_lowercase());
            let foreign = name.as_deref().is_some_and(|n| !standard.uses(n) && !n.starts_with("./"));
            let own_install = installs && !run.is_some_and(|r| standard.wrote(r));
            if !(foreign || own_install) {
                continue;
            }
            let raw = item_text(&lines, *item, list.item_indent);
            if is_the_job_s_alone(&raw.join("\n")) {
                continue;
            }
            let mut moved: Vec<String> = raw.iter().map(|l| l.replace("secrets.GITHUB_TOKEN", "github.token")).collect();
            if let Some(script) = run {
                let mut keys = Vec::new();
                if step["if"].is_badvalue() {
                    keys.extend(system_condition(script).map(|c| format!("if: {c}")));
                }
                if step["shell"].is_badvalue() {
                    keys.push(format!("shell: {}", default.unwrap_or_else(|| shell_for(step, runs_on))));
                }
                say_above_run(&mut moved, &keys);
            }
            let Some(parsed) = item_doc(&moved) else { continue };
            let does = work(&parsed);
            cut.push((item.0, item.2));
            match hands.iter_mut().find(|h| h.work == does) {
                Some(hand) => {
                    if !hand.jobs.iter().any(|j| j == job) {
                        hand.jobs.push(job.to_string());
                    }
                }
                None => hands.push(Hand {
                    text: moved,
                    work: does,
                    what: uses.map_or_else(
                        || {
                            run.and_then(|r| r.lines().map(str::trim).find(|l| !l.is_empty()))
                                .unwrap_or_default()
                                .to_string()
                        },
                        |u| u.split('@').next().unwrap_or(u).to_string(),
                    ),
                    jobs: vec![job.to_string()],
                }),
            }
        }
    }
    if hands.is_empty() {
        return None;
    }
    let kept: String = lines
        .iter()
        .enumerate()
        .filter(|(i, _)| !cut.iter().any(|(from, to)| (*from..*to).contains(i)))
        .map(|(_, l)| *l)
        .collect();
    Some((kept, hands))
}

/// `more` added to `hands`, a step two files both wrote said once.
pub fn gather(hands: &mut Vec<Hand>, more: Vec<Hand>) {
    for hand in more {
        match hands.iter_mut().find(|h| h.work == hand.work) {
            Some(same) => same.jobs.extend(hand.jobs.into_iter().filter(|j| !same.jobs.contains(j)).collect::<Vec<_>>()),
            None => hands.push(hand),
        }
    }
}

/// The jobs of a workflow that take the hook.
pub fn hooked_jobs(text: &str) -> Vec<String> {
    let Some(doc) = YamlLoader::load_from_str(text).ok().and_then(|d| d.into_iter().next()) else {
        return Vec::new();
    };
    let Some(jobs) = doc["jobs"].as_hash() else { return Vec::new() };
    jobs.iter()
        .filter(|(_, job)| {
            job["steps"]
                .as_vec()
                .is_some_and(|steps| steps.iter().any(|s| s["uses"].as_str().is_some_and(|u| u.trim_end_matches('/') == USES)))
        })
        .filter_map(|(id, _)| id.as_str().map(str::to_string))
        .collect()
}

/// The action that prepares a build, holding `hands`.
pub fn action(hands: &[Hand]) -> String {
    let mut out = String::from(
        "# What a build here needs besides Rust. Every job of the line's standard\n\
         # that builds takes it right after its Rust cache, by a step that runs\n\
         # only while this file is there.\n\
         name: Prepare\n\
         description: What a build needs besides Rust\n\
         runs:\n  using: composite\n  steps:\n",
    );
    for hand in hands {
        for line in &hand.text {
            out.push_str(&listed(line, 4));
            out.push('\n');
        }
    }
    out
}

/// Whether a file is an action of the repository's own: the one it is, or one
/// it keeps beside its workflows.
pub fn is_action(path: &str) -> bool {
    let (dir, name) = path.rsplit_once('/').unwrap_or(("", path));
    matches!(name, "action.yml" | "action.yaml") && (dir.is_empty() || dir.starts_with(".github/actions/"))
}

/// A composite action with a `shell:` on every script that named none, and how
/// many those were: GitHub refuses the whole action for one. `None` when there
/// is nothing to say.
pub fn with_shells(action: &str) -> Option<(String, usize)> {
    let doc = YamlLoader::load_from_str(action).ok()?.into_iter().next()?;
    if doc["runs"]["using"].as_str() != Some("composite") {
        return None;
    }
    let steps = doc["runs"]["steps"].as_vec()?;
    let eol = if action.contains("\r\n") { "\r\n" } else { "\n" };
    let lines: Vec<&str> = action.split_inclusive('\n').collect();
    let list = lists(&lines).into_iter().find(|l| l.job.is_none() && l.items.len() == steps.len())?;
    let mut out: Vec<String> = lines.iter().map(|l| l.to_string()).collect();
    let mut said = 0;
    // From the last, so that the lines above stay where they were read.
    for (step, item) in steps.iter().zip(&list.items).rev() {
        if step["run"].is_badvalue() || !step["shell"].is_badvalue() {
            continue;
        }
        let mut text = item_text(&lines, *item, list.item_indent);
        say_above_run(&mut text, &[format!("shell: {}", shell_for(step, None))]);
        out.splice(item.0..item.2, text.iter().map(|l| format!("{}{eol}", listed(l, list.item_indent))));
        said += 1;
    }
    (said > 0).then(|| (out.concat(), said))
}

/// The action as the repository has it, with whichever of `hands` it does not
/// hold yet put after its own steps, and a shell for each script without one.
pub fn add_to(existing: &str, hands: &[Hand]) -> String {
    let doc = YamlLoader::load_from_str(existing).ok().and_then(|d| d.into_iter().next());
    let held: Vec<Work> = doc
        .as_ref()
        .and_then(|d| d["runs"]["steps"].as_vec())
        .map(|steps| steps.iter().map(work).collect())
        .unwrap_or_default();
    let shelled = with_shells(existing).map(|(text, _)| text);
    let existing = shelled.as_deref().unwrap_or(existing);
    let missing: Vec<&Hand> = hands.iter().filter(|h| !held.contains(&h.work)).collect();
    if missing.is_empty() {
        return existing.to_string();
    }
    let lines: Vec<&str> = existing.split_inclusive('\n').collect();
    let Some(list) = lists(&lines).into_iter().find(|l| l.job.is_none()) else {
        // An action with no steps to add to: the hook's own, whole.
        return action(hands);
    };
    let mut out: String = lines[..list.end].concat();
    if !out.ends_with('\n') {
        out.push('\n');
    }
    for hand in missing {
        for line in &hand.text {
            out.push_str(&listed(line, list.item_indent));
            out.push('\n');
        }
    }
    out.push_str(&lines[list.end..].concat());
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// austeris' case: protoc set up by hand in two jobs, after the cache, with
    /// the token only an action's own context gives it.
    const CI: &str = "\
name: CI
on: push
jobs:
  check:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v7
      - uses: dtolnay/rust-toolchain@stable
      - uses: Swatinem/rust-cache@v2
      # The proto crate compiles the service contracts at build time.
      - uses: arduino/setup-protoc@v3
        with:
          repo-token: ${{ secrets.GITHUB_TOKEN }}
      - if: hashFiles('.github/actions/prepare/action.yml') != ''
        uses: ./.github/actions/prepare
      - run: cargo test
      - uses: codecov/codecov-action@v5
  msrv:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v7
      - uses: Swatinem/rust-cache@v2
      - uses: arduino/setup-protoc@v3
        with:
          repo-token: ${{ secrets.GITHUB_TOKEN }}
      - name: Install NASM
        run: sudo apt-get install -y nasm
      - if: hashFiles('.github/actions/prepare/action.yml') != ''
        uses: ./.github/actions/prepare
      - run: cargo check

  # Not built here, so nothing would run the action in its place.
  docs:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v7
      - uses: some/other-setup@v1
      - run: pnpm build
";

    fn standard() -> Standard {
        Standard {
            actions: ["actions/checkout", "dtolnay/rust-toolchain", "swatinem/rust-cache"]
                .iter()
                .map(|s| s.to_string())
                .collect(),
            lines: BTreeSet::new(),
        }
    }

    fn hooked(text: &str) -> impl Fn(&str) -> bool {
        let jobs = hooked_jobs(text);
        move |job: &str| jobs.iter().any(|j| j == job)
    }

    #[test]
    fn the_steps_a_job_prepared_by_hand_move_into_the_hook_s_action() {
        let (kept, hands) = take_out(CI, &hooked(CI), &standard()).expect("hand steps are found");
        assert_eq!(hooked_jobs(CI), ["check", "msrv"]);
        // One protoc, said once for both jobs that wrote it; NASM, by its script.
        assert_eq!(hands.len(), 2, "{hands:?}");
        assert_eq!(hands[0].what, "arduino/setup-protoc");
        assert_eq!(hands[0].jobs, ["check", "msrv"]);
        assert_eq!(hands[1].what, "sudo apt-get install -y nasm");
        assert!(!kept.contains("setup-protoc") && !kept.contains("nasm"), "{kept}");
        assert!(!kept.contains("service contracts"), "the step's comment goes with it:\n{kept}");
        // What is not preparation stays: the hook, the project's commands, a
        // step after them, and the job without the hook.
        for stays in [
            "uses: ./.github/actions/prepare",
            "run: cargo test",
            "codecov/codecov-action",
            "some/other-setup",
            "# Not built here",
        ] {
            assert!(kept.contains(stays), "`{stays}` went:\n{kept}");
        }
        assert!(YamlLoader::load_from_str(&kept).is_ok(), "{kept}");

        let action = action(&hands);
        let doc = &YamlLoader::load_from_str(&action).unwrap()[0];
        assert_eq!(doc["runs"]["using"].as_str(), Some("composite"));
        let steps = doc["runs"]["steps"].as_vec().unwrap();
        assert_eq!(steps.len(), 2);
        // An action has no `secrets`: the job's token is `github.token` there.
        assert_eq!(steps[0]["with"]["repo-token"].as_str(), Some("${{ github.token }}"));
        assert!(action.contains("    # The proto crate compiles"), "{action}");
        assert_eq!(steps[1]["run"].as_str(), Some("sudo apt-get install -y nasm"));
        assert!(with_shells(&action).is_none(), "every script names its shell:\n{action}");
    }

    /// nitid's case: one job for three systems and one for Linux, each with
    /// its own words for the same packages, and NASM beside them. GitHub
    /// refused the action, and the packages were in it twice.
    #[test]
    fn a_step_that_moves_says_what_an_action_s_step_has_to() {
        let hook = "      - if: hashFiles('.github/actions/prepare/action.yml') != ''\n        uses: ./.github/actions/prepare\n";
        let ci = format!(
            "jobs:
  check:
    runs-on: ${{{{ matrix.os }}}}
    steps:
      - name: Install Linux build deps (winit/wgpu)
        if: runner.os == 'Linux'
        # A broken index of somebody else's stops no build.
        run: |
          sudo apt-get update || echo carrying on
          sudo apt-get install -y libxkbcommon-dev

      - name: Install NASM (rav1d, for AVIF)
        uses: ilammy/setup-nasm@v1
{hook}      - run: cargo test
  msrv:
    runs-on: ubuntu-latest
    steps:
      - name: Install Linux build deps
        run: |
          sudo apt-get update || echo carrying on
          sudo apt-get install -y libxkbcommon-dev
{hook}  windows:
    runs-on: windows-latest
    steps:
      - run: choco install ninja
{hook}  named:
    runs-on: windows-latest
    defaults:
      run:
        shell: cmd
    steps:
      - run: winget install meson
{hook}"
        );
        let (_, hands) = take_out(&ci, &hooked(&ci), &standard()).unwrap();
        let action = action(&hands);
        let steps = "  steps:
    - name: Install Linux build deps (winit/wgpu)
      if: runner.os == 'Linux'
      # A broken index of somebody else's stops no build.
      shell: bash
      run: |
        sudo apt-get update || echo carrying on
        sudo apt-get install -y libxkbcommon-dev

    - name: Install NASM (rav1d, for AVIF)
      uses: ilammy/setup-nasm@v1
    - if: runner.os == 'Windows'
      shell: pwsh
      run: choco install ninja
    - if: runner.os == 'Windows'
      shell: cmd
      run: winget install meson
";
        assert!(action.ends_with(steps), "{action}");
        assert_eq!(hands[0].jobs, ["check", "msrv"], "said once for both");
    }

    /// What an earlier lyrn wrote is put right, and what it holds is known for
    /// what it is.
    #[test]
    fn a_script_without_a_shell_gets_one() {
        let written = "name: Prepare
runs:
  using: composite
  steps:
    # NASM, for the kernels.
    - name: Install NASM
      if: runner.os == 'Linux'
      run: |
        sudo apt-get install -y nasm

        nasm --version
    - uses: some/setup@v1
    - run: choco install nasm
      shell: pwsh
    - run: echo ready
";
        let (right, said) = with_shells(written).unwrap();
        assert_eq!(said, 2);
        assert_eq!(
            right,
            written
                .replace("      run: |\n", "      shell: bash\n      run: |\n")
                .replace("    - run: echo ready\n", "    - shell: bash\n      run: echo ready\n")
        );
        assert!(with_shells(&right).is_none());
        let crlf = written.replace('\n', "\r\n");
        assert_eq!(with_shells(&crlf).unwrap().0, right.replace('\n', "\r\n"));
        // An action that runs a program of its own has no steps to shell.
        assert!(with_shells("runs:\n  using: node24\n  main: index.js\n").is_none());

        let ci = "jobs:
  msrv:
    runs-on: ubuntu-latest
    steps:
      - run: |
          sudo apt-get install -y nasm

          nasm --version
      - uses: ./.github/actions/prepare
";
        let (_, hands) = take_out(ci, &hooked(ci), &standard()).unwrap();
        assert_eq!(add_to(written, &hands), right, "held already, and shelled");
    }

    #[test]
    fn an_action_is_known_by_its_place() {
        for path in ["action.yml", ".github/actions/prepare/action.yml", ".github/actions/deep/er/action.yaml"] {
            assert!(is_action(path), "{path}");
        }
        for path in [".github/workflows/action.yml", "docs/action.yml", ".github/actions/prepare/index.js"] {
            assert!(!is_action(path), "{path}");
        }
    }

    #[test]
    fn an_action_already_there_gets_only_what_it_lacks() {
        let (_, hands) = take_out(CI, &hooked(CI), &standard()).unwrap();
        let existing =
            "name: Prepare\nruns:\n  using: composite\n  steps:\n    - uses: arduino/setup-protoc@v3\n      with:\n        repo-token: ${{ github.token }}\n";
        let added = add_to(existing, &hands);
        assert!(added.starts_with(existing), "{added}");
        assert_eq!(added.matches("setup-protoc").count(), 1, "{added}");
        assert!(
            added.ends_with("    - name: Install NASM\n      if: runner.os == 'Linux'\n      shell: bash\n      run: sudo apt-get install -y nasm\n"),
            "{added}"
        );
        assert_eq!(add_to(&added, &hands), added, "nothing twice");
    }

    #[test]
    fn what_cannot_move_or_is_no_preparation_stays() {
        // A secret an action cannot read; a job without the hook.
        let secret = CI.replace("${{ secrets.GITHUB_TOKEN }}", "${{ secrets.PROTOC_TOKEN }}");
        let (kept, hands) = take_out(&secret, &hooked(&secret), &standard()).unwrap();
        assert_eq!(hands.len(), 1);
        assert!(kept.contains("secrets.PROTOC_TOKEN"), "{kept}");
        // Nor a variable, nor a limit of time, which no step of an action has.
        for alone in ["        env:\n          MIRROR: ${{ vars.MIRROR }}\n", "        timeout-minutes: 5\n"] {
            let ci = CI.replace("      - name: Install NASM\n", &format!("      - name: Install NASM\n{alone}"));
            let (kept, hands) = take_out(&ci, &hooked(&ci), &standard()).unwrap();
            assert_eq!(hands.len(), 1, "{alone}");
            assert!(kept.contains("apt-get install -y nasm"), "{kept}");
        }
        assert!(take_out(CI, &|_| false, &standard()).is_none());
        // The standard's own actions and scripts are no hand's work.
        let mut all = standard();
        all.actions.insert("arduino/setup-protoc".to_string());
        let (_, hands) = take_out(CI, &hooked(CI), &all).unwrap();
        assert_eq!(hands.iter().map(|h| h.what.as_str()).collect::<Vec<_>>(), ["sudo apt-get install -y nasm"]);
        all.lines.insert("sudo apt-get install -y nasm".to_string());
        assert!(take_out(CI, &hooked(CI), &all).is_none());
    }

    /// What the forms write is the standard: its actions, and its own
    /// package installs - the desktop form's WebKit - are nothing to move.
    #[test]
    fn the_standard_is_what_its_workflows_say() {
        let standard = Standard::read();
        for name in ["actions/checkout", "Swatinem/rust-cache", "dtolnay/rust-toolchain", "pnpm/action-setup"] {
            assert!(standard.uses(name), "{name} is not the standard's");
        }
        assert!(!standard.uses("arduino/setup-protoc"));
        assert!(
            standard.wrote("sudo apt-get update\nsudo apt-get install -y libwebkit2gtk-4.1-dev libgtk-3-dev libsoup-3.0-dev libjavascriptcoregtk-4.1-dev\n")
        );
        assert!(!standard.wrote("sudo apt-get install -y nasm"));
    }
}
