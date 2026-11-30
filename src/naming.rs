//! Project names and the line's accents.

use std::fmt;

/// The line's products and their accents, as dowel publishes them.
///
/// dowel derives a product's whole palette from this one colour, so `lyrn new`
/// only has to write a single line into the generated theme. The table is
/// taken from the `accent-<product>` items of the dowel-ui registry by
/// `tools/vendor-dowel.mjs`: it used to be typed in here, and by the time
/// dowel knew nineteen products this list still knew fourteen - `--accent
/// hilvan` was refused as an unknown colour. A product with a two-colour mark
/// is accented in its first colour.
pub fn line_accents() -> impl Iterator<Item = (&'static str, &'static str)> {
    include_str!("templates/dowel/accents.tsv").lines().filter_map(|line| line.split_once('\t'))
}

/// The accent a product without its own mark starts with: neutral graphite,
/// a placeholder that reads as "the mark has not been drawn yet".
///
/// Deliberately *not* the `#8E9AA3` the umbrella mark's tile is drawn in,
/// though both are the same placeholder graphite by intent. An accent is UI
/// colour - dowel derives text, borders and button fills from it - and
/// `#8E9AA3` carries 2.88:1 against white, below the floor for anything
/// readable; this one carries 4.93:1. The tile has no such duty: its colour
/// only has to part from the near-black plate behind it, which it does at
/// 5.65:1. Two roles, two values, one meaning. Measured before splitting them.
///
/// The tile's colour lives in the umbrella mark's masters, vendored from
/// dowel-ui, and is held in the drawn icons by `tests/placeholder_icon.rs`; a
/// second copy here would only be one more thing to fall out of step.
pub const PLACEHOLDER_ACCENT: &str = "#6E7079";

/// Why a name cannot be used.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NameError {
    Empty,
    TooLong(usize),
    BadStart(char),
    BadChar(char),
    BadEnd(char),
}

impl fmt::Display for NameError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            NameError::Empty => write!(f, "the name is empty"),
            NameError::TooLong(n) => {
                write!(f, "the name is {n} characters; npm stops at 214")
            }
            NameError::BadStart(c) => {
                write!(f, "the name starts with `{c}`; it has to start with a lowercase letter")
            }
            NameError::BadChar(c) => write!(f, "the name contains `{c}`; only lowercase letters, digits and hyphens are allowed"),
            NameError::BadEnd(c) => write!(f, "the name ends with `{c}`; it has to end with a letter or a digit"),
        }
    }
}

impl std::error::Error for NameError {}

impl NameError {
    /// What a name that can be used looks like.
    pub fn recipe(&self) -> String {
        "a name is lowercase letters, digits and hyphens, from a letter to a letter or a digit: `my-app`, `kasl2`".to_string()
    }
}

/// Check a project name against what a directory, a crate and an npm package
/// can all be called at once. The strictest of the three wins.
pub fn validate_name(name: &str) -> Result<(), NameError> {
    let mut chars = name.chars();
    let Some(first) = chars.next() else {
        return Err(NameError::Empty);
    };
    if name.len() > 214 {
        return Err(NameError::TooLong(name.len()));
    }
    if !first.is_ascii_lowercase() {
        return Err(NameError::BadStart(first));
    }
    if let Some(bad) = name.chars().find(|c| !(c.is_ascii_lowercase() || c.is_ascii_digit() || *c == '-')) {
        return Err(NameError::BadChar(bad));
    }
    let last = name.chars().next_back().expect("name is not empty");
    if last == '-' {
        return Err(NameError::BadEnd(last));
    }
    Ok(())
}

/// A title as a file's name: lowercase words joined by hyphens. Empty when no
/// ASCII letter or digit is left to name it by.
pub fn slug(title: &str) -> String {
    title
        .to_ascii_lowercase()
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|word| !word.is_empty())
        .collect::<Vec<_>>()
        .join("-")
}

/// Resolve `--accent`: either a product of the line, or a literal hex colour.
pub fn resolve_accent(input: &str) -> Result<String, String> {
    if let Some(hex) = product_accent(input) {
        return Ok(hex.to_string());
    }
    if is_hex_colour(input) {
        return Ok(input.to_uppercase());
    }
    Err(format!(
        "`{input}` is neither a product of the line nor a `#rrggbb` colour (products: {})",
        line_accents().map(|(p, _)| p).collect::<Vec<_>>().join(", ")
    ))
}

/// The accent of a product of the line, if `name` is one.
pub fn product_accent(name: &str) -> Option<&'static str> {
    line_accents().find(|(product, _)| *product == name).map(|(_, hex)| hex)
}

fn is_hex_colour(s: &str) -> bool {
    let Some(digits) = s.strip_prefix('#') else { return false };
    digits.len() == 6 && digits.chars().all(|c| c.is_ascii_hexdigit())
}

