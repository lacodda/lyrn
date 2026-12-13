# ADR 0015: What lyrn sends over the network, and the token it uses

- Status: accepted
- Date: 2026-12-13
- Supersedes: the account of network access in [ADR 0002](0002-no-telemetry.md);
  its decision - no telemetry - stands

## Context

ADR 0002 decided that lyrn collects nothing, and said in passing that its
only network access was the npm wrapper downloading a binary and the
installers resolving a release tag. That stopped being true long ago:
`lyrn repo` creates and configures a repository on GitHub and pushes to it,
`lyrn check`, `lyrn status` and `lyrn upgrade` read releases and CI runs,
`lyrn versions` and `lyrn deps` ask crates.io and npm, and `lyrn update`
reads the newest release. Several of those use a GitHub token found in the
environment or in the GitHub CLI.

A reviewer of the winget submission read ADR 0002 against the code and found
the two at odds, which is fair: a record that says less than the program does
is not a privacy statement, however good its intent.

## Decision

What lyrn sends, to whom and why is said in one public place, the
[Privacy](https://lyrn.lacodda.com/privacy/) page of the documentation site,
and that page is kept to the code the way the reference pages are.

- lyrn still collects nothing and has no server: no telemetry, no analytics,
  no crash reports, nothing sent at install time or in the background.
- A request is made only by a command that needs it, while it runs: public
  reads go to GitHub and the package registries without credentials; a
  command that acts on the repository on GitHub speaks to GitHub's API.
- The GitHub token comes from `GH_TOKEN`, `GITHUB_TOKEN` or `gh auth token`,
  goes only to GitHub's API over HTTPS, and is never stored, logged or
  printed. lyrn has no login of its own.
- Every command that writes to GitHub has a `--dry-run` that writes nothing.

## Consequences

- A new command, or a new request in an old one, changes the Privacy page in
  the same commit.
- winget's PrivacyUrl, and anybody running lyrn inside a company network,
  have one page to read instead of the code.
- ADR 0002's "no privacy policy" consequence is withdrawn: lyrn needs one to
  say what it does send, even with nothing collected.
