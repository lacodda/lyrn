//! `lyrn stage`: the ritual that starts a stage, as one command.
//!
//! A stage is one version, built from the record's plan to a tag. Before its
//! first commit the line asks the same few things every time: what the stage
//! is, whether the last release really went out, whether the tree is clean
//! and level with what was pushed, whether the stack is due its weekly
//! update - which is then the stage's first commit - and what the doctor and
//! the shopfront check say. The command asks them, says what stands in the
//! way, and leaves one line in rigger's record, so the stage's start is in
//! the diary next to the work it began and not only in git.
//!
//! What was asked is built as a model; the report and `--json` are two
//! renderings of it. The line in rigger's record is written either way: it is
//! what the command is for.

use std::error::Error;
use std::path::PathBuf;

use serde::Serialize;

use crate::cli::ReportArgs;
use crate::commands::check::{self, product::Product};
use crate::commands::doctor::stack::Stack;
use crate::commands::doctor::{self, Level, Outcome, Repo};
use crate::commands::standing::{Asked, BranchFacts, CiFacts, Release, StackFacts, StageFacts, Standing, TreeFacts};
use crate::rigger;

/// The last release, and what its CI said.
#[derive(Serialize)]
struct ReleaseFacts<'a> {
    #[serde(flatten)]
    release: &'a Release,
    /// Null when the repository is not on GitHub.
    ci: Option<CiFacts>,
}

/// What a list of outcomes comes to.
#[derive(Serialize)]
struct Summary {
    /// The rules or shopfronts that failed.
    failed: Vec<String>,
    /// The ones that ask for a look.
    to_look_at: Vec<String>,
    passed: usize,
    not_applicable: usize,
}

/// Something that stands in the way of the stage's first commit.
#[derive(Serialize)]
struct InTheWay {
    code: &'static str,
    text: String,
}

/// How the diary of the open sitting took the line.
#[derive(Serialize)]
#[serde(tag = "state", rename_all = "snake_case")]
enum DiaryFacts {
    Sitting { since: String },
    NoSitting,
    Apart,
    NotRead { error: String },
}

/// What came of leaving the line in rigger's record.
#[derive(Serialize)]
#[serde(tag = "state", rename_all = "snake_case")]
enum Record {
    Noted {
        project: String,
        line: String,
        diary: DiaryFacts,
    },
    /// Rigger's record does not hold this repository.
    UnknownRepository,
    /// Rigger could not be asked which project this is.
    NotRead {
        error: String,
    },
    /// The project is known, and the line could not be written.
    Failed {
        project: String,
        error: String,
    },
}

#[derive(Serialize)]
struct Report<'a> {
    path: String,
    name: &'a str,
    stage: Option<Asked<&'a StageFacts>>,
    release: Option<ReleaseFacts<'a>>,
    branch: BranchFacts<'a>,
    tree: TreeFacts,
    stack: Option<&'a StackFacts>,
    doctor: &'a Summary,
    check: &'a Summary,
    in_the_way: &'a [InTheWay],
    record: &'a Record,
}

