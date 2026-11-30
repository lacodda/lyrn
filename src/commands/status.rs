//! `lyrn status`: where the repository stands, on one screen.
//!
//! The branch against what was pushed, the work tree, the last release and
//! what has been committed since, what GitHub's CI said about the last pushed
//! commit, how old the stack is, and the stage rigger's record says is being
//! built. Each line comes from the place that knows it - git, GitHub, the
//! history, the record - and none of it is kept here.
//!
//! What was found is built once, as a model; the report and `--json` are two
//! renderings of it, so they cannot say different things.

use std::error::Error;
use std::path::PathBuf;

use serde::Serialize;

use crate::cli::ReportArgs;
use crate::commands::check::product::Product;
use crate::commands::doctor::Repo;
use crate::commands::doctor::stack::Stack;
use crate::commands::standing::{Asked, BranchFacts, CiFacts, Release, StackFacts, StageFacts, Standing, TreeFacts};
use crate::rigger;

/// What the CI line says: a verdict, or why there is none to ask for.
enum CiLine {
    NotOnGitHub,
    NothingPushed,
    Asked(CiFacts),
}

/// What the record says of the stage, in the words the report has for each
/// answer; `--json` keeps the stage and the failure and says null otherwise.
enum StageLine {
    NotRead(String),
    Unknown,
    NoStage(String),
    Open(StageFacts),
}

#[derive(Serialize)]
struct Report<'a> {
    path: String,
    name: &'a str,
    version: Option<&'a str>,
    branch: BranchFacts<'a>,
    tree: TreeFacts,
    release: Option<&'a Release>,
    ci: Option<&'a CiFacts>,
    stack: Option<&'a StackFacts>,
    stage: Option<Asked<&'a StageFacts>>,
}

pub fn run(args: ReportArgs) -> Result<(), Box<dyn Error>> {
    let path = args.path.unwrap_or_else(|| PathBuf::from("."));
    if !path.is_dir() {
        return Err(crate::fail::not_a_directory(&path, "status"));
    }
    let repo = Repo::read(&path);
    let Some(git) = &repo.git else {
        return Err(crate::fail::not_in_a_repository(&path, "status"));
    };
    let product = Product::read(&repo);
    let standing = Standing::read(git);
    let version = product.version().map(|(_, version)| version.to_string());

    let pushed = standing
        .upstream
        .as_ref()
        .and_then(|_| git.run(&["rev-parse", "@{u}"]))
        .map(|s| s.trim().to_string());
    let ci = match (&product.github, &pushed) {
        (Some(slug), Some(commit)) => CiLine::Asked(CiFacts::ask(slug, commit)),
        (None, _) => CiLine::NotOnGitHub,
        (_, None) => CiLine::NothingPushed,
    };
    let now = jiff::Timestamp::now();
    let stack = Stack::read(&repo, now)
        .updated
        .map(|updated| StackFacts::read(&updated, now.to_zoned_datetime(jiff::tz::TimeZone::UTC).date()));
    let stage = stage_line(&repo.root);

    if args.format.json {
        let report = Report {
            path: repo.root.display().to_string(),
            name: &product.name,
            version: version.as_deref(),
            branch: standing.branch_facts(),
            tree: standing.tree_facts(),
            release: standing.release.as_ref(),
            ci: match &ci {
                CiLine::Asked(facts) => Some(facts),
                _ => None,
            },
            stack: stack.as_ref(),
            stage: match &stage {
                StageLine::NotRead(reason) => Some(Asked::Failed { error: reason.clone() }),
                StageLine::Open(facts) => Some(Asked::Found(facts)),
                _ => None,
            },
        };
        return crate::out::json(&report);
    }

    let heading = match &version {
        Some(version) => format!("{} {version}", product.name),
        None => product.name.clone(),
    };
    say!("lyrn status: {}, {heading}\n", repo.root.display());
    say!("branch    {}", standing.branch_text());
    say!("tree      {}", standing.tree_text());
    match &standing.release {
        Some(release) => say!("released  {}", release.text()),
        None => say!("released  nothing yet - no version tag behind this commit"),
    }
    match &ci {
        CiLine::Asked(facts) => {
            let which = if standing.ahead == 0 { "" } else { " (the last pushed commit)" };
            say!("ci        {}{which}", facts.text());
        }
        CiLine::NotOnGitHub => say!("ci        not on GitHub - no remote names a repository there"),
        CiLine::NothingPushed => say!("ci        nothing pushed to ask about"),
    }
    if let Some(stack) = &stack {
        say!("stack     {}", stack.text());
    }
    say!("stage     {}", stage_text(&stage));
    Ok(())
}

/// The stage rigger's record says is being built here.
fn stage_line(root: &std::path::Path) -> StageLine {
    match rigger::project_for(root) {
        Err(reason) => StageLine::NotRead(reason),
        Ok(None) => StageLine::Unknown,
        Ok(Some(project)) => match rigger::stage(&project) {
            Err(reason) => StageLine::NotRead(reason),
            Ok(None) => StageLine::NoStage(project),
            Ok(Some(stage)) => StageLine::Open(StageFacts::read(&project, &stage)),
        },
    }
}

fn stage_text(stage: &StageLine) -> String {
    match stage {
        StageLine::NotRead(reason) => format!("not read - {reason}"),
        StageLine::Unknown => "rigger's record does not know this repository".to_string(),
        StageLine::NoStage(project) => format!("none: rigger's record has no stage for {project}"),
        StageLine::Open(stage) => {
            let open = match stage.tasks.len() {
                0 => "every task closed".to_string(),
                1 => "1 task open".to_string(),
                n => format!("{n} tasks open"),
            };
            format!("{} · {}, {open} - `rigger context {}`", stage.version, stage.title, stage.project)
        }
    }
}
