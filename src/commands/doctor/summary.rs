//! The job a release tag waits for: `ci`, which answers for every other job
//! of ci.yml.
//!
//! The standard ends ci.yml in that job from 2026.11.6, and `lyrn repo` makes
//! it the one check a tag waits for. Its `needs` is the whole of its promise:
//! a job it does not list can be red and the tag still goes out. The standard
//! writes the list for the jobs the standard has, and a repository adds jobs
//! of its own - a frontend, a docs build - so the list is not the standard's
//! to keep as text. It is a fact of the file: every job but the summary
//! itself and what comes after it - the job that puts a release out waits for
//! `ci`, so `ci` cannot wait for it. `lyrn upgrade` writes it so whatever the
//! merge brought, and the doctor's `standard` rule holds the file to it.

use yaml_rust2::{Yaml, YamlLoader};

use crate::commands::repo::SUMMARY_JOB;

/// The workflow whose summary job a tag waits for.
pub const FILE: &str = ".github/workflows/ci.yml";

/// The jobs the summary job is to wait for, in the order written, and those
/// it does wait for; `None` when the text does not parse or has no summary job.
fn read(text: &str) -> Option<(Vec<String>, Vec<String>)> {
    let docs = YamlLoader::load_from_str(text).ok()?;
    let jobs = docs.first()?["jobs"].as_hash()?;
    let all: Vec<(String, Vec<String>)> = jobs
        .iter()
        .filter_map(|(id, job)| {
            let needs = match &job["needs"] {
                Yaml::String(one) => vec![one.clone()],
                Yaml::Array(many) => many.iter().filter_map(|n| n.as_str().map(str::to_string)).collect(),
                _ => Vec::new(),
            };
            Some((id.as_str()?.to_string(), needs))
        })
        .collect();
    let (_, waited) = all.iter().find(|(id, _)| id == SUMMARY_JOB)?;
    // The summary, and every job that waits for it, whatever stands between.
    let mut after = vec![SUMMARY_JOB.to_string()];
    while let Some((id, _)) = all.iter().find(|(id, needs)| !after.contains(id) && needs.iter().any(|n| after.contains(n))) {
        after.push(id.clone());
    }
    let wanted = all.iter().map(|(id, _)| id.clone()).filter(|id| !after.contains(id)).collect();
    Some((wanted, waited.clone()))
}

/// The jobs of the file the summary job does not wait for, in the order
/// written; `None` when there is no summary job to ask.
pub fn unwaited(text: &str) -> Option<Vec<String>> {
    let (wanted, waited) = read(text)?;
    Some(wanted.into_iter().filter(|id| !waited.contains(id)).collect())
}

/// The text with the summary job's `needs` listing every job of the file that
/// comes before it, in the order they are written, and nothing else touched. A text
/// with no summary job, or one already waiting for every job, comes back as
/// it was.
pub fn wait_for_every_job(text: &str) -> String {
    let Some((wanted, waited)) = read(text) else {
        return text.to_string();
    };
    let wanted: Vec<&String> = wanted.iter().collect();
    if wanted.len() == waited.len() && wanted.iter().all(|id| waited.contains(id)) {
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

    /// The job that puts a release out waits for the summary, and whatever
    /// waits for that job does too: the summary cannot wait for them.
    #[test]
    fn what_waits_for_the_summary_is_not_waited_for() {
        let after = "  tell:\n    needs: publish\n    runs-on: ubuntu-latest\n  publish:\n    needs: [check, ci]\n    runs-on: ubuntu-latest\n";
        let text = format!("{CI}{after}");
        assert_eq!(unwaited(&text), Some(vec!["frontend".to_string()]));
        let fixed = wait_for_every_job(&text);
        assert_eq!(fixed, format!("{}{after}", wait_for_every_job(CI)));
    }

    #[test]
    fn a_workflow_without_the_summary_job_is_not_asked() {
        let without = "jobs:\n  check:\n    runs-on: ubuntu-latest\n";
        assert_eq!(unwaited(without), None);
        assert_eq!(wait_for_every_job(without), without);
        assert_eq!(wait_for_every_job("not: [yaml"), "not: [yaml");
    }
}
