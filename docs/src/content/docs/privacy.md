---
title: Privacy
description: What lyrn reads, what it sends over the network and to whom, the GitHub token it uses and what it does not keep.
---

lyrn collects nothing about you or how you use it. It has no telemetry, no
analytics and no crash reports, and no server of lyrn's receives anything:
there is none. What it does send goes to GitHub and to the package registries,
only when a command you run needs them, and this page says which.

## Commands that work offline

`lyrn new`, `lyrn init` and `lyrn adopt` write a project from templates built
into the program; `lyrn add` copies dowel's items from the `dowel-ui` already
installed in the project; `lyrn doctor`, `lyrn docs`, `lyrn adr`,
`lyrn assets`, `lyrn brand`, `lyrn changelog` and `lyrn clean` read and write
files on your machine. None of them sends anything.

What reaches the network around them is done by other tools, and is yours to
turn off:

- `lyrn new` and `lyrn init` run the new project's install - `pnpm install`,
  `cargo fetch` - which download its dependencies from npm and crates.io.
  `--no-hooks` skips them.
- A template from outside (`--template owner/repo@tag`) is cloned from
  GitHub.
- `lyrn ci`, `lyrn msrv` and `lyrn readme` run the project's own commands -
  its workflow's steps, `cargo`, its build - which fetch what they fetch.

## Public data, read without credentials

These commands read what anybody can read, with plain HTTPS requests that
carry no token and nothing about you beyond what any request carries - your IP
address, and a user agent naming lyrn and its version:

| Command | What it reads | From |
| --- | --- | --- |
| `lyrn update` | the newest release, its installer and its archive | github.com, raw.githubusercontent.com |
| `lyrn versions`, `lyrn deps` | the newest versions of a package and its dependencies | crates.io, the npm registry, github.com |
| `lyrn check` | the project's own pages: its registries, its release, its site | crates.io, the npm registry, GitHub, the site's address |
| `lyrn stand` | the stand's health endpoint | the address of your stand |

The package names asked about are your project's and its dependencies'.

## The GitHub token

Some commands speak to GitHub's API about your repository, and use a GitHub
token when one is at hand: `lyrn repo`, `lyrn status`, `lyrn upgrade`,
`lyrn check` (a release's page and CI), `lyrn stand` and
`lyrn template follow`. Reading a public repository needs none; writing to
one - `lyrn repo`, `lyrn stand` - does.

- **Where it comes from.** `GH_TOKEN`, else `GITHUB_TOKEN`, else the token
  the GitHub CLI is logged in with (`gh auth token`). lyrn asks for no
  token of its own and has no login.
- **Where it goes.** Only to GitHub's API (`api.github.com`), in the
  `Authorization` header of a request made over HTTPS. It is never sent
  anywhere else.
- **What is kept.** Nothing. The token is read when the command starts and
  forgotten when it ends; lyrn never writes it to a file, a log or its
  output.

## What goes to GitHub

What a command sends GitHub is what it was run to do, and nothing about you
beyond what GitHub already knows from the token:

- `lyrn repo` reads the repository's settings and writes the ones the project
  asks for: creates the repository when there is none, sets its description,
  homepage and topics, opens private vulnerability reports, writes rules for
  tags and the main branch, turns on Pages, and pushes the commits you made
  with `git push`, using git's own credentials. `--dry-run` shows all of it
  and writes nothing.
- `lyrn template follow` commits the form over each template clone you name,
  pushes it, and tags it once its CI passed. `--dry-run` writes nothing.
- `lyrn stand` starts the workflow that builds the stand's image and reads
  how it went.
- `lyrn status`, `lyrn upgrade` and `lyrn check` read: the CI runs of a
  commit, a release, a file at a tag.

Nothing is sent to GitHub that is not already in your repository or its
settings, and nothing goes to a third party: GitHub handles what it receives
under the [GitHub Privacy Statement](https://docs.github.com/site-policy/privacy-policies/github-general-privacy-statement),
npm and crates.io under their own.

## You decide

Nothing runs in the background, and nothing is sent at install time or on a
schedule: every request above is made by a command you typed, while it runs.
A command that writes to GitHub has a `--dry-run` that writes nothing. Without
a token, the commands that need one say so and stop.

The installers and the npm package download the release you asked for from
GitHub, and nothing else.

Questions about this page: [open an issue](https://github.com/lacodda/lyrn/issues).