pub fn run(args: ReportArgs) -> Result<(), Box<dyn Error>> {
    let path = args.path.unwrap_or_else(|| PathBuf::from("."));
    if !path.is_dir() {
        return Err(crate::fail::not_a_directory(&path, "stage"));
    }
    let repo = Repo::read(&path);
    let Some(git) = &repo.git else {
        return Err(crate::fail::Recipe::boxed(
            format!("`{}` is not in a git repository, and a stage ends in a tag, which needs one", path.display()),
            "run `lyrn stage` inside a repository's clone, or `git init` this one first",
        ));
    };
    let product = Product::read(&repo);
    let standing = Standing::read(git);

    let mut in_the_way: Vec<InTheWay> = Vec::new();
    let mut way = |code: &'static str, text: String| in_the_way.push(InTheWay { code, text });
    let mut facts: Vec<String> = Vec::new();

    let project = rigger::project_for(&repo.root);
    let stage = match &project {
        Ok(Some(name)) => rigger::stage(name),
        Ok(None) => Err("rigger's record does not know this repository".to_string()),
        Err(reason) => Err(reason.clone()),
    };
    let stage_facts = match (&project, &stage) {
        (Ok(Some(name)), Ok(Some(stage))) => Some(StageFacts::read(name, stage)),
        _ => None,
    };
    if let Some(stage) = &stage_facts {
        facts.push(format!("Stage {} began", stage.version));
        if let Some(release) = &standing.release
            && crate::registries::version_cmp(&stage.version, &release.tag).is_le()
        {
            way(
                "stage_behind_git",
                format!(
                    "the stage is {}, and {} is already tagged: the record's plan is behind git",
                    stage.version, release.tag
                ),
            );
        }
    } else if matches!(stage, Ok(None)) {
        way("no_stage", "rigger's record names no stage to start".to_string());
    }
    if facts.is_empty() {
        facts.push("A stage began".to_string());
    }
    if let Some(head) = &standing.head {
        facts[0].push_str(&format!(" at {}", &head[..head.len().min(7)]));
    }

    let release = standing.release.as_ref().map(|release| {
        let ci = product.github.as_ref().map(|slug| CiFacts::ask(slug, &release.commit));
        if ci.as_ref().is_some_and(CiFacts::is_unfinished) {
            way(
                "release_ci_not_green",
                format!("the CI of {} is not green: the last release is not finished", release.tag),
            );
        }
        facts.push(format!("{} out on {}", release.tag, release.day));
        ReleaseFacts { release, ci }
    });

    if !standing.clean() {
        way("tree_not_clean", "the work tree is not clean: commit the changes, or put them away".to_string());
    }
    if standing.ahead > 0 {
        way(
            "unpushed_commits",
            "commits are waiting to be pushed: the last stage is not finished until they are".to_string(),
        );
    }
    if standing.behind > 0 {
        way("behind_upstream", "the upstream has commits this branch does not: pull them first".to_string());
    }
    facts.push(format!("tree {}", standing.tree_text()));

    let now = jiff::Timestamp::now();
    let stack = Stack::read(&repo, now)
        .updated
        .map(|updated| StackFacts::read(&updated, now.to_zoned_datetime(jiff::tz::TimeZone::UTC).date()));
    if let Some(stack) = &stack {
        if stack.due {
            way("stack_due", "the stack is due: update it first, in one `chore(deps)` commit".to_string());
            facts.push("stack due".to_string());
        } else {
            let text = stack.text();
            facts.push(format!("stack {}", text.split(", on ").next().unwrap_or(&text)));
        }
    }

    let doctor_outcomes = doctor::check_all(&repo);
    let doctor = summary(doctor_outcomes.iter().map(|(rule, outcome)| (rule.name(), outcome)));
    let check_outcomes = check::check_all(&repo, &product);
    let check = summary(check_outcomes.iter().map(|(shop, outcome)| (shop.name(), outcome)));
    facts.push(format!("doctor: {}", doctor.text()));
    facts.push(format!("check: {}", check.text()));
    if check_outcomes.iter().any(|(_, o)| o.level() == Some(Level::Fail)) {
        way("shopfront_disagrees", "a shopfront disagrees: `lyrn check` says which".to_string());
    }

    // Semicolons between the facts: each of them may hold commas.
    let line = format!("{}.", facts.join("; "));
    let record = match project {
        Ok(Some(name)) => match rigger::note_state(&name, &line) {
            // The line is noted so the stage's start is in the diary beside
            // its work; whether it is depends on a sitting being open.
            Ok(()) => Record::Noted {
                diary: match rigger::diary_of(&name, &line) {
                    Ok(rigger::Diary::Sitting(since)) => DiaryFacts::Sitting { since },
                    Ok(rigger::Diary::NoSitting) => DiaryFacts::NoSitting,
                    Ok(rigger::Diary::Apart) => DiaryFacts::Apart,
                    Err(error) => DiaryFacts::NotRead { error },
                },
                project: name,
                line,
            },
            Err(error) => Record::Failed { project: name, error },
        },
        Ok(None) => Record::UnknownRepository,
        Err(error) => Record::NotRead { error },
    };

    if args.format.json {
        let report = Report {
            path: repo.root.display().to_string(),
            name: &product.name,
            stage: match &stage {
                Err(reason) => Some(Asked::Failed { error: reason.clone() }),
                Ok(_) => stage_facts.as_ref().map(Asked::Found),
            },
            release,
            branch: standing.branch_facts(),
            tree: standing.tree_facts(),
            stack: stack.as_ref(),
            doctor: &doctor,
            check: &check,
            in_the_way: &in_the_way,
            record: &record,
        };
        return crate::out::json(&report);
    }

    say!("lyrn stage: {}, {}\n", repo.root.display(), product.name);
    match (&stage, &stage_facts) {
        (_, Some(stage)) => {
            say!("stage     {} · {}, from rigger's record", stage.version, stage.title);
            for task in &stage.tasks {
                say!("            [{}] {}", task.id, task.title);
            }
        }
        (Ok(_), None) => say!("stage     none - rigger's record has no stage for this project; plan one first"),
        (Err(reason), None) => say!("stage     not read - {reason}"),
    }
    match &release {
        Some(release) => {
            let ci_part = release.ci.as_ref().map_or(String::new(), |c| format!("; CI {}", c.text()));
            say!("release   {}{ci_part}", release.release.text());
        }
        None => say!("release   nothing released yet"),
    }
    say!("tree      {}, {}", standing.tree_text(), standing.branch_text());
    if let Some(stack) = &stack {
        if stack.due {
            say!("stack     {}", stack.text());
            say!("          the stage starts with one `chore(deps)` commit - `lyrn deps` lists what is behind");
        } else {
            say!("stack     {}, so the stage needs no update", stack.text());
        }
    }
    say!("doctor    {}", doctor.text());
    say!("check     {}", check.text());

    say!();
    if in_the_way.is_empty() {
        say!("Nothing stands in the way.");
    } else {
        say!("Before the stage's first commit:");
        for item in &in_the_way {
            say!("  - {}", item.text);
        }
    }

    match &record {
        Record::Noted { project, line, diary } => {
            say!("\nIn rigger's record for {project}: {line}");
            match diary {
                DiaryFacts::Sitting { since } => say!("In the diary of the sitting open since {}.", moment(since)),
                DiaryFacts::NoSitting => say!(
                    "No sitting is open, so the line is in the hub's state block and in no diary - `rigger session start {project}` before `lyrn stage` puts it beside the work."
                ),
                DiaryFacts::Apart => {
                    say!("This rigger keeps state lines apart from the sitting's diary; rigger 0.47.0 puts them in it.")
                }
                DiaryFacts::NotRead { error } => say!("Whether it is in a sitting's diary was not read - {error}"),
            }
        }
        Record::Failed { error, .. } => say!("\nNot recorded in rigger - {error}"),
        Record::UnknownRepository => say!("\nNot recorded: rigger's record does not know this repository"),
        Record::NotRead { error } => say!("\nNot recorded - {error}"),
    }
    Ok(())
}

