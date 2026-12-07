use anyhow::{Result, anyhow};

use crate::cli::HelloArgs;
use crate::output::{self, WithRecipe};

/// A command that can fail says what went wrong and what to do about it:
/// `.recipe(...)` puts the second on a line of its own under `error:`.
pub fn run(args: HelloArgs) -> Result<()> {
    if args.name.trim().is_empty() {
        let blank: Result<()> = Err(anyhow!("there is nobody to greet"));
        return blank.recipe("pass a name that is not blank: `{{ name }} hello world`");
    }
    output::line(format_args!("Hello, {}!", args.name));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn greets_without_failing() {
        let args = HelloArgs { name: "world".into() };
        assert!(run(args).is_ok());
    }

    #[test]
    fn a_blank_name_is_refused_with_what_to_do() {
        let error = run(HelloArgs { name: "  ".into() }).unwrap_err();
        assert!(output::recipe_of(&error).is_some_and(|recipe| recipe.contains("hello world")));
    }
}
