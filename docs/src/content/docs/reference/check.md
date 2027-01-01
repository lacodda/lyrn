---
title: lyrn check
description: Hold the shopfronts to each other - versions, descriptions, the commands the README shows, where the documentation site lives - on every commit, and check what a release put out.
---

```console
$ lyrn check [path...] [--json]
$ lyrn check --all [--json]
$ lyrn check [path] --release [tag] [--install]
$ lyrn check --explain <check>
```

A product of the line is shown in several places at once - crates.io, npm,
GitHub, the documentation site, the installers - and each place renders its own
copy of what the product is called, which version it is, what it says about
itself and which commands it has. They drift without a sound: nothing fails
when `npm/package.json` still says the old number, or the README shows a
command that was renamed, and the drift is only seen once it is published.

`lyrn check` reads the shopfronts of a repository - the one the current
directory is in, or the one at `path` - and holds them to each other. It finds
them by the standard's layout rather than by a list, so the file nobody wrote
into a list is not the one left behind. It runs in a gate, on every commit,
rather than on the day of the release:

```console
$ lyrn check
lyrn check: ~/word-count, word-count 0.2.0

✗ versions
    ✗ npm/package.json says 0.1.0, the product is 0.2.0 (Cargo.toml)
      → write 0.2.0 into npm/package.json
    ✗ npm/package.json pins the binary at v0.1.0 (`word-count.binary`), the product is 0.2.0
      → set `word-count.binary` to v0.2.0: the wrapper downloads the release it names
    why: lyrn check --explain versions
✗ changelog
    ✗ CHANGELOG.md has no section for 0.2.0, the version the manifests say
      → write it in the commit that moves the number: `git cliff --unreleased --tag v0.2.0 --prepend CHANGELOG.md`
    why: lyrn check --explain changelog
✓ descriptions  Cargo.toml and npm/package.json, docs/astro.config.mjs say the same
✓ readme        one README, its 3 links absolute
✗ commands
    ✗ README.md:27 shows `word-count count`, which `word-count --help` does not list
      → show a command the program has, or give the program the command
    why: lyrn check --explain commands
✓ site          https://lacodda.github.io/word-count/, a project site
✓ installers    2 installers fetch releases from lacodda/word-count by the redirect, for files the release page carries
✓ release       furca reads release.toml: 2 manifests, 2 packages

3 failed, 5 passed
```

A failure (`✗`) makes `lyrn check` exit with 1, so it works as a gate: put it
after the tests, which have just built the program the `commands` check reads.
Every repository the line starts carries the gate already, as
`.github/workflows/shopfronts.yml`: on every push - documentation alone
included, since the shopfronts are mostly documentation - it installs the lyrn
that wrote the workflow from its release and runs `lyrn check`. A newer lyrn
arrives with the next version of the standard, through
[`lyrn upgrade`](/reference/upgrade/).
A check that does not apply - `site` in a repository with no documentation
site - says why and counts as neither. `lyrn check` reads the repository and
writes nothing to it.

The release itself - moving the number, writing the changelog, tagging,
publishing - is the release engine's, `furca release`, and it releases a
repository from `release.toml`. `lyrn check` keeps the shopfronts agreeing in
between: it knows which files are shopfronts, which is how it can tell
`release.toml` that it forgot one, and it reads `release.toml` the way the
engine does, through the engine's own crate.

## What a release put out

`--release` adds the checks of a release that went out - the newest one, or
the `tag` named: its page and files, the registries, the links, and the
`Checked live` list its notes end with. `--install` installs it too, into a
temporary directory, and proves the build. They ask the forge and the
registries, so they are not part of the gate on every commit; they belong to
the end of a stage, after the tag:

```console
$ lyrn check --release --install
  install  tools/install.ps1 for v2.16.0
  ...
✓ release       furca reads release.toml: 2 manifests, 2 packages
✓ page          v2.16.0: out with every file release.toml lists (3 of 3)
✓ registries    v2.16.0: 2.16.0 is in crates.io, npm
✓ links         v2.16.0: 3 links answer
! live
    ! v2.16.0: not ticked yet - Run by hand on a real machine: what this release changed works as these notes say
      → tick it on the release page once it holds: https://github.com/lacodda/lyrn/releases/tag/v2.16.0
    why: lyrn check --explain live
✓ install       v2.16.0 installed by its own installer: the release's own build, as in lyrn-v2.16.0-x86_64-pc-windows-msvc.zip
```

For a program - a `release.toml` with `[post.install]` - `taps` reads the
owner's Homebrew tap and Scoop bucket too, where the README or the site sends
a reader to them.

Every check but `live` and `taps` is the engine's own: `furca release verify [tag]
--install` asks the same questions the same way, and a release that passes one
passes the other. With `--all` they ask about the newest release of every
project in the record, one column each. The forge is asked with the token
`GH_TOKEN`, `GITHUB_TOKEN` or the `gh` CLI offers, and anonymously
otherwise.

## The checks

### versions

Every manifest of the product says one version: the top Cargo.toml, the npm
wrapper's `package.json`, an application's `tauri.conf.json` and its
`package.json`, a frontend's or a documentation site's `package.json` when they
carry the number at all. A manifest belongs to the product unless it is a
test's material or an example, is private and keeps `0.0.0` or `0.0.1` - no
version of its own - or is published under a name that is not the product's
and released on its own. The number the top manifest says is the product's.

An npm wrapper pins the release it downloads its binary from
(`"word-count": { "binary": "v0.2.0" }`), and the pin says `v` and the same
number: a pin that lags installs the previous program under the new version.
Cargo.lock records the workspace's own packages too, and a lock still holding
the old number is refused by every `--locked` build. And when the repository
keeps a `release.toml`, its `project.manifests` lists every manifest that
carries the number, since `furca release` rewrites only the files it lists.

### changelog

`CHANGELOG.md` has a section for the version the manifests say - `## [X.Y.Z] -
date`, `## X.Y.Z`, `## [vX.Y.Z]`. The number moves in the release commit, and
its section moves with it: the release page is written from it. Before the
first release, a changelog with no version sections passes.

### descriptions

The product says the same sentence about itself on every shopfront. The top
manifest says it first - the top Cargo.toml's package, else the top
`package.json` of an application - and its npm wrapper, the top `package.json`
of an application and the `description` of the Starlight site say it in the
same words, give or take the full stop a caption leaves off and the curl of a
quote. A library published beside the product describes that library and is
left alone. A workspace has no top package to speak for the whole, so there
only an npm wrapper is held to the crate it installs.

### readme

One README for every registry: the root one, which a crate names in `readme`
and an npm wrapper copies in when it is packed. A README beside a published
package of the product fails, and so does a crate whose `readme` names
anything but the root README. Every link and image in the root README is
absolute - `assets/logo.svg` resolves on GitHub and nowhere else; `http`,
`https`, `mailto` and `#anchors` pass, and links in code are not links.

### commands

Every `$ <program> <command>` line in the README and in the pages under
`docs/` names a command `<program> --help` lists, and a second word a
subcommand of it when the command has some. Decisions in `docs/adr/` are
history and are left out. The programs are the product's own Cargo packages
that parse their arguments with clap, and the help is read from the build in
`target/debug` - built first, with `--locked`, when a source is newer. A program
that takes flags and no commands - a service - passes with nothing to page, and
a line that gives it a command fails.

On a Starlight site, every command has a page under
`src/content/docs/reference/` named after it, or is named as `<program>
<command>` on a page of the site: a command without a page does not exist. And
`--help` itself has to answer with no environment at all - a program that
reads its configuration before its arguments cannot say what it does.

### site

