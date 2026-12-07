use anyhow::Result;

use crate::{output, update};

pub fn run() -> Result<()> {
    let current = env!("CARGO_PKG_VERSION");
    match update::latest_tag()? {
        Some(tag) if tag.trim_start_matches('v') != current => {
            output::line(format_args!("A newer release is available: {tag} (this is {current})"));
            output::line("Install it with:");
            output::line(format_args!("  {}", update::install_command()));
        }
        Some(_) => output::line(format_args!("{} {current} is the latest release.", env!("CARGO_PKG_NAME"))),
        None => output::line("Cannot tell what the latest release is right now."),
    }
    Ok(())
}
