//! The job a release tag waits for: `ci`, which answers for every other job
//! of ci.yml.
//!
//! The standard ends ci.yml in that job from 2026.11.6, and `lyrn repo` makes
//! it the one check a tag waits for. Its `needs` is the whole of its promise:
//! a job it does not list can be red and the tag still goes out. The standard
//! writes the list for the jobs the standard has, and a repository adds jobs
//! of its own - a frontend, a docs build - so the list is not the standard's
//! to keep as text. It is a fact of the file: every job but the summary
//! itself. `lyrn upgrade` writes it so whatever the merge brought, and the
//! doctor's `standard` rule holds the file to it.

use yaml_rust2::{Yaml, YamlLoader};

use crate::commands::repo::SUMMARY_JOB;

/// The workflow whose summary job a tag waits for.
pub const FILE: &str = ".github/workflows/ci.yml";

/// The jobs of a workflow in the order written, and what the summary job
/// waits for; `None` when the text does not parse or has no summary job.
fn read(text: &str) -> Option<(Vec<String>, Vec<String>)> {
    let docs = YamlLoader::load_from_str(text).ok()?;
    let jobs = docs.first()?["jobs"].as_hash()?;
    let ids: Vec<String> = jobs.keys().filter_map(|k| k.as_str().map(str::to_string)).collect();
    let summary = &jobs.get(&Yaml::String(SUMMARY_JOB.to_string()))?["needs"];
    let needs = match summary {
        Yaml::String(one) => vec![one.clone()],
        Yaml::Array(many) => many.iter().filter_map(|n| n.as_str().map(str::to_string)).collect(),
        _ => Vec::new(),
    };
    Some((ids, needs))
}

/// The jobs of the file the summary job does not wait for, in the order
/// written; `None` when there is no summary job to ask.
pub fn unwaited(text: &str) -> Option<Vec<String>> {
    let (ids, needs) = read(text)?;
    Some(ids.into_iter().filter(|id| id != SUMMARY_JOB && !needs.contains(id)).collect())
}

/// The text with the summary job's `needs` listing every other job of the
/// file, in the order they are written, and nothing else touched. A text
/// with no summary job, or one already waiting for every job, comes back as
/// it was.
pub fn wait_for_every_job(text: &str) -> String {
    let Some((ids, needs)) = read(text) else {
        return text.to_string();
    };
    let wanted: Vec<&String> = ids.iter().filter(|id| *id != SUMMARY_JOB).collect();
    if wanted.len() == needs.len() && wanted.iter().all(|id| needs.contains(id)) {
        return text.to_string();
    }
    rewrite_needs(text, &wanted).unwrap_or_else(|| text.to_string())
}

/// The lines of the summary job's `needs` replaced by a block list of
/// `wanted`, at the indentation the job already uses.
fn rewrite_needs(text: &str, wanted: &[&String]) -> Option<String> {
    let lines: Vec<&str> = text.split_inclusive('\n').collect();
    let indent = |line: &str| line.len() - line.trim_start_matches(' ').len();
    let blank = |line: &str| line.trim().is_empty() || line.trim_start().starts_with('#');

    let jobs = lines.iter().position(|l| l.trim_end() == "jobs:")?;
    let job_indent = lines[jobs + 1..].iter().find(|l| !blank(l)).map(|l| indent(l))?;
    let header = format!("{SUMMARY_JOB}:");
    let start = jobs + 1 + lines[jobs + 1..].iter().position(|l| indent(l) == job_indent && l.trim() == header)?;
    let end = lines[start + 1..]
        .iter()
        .position(|l| !blank(l) && indent(l) <= job_indent)
        .map_or(lines.len(), |at| start + 1 + at);
    let key_indent = lines[start + 1..end].iter().find(|l| !blank(l)).map(|l| indent(l))?;

    let needs = (start + 1..end).find(|&i| indent(lines[i]) == key_indent && lines[i].trim_start().starts_with("needs:"));
    let item_indent = needs
        .and_then(|at| lines[at + 1..end].iter().find(|l| l.trim_start().starts_with("- ")).map(|l| indent(l)))
        .unwrap_or(key_indent + 2);
    let mut block = format!("{}needs:\n", " ".repeat(key_indent));
    for id in wanted {
        block.push_str(&format!("{}- {id}\n", " ".repeat(item_indent)));
    }

    let (from, to) = match needs {
        Some(at) => {
            // An inline value (`needs: [a, b]`) ends on its own line; a block
            // list runs while the lines are its items.
            let inline = !lines[at].trim_end().trim_start().eq("needs:");
            let mut to = at + 1;
            if !inline {
                while to < end && (lines[to].trim_start().starts_with("- ") && indent(lines[to]) > key_indent) {
                    to += 1;
                }
            }
            (at, to)
        }
        // No `needs` at all: right under the job's name.
        None => (start + 1, start + 1),
    };
    let mut out = String::with_capacity(text.len() + block.len());
    out.extend(lines[..from].iter().copied());
    out.push_str(&block);
    out.extend(lines[to..].iter().copied());
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    const CI: &str = "\
name: CI
on: push
jobs:
  check:
    runs-on: ubuntu-latest
    steps: []
  frontend:
    runs-on: ubuntu-latest
    steps: []
  msrv:
    runs-on: ubuntu-latest
    steps: []

  # The one check a release tag waits for.
  ci:
    name: ci
    if: always()
    needs:
      - check
      - msrv
    runs-on: ubuntu-latest
    steps:
      - name: Every job passed
        run: echo ok
";

    #[test]
    fn a_job_of_the_repository_s_own_is_one_the_summary_waits_for() {
        assert_eq!(unwaited(CI), Some(vec!["frontend".to_string()]));
        let fixed = wait_for_every_job(CI);
        assert_eq!(unwaited(&fixed), Some(Vec::new()), "{fixed}");
        assert!(
            fixed.contains("    needs:\n      - check\n      - frontend\n      - msrv\n    runs-on:"),
            "{fixed}"
        );
        assert_eq!(
            fixed.replace("      - frontend\n", ""),
            CI,
            "only the list changed, in the order the jobs are written"
        );
        assert_eq!(wait_for_every_job(&fixed), fixed, "a summary that waits for every job is left alone");
    }

    #[test]
    fn an_inline_list_or_none_becomes_the_whole_list() {
        let inline = CI.replace("    needs:\n      - check\n      - msrv\n", "    needs: [check]\n");
        let fixed = wait_for_every_job(&inline);
        assert_eq!(unwaited(&fixed), Some(Vec::new()), "{fixed}");
        assert!(!fixed.contains("[check]"), "{fixed}");

        let none = CI.replace("    needs:\n      - check\n      - msrv\n", "");
        assert_eq!(unwaited(&none), Some(vec!["check".into(), "frontend".into(), "msrv".into()]));
        assert_eq!(unwaited(&wait_for_every_job(&none)), Some(Vec::new()));
    }

    #[test]
    fn a_workflow_without_the_summary_job_is_not_asked() {
        let without = "jobs:\n  check:\n    runs-on: ubuntu-latest\n";
        assert_eq!(unwaited(without), None);
        assert_eq!(wait_for_every_job(without), without);
        assert_eq!(wait_for_every_job("not: [yaml"), "not: [yaml");
    }
}
