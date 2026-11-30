//! Where a repository stands, as git and GitHub see it: the branch and how it
//! sits against its upstream, what the work tree holds, the last release and
//! what has been committed since, and what the CI said about a commit.
//!
//! `status` and `stage` say these things, and they say them from here, so the
//! two can never read the same history two ways. Each thing is data first
//! (what `--json` prints) and a few words second, made from the data.

use jiff::Span;
use jiff::civil::Date;
use serde::Serialize;

use crate::commands::doctor::Git;
use crate::commands::doctor::stack::Updated;
use crate::rigger::Stage;
use crate::template::github::{self, Verdict};

/// How long a stack update holds, as the doctor's stack has it.
const UPDATE_HOLDS_DAYS: i64 = 7;

pub struct Standing {
    pub branch: Option<String>,
    /// `origin/main`, when the branch tracks one.
    pub upstream: Option<String>,
    pub ahead: usize,
    pub behind: usize,
    pub changed: usize,
    pub untracked: usize,
    /// The commit checked out, in full.
    pub head: Option<String>,
    pub release: Option<Release>,
}

/// The newest version tag behind the commit checked out.
#[derive(Serialize)]
pub struct Release {
    pub tag: String,
    pub day: String,
    pub commit: String,
    /// Commit subjects since the tag, newest first.
    pub since: Vec<String>,
}

/// The branch against its upstream, as data.
#[derive(Serialize)]
pub struct BranchFacts<'a> {
    pub name: Option<&'a str>,
    pub upstream: Option<&'a str>,
    pub ahead: usize,
    pub behind: usize,
}

/// What the work tree holds, as data.
#[derive(Serialize)]
pub struct TreeFacts {
    pub changed: usize,
    pub untracked: usize,
}

/// A question that was asked and could not be answered: the JSON says so in
/// the place of the answer, rather than failing the run.
#[derive(Serialize)]
#[serde(untagged)]
pub enum Asked<T> {
    Found(T),
    Failed { error: String },
}

impl Standing {
    pub fn read(git: &Git) -> Standing {
        let line = |args: &[&str]| git.run(args).map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
        let branch = line(&["symbolic-ref", "--quiet", "--short", "HEAD"]);
        let upstream = line(&["rev-parse", "--abbrev-ref", "--symbolic-full-name", "@{u}"]);
        let (behind, ahead) = upstream
            .as_ref()
            .and_then(|_| line(&["rev-list", "--left-right", "--count", "@{u}...HEAD"]))
            .and_then(|counts| {
                let mut parts = counts.split_whitespace().map(|n| n.parse::<usize>().unwrap_or(0));
                Some((parts.next()?, parts.next()?))
            })
            .unwrap_or((0, 0));
        let status = git.run(&["status", "--porcelain"]).unwrap_or_default();
        let untracked = status.lines().filter(|l| l.starts_with("??")).count();
        let changed = status.lines().filter(|l| !l.trim().is_empty()).count() - untracked;
        let release = line(&["describe", "--tags", "--abbrev=0", "--match", "v[0-9]*"]).map(|tag| {
            let since = git
                .run(&["log", "--format=%s", &format!("{tag}..HEAD")])
                .unwrap_or_default()
                .lines()
                .map(str::to_string)
                .collect();
            Release {
                day: line(&["log", "-1", "--format=%cs", &tag]).unwrap_or_default(),
                commit: line(&["rev-list", "-n", "1", &tag]).unwrap_or_default(),
                since,
                tag,
            }
        });
        Standing {
            branch,
            upstream,
            ahead,
            behind,
            changed,
            untracked,
            head: line(&["rev-parse", "HEAD"]),
            release,
        }
    }

