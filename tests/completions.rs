//! `lyrn completions <shell>`, held through the real binary.

mod common;

use common::lyrn;

/// A script for each shell clap knows, naming lyrn's commands.
#[test]
fn every_shell_gets_a_script_that_knows_the_commands() {
    for (shell, mark) in [
        ("bash", "complete -F"),
        ("zsh", "#compdef lyrn"),
        ("fish", "complete -c lyrn"),
        ("powershell", "Register-ArgumentCompleter"),
        ("elvish", "edit:completion:arg-completer"),
    ] {
        let output = lyrn().args(["completions", shell]).assert().success().get_output().stdout.clone();
        let script = String::from_utf8_lossy(&output);
        assert!(script.contains(mark), "{shell}: no `{mark}`");
        for command in ["doctor", "upgrade", "completions"] {
            assert!(script.contains(command), "{shell}: `{command}` is not completed");
        }
    }
    lyrn().args(["completions", "nushell-of-tomorrow"]).assert().failure();
}
