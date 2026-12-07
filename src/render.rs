//! Placeholder substitution.
//!
//! The syntax is `{{ name }}`: braces, optional spaces, a key. It was chosen
//! over `${name}` because a generated project is full of shell and JavaScript
//! that uses `${...}` for its own purposes, and over bare `{name}` because
//! Rust format strings and CSS both use single braces.

use std::fmt;

use crate::model::Context;

/// A placeholder the template asked for but the context cannot fill.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnknownPlaceholder {
    pub key: String,
}

impl fmt::Display for UnknownPlaceholder {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "the template asks for `{{{{ {} }}}}`, which nothing defines", self.key)
    }
}

impl std::error::Error for UnknownPlaceholder {}

/// Replace every `{{ key }}` in `input` with its value from `context`.
///
/// An unknown key is an error rather than an empty string: a template that
/// silently renders half a value produces a project that looks fine and is
/// wrong, which is the expensive kind of wrong.
pub fn render(input: &str, context: &Context) -> Result<String, UnknownPlaceholder> {
    let mut out = String::with_capacity(input.len());
    let mut rest = input;

    while let Some(start) = rest.find("{{") {
        let (before, from_open) = rest.split_at(start);
        out.push_str(before);

        // `${{{ key }}` is a shell's `${...}` around a placeholder - an
        // installer's `${{{ env_prefix }}_VERSION:-}`. No GitHub Actions
        // expression opens with three braces, so the first one is the shell's.
        if before.ends_with('$') && from_open.starts_with("{{{") {
            out.push('{');
            rest = &from_open[1..];
            continue;
        }

        let Some((inside, after)) = from_open[2..].split_once("}}") else {
            // An unpaired `{{` is literal text, not a broken placeholder.
            out.push_str(from_open);
            return Ok(out);
        };
        rest = after;

        // `${{ ... }}` belongs to GitHub Actions, which uses the same braces
        // for its own expressions. The dollar tells them apart, so a workflow
        // can carry both without being excluded from substitution entirely.
        if before.ends_with('$') {
            out.push_str("{{");
            out.push_str(inside);
            out.push_str("}}");
            continue;
        }

        let key = inside.trim();
        match context.get(key) {
            Some(value) => out.push_str(value),
            None => return Err(UnknownPlaceholder { key: key.to_string() }),
        }
    }

    out.push_str(rest);
    Ok(out)
}

/// Every placeholder key a template file mentions, in order of appearance.
///
/// This is what `lyrn template check` holds a template to: no file may ask
/// for a variable the generator cannot provide.
pub fn placeholders(input: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut rest = input;

    while let Some(start) = rest.find("{{") {
        let (before, from_open) = rest.split_at(start);
        // A shell's `${` around a placeholder, as `render` reads it.
        if before.ends_with('$') && from_open.starts_with("{{{") {
            rest = &from_open[1..];
            continue;
        }
        let Some((inside, after)) = from_open[2..].split_once("}}") else { break };
        rest = after;
        // `${{ ... }}` is a GitHub Actions expression, not a placeholder; and
        // `{{#addon}}` / `{{^addon}}` / `{{/addon}}` are section markers the
        // generator strips before rendering.
        let key = inside.trim();
        if !before.ends_with('$') && !key.starts_with(['#', '^', '/']) {
            found.push(key.to_string());
        }
    }

    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ctx() -> Context {
        let mut c = Context::new();
        c.set("name", "demo-app").set("accent", "#6D7BF2");
        c
    }

    #[test]
    fn substitutes_a_placeholder() {
        assert_eq!(render("hello {{ name }}", &ctx()).unwrap(), "hello demo-app");
    }

    #[test]
    fn tolerates_missing_spaces() {
        assert_eq!(render("{{name}}", &ctx()).unwrap(), "demo-app");
    }

    #[test]
    fn substitutes_every_occurrence() {
        let out = render("{{ name }}/{{ name }}", &ctx()).unwrap();
        assert_eq!(out, "demo-app/demo-app");
    }

    #[test]
    fn leaves_single_braces_alone() {
        // CSS and Rust format strings must survive untouched.
        let input = ":root { --accent-base: red }";
        assert_eq!(render(input, &ctx()).unwrap(), input);
    }

    #[test]
    fn leaves_shell_and_js_interpolation_alone() {
        let input = "echo ${HOME} and `${count}`";
        assert_eq!(render(input, &ctx()).unwrap(), input);
    }

    #[test]
    fn a_shell_expansion_around_a_placeholder_is_rendered() {
        // The cli form's install.sh shipped `${{{ env_prefix }}_VERSION:-}`
        // as it was written: the renderer took it for a GitHub expression,
        // and sh refused the script as a bad substitution.
        let input = r#"TAG="${{{ name }}_VERSION:-}" and ${{ github.ref }}"#;
        assert_eq!(render(input, &ctx()).unwrap(), r#"TAG="${demo-app_VERSION:-}" and ${{ github.ref }}"#);
        assert_eq!(placeholders(input), vec!["name".to_string()]);
    }

    #[test]
    fn an_unpaired_open_brace_is_literal() {
        assert_eq!(render("a {{ b", &ctx()).unwrap(), "a {{ b");
    }

    #[test]
    fn an_unknown_key_is_an_error_not_an_empty_string() {
        let err = render("{{ nope }}", &ctx()).unwrap_err();
        assert_eq!(err.key, "nope");
        assert_eq!(err.to_string(), "the template asks for `{{ nope }}`, which nothing defines");
    }

    /// Only a dollar makes the first of three braces a shell's: without one,
    /// `{{{ name }}` asks for a key `{ name`, and `lyrn template check` names
    /// the very key the render refuses.
    #[test]
    fn three_braces_without_a_dollar_ask_for_what_template_check_names() {
        let input = "a {{{ name }}";
        assert_eq!(render(input, &ctx()).unwrap_err().key, "{ name");
        assert_eq!(placeholders(input), vec!["{ name".to_string()]);
    }

    /// An Actions expression is passed through whole, however short, and
    /// what follows it is read afresh.
    #[test]
    fn an_actions_expression_ends_where_its_braces_close() {
        assert_eq!(render("${{}}{{ name }}", &ctx()).unwrap(), "${{}}demo-app");
        assert_eq!(render("${{ a{{}}{{ name }}", &ctx()).unwrap(), "${{ a{{}}demo-app");
        assert_eq!(render("x ${{ unclosed", &ctx()).unwrap(), "x ${{ unclosed");
        assert_eq!(placeholders("${{}}{{ name }}"), vec!["name".to_string()]);
    }

    #[test]
    fn reports_the_placeholders_a_file_uses() {
        assert_eq!(placeholders("{{ a }} x {{ b }}"), vec!["a".to_string(), "b".to_string()]);
    }

    #[test]
    fn an_empty_input_renders_empty() {
        assert_eq!(render("", &ctx()).unwrap(), "");
    }
}
