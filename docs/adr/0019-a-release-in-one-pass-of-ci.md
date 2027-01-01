# ADR 0019: A release in one pass of ci.yml

- Status: accepted
- Date: 2027-01-01

## Context

Every form had a `release.yml` that a pushed tag started, and it built the
archives a second time: `ci.yml` had built and tested the same commit on the
same three systems an hour before. What was tested was not what went out, and
each system was asked of GitHub twice. macOS made it a matter of days: GitHub
gives few such machines, drops a job that waited fifteen minutes for one, and a
release stood half done - tagged, with no page - until somebody started the run
again by hand. The same machines were asked for on every push.

Three projects of the line had moved to one pass by themselves, each with its
own copy of the script that decides whether a release is due, and the three had
begun to differ.

## Decision

`ci.yml` of every form releases. Its first job asks furca whether this commit
is a release (`furca release due`, from furca's own action, at the version lyrn
is built with); the form's jobs check it and, when it is, pack what they
checked; `ci` answers for all of them; and `publish`, which waits for `ci`,
lays out the page as a draft with the archives' checksums compared, sets the
tag, starts `publish.yml` for the registries and puts the page out last. A run
that stops before that can be started again and goes on.

- The file is written from pieces shared by the eight forms, so the pass is
  fixed in one place. What a form adds is its own jobs.
- `publish.yml` stays a workflow of its own, because npm and crates.io trust a
  publisher by the name of its file, and it is started by name: a tag pushed
  with the workflow's token starts nothing.
- macOS is asked for by a release, once a day and by hand. An early build
  (`2.0.0-alpha.1`) is not made for it and goes to no registry.
- `rerun.yml` starts again a run that GitHub had no machine for, and leaves
  alone one where a job failed on its own.
- The pass runs on `main` and on `next`, the branch of the next major version.
- A repository without `release.toml` is only checked, so `lyrn adopt` can
  bring the file to one that is released some other way.

## Consequences

- A release needs every check green on the release commit itself, including
  macOS on it, and takes as long as the slowest of them. In exchange there is
  no second build that can fail after the tag.
- `lyrn upgrade` brings `ci.yml` and leaves `release.yml`, `publish.yml` and
  `release.toml` to the repository: they are its own. Where they disagree with
  the new `ci.yml`, the upgrade names each place and does not commit, and
  `lyrn check` holds them to each other from then on.
- What breaks on macOS alone shows the next morning rather than on the push. A
  project that is mostly about macOS asks for it on every push again, in one
  expression of the first job.
