---
title: lyrn upgrade
description: Catch a repository up with the newest version of the line's standard, or of the template it was made from, as a three-way merge and one commit.
---

```console
$ lyrn upgrade [path] [--dry-run] [--yes]
```

The standard moves on - a workflow gains a job, `cliff.toml` a group - and the
repositories it was written into stay where they were. `lyrn.toml` says which
version each one carries; `lyrn upgrade` brings it to the version this lyrn
writes, and commits the result as one change.

```console
$ lyrn upgrade --yes
lyrn upgrade: `.`, a cli project, from the standard 2026.10 to 2026.11

What the standard changed since:
  2026.11
    - A shopfront workflow, `.github/workflows/shopfronts.yml`: `lyrn check` on every push, ...
    - cliff.toml keeps the changelog's explanation in its header, ...
    ...

  .github/workflows/shopfronts.yml  added
  CHANGELOG.md                      merged: the standard's change, beside the repository's own
  cliff.toml                        updated
  lyrn.toml                         updated

Committed: chore(standard): take the line's standard 2026.11
  git show --stat    # what the upgrade changed
```

What each version changed is listed on
[The standard, version by version](/concepts/the-standard-by-version/).

## A three-way merge

Every file of the standard is merged from three versions of it: what the
standard wrote then, what the repository has now, and what the standard writes
today. lyrn keeps every version of the standard it has released, as templates,
and renders the old one and the new one with the repository's own name,
description, accent and add-ons - so a line the two render alike is a line the
standard did not change, whatever the repository says in it.

| Step | When |
| --- | --- |
| `added` | The standard writes a file the repository does not have |
| `updated` | The standard changed a file the repository had left as it was written |
| `merged` | Both changed the file, in different places: the repository's lines are kept and the standard's change lands beside them |
| `needs a hand` | Both changed the same lines - see below |
| `removed` | The standard no longer writes a file the repository had left as it was |
| `kept` | The repository keeps the file under another name (`LICENSE.md`), its own decision log in `docs/adr/`, or a file the standard dropped and the repository changed |

The README is never merged: it is the product's words, and the standard's
README was only ever their first draft. `.mailmap` and `llms.txt` are brought
where there are none and never merged into one that is there: who is who in
the history, and the map an agent reads, are the repository's own once written.
What the standard brings links only to what the repository will have - an
`llms.txt` without a contributing guide it lacks, an index of decisions without
a form's own decision that adoption never wrote. The changelog is not merged either,
but split: its releases are the repository's and stay as they are, and the
header above them - the text `cliff.toml` writes there - is the standard's,
since `git cliff --prepend` keeps it on top only while the two are the same. A
changelog once written with `--output` lost its header, and gets the
standard's back over all its releases, and says so rather than calling it a
merge. A header of the repository's own, the same one its `cliff.toml` names, is
that pair already and is left alone. A file checked out with `\r\n` line ends is
merged on its lines and written back with them.

The `ci` job of `ci.yml` - the one check a release waits for - comes
out of the merge waiting for every other job that checks the commit, the repository's own
included: the standard's list names only the jobs the standard writes, and a
`frontend` it did not write would otherwise go unwaited for.

A job the standard now gives its hook - the step that runs
`./.github/actions/prepare` right after the Rust cache - may have set up its
build by hand on that very spot: protoc, NASM, a package install. Merged as it
is, that is the same lines changed on both sides in every job. So before the
merge those steps leave the jobs for `.github/actions/prepare/action.yml`, said
once however many jobs had them, and the merge meets nothing but the standard's
lines; the step list names them. On the way a script gets the `shell:` a step
of an action has to name, and a package install the `if: runner.os` of its
system, since the action runs in every job that builds. A step that needs a
secret or a variable of the repository's own, or a time limit, stays in its
job: a step of an action has none of them.

