//! `turnout`: a project's turnout.json says only what turnout's schema has.
//!
//! turnout reads the file itself, every time it reads its catalog, and
//! refuses a key its schema does not have: a misspelt `helth` is a stand
//! nobody asks, and turnout says so only on the machine that deploys, when
//! it next reads the catalog. lyrn reads two keys of the file - the app's
//! name and its stand - and leaves the rest to turnout, so a key lyrn does
//! not read is not wrong; one turnout's schema does not have is. The schema
//! is turnout's own, published beside its reference, and lyrn keeps the one
//! copy of it this rule reads.

use serde_json::{Map, Value};

use super::{Finding, Outcome, Repair, Repo, plural};
use crate::turnout::{FILE, SCHEMA, SCHEMA_URL};

/// Where turnout describes every key of the file.
const REFERENCE: &str = "https://lacodda.github.io/turnout/reference/turnout-json/";

/// The keys lyrn reads, at the top of the file: the rest are turnout's.
const LYRN_READS: &[&str] = &["name", "stand"];

pub fn check(repo: &Repo) -> Outcome {
    if !repo.has_file(FILE) {
        return Outcome::Skip(format!("no {FILE}"));
    }
    let Some(text) = repo.read_text(FILE) else {
        return Outcome::Found(vec![Finding::fail(format!("{FILE} cannot be read as text"))]);
    };
    let file = match serde_json::from_str::<Value>(&text) {
        Ok(Value::Object(file)) => file,
        Ok(_) => return Outcome::Found(vec![Finding::fail(format!("{FILE} is not a JSON object, which is what turnout reads"))]),
        Err(e) => return Outcome::Found(vec![Finding::fail(format!("{FILE} is not JSON: {e}"))]),
    };
    let schema: Value = serde_json::from_str(SCHEMA).expect("turnout's schema is JSON");

    let mut findings: Vec<Finding> = unknown_keys(&file, &schema)
        .into_iter()
        .map(|key| {
            Finding::fail(format!("{FILE}: `{key}` is no key of turnout's schema, and turnout refuses the file over it"))
                .fix(format!("spell it as turnout does, or take it out: every key is at {REFERENCE}"))
        })
        .collect();
    if !file.contains_key("$schema") {
        let finding = Finding::fail(format!("{FILE} names no $schema, so an editor cannot check it against turnout's"))
            .fix(format!("add `\"$schema\": \"{SCHEMA_URL}\"` at its top"));
        findings.push(match with_schema(&text) {
            Some(fixed) => finding.repair(Repair::new(FILE, fixed, "names turnout's schema as its $schema")),
            None => finding,
        });
    }
    Outcome::from_findings(findings, || {
        let mut theirs: Vec<&str> = file
            .keys()
            .map(String::as_str)
            .filter(|key| !LYRN_READS.contains(key) && *key != "$schema")
            .collect();
        theirs.sort_unstable();
        let keys = plural(file.len(), "key", "keys");
        match theirs.as_slice() {
            [] => format!("{keys}, all in turnout's schema"),
            theirs => format!("{keys}, all in turnout's schema; lyrn leaves {} to turnout", theirs.join(", ")),
        }
    })
}

/// The keys of the file that turnout's schema does not have, at the top and
/// in the stand, as `helth` or `stand.helth`. Only an object whose schema
/// refuses what it does not name is read: under `commands` a key is a name.
fn unknown_keys(file: &Map<String, Value>, schema: &Value) -> Vec<String> {
    let mut unknown = Vec::new();
    let mut walk = |object: &Map<String, Value>, schema: &Value, prefix: &str| {
        if schema["additionalProperties"] != Value::Bool(false) {
            return;
        }
        for key in object.keys() {
            if schema["properties"].get(key).is_none() {
                unknown.push(format!("{prefix}{key}"));
            }
        }
    };
    walk(file, schema, "");
    if let Some(Value::Object(stand)) = file.get("stand") {
        walk(stand, &schema["properties"]["stand"], "stand.");
    }
    unknown.sort();
    unknown
}

