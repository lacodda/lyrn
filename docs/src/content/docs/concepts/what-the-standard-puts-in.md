---
title: What the standard puts in
description: Why a generated project carries more than an app.
---

A generated project holds more than the code that runs. Everything else in it
is there because leaving it out costs more later.

## The files

| File | Why it is there |
| --- | --- |
| `.github/workflows/ci.yml` | The gate, running exactly what `pnpm lint` runs locally - and, for a commit that carries a new version, [the release](/concepts/one-pass-release/) |
| `.github/workflows/rerun.yml` | A run GitHub had no machine for is started again without anybody watching |
| `cliff.toml`, `CHANGELOG.md` | The changelog is generated from the history, a release at a time with `git cliff --prepend`, so the history has to be worth generating from |
| `docs/adr/` | Decisions outlive the conversation that produced them |
| `.editorconfig` | Indentation stops being a matter of whose editor opened the file |
| `.gitattributes` | `eol=lf`, so a tool that rewrites a file to CRLF cannot hide the real change in the diff |
| `.mailmap` | Who is who in the history, starting with the author: pushed commits are never rewritten, so an old alias is mapped here, and on CI - where a runner has no identity - [`lyrn doctor`](/reference/doctor/#authors) holds every author to this list |
| `components.json` | `shadcn add` knows where to copy a dowel primitive |
| `lyrn.toml` | What this was generated from, the [version of the standard](/concepts/the-standard-by-version/) it carries and whether it has a mark yet, for [`lyrn doctor`](/reference/doctor/) and [`lyrn upgrade`](/reference/upgrade/) |
| `CONTRIBUTING.md` | The gate, where things live, how commits are written - so the README can stay a shopfront |
| `llms.txt` | The same map for an agent; assistants' own instruction files stay on the machine, out of git |
| `SECURITY.md` | A vulnerability is reported privately, not in a public issue |
| `CODE_OF_CONDUCT.md` | Contributor Covenant 3.0, with reports going privately to the maintainers |
| `.github/ISSUE_TEMPLATE/`, `pull_request_template.md` | A report arrives with the version, the platform and a way to reproduce it |
| `.github/workflows/audit.yml` | Published advisories and licenses, on every push and every Monday |
| `.github/workflows/shopfronts.yml` | [`lyrn check`](/reference/check/) on every push, documentation alone included: the README, the manifests, the changelog and the site say the same thing |
| `deny.toml` | What the audit holds Rust crates to; npm packages get `tools/check-licenses.mjs` |
| `assets/` | The mark's three masters - the line's umbrella mark until the product has its own |

## Dependabot is off, the audit is on

Every repository starts with two decisions recorded: that decisions are
recorded, and that Dependabot is off on purpose. Version updates are done by
hand, at most once a week, in a commit somebody reads - majors included. The
half of Dependabot worth keeping is the audit workflow: it fails on a published
advisory against a dependency, and on a dependency under a license outside the
list the line accepts (permissive licenses, and MPL-2.0, whose copyleft stops
at the file). It also runs on Monday mornings, so an advisory published while
nothing was pushed still turns it red. A documentation site added later brings
an audit of its own packages, `docs-audit.yml`, since the repository's audit
does not look inside `docs/`.

Private vulnerability reporting has to be switched on for the repository for
the link in `SECURITY.md` to work, and GitHub starts a repository with it off:
[`lyrn repo`](/reference/repo/) switches it on, with the rest of what GitHub
keeps outside the files. Both `SECURITY.md` and the code of conduct say what to
do if it is not.

## What a build needs besides Rust

Some builds need a program the runner lacks: protoc for a crate that compiles
protocol buffers, NASM for an image codec. Said in a job of ci.yml, it has to
be said again in every job that builds and in the shopfronts - and the standard's own lines are right beside it, so the next version of the
standard meets it in every file.

So every job of the standard that builds, right after its Rust cache, takes
one step of the repository's:

```yaml
- if: hashFiles('.github/actions/prepare/action.yml') != ''
  uses: ./.github/actions/prepare
```

Until `.github/actions/prepare/action.yml` is there the step does not run. Once
it is, it is a [composite action](https://docs.github.com/en/actions/sharing-automations/creating-actions/creating-a-composite-action)
holding the preparation once, for every job and every system:

```yaml
name: Prepare the build
runs:
  using: composite
  steps:
    - uses: arduino/setup-protoc@v3
      with:
        repo-token: ${{ github.token }}
```

An action reads no `secrets`: the job's token is `github.token`. A step that
needs a secret of the repository's own stays in its job.
[`lyrn upgrade`](/reference/upgrade/) moves the steps a job set up by hand into
the action as it brings the hook, [`lyrn doctor`](/reference/doctor/#standard)
finds one added beside the hook later, and [`lyrn ci`](/reference/ci/) runs the
action as a runner would.

## The shopfronts are checked where the program goes out

The shopfronts' check builds the program to read its commands from its own
`--help`. A program released for Windows alone - every archive release.toml's
`[page] assets` attaches is a Windows one - is built for that check on Windows:
on Linux it may not build at all, and if it does, the commands it lists are a
build nobody downloads. `lyrn adopt` and `lyrn upgrade` write the `check` job's
`runs-on` from that list, and `lyrn doctor` holds the file to it, so it is a
fact of the repository, not a line to edit.

## The gate is one script

`pnpm lint` is eslint, then `tsc --noEmit`, then the tests. CI runs that same
script rather than its own sequence, so there is no way for the two to drift
apart and no way to be surprised by CI.

## The first commit

lyrn does not leave an uncommitted directory behind. The project starts as a
repository on `main` with one Conventional Commit, because the changelog
config it ships with reads Conventional Commits — a history that starts
messy cannot be tidied retroactively.

## Colour goes through the theme

A component names a token and never writes a colour down, which is what lets
the theme swap it underneath and the product's accent move. `eslint` enforces
it via `dowel/no-raw-color`, so it is a rule rather than a habit.
