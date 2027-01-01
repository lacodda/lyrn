---
title: The standard, version by version
description: What each version of the line's standard changed, and how a repository catches up with it.
---

The standard is the set of files every repository of the line carries beside its
code - the [list is here](/concepts/what-the-standard-puts-in/). It has a version of
its own, the year and the month it changed, and `lyrn.toml` records the one a
repository was generated or adopted at:

```toml
[template]
standard = "2026.11"
```

[`lyrn upgrade`](/reference/upgrade/) carries a repository from its version to
the newest, merging each change into the files as they are now, and
[`lyrn doctor`](/reference/doctor/#standard) says when one is behind. A version
never changes once a release of lyrn has carried it: a later change to a file of
the standard is a new version, and a second one in a month is `2026.11.1`.

## 2027.1

- ci.yml releases in one pass: a commit that carries a new version is checked, packed by the jobs that tested it, tagged once all of them are green, and put out. Nothing is built a second time after the tag, and there is no release.yml. `lyrn upgrade` brings the file, names what in the repository's own release.toml, publish.yml and release.yml no longer agrees with it, and leaves the upgrade uncommitted until it does; `lyrn check` holds them to each other.
- macOS is asked for by a release, once a day and by hand rather than on every push, and not by an early build. `lyrn doctor` names a ci.yml that still asks for it on every push.
- ci.yml can be started by hand, and rerun.yml is a file of the standard: a run GitHub had no machine for is started again without anybody watching. `lyrn doctor --fix` adds `workflow_dispatch` where it is missing.
- The branch `next` of the next major version is checked as `main` is, and an early build - 2.0.0-alpha.1 - goes out from it as a pre-release and to no registry. `lyrn doctor` has a rule for it: a push to `next` starts CI, and every release of `main` is on it.
- In the files a project starts with rather than the standard's: the publish.yml of the cli and workspace forms sends each version to winget once WINGET_TOKEN is set, says so and passes until then, and says what to do about a package a registry has never seen; `lyrn doctor --fix` adds the winget job. Their `self-update` has two channels, and a release whose `[page] assets` name channels.json puts on its page which version each offers.

## 2026.12.2

- shopfronts.yml downloads lyrn's installer whole before it runs it, and asks again when the network fails: an answer of 503 used to pass the step that installs and stop the next one with "lyrn: command not found".
- `lyrn upgrade` names the shell of a script it moves into .github/actions/prepare, and the system of a package install; a script that names none makes GitHub refuse the whole action. `lyrn doctor` finds such an action, and `--fix` puts it right.
- In the files a project starts with rather than the standard's: the cli and workspace forms' installers start the program they brought before it takes the place of the one that is there, so one that does not run on the machine changes nothing and is said to be so; the npm wrapper unpacks with Windows' own tar, as install.ps1 does, and installs from PowerShell 7 too; the archive for Linux is linked statically, `x86_64-unknown-linux-musl`, and starts on any Linux, where one built against the newest runner did not on Ubuntu 22.04 or Debian 12. `lyrn check` holds a wrapper to the first and warns of a build that is not the second.

## 2026.12.1

- llms.txt is a file of the standard: the map an agent reads first, to the README, the contributing guide, the decisions and the changelog. `lyrn adopt` writes it as `lyrn new` always has, its links fitted to what the repository holds - a CONTRIBUTING.md it does not have is left out, a licence kept as LICENSE.md is linked under that name, a log of decisions of its own is linked where it is. `lyrn upgrade` brings it where there is none and never merges into one that is there, and in a lyrn project without it `lyrn doctor` says so and `--fix` writes it as adopt would.
- Nothing adopt or upgrade writes links to a file the repository will not have: the index of decisions of a workspace, mono, plugin or tauri-plugin repository adopted without the form's own third decision no longer lists it, and `lyrn upgrade` takes that row out of an index adopted before.

## 2026.12

- .mailmap is a file of the standard: who is who in the history, starting with the author by the global git identity. `lyrn new` writes it into the first commit, `lyrn adopt` and `lyrn upgrade` bring it where there is none and never merge into one that is there, and on CI - where a runner has no identity of its own - `lyrn doctor` holds every author to it.
- shopfronts.yml holds a documentation site to the program where the repository has one: `lyrn docs check` after `lyrn check` - every command, subcommand and flag on a page, every link inside the site answering. The docs form writes a page for every command from the program's own `--help`, so a site it adds passes from the start.
- In the files a project starts with rather than the standard's: the cli and workspace forms print through an output layer - a closed pipe ends the run as it would have rather than in a panic with 101, `NO_COLOR` and `CLICOLOR` decide the colour of `error:`, and an error says what to do about it on a line of its own; the installers take `<APP>_RELEASES_URL`, and the form's tests run the installer for the machine against a release served from it.

## 2026.11.7

- Every job of the standard that builds takes the repository's own preparation right after its Rust cache: a step that runs ./.github/actions/prepare while .github/actions/prepare/action.yml is there - protoc, NASM, whatever a build needs besides Rust, said once instead of in every job. `lyrn upgrade` moves the steps a job set up by hand into that action, `lyrn doctor` finds any added beside the hook, and `lyrn ci` runs it.
- shopfronts.yml installs lyrn on Windows as well as on Linux and macOS, and its `check` job builds the program where it goes out: on Windows for a program whose release attaches only Windows archives, by release.toml's `[page] assets`. `lyrn upgrade` and `lyrn adopt` write the runner so, and `lyrn doctor` holds the file to it.

## 2026.11.6

- ci.yml ends in one job, `ci`, that needs every other job, runs always and fails if any of them failed: the release tag's ruleset requires it alone, so a matrix that changes no longer makes the next tag wait for a job that does not run. `lyrn repo` requires `ci` alone where the CI has it.
- The pull request template asks for CI green on the last commit, rather than the gate green locally: the line's full gate runs in CI.
- In the files a project starts with rather than the standard's: dowel-ui 1.0, and the spa form's sign-in screen (`--with auth`) is dowel's LoginScreen block.

## 2026.11.5

- The cli and workspace forms' README installs the program with Homebrew from the owner's tap and with Scoop from the owner's bucket, before cargo and the installers: the line's programs go out through OWNER/homebrew-tap and OWNER/scoop-bucket, and `lyrn check --release` holds both lists to the program.

## 2026.11.4

- tools/check-licenses.mjs is a file of the standard wherever the audit runs it at the top of the repository, so `adopt` and `upgrade` bring it, and it accepts a package one by one: name, version and reason, with an entry for a package the build no longer has failing the check.
- .editorconfig says what the tools write: four spaces in Rust, as rustfmt does, and tabs in the site's scripts, as Starlight's scaffold does.
- In the files a project starts with rather than the standard's: `[gate]` in `release.toml` is formatting, or the lint where there is no cargo - seconds and no compiling, since CI runs the rest before the tag; dowel-ui 0.43, with the minimatch advisory no longer accepted; the spa and desktop start files call `overlayScrollbars()`, and the desktop window asks WebView2 for its overlay bar.

## 2026.11.3

- cliff.toml no longer carries git-cliff's sample `skip_tags = "v0.1.0-beta.1"`: it skipped a tag no repository of the line has, and furca's release engine read it as a stale version in every repository, which stops a release.
- In the files a project starts with rather than the standard's - the release contour, which `lyrn new` writes once: every form has a `release.toml` furca's engine releases it from, a release page whose notes end with the `Checked live` list of `.github/release-notes.md`, and a publish that waits for the release; the installers leave the PATH alone under `<APP>_NO_PATH` and move a running program aside on Windows.

## 2026.11.2

- The plugin form's README says what its host does with the `meta` a reply carries, in the host's own words - kilna merges it into the subject's fields, kasl shows it under the plugin's message - instead of kilna's answer for every host; kasl is a host (`--host kasl`).

## 2026.11.1

- Every workflow that sets up Node asks for the newest release of its major (`check-latest: true`): the one the runner has cached lags the floor Astro and Vite raise in patch releases, and Astro 7.4.2 refused the Node 22.23.3 GitHub's runners had.
- In the files a project starts with rather than the standard's: the docs form's workflows ask for the newest Node too, and `lyrn doctor --fix` adds the line to the others; the docs form no longer brings `export-assets.mjs`, since `lyrn assets` draws the mark.

## 2026.11

- A shopfront workflow, `.github/workflows/shopfronts.yml`: `lyrn check` on every push, documentation alone included, with lyrn installed from the release that wrote it.
- cliff.toml keeps the changelog's explanation in its header, so `git cliff --prepend` writes each release under it instead of burying it, opens every release with the blank line that parts it from the one above, and gives `chore(standard)` commits a group of their own.
- CHANGELOG.md starts as exactly that header, and says how a release is added to it: `git cliff --unreleased --tag vX.Y.Z --prepend CHANGELOG.md`.
- lyrn.toml records the add-ons a project was generated with, which `lyrn upgrade` renders the standard with; the plugin form's own table follows the shared one.
- The desktop form's CI builds on the rust-version it declares, as the other Rust forms' does.
- The service form with a web UI gates `frontend/` in CI too: install, lint, build - the release binary carries what it builds.
- Every form's README says the project's promise as a quote under its title.
- In the files a project starts with rather than the standard's: pnpm installs what fell behind the lockfile before any script runs (`verifyDepsBeforeRun: install`, which `lyrn doctor --fix` adds to the others), and the cli form's crate names its repository.

## 2026.10

- The first version lyrn keeps: the files lyrn 2.10.0 wrote into every repository it started or adopted.
- A licence, a changelog generated by git-cliff, editor and git settings, and `lyrn.toml`.
- The CI gate, and an audit workflow in place of Dependabot's pull requests, with ADR 0002 saying why.
- A security policy, a Code of Conduct, issue and pull request templates, and the first ADRs.
- The coding assistants' files kept out of git by the block that ends `.gitignore`.
