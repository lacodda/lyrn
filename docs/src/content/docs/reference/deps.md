---
title: lyrn deps
description: When the stack was last brought up to date, and which dependencies are behind - the versions a build uses beside the newest there are.
---

```console
$ lyrn deps [path]
```

The line brings its whole stack up to date at the start of a version, at most
once a week, in one `chore(deps)` commit - major versions included, with the
code they break fixed in the same commit. `lyrn deps` says whether the week has
passed, read from the history rather than remembered, and what an update would
move.

```console
$ lyrn deps
lyrn deps: ~/lyrn

stack     updated 6 days ago, on 2026-10-13 - holds until 2026-10-20
on        edition 2024 · msrv 1.88 · node 22 · pnpm 10.34.9 · actions on the standard
rust      stable 1.99.1, the newest

Cargo.toml - crates.io
  (17 up to date)

docs/package.json - npm
  astro               7.3.8   → 7.4.0
  (2 up to date)

1 dependency behind.
```

- **stack** is the last `chore(deps)` (or `build(deps)`) commit; a project's
  first commit counts, since it starts on the stack of its day. Once a week has
  passed the next stage starts with an update, and a version that began on an
  older stack and shipped without one is named.
- **on** is the stack [`lyrn doctor`](/reference/doctor/#the-stack) reads,
  each cell behind the standard saying what the standard is on.
- **rust** is `rustup check` about the stable toolchain, when rustup is there.

Each package that builds here - every workspace member in a Cargo.lock, every
importer in a pnpm lockfile - is listed with its direct dependencies at the
version the lockfile resolves, beside the newest stable version on crates.io
(read from its sparse index) or the version npm installs by default. A step
across a breaking version - by Cargo's reading of semver, where `0.13` to
`0.14` is one - is marked, since that is the one whose code has to change in
the same commit.

A repository that carries templates - lyrn itself, or a template repository -
pins what the projects it starts will build with, and nothing builds those pins
there, so no lockfile would say they fell behind. Every `package.json.tmpl` and
`Cargo.toml.tmpl`, with the `dowel-ui` of `templates/dowel/VERSION`, gets a list
of its own, the same way. A pin of fewer than three numbers (`clap = "4"`) asks
Cargo for the newest compatible version, so only a breaking one leaves it
behind.

`lyrn deps` says; it updates nothing and exits with 0.

## As JSON

```console
$ lyrn deps --json
```

One JSON document and nothing else on stdout, from the same findings the
report is written from. Only what is behind is listed; what is current is
counted.

```json
{
  "path": "~/lyrn",
  "stack": {
    "updated": "2026-10-13",
    "days_ago": 6,
    "due": false,
    "due_on": "2026-10-20",
    "skipped_by": null
  },
  "toolchain": {
    "edition": "2024",
    "msrv": "1.88",
    "toolchain": null,
    "node": 22,
    "pnpm": "10.34.9",
    "actions_behind": [],
    "standard": { "edition": "2024", "node": 22, "pnpm": "10.34.9" }
  },
  "rust": { "installed": "1.99.1", "newest": "1.99.1", "up_to_date": true },
  "groups": [
    {
      "manifest": "docs/package.json",
      "registry": "npm",
      "behind": [{ "name": "astro", "current": "7.3.8", "newest": "7.4.0", "breaking": false }],
      "unknown": [],
      "up_to_date": 2
    }
  ],
  "summary": { "behind": 1, "breaking": 0, "unknown": 0 }
}
```

- **stack** is `null` outside git; **rust** is `null` without a Cargo.toml or
  without rustup.
- **groups** has a package for each lockfile entry or template that pins
  dependencies. `breaking` marks a newest version across a breaking step, the
  one whose code has to change in the same commit. A dependency whose registry
  could not be asked is in `unknown` with the reason as `error`; it does not
  fail the run.
