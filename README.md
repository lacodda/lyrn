<p align="center"><img src="https://raw.githubusercontent.com/lacodda/lyrn/main/assets/banner.svg" alt="lyrn - a new app of the line, one command" width="720"></p>

> Start a new web application on the lacodda line's stack with one command - one stack assembled to the end, and a repository ready to work in from the first commit.

<p align="center">
  <a href="https://crates.io/crates/lyrn"><img src="https://img.shields.io/crates/v/lyrn?style=flat-square" alt="crates.io"></a>
  <a href="https://www.npmjs.com/package/lyrn"><img src="https://img.shields.io/npm/v/lyrn?style=flat-square" alt="npm"></a>
  <a href="https://github.com/lacodda/lyrn/actions"><img src="https://img.shields.io/github/actions/workflow/status/lacodda/lyrn/ci.yml?style=flat-square" alt="CI"></a>
  <a href="https://github.com/lacodda/lyrn/blob/main/LICENSE"><img src="https://img.shields.io/github/license/lacodda/lyrn?style=flat-square" alt="License"></a>
</p>

## What it is

`lyrn new` creates a repository that is ready to work in: Vite, React,
TypeScript, Tailwind and the [dowel](https://lacodda.github.io/dowel) design
system, together with the things a project usually grows only after the third
time somebody wishes it had them — a CI gate and an audit, a changelog, the
first decisions, a security policy and a code of conduct, an editor config, a
license.

It is not a scaffolder for any framework you like. It is **one stack, assembled
to the end**. The choice a generator usually hands back to you has already been
made, and made the same way for every product on the line.

## A day in the life

<!-- snap -->
```console
$ lyrn new demo-app --accent kilna --yes
Created 53 files in `demo-app`.
Wearing the mark of kilna, every raster drawn from it.
Installing dependencies... done
Starting the repository... done
Staging the first commit... done
Creating the first commit... done

Next:
  cd demo-app
  pnpm dev

Then `lyrn repo` puts it on GitHub, kept the way the project says.
```

<!-- snap: keep ^(> eslint|registry:| *Test Files| *Tests) -->
```console
$ cd demo-app && pnpm lint
> eslint . && tsc --noEmit && pnpm registry && pnpm test
registry: 2 copies match dowel-ui 1.6.1
 Test Files  3 passed (3)
      Tests  4 passed (4)
```

That gate is the same one CI runs, so a green terminal means a green pull
request.

<!-- snap -->
```console
$ lyrn doctor
lyrn doctor: ~/demo-app, a `spa` project on standard 2027.1

✓ standard   all 24 files of the `spa` standard
✓ readme     the longest block is 18 words, in 25 lines
✓ changelog  no release yet
✓ mark       a mark of its own
✓ assets     three levels in assets/, 4 copies and icons in place
- turnout    no turnout.json
✓ language   53 text files in English, translations in their places
✓ private    nothing from this computer in 53 text files
✓ case       57 tracked files, no two named alike but for case
✓ actions    10 actions in 4 workflows, none retired or behind the standard
- msrv       not a Rust project
✓ node       pnpm 10 and Node 22+ across 1 project
✓ audit      1 lockfile audited
- next       no `next` branch: one line of versions
✓ ai-traces  no assistant files tracked or in the history, no stamps, .gitignore keeps them out
✓ authors    1 commit, all by Kirill Lakhtachev <lahtachev@gmail.com>
✓ identity   commits as `Kirill Lakhtachev <lahtachev@gmail.com>`, the global identity; the global excludes file keeps assistant files out
- line       the line's registry was not read - rigger is not installed here

14 passed, 4 not applicable
stack: node 22 · pnpm 10.34.9 · actions on the standard · updated yesterday
```

On an older repository the same command says what is off - a retired action,
a lockfile nobody audits, an old alias in the history - with the fix for each;
`--fix` writes the safe ones, `--all` holds every repository you have to the
standard in one table, and `lyrn doctor --explain <rule>` says why it exists.

Before a release, `lyrn check` holds the shopfronts to each other - one
version, one description, only commands that exist - and `lyrn ci` runs the CI
the push would start on a clean copy of the commit, so a red run is seen here
first.

Every form releases in one pass: `ci.yml` checks the release commit, packs what
it checked, tags it and puts it out, by the `release.toml` furca's release
engine reads. After that, `lyrn check --release --install` checks what went out - the
page, the registries, the `Checked live` list of its notes, the build its
installer puts in place. When the standard moves on, `lyrn upgrade` merges what
changed into the repository's files and commits it as one change.

## Install

```console
$ brew install lacodda/tap/lyrn                                    # macOS, Linux
$ scoop bucket add lacodda https://github.com/lacodda/scoop-bucket  # Windows
$ scoop install lyrn
$ npm install -g lyrn                                              # anywhere with Node
$ cargo install lyrn                                               # from source
$ curl -fsSL https://raw.githubusercontent.com/lacodda/lyrn/main/tools/install.sh | sh
PS> irm https://raw.githubusercontent.com/lacodda/lyrn/main/tools/install.ps1 | iex
```

The last two need no package manager. `lyrn update` moves lyrn on to its
newest release, or names the command of the manager that installed it.

With Node, a project can start with nothing installed: this is `lyrn new` of
the newest release, its options after the `--`.

```console
$ npm create lyrn@latest my-app -- --form cli
```

## Usage

```console
$ lyrn new <name> [options]      # a project in a directory of its own
$ lyrn init [path] [options]     # the same, in a directory that already exists
$ lyrn adopt [path]              # the standard's missing files, into an old repository
$ lyrn upgrade [path]            # the newest standard, merged into the files and committed
$ lyrn doctor [path...] [--fix]  # what is off against the standard, why, and the safe repairs
$ lyrn check [path...]           # the shopfronts held to each other; --release: what went out
$ lyrn repo [path]               # the repository on GitHub, kept the way the project says; tags on green CI
$ lyrn open [place]              # a shopfront in the browser: repo, docs, ci, release, crate, npm
$ lyrn clean [path...]           # what a build or an install writes again, removed, with what it weighed
$ lyrn stand up [--server <s>]   # a service on its stand through turnout, its health asked
$ lyrn stand image [--ci]        # the stand's image built on the stand's machine, or in CI
$ lyrn assets [--from <dir>]     # the mark laid out by the canon, every raster drawn from its masters
$ lyrn brand pick [name]         # a new mark's code and colour, held to the line's marks
$ lyrn ci [job...]               # the CI a push of this commit would start, run here first
$ lyrn stage                     # start a stage: what stands in its way, and a line in rigger's record
$ lyrn status                    # where the repository stands, on one screen
$ lyrn versions                  # where the version is written, and where it went
$ lyrn deps                      # how old the stack is, and which dependencies are behind
$ lyrn msrv                      # the oldest Rust the code builds on, measured and written
$ lyrn adr new <title>           # a decision written down, under the next number of the log
$ lyrn docs ref [command]        # a command's page, from its own --help
$ lyrn docs check                # the site held to the program: every command, flag and link
$ lyrn docs dev                  # the site served as you write it
$ lyrn readme snap               # the README's marked transcripts, taken again from the build
$ lyrn changelog --screens       # a version's images, into its section of the changelog
$ lyrn forms                     # the forms, their add-ons, and your own templates
$ lyrn template check [path]     # hold a template to what lyrn accepts
$ lyrn completions <shell>       # the script that completes commands and flags in bash, zsh, fish, PowerShell
$ lyrn update                    # the newest release in place of this one, or the package manager's command
```

| Option | What it does |
| --- | --- |
| `--form <form>` | The shape of the project (default: `spa`) |
| `--template <source>` | A template instead: a path, a name in `~/.lyrn/templates`, or `owner/repo@tag` |
| `--host <host>` | The application a plugin extends; `--form plugin` only |
| `--accent <colour>` | A product of the line, or a `#rrggbb` value |
| `--description <text>` | One line describing what the project is |
| `--author <name>` | Recorded in LICENSE; defaults to the global `git config user.name` |
| `--path <path>` | Where to create it; `--form docs` adds to the current directory |
| `--repo <owner/name>` | The GitHub repository it will live in |
| `--with <addon,...>` | Optional pieces of the form, comma-separated |
| `-y`, `--yes` | Accept the defaults instead of asking |
| `--dry-run` | Show the tree that would be written, and write nothing |
| `--no-hooks` | Skip installing dependencies and starting the repository |

Without `--yes` and with a terminal attached, lyrn asks for what it is missing.
Without a terminal — in CI, in a script — it takes the defaults and never
blocks waiting for an answer. `--quiet` keeps only the answer and what went
wrong, `--json` gives the reading commands' answer as data, and an error says
on the line under it what to do:
[Output and errors](https://lyrn.lacodda.com/reference/output/).

## The accent

A generated project states one thing about its own appearance, and the theme
derives the rest — the hover shade, the soft fill, the focus ring, the tint the
greys carry, and what colour text has to be on an accent fill:

```css
:root {
  --accent-base: #d9569e;
}
```

`--accent` takes either a colour or the name of a product on the line, in which
case the project wears that product's mark too; a colour alone leaves the line's
umbrella mark on until the project has one of its own.

## Forms

| Form | What it produces |
| --- | --- |
| `spa` | Single-page app: Vite, React, TypeScript, Tailwind, dowel |
| `cli` | Command-line tool: Rust, clap, anyhow, dialoguer |
| `desktop` | Desktop app: Tauri 2 around the spa stack |
| `service` | HTTP service: axum, sqlx, Postgres |
| `workspace` | Cargo workspace: a library crate plus the CLI that uses it |
| `mono` | pnpm monorepo publishing a TypeScript package to npm |
| `plugin` | Plugin for a host of the line: an executable speaking JSON over stdio |
| `tauri-plugin` | Tauri 2 plugin: a Rust crate and the npm package that calls it |
| `docs` | Documentation site added to an existing repository: Starlight, llms.txt |

What each one looks like, and the gate it ships with:
[Gallery](https://lyrn.lacodda.com/gallery/). The spa form, whole, as every
release writes it: [lacodda/lyrn-demo](https://github.com/lacodda/lyrn-demo).

A form can carry optional pieces. The line's four CLIs agree on clap, anyhow
and dialoguer and disagree about everything else, so the rest is asked for:

```console
$ lyrn new my-tool --form cli --with keyring,self-update
```

`lyrn forms` lists them under each form: `keyring` and `self-update` for the
CLIs, `i18n` for the desktop, `router`, `tanstack-query`, `auth` and `pwa` for
the spa, a web UI and a `demo` for the service. Each is what the line's
products already do, and none is generated unless asked for — a project should
not carry code it never calls. What each one writes:
[Forms](https://lyrn.lacodda.com/reference/forms/).

The rest - a workspace publishing its core as a crate, a pnpm monorepo, a
plugin for a host of the line, both halves of a Tauri plugin, a documentation
site added to an existing repository - each carries a gate that catches what
its shape gets wrong: [Forms](https://lyrn.lacodda.com/reference/forms/).

## Templates from outside

`--template` generates from a template that is not built in: a directory of
yours, one under `~/.lyrn/templates` - which, named after a form, takes that
form's place - or a GitHub repository at a tag. A tag is used only once the
template's own CI has passed on that very commit, and `lyrn.toml` records which
commit it was. cargo-generate templates are read too.

```console
$ lyrn new my-app --template lacodda/template-spa@v1.0.0
```

`lyrn template export spa` writes a built-in form out as a template repository
to start from, `lyrn template follow` keeps it up with the form, and `lyrn
upgrade` takes a project made from it to its newest green tag:
[Templates](https://lyrn.lacodda.com/reference/template/).

More forms — egui — follow in 2.x.

## Status

v2.29.0, in daily use. All nine forms pass their own `lyrn doctor` and their
gate on Linux, macOS and Windows on every push, and the eight that start a
repository release through furca's engine; `lyrn adopt` and `lyrn upgrade`
bring older repositories to the newest standard. What landed in each version:
[CHANGELOG](https://github.com/lacodda/lyrn/blob/main/CHANGELOG.md).

## Migrating from 1.x

<!-- historical versions -->
Version 1 wrapped webpack and generated its configuration. That job belongs to
Vite now, and the wrapper is gone: `lyrn create`, `start`, `build` and `export`
no longer exist. An existing 1.x project keeps working — pin `lyrn@1.3.0`, or
move to Vite directly, which is what the 1.x templates were producing
configuration for anyway.
<!-- /historical versions -->

## Privacy

lyrn collects nothing and has no server. It reaches the network only when a
command you run needs to - GitHub and the package registries - and a GitHub
token it finds in `GH_TOKEN`, `GITHUB_TOKEN` or `gh auth token` goes to
GitHub's API and nowhere else, and is never stored. What each command sends:
[Privacy](https://lyrn.lacodda.com/privacy/).

## Contributing

The gate, where things live and how commits are written:
[CONTRIBUTING.md](https://github.com/lacodda/lyrn/blob/main/CONTRIBUTING.md).

## License

MIT (c) [Kirill Lakhtachev](https://lacodda.com)
