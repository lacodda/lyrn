// Every line goes through `output`, which survives a closed pipe and says
// an error with what to do about it; `println!` would panic on the former.
#![deny(clippy::print_stdout, clippy::print_stderr)]

mod cli;
mod commands;
mod output;
{{#self-update}}
mod update;
{{/self-update}}

use std::process::ExitCode;

use clap::Parser;

fn main() -> ExitCode {
    let cli = cli::Cli::parse();

    let result = match cli.command {
        cli::Command::Hello(args) => commands::hello::run(args),
{{#keyring}}
        cli::Command::Secret { command } => commands::secret::run(command),
{{/keyring}}
{{#self-update}}
        cli::Command::SelfUpdate(args) => commands::self_update::run(args),
{{/self-update}}
    };

    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            // The chain matters: the top line says what failed, the causes say
            // why. Printing only the outer error loses the actual reason.
            output::error(&e);
            ExitCode::FAILURE
        }
    }
}