/// The file with `$schema` as its first key, laid out as the keys below it:
/// on a line of its own with their indent, or before them on the one line.
fn with_schema(text: &str) -> Option<String> {
    let open = text.find('{')?;
    let (head, after) = text.split_at(open + 1);
    let entry = format!("\"$schema\": \"{SCHEMA_URL}\",");
    let spaced = after.trim_start_matches([' ', '\t']);
    let newline = if spaced.starts_with("\r\n") {
        "\r\n"
    } else if spaced.starts_with('\n') {
        "\n"
    } else {
        return Some(format!("{head}{entry} {}", after.trim_start()));
    };
    let below = &spaced[newline.len()..];
    let indent: String = below.chars().take_while(|c| *c == ' ' || *c == '\t').collect();
    Some(format!("{head}{newline}{indent}{entry}{after}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn repo_with(text: &str) -> (tempfile::TempDir, Repo) {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join(FILE), text).unwrap();
        let repo = Repo::on_disk(dir.path());
        (dir, repo)
    }

    fn said(outcome: &Outcome) -> Vec<String> {
        outcome.findings().iter().map(|f| f.what.clone()).collect()
    }

    #[test]
    fn a_file_with_turnout_s_keys_passes_and_says_which_are_turnout_s() {
        let (_dir, repo) = repo_with(
            r#"{
  "$schema": "https://lacodda.github.io/turnout/turnout.schema.json",
  "name": "demo-svc",
  "commands": {"build": "cargo build", "any-name": "x"},
  "dist": "target/stand",
  "dev_port": 5173,
  "stand": {"port": 8100, "restart": "up", "health": "/api/health", "secrets": {"deploy/.env": ["A"]}}
}"#,
        );
        match check(&repo) {
            Outcome::Pass(text) => assert_eq!(text, "6 keys, all in turnout's schema; lyrn leaves commands, dev_port, dist to turnout"),
            other => panic!("{other:?}"),
        }
    }

    /// A key turnout's schema lacks fails, at the top or in the stand; a key
    /// lyrn does not read but turnout does is no finding at all.
    #[test]
    fn a_key_turnout_s_schema_does_not_have_is_told_from_one_lyrn_does_not_read() {
        let (_dir, repo) =
            repo_with(r#"{"$schema": "s", "name": "x", "env_var": "API", "envvar": "API", "stand": {"port": 8100, "restart": "up", "helth": "/"}}"#);
        let outcome = check(&repo);
        assert_eq!(
            said(&outcome),
            [
                "turnout.json: `envvar` is no key of turnout's schema, and turnout refuses the file over it",
                "turnout.json: `stand.helth` is no key of turnout's schema, and turnout refuses the file over it",
            ]
        );
        assert!(outcome.findings().iter().all(|f| f.level == super::super::Level::Fail));
    }

    #[test]
    fn a_file_with_no_schema_is_given_one_as_its_first_key() {
        let text = "{\n  \"name\": \"demo-svc\",\n  \"stand\": {\"port\": 8100, \"restart\": \"up\"}\n}\n";
        let (_dir, repo) = repo_with(text);
        let outcome = check(&repo);
        let finding = &outcome.findings()[0];
        assert!(finding.what.contains("names no $schema"), "{}", finding.what);
        let fixed = String::from_utf8(finding.repair.as_ref().unwrap().contents.clone()).unwrap();
        assert_eq!(
            fixed,
            "{\n  \"$schema\": \"https://lacodda.github.io/turnout/turnout.schema.json\",\n  \"name\": \"demo-svc\",\n  \"stand\": {\"port\": 8100, \"restart\": \"up\"}\n}\n"
        );
        let (_dir, repo) = repo_with(&fixed);
        assert!(matches!(check(&repo), Outcome::Pass(_)));

        let crlf = with_schema("{\r\n\t\"name\": \"x\"\r\n}\r\n").unwrap();
        assert_eq!(crlf, format!("{{\r\n\t\"$schema\": \"{SCHEMA_URL}\",\r\n\t\"name\": \"x\"\r\n}}\r\n"));
        let one_line = with_schema(r#"{"name": "x"}"#).unwrap();
        assert_eq!(one_line, format!(r#"{{"$schema": "{SCHEMA_URL}", "name": "x"}}"#));
        assert!(serde_json::from_str::<Value>(&one_line).is_ok());
    }

    #[test]
    fn a_file_that_is_not_json_fails_and_none_is_skipped() {
        let (_dir, repo) = repo_with("{\"name\": ");
        assert!(said(&check(&repo))[0].starts_with("turnout.json is not JSON"));
        let (_dir, repo) = repo_with("[]");
        assert!(said(&check(&repo))[0].contains("not a JSON object"));
        let dir = tempfile::tempdir().unwrap();
        assert!(matches!(check(&Repo::on_disk(dir.path())), Outcome::Skip(_)));
    }
}
