---
title: lyrn status
description: Where the repository stands, on one screen - the branch, the work tree, the last release, its CI, the stack and the stage.
---

```console
$ lyrn status [path]
```

Where the repository stands, each line from the place that knows it: git for
the branch against what was pushed and for the work tree, the tags for the
last release and what has been committed since, GitHub for what the CI said
about the last pushed commit, the history for how old the stack is, and
[rigger](https://github.com/lacodda/rigger)'s record for the stage being built.

```console
$ lyrn status
lyrn status: ~/lyrn, lyrn 2.12.0

branch    main, 1 commit ahead of origin/main - not pushed
tree      clean
released  v2.12.0 on 2026-10-13, 1 commit since: 1 fix
ci        green on 4f5027b (the last pushed commit)
stack     updated 6 days ago, on 2026-10-13 - holds until 2026-10-20
stage     v2.13.0 · Rituals as commands, 3 tasks open - `rigger context lyrn`
```

- **released** counts the commits since the newest version tag behind this
  one, by their Conventional Commits type.
- **ci** asks GitHub about the commit the branch's upstream is at - with the
  token `gh` is logged in with, or `GH_TOKEN`, when there is one, and
  anonymously otherwise.
- **stack** holds for a week: the line brings its stack up to date at the start
  of a version, at most once a week, and [`lyrn deps`](/reference/deps/) says
  what an update would move.
- **stage** is rigger's; without rigger, or for a repository its record does
  not know, the line says so.

Nothing here is kept by lyrn, and `lyrn status` exits with 0.

## As JSON

```console
$ lyrn status --json
```

One JSON document and nothing else on stdout, for a script or a status bar to
read. It is built from the same facts the report is written from, so the two
never disagree. It holds facts rather than sentences: keys in snake_case,
numbers as numbers, `null` for what is not there, and arrays for lists.

```json
{
  "path": "~/lyrn",
  "name": "lyrn",
  "version": "2.12.0",
  "branch": { "name": "main", "upstream": "origin/main", "ahead": 1, "behind": 0 },
  "tree": { "changed": 0, "untracked": 0 },
  "release": {
    "tag": "v2.12.0",
    "day": "2026-10-13",
    "commit": "4f5027b…",
    "since": ["fix: …"]
  },
  "ci": { "commit": "4f5027b…", "verdict": "green", "jobs": [] },
  "stack": {
    "updated": "2026-10-13",
    "days_ago": 6,
    "due": false,
    "due_on": "2026-10-20",
    "skipped_by": null
  },
  "stage": {
    "project": "lyrn",
    "version": "v2.13.0",
    "title": "Rituals as commands",
    "tasks": [{ "id": 7, "title": "…" }]
  }
}
```

- **release** is `null` before the first version tag; `since` lists the subjects
  of the commits made after it, newest first.
- **ci** is `null` when no remote names a repository on GitHub or nothing was
  pushed. `verdict` is `green`, `red`, `running`, `none` (nothing ran) or
  `unknown`, which GitHub could not be asked for: `reason` then says why.
  `jobs` names what is still running, or what failed.
- **stack** is `null` outside git. `due` is true once the week an update holds
  for has passed, and `due_on` is the day it did or will.
- **stage** is `null` when rigger's record does not know the repository or has
  no stage for it. When rigger could not be read it is `{ "error": "…" }`: the
  run does not fail for it.

A directory that is not a repository ends the run as it does without `--json`:
`error:` and a recipe on stderr, and nothing on stdout.
