use anyhow::{Context, Result};
use semver::Version;

use crate::{
    cli::SelfUpdateArgs,
    output,
    update::{self, Channel},
};

pub fn run(args: SelfUpdateArgs) -> Result<()> {
    let name = env!("CARGO_PKG_NAME");
    let current = Version::parse(env!("CARGO_PKG_VERSION")).context("the version this was built as")?;
    let channel = args.channel.unwrap_or_else(|| Channel::of(&current));
    let Some(newest) = update::newest(channel)? else {
        output::line("Cannot tell what the latest release is right now.");
        return Ok(());
    };

    if !update::wanted(&newest, channel, &current) {
        output::line(match channel {
            Channel::Stable => format!("{name} {current} is the latest release."),
            Channel::Alpha => format!("{name} {current} is the latest there is, early builds included."),
        });
        return Ok(());
    }
    output::line(if newest > current {
        format!("A newer release is available: v{newest} (this is {current})")
    } else {
        format!("The latest finished release is v{newest} (this is the early build {current})")
    });
    output::line("Install it with:");
    output::line(format_args!("  {}", update::install_command(&newest)));
    Ok(())
}