    pub fn branch_facts(&self) -> BranchFacts<'_> {
        BranchFacts {
            name: self.branch.as_deref(),
            upstream: self.upstream.as_deref(),
            ahead: self.ahead,
            behind: self.behind,
        }
    }

    pub fn tree_facts(&self) -> TreeFacts {
        TreeFacts {
            changed: self.changed,
            untracked: self.untracked,
        }
    }

    /// The branch against its upstream, in a few words.
    pub fn branch_text(&self) -> String {
        let branch = self.branch.as_deref().map_or("no branch (a detached commit)".to_string(), |b| b.to_string());
        let Some(upstream) = &self.upstream else {
            return format!("{branch}, tracking nothing - never pushed");
        };
        match (self.ahead, self.behind) {
            (0, 0) => format!("{branch}, level with {upstream}"),
            (ahead, 0) => format!("{branch}, {} ahead of {upstream} - not pushed", commits(ahead)),
            (0, behind) => format!("{branch}, {} behind {upstream}", commits(behind)),
            (ahead, behind) => format!("{branch}, {} ahead of {upstream} and {behind} behind", commits(ahead)),
        }
    }

    pub fn tree_text(&self) -> String {
        match (self.changed, self.untracked) {
            (0, 0) => "clean".to_string(),
            (changed, 0) => format!("{} changed", files(changed)),
            (0, untracked) => format!("{} untracked", files(untracked)),
            (changed, untracked) => format!("{} changed, {untracked} untracked", files(changed)),
        }
    }

    pub fn clean(&self) -> bool {
        self.changed == 0 && self.untracked == 0
    }
}

impl Release {
    /// The release and what came after it: "v2.12.0 on 2026-10-13, 3
    /// commits since: 2 feat, 1 fix".
    pub fn text(&self) -> String {
        let at = format!("{} on {}", self.tag, self.day);
        if self.since.is_empty() {
            return format!("{at}, nothing committed since");
        }
        let mut kinds: Vec<(String, usize)> = Vec::new();
        for subject in &self.since {
            let kind = subject
                .split([':', '(', '!'])
                .next()
                .filter(|k| !k.is_empty() && k.chars().all(|c| c.is_ascii_lowercase()))
                .unwrap_or("other")
                .to_string();
            match kinds.iter_mut().find(|(k, _)| *k == kind) {
                Some((_, n)) => *n += 1,
                None => kinds.push((kind, 1)),
            }
        }
        let kinds: Vec<String> = kinds.iter().map(|(k, n)| format!("{n} {k}")).collect();
        format!("{at}, {} since: {}", commits(self.since.len()), kinds.join(", "))
    }
}

/// What GitHub's CI said about a commit.
#[derive(Serialize)]
pub struct CiFacts {
    /// The commit asked about, in full.
    pub commit: String,
    /// `green`, `red`, `running`, `none`, or `unknown` when GitHub could not
    /// be asked.
    pub verdict: &'static str,
    /// The jobs still running, or the ones that failed.
    pub jobs: Vec<String>,
    /// Why GitHub could not be asked.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

impl CiFacts {
    pub fn ask(slug: &str, commit: &str) -> CiFacts {
        let (verdict, jobs, reason) = match github::ci(slug, commit) {
            Ok(Verdict::Green) => ("green", Vec::new(), None),
            Ok(Verdict::NoCi) => ("none", Vec::new(), None),
            Ok(Verdict::Running(names)) => ("running", names, None),
            Ok(Verdict::Failed(names)) => ("red", names, None),
            Err(reason) => ("unknown", Vec::new(), Some(reason.to_string())),
        };
        CiFacts {
            commit: commit.to_string(),
            verdict,
            jobs,
            reason,
        }
    }

    /// What the CI said, in a few words.
    pub fn text(&self) -> String {
        let short = &self.commit[..self.commit.len().min(7)];
        let jobs = self.jobs.join(", ");
        match self.verdict {
            "green" => format!("green on {short}"),
            "none" => format!("nothing ran on {short}"),
            "running" => format!("still running on {short}: {jobs}"),
            "red" => format!("red on {short}: {jobs}"),
            _ => format!("could not ask GitHub - {}", self.reason.as_deref().unwrap_or_default()),
        }
    }

