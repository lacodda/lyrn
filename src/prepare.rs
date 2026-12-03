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

use std::collections::BTreeSet;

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
    /// The step as YAML reads it, which is how two jobs' copies are the same.
    doc: Yaml,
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

/// Whether a script installs system packages.
fn installs_packages(script: &str) -> bool {
    let install =
        Regex::new(r"(?m)^\s*(?:sudo\s+)?(?:apt-get|apt|dnf|yum|snap|apk|pacman)\s+(?:-\S+\s+)*(?:install|add|-S)\b|\b(?:brew|choco|winget|scoop)\s+install\b")
            .expect("a valid pattern");
    install.is_match(script)
}

/// Whether a step reads a secret other than the job's own token, which an
/// action cannot: secrets reach an action only as its inputs.
fn needs_a_secret(text: &str) -> bool {
    let secret = Regex::new(r"secrets\.([A-Za-z_][A-Za-z0-9_]*)").expect("a valid pattern");
    secret.captures_iter(text).any(|c| &c[1] != "GITHUB_TOKEN")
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
            if needs_a_secret(&raw.join("\n")) {
                continue;
            }
            let moved: Vec<String> = raw.iter().map(|l| l.replace("secrets.GITHUB_TOKEN", "github.token")).collect();
            let Some(parsed) = item_doc(&moved) else { continue };
            cut.push((item.0, item.2));
            match hands.iter_mut().find(|h| h.doc == parsed) {
                Some(hand) => {
                    if !hand.jobs.iter().any(|j| j == job) {
                        hand.jobs.push(job.to_string());
                    }
                }
                None => hands.push(Hand {
                    text: moved,
                    doc: parsed,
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
        match hands.iter_mut().find(|h| h.doc == hand.doc) {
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
            out.push_str(&format!("    {line}\n"));
        }
    }
    out
}

/// The action as the repository has it, with whichever of `hands` it does not
/// hold yet put after its own steps.
pub fn add_to(existing: &str, hands: &[Hand]) -> String {
    let doc = YamlLoader::load_from_str(existing).ok().and_then(|d| d.into_iter().next());
    let held: Vec<Yaml> = doc.as_ref().and_then(|d| d["runs"]["steps"].as_vec().cloned()).unwrap_or_default();
    let missing: Vec<&Hand> = hands.iter().filter(|h| !held.contains(&h.doc)).collect();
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
            out.push_str(&format!("{}{line}\n", " ".repeat(list.item_indent)));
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
            added.ends_with("    - name: Install NASM\n      run: sudo apt-get install -y nasm\n"),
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