/// What a list of outcomes comes to.
fn summary<'a>(outcomes: impl Iterator<Item = (&'a str, &'a Outcome)>) -> Summary {
    let mut summary = Summary {
        failed: Vec::new(),
        to_look_at: Vec::new(),
        passed: 0,
        not_applicable: 0,
    };
    for (name, outcome) in outcomes {
        match (outcome, outcome.level()) {
            (Outcome::Pass(_), _) => summary.passed += 1,
            (Outcome::Skip(_), _) => summary.not_applicable += 1,
            (_, Some(Level::Fail)) => summary.failed.push(name.to_string()),
            _ => summary.to_look_at.push(name.to_string()),
        }
    }
    summary
}

impl Summary {
    /// "1 failed (audit), 12 passed".
    fn text(&self) -> String {
        let mut parts = Vec::new();
        if !self.failed.is_empty() {
            parts.push(format!("{} failed ({})", self.failed.len(), self.failed.join(", ")));
        }
        if !self.to_look_at.is_empty() {
            parts.push(format!("{} to look at ({})", self.to_look_at.len(), self.to_look_at.join(", ")));
        }
        parts.push(format!("{} passed", self.passed));
        if self.not_applicable > 0 {
            parts.push(format!("{} not applicable", self.not_applicable));
        }
        parts.join(", ")
    }
}

/// `2026-11-09T11:09:11Z` as `2026-11-09 11:09 UTC`; anything else as it is.
fn moment(stamp: &str) -> String {
    match stamp.split_once('T') {
        Some((day, time)) if time.len() >= 5 && stamp.ends_with('Z') => format!("{day} {} UTC", &time[..5]),
        _ => stamp.to_string(),
    }
}
