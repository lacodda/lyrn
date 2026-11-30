---
title: Output and errors
description: How lyrn prints for a person, a pipe and a script - --quiet, colour, --json - and how an error says what to do about it.
---

lyrn prints for three readers, and every command follows the same rules.

## A person at a terminal

The marks of a report - `✓` passed, `✗` failed, `!` to look at, `→` the fix -
and the `error:` and `warning:` that open a diagnostic are in colour when the
stream is a terminal. The environment can say otherwise, in the order clap and
most command-line programs read it:

- `NO_COLOR` set to anything (see [no-color.org](https://no-color.org)): no colour.
- `CLICOLOR_FORCE` set to anything but `0`: colour, into a pipe too.
- `CLICOLOR=0`: no colour.

## A pipe or a log

The same lines, without colour. A reader that stops early - `lyrn new app |
head -2` - costs the rest of what lyrn says, never the work: the files are
written and the first commit is made all the same.

## A script

`--quiet` (`-q`) goes before or after the command, and keeps what was asked
for and what went wrong:

- the steps of a run (`pnpm install... done`, `Created 42 files`) and the
  advice after it (`Next: cd app`) are dropped;
- a command's answer - a report, a listing, a dry run's tree, the path of the
  page `lyrn docs guide` wrote - is printed;
- errors and warnings always are, on stderr.

```console
$ lyrn new app --form cli --yes --quiet
$ echo $?
0
```

A command that reads and reports takes `--json`, and then stdout carries one
JSON document and nothing else: [`lyrn status`](/reference/status/),
[`lyrn versions`](/reference/versions/), [`lyrn deps`](/reference/deps/),
[`lyrn stage`](/reference/stage/), [`lyrn forms`](/reference/forms/),
[`lyrn doctor`](/reference/doctor/) and [`lyrn check`](/reference/check/). A
command with nothing to print as data refuses `--json` rather than answering a
script with prose.

## Errors

A failed run says what went wrong and, on the line under it, what gets past
it:

```console
$ lyrn new app
error: `app` already exists and is not empty
  → give the project another name, or another directory with `--path`; `lyrn init` starts one in a directory that has files
```

A program lyrn needs and cannot find is named, with where it comes from:

```console
error: `gh` is not installed here, or not on PATH
  → install the GitHub CLI from https://cli.github.com, then `gh auth login`
```

The exit code is `0` when the run did what it was asked, and `1` when it did
not - an error, or a report with something failed in it, which is what a gate
reads.