The documentation site agrees with itself about where it lives. Two
arrangements are consistent: a project site on `owner.github.io/name`, built
with `base: '/name'`, or a domain of its own named in `public/CNAME`, built for
that domain with no `base` and with links written from the root. A mixture
fails - every asset is asked for under a path the server does not have - and
so does a `/name/` link left in the content of a site that has a domain.
`site` and `base` are read from `astro.config.mjs` written in place, as a
constant, or as the parts of a `new URL(...)`.

The `homepage` of the product's published manifests (and a crate's
`documentation`, unless it is docs.rs) leads to wherever the site is.

### installers

`tools/install.sh` and `tools/install.ps1` name the repository they belong to,
read from the remote or a manifest's `repository`; they read the newest tag
from the redirect of `/releases/latest`, never from `api.github.com`, which
answers sixty anonymous questions an hour per address; and a `cargo install
<name>` they suggest names a crate of the repository.

A Windows installer that unpacks the release does it with tar by its full
path, `System32\tar.exe`, and stops when `$LASTEXITCODE` says the unpack
failed. `Expand-Archive` fails in Windows PowerShell started from PowerShell
7, which stopped the release of lyrn 2.22.0, and a bare `tar` is whichever one
comes first on the `PATH`, which may read no zip. The scripts of the npm
wrapper, under `npm/`, are held to the same: there `Expand-Archive` fails and
leaves with 0, and the wrapper goes on to a program that was never unpacked.

A build for Linux made on `ubuntu-latest` for `x86_64-unknown-linux-gnu` starts
only where glibc is as new as that runner's - not on Ubuntu 22.04, Debian 12 or
Alpine. An installer that brings one is a warning; the way out is a static
build, `x86_64-unknown-linux-musl`, or an older runner where a library stands
in the way of one.

With a `release.toml`, the engine holds them to the release page too: every
target an installer asks for - `x86_64-pc-windows-msvc`, `aarch64-apple-darwin`
- is a file `[page] assets` says the page carries. kasl's installer once asked
for `unknown-linux-musl` archives no release had ever built.

### release

`release.toml` says how the repository is released, and furca's engine reads
it without a problem: the manifests, the changelog and the workflows it names
are there, every key is one it knows, and `[post.install]` has the installers
it runs. A repository whose workflows put releases out and that has no
`release.toml` gets a warning - the engine cannot release it. [`lyrn
new`](/reference/new/) writes one for every form.

Where `ci.yml` sets the tag itself, as the standard's does in
[one pass](/concepts/one-pass-release/), the files that tell of a release are
held to each other as well:

- the job that sets the tag waits, directly or through `ci`, for every other
  job;
- no other workflow makes a release page for a pushed tag;
- the workflow `[ci] publish` names can be started by hand, and `ci.yml` starts
  it: a tag pushed with the workflow's own token starts nothing;
- every target `[page] assets` promises an archive for is one `ci.yml` names -
  a warning, since a script may pack it;
- where `[page] assets` name `channels.json`, `ci.yml` writes it.

### page

With `--release`: the release page is out, not a draft, with every file
`[page] assets` lists, `{tag}` and `{version}` filled in.

### registries

With `--release`: crates.io and npm hold the released version of every
package `release.toml` names. A package a registry has never seen is
published the first time by hand.

### links

With `--release`: every homepage, documentation and repository link the
manifests show answers.

### live

With `--release`: every box of the `Checked live` list the release's notes
end with is ticked. The list comes from `.github/release-notes.md`, which
the release adds after the changelog's section: the first box says the
release reached a machine the way a user gets it - installed from its own
page, deployed to its stand - and the last that what it changed was run by
hand. They are ticked on the release page once they hold, so the fact lives in
the notes rather than in memory. A release whose notes have no such list -
one from before the list existed - is not applicable.

### install

With `--release --install`: the repository's own installer -
`tools/install.ps1` on Windows, `tools/install.sh` elsewhere - installs the
release into a temporary directory with `<APP>_NO_PATH=1`, so neither the
user's place nor the PATH is touched; the installed program prints the version
and hashes the same as the binary in the release page's archive, and so does
every alias. A `release.toml` without `[post.install]` has nothing to
install.