    /// Whether the run is red or still going.
    pub fn is_unfinished(&self) -> bool {
        matches!(self.verdict, "red" | "running")
    }
}

/// When the stack was last brought up to date, and whether that still holds.
#[derive(Serialize)]
pub struct StackFacts {
    /// The day of the last `chore(deps)` commit.
    pub updated: Option<String>,
    pub days_ago: Option<i64>,
    /// Whether the week an update holds for has passed.
    pub due: bool,
    /// The day the update stops holding: past when it is due, ahead when not.
    pub due_on: Option<String>,
    /// The newest version, when it shipped on a stack a week old or more.
    pub skipped_by: Option<String>,
}

impl StackFacts {
    pub fn read(updated: &Updated, today: Date) -> StackFacts {
        let skipped_by = updated.skipped_by.clone();
        let Some((day, days)) = &updated.last else {
            return StackFacts {
                updated: None,
                days_ago: None,
                due: true,
                due_on: None,
                skipped_by,
            };
        };
        let until = day
            .parse::<Date>()
            .ok()
            .and_then(|d| d.checked_add(Span::new().days(UPDATE_HOLDS_DAYS)).ok())
            .unwrap_or(today);
        StackFacts {
            updated: Some(day.clone()),
            days_ago: Some(*days),
            due: until <= today,
            due_on: Some(until.to_string()),
            skipped_by,
        }
    }

    pub fn text(&self) -> String {
        let (Some(day), Some(days), Some(until)) = (&self.updated, self.days_ago, &self.due_on) else {
            return "never brought up to date - no `chore(deps)` commit in the history".to_string();
        };
        let ago = match days {
            0 => "today".to_string(),
            1 => "yesterday".to_string(),
            n => format!("{n} days ago"),
        };
        if self.due {
            format!("updated {ago}, on {day} - due since {until}")
        } else {
            format!("updated {ago}, on {day} - holds until {until}")
        }
    }
}

/// The stage rigger's record says is being built, as data.
#[derive(Serialize)]
pub struct StageFacts {
    pub project: String,
    pub version: String,
    pub title: String,
    /// The tasks still open.
    pub tasks: Vec<TaskFacts>,
}

#[derive(Serialize)]
pub struct TaskFacts {
    pub id: i64,
    pub title: String,
}

impl StageFacts {
    pub fn read(project: &str, stage: &Stage) -> StageFacts {
        StageFacts {
            project: project.to_string(),
            version: stage.version.clone(),
            title: stage.title.clone(),
            tasks: stage
                .tasks
                .iter()
                .map(|(id, task)| TaskFacts {
                    id: *id,
                    title: first_line(task),
                })
                .collect(),
        }
    }
}

/// A task's first line, without the Markdown emphasis a plan wraps it in.
pub fn first_line(task: &str) -> String {
    task.lines().next().unwrap_or_default().replace("**", "")
}

fn commits(n: usize) -> String {
    if n == 1 { "1 commit".to_string() } else { format!("{n} commits") }
}

fn files(n: usize) -> String {
    if n == 1 { "1 file".to_string() } else { format!("{n} files") }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_came_after_a_release_is_counted_by_kind() {
        let release = Release {
            tag: "v1.2.0".into(),
            day: "2026-10-13".into(),
            commit: "abc".into(),
            since: vec![
                "feat(ci): run here".into(),
                "fix: a thing".into(),
                "feat!: break".into(),
                "Merge branch x".into(),
            ],
        };
        assert_eq!(release.text(), "v1.2.0 on 2026-10-13, 4 commits since: 2 feat, 1 fix, 1 other");
    }

    #[test]
    fn an_update_holds_for_a_week() {
        let today = Date::new(2026, 10, 19).unwrap();
        let updated = |day: &str, days: i64| Updated {
            last: Some((day.to_string(), days)),
            skipped_by: None,
        };
        let held = StackFacts::read(&updated("2026-10-13", 6), today);
        assert_eq!(held.text(), "updated 6 days ago, on 2026-10-13 - holds until 2026-10-20");
        assert!(!held.due);
        let due = StackFacts::read(&updated("2026-10-12", 7), today);
        assert_eq!(due.text(), "updated 7 days ago, on 2026-10-12 - due since 2026-10-19");
        assert!(due.due);
        assert!(StackFacts::read(&Updated { last: None, skipped_by: None }, today).due);
    }

    #[test]
    fn a_ci_that_could_not_be_asked_says_why_in_both_forms() {
        let ci = CiFacts {
            commit: "0123456789".into(),
            verdict: "unknown",
            jobs: Vec::new(),
            reason: Some("offline".into()),
        };
        assert_eq!(ci.text(), "could not ask GitHub - offline");
        assert_eq!(serde_json::to_value(&ci).unwrap()["reason"], "offline");
        assert!(!ci.is_unfinished());
    }
}
