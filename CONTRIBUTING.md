# Contributing to lyrn

## The gate

```console
$ cargo fmt --all --check && cargo clippy --all-targets -- -D warnings && cargo test
```

The same commands CI runs on Linux and Windows - on macOS too in a release and
once a day - so a green terminal means a green pull request. `rust-version` in `Cargo.toml` is a promise to
anyone running `cargo install`, and a CI job builds on exactly that version.

The tests are only half of it. A template that does not build is not a
template, so CI also generates every form - every add-on of the cli, the spa's
add-ons alone and all together - and runs the gate each generated project
ships with, on the platforms it claims. Those jobs are in
`.github/workflows/ci.yml`; a change to a form is not done until they are
green. One more starts each form the way a person does - `lyrn new` with its
hooks - and holds it to its own `lyrn doctor` and `lyrn check`, with the time
from `lyrn new` to its gate green measured against a ceiling.

## The mutants

The generator's tests are worth what they catch. CI runs
[cargo-mutants](https://mutants.rs) on the lines a change touched in
`src/render.rs` and `src/generate.rs`, and every mutant has to fail a test;
the Mutants workflow does every line of them, by hand and every Monday.
`.cargo/mutants.toml` names the files and the tests. To see one locally:

```console
$ cargo mutants --file src/render.rs
```

## The trees

`tests/trees/` holds what `lyrn new --dry-run` prints for every form and every
combination of its add-ons. A file that moved, vanished or arrived with an
unrelated add-on still builds, and nothing else in the gate would notice. After
a deliberate change:

```console
$ LYRN_BLESS=1 cargo test --test trees
```

then read the diff of `tests/trees/` before committing it.

## The standard's versions

`src/standard/archive/` keeps every version of the standard a release has
carried: what it changed, and the template of each of its files by form.
`lyrn upgrade` renders a repository's version from there as the ancestor of
its merge, so a released version never changes. A change to a file of the
standard goes into the version being built - the `standard` of every
`template.toml` - and once that one has been released, into a new one:

```console
$ LYRN_BLESS=1 cargo test standard
```

writes the archive of the version the templates say, keeping its `changes`,
which are written by hand: one line for each change, in the words the upgrade
commit and [the page of versions](https://lyrn.lacodda.com/concepts/the-standard-by-version/)
repeat. A release freezes its version: its line - version and the hash of its
index - goes into `FROZEN` in `src/standard/mod.rs` with the release commit,
and the test refuses any change to it from then on. Starting the next version
without that line is refused too, with the line to add.

## The README's transcripts

The console blocks marked `<!-- snap -->` in the README are what this commit's
build prints, taken in a scratch directory by the command itself. After a change
to what they show:

```console
$ cargo run -- readme snap
```

then read the diff before committing it. `--check` says what no longer matches
and writes nothing.

## Where things live

| Path | What lives there |
| --- | --- |
| `src/cli.rs` | The command surface: every flag and subcommand |
| `src/commands/` | Each command: `new`, `init`, `adopt`, `upgrade`, `doctor`, `check`, `repo`, `open`, `clean`, `stand`, `ci`, `stage`, `status`, `versions`, `deps`, `adr`, `docs`, `readme`, `changelog`, `template` |
| `src/standard/` | Every version of the standard: what it changed, and its templates, which `upgrade` merges from |
| `src/workflows/` | GitHub workflows read as GitHub reads them: jobs, matrices, triggers, expressions |
| `src/rigger.rs`, `src/turnout.rs`, `src/registries.rs` | What lyrn asks rigger's record and turnout's catalog, and crates.io, npm and GitHub |
| `src/templates/` | The built-in forms: one module and one directory of template files each |
| `src/templates/community.rs` | What every repository a form starts carries, written once |
| `src/templates/dowel/` | Copies taken from a published dowel-ui: primitives, accents, every product's masters |
| `src/mark/` | The mark drawn: levels, the `.ico`, the social preview, and the font it is set in |
| `src/template/` | Templates from outside: a directory, a GitHub tag, cargo-generate |
| `src/generate.rs`, `src/render.rs` | From a template and a context to files on disk |
| `tests/` | The binary run as a user runs it, and the trees |
| `tools/vendor-dowel.mjs` | Takes the dowel copies from a published dowel-ui |
| `docs/` | The documentation site; decisions in `docs/adr/` |

A form is a directory of files plus a list in its module saying which file
goes where and with which add-on. Text files are rendered - `{{ name }}` and
the rest - and a file that has to keep its braces is listed as `verbatim` in
the form's `template.toml`. What one form borrows from another it takes by
rule rather than by copying the file (ADR 0005).

The dowel copies are never edited by hand: `node tools/vendor-dowel.mjs
<version>` takes them from that dowel-ui, and the generated project's own gate
compares them with the dowel-ui it installed.

## Commits

[Conventional Commits](https://www.conventionalcommits.org/), in English:
`feat:`, `fix:`, `docs:`, `chore:` and the rest. The changelog is generated
from them (`cliff.toml`), so a commit message is the line the release notes
will carry.

## Decisions

An architectural decision gets a record in [`docs/adr/`](docs/adr/README.md):
one file, numbered, newest last, which `lyrn adr new "<title>"` starts and lists
in the index. A decision that replaces an earlier one says so, and the earlier
one is marked superseded rather than deleted.

## Dependencies

Updated by hand, at most once a week, in a commit of their own - Dependabot is
off on purpose ([ADR 0010](docs/adr/0010-dependabot-is-off.md)). The audit
workflow fails on a published advisory, and on a dependency whose license is
not on the accepted list in `deny.toml`.

## Assistant files

Instructions for coding assistants - `CLAUDE.md`, `AGENTS.md`, `.claude/`,
`.cursor/` and the like - stay on the machine they were written for, and
`.gitignore` keeps them out of the repository. What anyone needs to know about
the project, human or agent, is in this file and in [`llms.txt`](llms.txt).

## Conduct and security

Everyone taking part follows the [Code of Conduct](CODE_OF_CONDUCT.md). A
vulnerability is reported privately, as [SECURITY.md](SECURITY.md) describes -
never in a public issue.

## License

By contributing, you agree that your contributions are licensed under the
project's [MIT license](LICENSE).
