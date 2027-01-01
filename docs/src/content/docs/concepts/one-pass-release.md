---
title: A release in one pass
description: The commit that carries a new version is checked, packed, tagged and put out by one run of ci.yml - and how a repository that releases some other way moves to it.
---

A release starts with a commit: `chore(release): v1.4.0`, the new number in the
manifests and its section in the changelog. `furca release run` makes it and
pushes it. Everything after that is one run of `.github/workflows/ci.yml`, the
same file that checks every other commit.

What goes out is what was checked. A second workflow, started by the tag, would
build the archives again on machines asked for again: a build that can fail
once the tag is out, and a program nobody ran a test on.

## The jobs

| Job | What it does |
| --- | --- |
| `plan` | Asks furca whether a release is due: a version no tag has, a release commit that says it, and no work on the next version since. Names the systems the others run on |
| the form's own | The gate, as on any commit. In a release, the jobs that build a program pack it too, right after its tests |
| `ci` | Waits for all of them and answers for all of them: the one check a ruleset needs to name |
| `publish` | In a release, once `ci` is green: lays out the page as a draft, compares the checksum of every file on it with what was built, sets the tag, starts `publish.yml`, and puts the page out |

The page goes out last on purpose. A run that stops anywhere before that - a
registry that is down, a runner that dies - is started again with **Re-run
failed jobs** and goes on from where it was. A fix pushed over a red release
commit goes out under the same number, since no tag has it yet.

`publish.yml` is a workflow of its own because npm and crates.io trust a
publisher by the name of its file. `ci.yml` starts it by name: a tag pushed with
the workflow's own token starts nothing by itself. The first version of a
package is published by hand - a registry has nobody to trust for a name it has
never seen - and `gh workflow run publish.yml -f tag=v1.4.0` sends the rest of a
release that a registry refused halfway.

winget is one of them for the cli and workspace forms. It takes a version as a
pull request to
[microsoft/winget-pkgs](https://github.com/microsoft/winget-pkgs) from your own
account, so the job needs `WINGET_TOKEN`, a classic token with the `public_repo`
scope; until the secret is set, or while winget-pkgs does not know the program
yet, it says so and passes.

## macOS

GitHub has few machines with macOS, and a job can wait an hour for one or be
dropped. So a push is checked on Linux and Windows, and macOS joins in a
release, in the daily run and in one started by hand (`gh workflow run ci.yml`).
A release takes an Intel machine, which nobody waits for and which builds for
arm64 as well; a run started again takes the other kind.

A project that is mostly about macOS asks for it on every push: the list of
systems is one expression in the `plan` job, `outputs.os`.

`rerun.yml` watches for a run that GitHub had no machine for and starts it
again after five minutes, up to five times. A run where a job failed on its own
is left red.

## The next major version

`ci.yml` runs on `main` and on `next`. A large change is made on `next` while
`main` goes on releasing small ones, and an early build of it goes out from
there: the version `2.0.0-alpha.1` in the manifests of a release commit on
`next`. Its page is a pre-release, never the latest one, so nobody's installer
brings it unasked; it is not built for macOS; and it goes to no registry, where
it would be what everybody installs. Whoever wants the early builds of a program
with [`self-update`](/reference/forms/#add-ons-1) asks it for them with
`--channel alpha`.

After every release from `main`, merge `main` into `next`.
[`lyrn doctor`](/reference/doctor/#next) says when that was forgotten, and when
a push to `next` starts no check at all.

## Moving a repository

A repository made by an earlier lyrn has a `release.yml` that a pushed tag
starts. [`lyrn upgrade`](/reference/upgrade/) brings the new `ci.yml` and
`rerun.yml`, and does not touch the files of the release, which are the
repository's own. It names what no longer agrees and leaves the upgrade
uncommitted:

1. **`git rm .github/workflows/release.yml`.** Whatever it did beyond building
   and attaching archives - a licence copied into one, a program started on
   another Linux - moves to the job of `ci.yml` that packs.
2. **Start `publish.yml` by hand alone.** Its `on:` keeps `workflow_dispatch`
   with the `tag` input and loses `push`; its first job waits for the release
   page to be out rather than for `release.yml`; every
   `ref: ${{ github.event_name == ... }}` becomes `ref: ${{ inputs.tag }}`.
   `lyrn new <name> --form <form>` in an empty directory writes one to copy.
3. **Read `release.toml` again.** `[page] assets` lists what the pass packs, and
   `[ci] publish` stays `publish.yml`. A program that looks for a newer one of
   itself names `channels.json` there too, and the pass writes it.

Then [`lyrn check`](/reference/check/#release) holds the three to each other,
and `git commit` with the message the upgrade printed finishes it. The first
release after that is an ordinary one: `furca release run` pushes the release
commit, waits for the run, finds the tag standing and checks what went out.

## A program that allocates in many threads

The archive for Linux is linked against musl, whose allocator is slow when many
threads allocate at once. A command that runs for a moment does not feel it; a
server or an indexer does, and brings its own:

```toml
[target.'cfg(target_env = "musl")'.dependencies]
mimalloc = { version = "0.1", default-features = false }
```

```rust
#[cfg(target_env = "musl")]
#[global_allocator]
static ALLOCATOR: mimalloc::MiMalloc = mimalloc::MiMalloc;
```