### taps

With `--release`, for a `release.toml` with `[post.install]`: the program is
listed in the `packages.json` of its owner's tap and bucket -
`OWNER/homebrew-tap` and `OWNER/scoop-bucket` - which their formulas and
manifests are written from by the newest release. The README of the `cli` and
`workspace` forms says `brew install OWNER/tap/NAME` and `scoop install NAME`,
and without the entry both find nothing. The entry has to name the program as
the README installs it, the repository it is released from and the program it
puts on the PATH; a homepage other than the manifests' is one to look at.

A list is held to the program where the shopfronts send a reader to it - a
`brew install` or a `scoop install` in the README or on a page of the site -
and nowhere else. A program installed only by its own script has neither: the
check says so and is not applicable, rather than failing on a list nobody meant
it to be in. A program for Windows alone - every archive `[page] assets` names
is a Windows one - has nothing for Homebrew, which installs on macOS and Linux:
a `brew install` in its shopfronts fails without the tap being asked, since no
entry there would make the promise one anybody can keep.

The name is the one the release page's archives begin with -
`relay-server-{tag}-<target>.tar.gz` in `[page] assets` - since that is what
the tap's and the bucket's scripts look for, and the program is the one
`[post.install]` puts on the PATH: in a workspace whose product is named after
the workspace, both are the server's, not the product's. The homepage is the
installed program's crate's, else `[workspace.package]`'s - never a library's
of the same workspace. A program that is missing is handed the entry to add:

```console
✗ taps
    ✗ demo is not in owner/homebrew-tap's packages.json, so `brew install owner/tap/demo` finds nothing
      → add to packages.json in owner/homebrew-tap:
        {
          "name": "demo",
          "repo": "owner/demo",
          "desc": "A demo",
          "homepage": "https://owner.github.io/demo/",
          "license": "MIT",
          "bin": "demo"
        }
```

## Many repositories

Name more than one, and the report is a table: a mark per check, a row per
repository. `--all` checks every project in
[rigger](https://github.com/lacodda/rigger)'s record, as
[`lyrn doctor --all`](/reference/doctor/#every-repository) does.

```console
$ lyrn check word-count lyrn
lyrn check: 2 repositories

            versions changelog descriptions readme commands site installers release
word-count  ✗        ✗         ✓            ✓      ✗        ✓    ✓          -
lyrn        ✓        ✓         ✓            ✓      ✓        ✓    ✓          ✓

1 fails, 1 passes
`lyrn check <path>` says what is off in one of them and how to put it right
```

## JSON

`--json` prints one document of the same shape for one repository or many:

```json
{
  "lyrn": "2.13.0",
  "repositories": [
    {
      "name": "word-count",
      "path": "/home/ada/word-count",
      "product": "word-count 0.2.0",
      "result": "fail",
      "reason": null,
      "checks": [
        {
          "check": "versions",
          "result": "fail",
          "text": null,
          "findings": [
            {
              "level": "fail",
              "what": "npm/package.json says 0.1.0, the product is 0.2.0 (Cargo.toml)",
              "fix": "write 0.2.0 into npm/package.json"
            }
          ]
        }
      ]
    }
  ],
  "skipped": []
}
```

`result` is `pass`, `warn`, `fail`, or `missing` for a path that is not there;
a check's `result` is also `skip` when it does not apply.

## Options

| Option | What it does |
| --- | --- |
| `[path...]` | The repositories to check; defaults to the one the current directory is in |
| `--all` | Every project in rigger's record |
| `--json` | One JSON document instead of the report |
| `--release [tag]` | Check what a release put out too - the newest, or `tag`: its page, registries, links and `Checked live` list |
| `--install` | With `--release`: install it into a temporary directory and prove the build |
| `--explain <check>` | Why a check exists and how to satisfy it, instead of checking |