`release.toml`, `publish.yml` and the `release.yml` that earlier versions of the
standard wrote are the repository's own, and an upgrade does not touch them. The
standard 2027.1 has `ci.yml` put the release out by itself, and what those files
say has to agree with it. Where it does not - a `release.yml` that would make the
page a second time, a `publish.yml` that waits for a tag nobody pushes - the
upgrade writes its files, names each place and how to put it right, commits
nothing and ends with exit code 1.
[Moving a repository](/concepts/one-pass-release/#moving-a-repository) goes
through it step by step.

The shopfronts' `check` job comes out running where the program goes out - on
Windows for a program whose release attaches only Windows archives - whatever
the file said before; see
[what the standard puts in](/concepts/what-the-standard-puts-in/).

## Where both changed the same lines

The file gets the markers git uses, with the three versions named:

```text
<<<<<<< yours
standard = "2026.10" # held here on purpose
||||||| standard 2026.10
standard = "2026.10"
=======
standard = "2026.11"
>>>>>>> standard 2026.11
```

Every file is still written, nothing is committed, and the run ends with exit
code 1. Keep what both sides meant, drop the markers, and commit with the
message it prints. Until then [`lyrn doctor`](/reference/doctor/#standard)
reports the place as a failure.

## The commit, and the changelog

A clean upgrade commits only the files it wrote, as
`chore(standard): take the line's standard 2026.11`, with what each version
changed in the body. That commit is how the changelog learns which standard
the repository caught up with: the changelog is written by git-cliff from the
commits, and the standard's `cliff.toml` gives `chore(standard)` a group of its
own, so the next release says it under **Standard**. A line typed into
CHANGELOG.md by hand would land under the wrong release, or be written over.

Files the upgrade would change that hold work not yet committed stop it before
anything is written: the merge would read the unfinished work as the
repository's version, and the commit would carry it under the standard's name.

## What it needs

- `lyrn.toml` with `[template] standard` - written by
  [`lyrn new`](/reference/new/) and [`lyrn adopt`](/reference/adopt/). A
  repository without one is adopted first.
- A version of the standard this lyrn keeps. The oldest is 2026.10, the first
  version lyrn recorded; a newer one than this lyrn writes asks for a newer
  lyrn.
- A built-in form, or a template from GitHub at a tag - see below. A project
  generated from a directory, `path:<name>` or `local:<name>`, is refused: a
  directory keeps no revision to merge from.

A repository already on the newest version has nothing to do, and says so.

## A project made from a template

A project generated with `--template owner/repo@tag` records the tag and its
commit in `lyrn.toml`. Its standard is the template's, so the template is what
it catches up with:

- **The base** of the merge is the template at the recorded commit - not lyrn's
  archive - rendered with the project's name, description, accent and add-ons.
- **The new version** is the newest tag after the recorded one whose CI passed,
  asked about newest first, the way `lyrn new --template` asks. A newer tag
  whose CI is red, still running or absent is passed over, and named.
- **The files** are the template's files of the standard, as for a built-in
  form; what else the template writes - its code - is the project's once
  generated, and a change the template made to it is not brought in.

```console
$ lyrn upgrade --yes
lyrn upgrade: `.`, a cli project, from the template lacodda/template-cli@v1.1.0 to v1.2.0, the standard 2026.10 to 2026.11.4

  v1.3.0 passed over: its CI failed: generate (keyring) (failure)

What the standard changed since:
  2026.11
    - A shopfront workflow, `.github/workflows/shopfronts.yml`: ...

  .github/workflows/shopfronts.yml  added
  lyrn.toml                         updated

Committed: chore(standard): take the template lacodda/template-cli@v1.2.0
```

The markers of a place both changed name the two tags, `||||||| lacodda/template-cli@v1.1.0`
and `>>>>>>> lacodda/template-cli@v1.2.0`. A template whose newest green tag is
the one recorded has nothing to give, and says so. A template that moves with
lyrn's forms is kept up by [`lyrn template follow`](/reference/template/#lyrn-template-follow),
which tags it only once its CI passed.

## Options

| Option | Default | What it does |
| --- | --- | --- |
| `[path]` | `.` | The repository to upgrade |
| `--dry-run` | — | Print what would change, with the diffs, and write nothing |
| `-y`, `--yes` | — | Write without asking; otherwise, at a terminal, the diffs are shown and the question asked first |