/// A value as a JSON string literal, quotes included.
///
/// Also a valid JavaScript string and a valid YAML double-quoted scalar, which
/// is why templates that paste text into either use it.
pub fn json_string(value: &str) -> String {
    let mut out = String::with_capacity(value.len() + 2);
    out.push('"');
    for c in value.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// The description as one line: every run of whitespace, newlines included,
/// becomes a single space.
///
/// It is asked for as one line and pasted into places where a second line is
/// code - after `///`, in a TOML value, in a `<meta>` - so a newline in
/// `--description` would otherwise end a doc comment and start a syntax error.
pub fn one_line(value: &str) -> String {
    value.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// A value as a Rust string literal, quotes included.
///
/// Not the JSON spelling: Rust writes a code point as `\u{1}`, and JSON's
/// `\u0001` does not compile.
pub fn rust_string(value: &str) -> String {
    let mut out = String::with_capacity(value.len() + 2);
    out.push('"');
    for c in value.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c.is_control() => out.push_str(&format!("\\u{{{:x}}}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// A value as HTML text, safe in an attribute and between tags - and in JSX
/// text too, which reads the same entities but also takes `{` and `}` as the
/// start and end of an expression.
pub fn html_text(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for c in value.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            '{' => out.push_str("&#123;"),
            '}' => out.push_str("&#125;"),
            c => out.push(c),
        }
    }
    out
}

/// A value inside a `/* */` comment: the one sequence that would end it early
/// is split apart.
pub fn comment_text(value: &str) -> String {
    value.replace("*/", "* /")
}

/// Turn a project name into the title a README and an `<h1>` show.
pub fn title_from_name(name: &str) -> String {
    name.split('-')
        .filter(|part| !part.is_empty())
        .map(|part| {
            let mut chars = part.chars();
            match chars.next() {
                Some(first) => first.to_ascii_uppercase().to_string() + chars.as_str(),
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Turn a project name into a Rust type name: `my-plugin` -> `MyPlugin`.
///
/// The title is not reusable here: it separates words with a space, which a
/// type name cannot contain, and a template that used it would produce code
/// that does not compile rather than code that reads oddly.
pub fn type_from_name(name: &str) -> String {
    title_from_name(name).split_whitespace().collect()
}

/// Turn a hyphenated key into the JavaScript spelling: `read-file` -> `readFile`.
pub fn camel_from_key(key: &str) -> String {
    let mut parts = key.split('-').filter(|part| !part.is_empty());
    let first = parts.next().unwrap_or_default().to_string();

    parts.fold(first, |mut out, part| {
        let mut chars = part.chars();
        if let Some(head) = chars.next() {
            out.push(head.to_ascii_uppercase());
            out.push_str(chars.as_str());
        }
        out
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_title_becomes_a_file_s_name() {
        assert_eq!(slug("Dependabot is off, on purpose!"), "dependabot-is-off-on-purpose");
        assert_eq!(slug("  API v2 "), "api-v2");
        assert_eq!(slug("Только русский"), "");
    }

    #[test]
    fn accepts_a_plain_name() {
        assert!(validate_name("demo-app").is_ok());
    }

    #[test]
    fn accepts_digits_inside() {
        assert!(validate_name("app2").is_ok());
    }

    #[test]
    fn rejects_an_empty_name() {
        assert_eq!(validate_name(""), Err(NameError::Empty));
    }

    #[test]
    fn rejects_uppercase() {
        // npm refuses uppercase in a package name, so the line never uses it.
        assert_eq!(validate_name("DemoApp"), Err(NameError::BadStart('D')));
    }

    #[test]
    fn rejects_a_leading_digit() {
        assert_eq!(validate_name("2fast"), Err(NameError::BadStart('2')));
    }

    #[test]
    fn rejects_underscores_and_spaces() {
        assert_eq!(validate_name("demo_app"), Err(NameError::BadChar('_')));
        assert_eq!(validate_name("demo app"), Err(NameError::BadChar(' ')));
    }

    #[test]
    fn rejects_a_trailing_hyphen() {
        assert_eq!(validate_name("demo-"), Err(NameError::BadEnd('-')));
    }

    #[test]
    fn resolves_a_product_of_the_line_to_its_mark() {
        assert_eq!(resolve_accent("kilna").unwrap(), "#D9569E");
    }

    #[test]
    fn resolves_a_literal_colour() {
        assert_eq!(resolve_accent("#a1b2c3").unwrap(), "#A1B2C3");
    }

    #[test]
    fn rejects_a_colour_without_a_hash() {
        assert!(resolve_accent("a1b2c3").is_err());
    }

    #[test]
    fn rejects_a_short_colour() {
        // `#abc` is valid CSS but dowel's derivation reads six digits.
        assert!(resolve_accent("#abc").is_err());
    }

    #[test]
    fn every_accent_in_the_registry_is_a_six_digit_colour() {
        let mut count = 0;
        for (product, hex) in line_accents() {
            assert!(is_hex_colour(hex), "{product} has a malformed accent: {hex}");
            count += 1;
        }
        assert!(count > 0, "the accents table is empty");
        assert!(is_hex_colour(PLACEHOLDER_ACCENT));
    }

    /// The products that joined the line after the table stopped being typed
    /// by hand - the reason it stopped.
    #[test]
    fn every_product_of_the_line_has_its_accent() {
        for product in ["hilvan", "rhapsod", "scheda", "furca", "rigger"] {
            assert!(product_accent(product).is_some(), "`--accent {product}` would be refused");
        }
    }

    #[test]
    fn builds_a_type_name_without_the_spaces_a_title_has() {
        assert_eq!(type_from_name("word-count"), "WordCount");
        assert_eq!(type_from_name("plain"), "Plain");
    }

    #[test]
    fn builds_the_javascript_spelling_of_a_command_key() {
        assert_eq!(camel_from_key("read-file"), "readFile");
        assert_eq!(camel_from_key("describe"), "describe");
        assert_eq!(camel_from_key("a-b-c"), "aBC");
    }

    #[test]
    fn builds_a_title_from_a_hyphenated_name() {
        assert_eq!(title_from_name("demo-app"), "Demo App");
        assert_eq!(title_from_name("lyrn"), "Lyrn");
    }
}
