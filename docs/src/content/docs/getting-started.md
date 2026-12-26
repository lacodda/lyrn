---
title: Getting Started
description: Create a new web application on the lacodda line's stack with one command.
---

lyrn creates a repository that is ready to work in: Vite, React, TypeScript,
Tailwind and the [dowel](https://lacodda.github.io/dowel) design system, plus
the things a project usually grows only after the third time somebody wishes it
had them — a CI gate, a changelog, an ADR directory, an editor config.

## Install

On macOS and Linux, with Homebrew:

```console
$ brew install lacodda/tap/lyrn
```

On Windows, with Scoop:

```console
$ scoop bucket add lacodda https://github.com/lacodda/scoop-bucket
$ scoop install lyrn
```

Anywhere with Node:

```console
$ npm install -g lyrn
```

Or with cargo:

```console
$ cargo install lyrn
```

Or without a package manager at all:

```console
$ curl -fsSL https://raw.githubusercontent.com/lacodda/lyrn/main/tools/install.sh | sh
```

```powershell
irm https://raw.githubusercontent.com/lacodda/lyrn/main/tools/install.ps1 | iex
```

Whichever way it came, `lyrn update` moves it on to the newest release: an
installer's lyrn it updates in place, and for one a package manager keeps it
names that manager's command - see [lyrn update](/reference/update/).

## Or install nothing

With Node, npm fetches the newest lyrn, starts one project with it and puts
nothing on the `PATH`:

```console
$ npm create lyrn@latest demo-app
$ npm create lyrn@latest demo-app -- --form cli --accent kilna
```

It is `lyrn new`: the project's name, then any of
[its options](/reference/new/#options) after a `--`, without which npm takes
them for its own. For what comes once the project exists - `lyrn doctor`,
`lyrn repo`, `lyrn upgrade` - install lyrn.

## Create a project

```console
$ lyrn new demo-app --accent kilna
Created 49 files in `demo-app`.
Installing dependencies... done
Starting the repository... done
Staging the first commit... done
Creating the first commit... done

Next:
  cd demo-app
  pnpm dev

Then `lyrn repo` puts it on GitHub, kept the way the project says.
```

The project is already a git repository with one Conventional Commit in it, its
dependencies are installed, and `pnpm dev` runs.

## Check it

```console
$ cd demo-app
$ pnpm lint
```

That single script is eslint, `tsc --noEmit` and the tests — the same gate the
generated `.github/workflows/ci.yml` runs. A green terminal means a green pull
request.

## See it first

Nothing has to be written to find out what would be:

```console
$ lyrn new demo-app --dry-run
Would create 49 files in `demo-app`:

  ├── .github/
  │   ├── ISSUE_TEMPLATE/
  │   │   ├── bug_report.yml
  │   │   ├── config.yml
  │   │   └── feature_request.yml
  │   ├── workflows/
  │   │   ├── audit.yml
  │   │   ├── ci.yml
  │   │   ├── release.yml
  │   │   └── shopfronts.yml
  │   ├── pull_request_template.md
  │   └── release-notes.md
  ├── assets/
  ...
```

## Answer nothing

With a terminal attached lyrn asks for what it is missing. In a script or in
CI there is nobody to ask, so it takes the defaults and never blocks:

```console
$ lyrn new demo-app --yes
```
