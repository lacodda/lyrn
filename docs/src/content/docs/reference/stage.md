---
title: lyrn stage
description: Start a stage - what it is, what stands in its way - and leave a line about it in rigger's record.
---

```console
$ lyrn stage [path]
```

A stage is one version, built from the plan to a tag. Before its first commit
the same few questions come up every time: which stage is it, did the last
release really go out, is the tree clean and level with what was pushed, is the
stack due its weekly update - which is then the stage's first commit - and
what do the doctor and the shopfront check say. `lyrn stage` asks them, says
what stands in the way, and leaves one line in
[rigger](https://github.com/lacodda/rigger)'s record, so the start of the stage
is in the diary next to the work it began, and not only in git.

```console
$ lyrn stage
lyrn stage: ~/word-count, word-count

stage     v0.2.0 · Counting by lines, from rigger's record
            [41] `word-count --lines`
            [42] Read from standard input
release   v0.1.0 on 2026-10-19, nothing committed since; CI green on 25bd80d
tree      clean, main, level with origin/main
stack     updated today, on 2026-10-19 - holds until 2026-10-26, so the stage needs no update
doctor    1 to look at (mark), 12 passed
check     7 passed

Nothing stands in the way.

In rigger's record for word-count: Stage v0.2.0 began at 25bd80d; v0.1.0 out on 2026-10-19; tree clean; stack updated today; doctor: 1 to look at (mark), 12 passed; check: 7 passed.
In the diary of the sitting open since 2026-10-20 09:14 UTC.
```

- **stage** is the stage rigger's record says is being built, with its open
  tasks. A stage whose version is already tagged means the record's plan is
  behind git.
- **release** is the newest version tag behind the commit, what has been
  committed since, and what GitHub's CI said about the tag's commit: a release
  whose CI is red or still running is not finished.
- **tree** has to be clean, with nothing waiting to be pushed and nothing to
  pull.
- **stack** says whether the week since the last `chore(deps)` has passed; when
  it has, the stage starts with the update, and [`lyrn deps`](/reference/deps/)
  lists what it moves.
- **doctor** and **check** are [`lyrn doctor`](/reference/doctor/) and
  [`lyrn check`](/reference/check/), counted; a shopfront that disagrees is
  something to put right before the stage adds to it.

What stands in the way is listed at the end; `lyrn stage` itself exits with 0,
since a ritual reports rather than refuses. The line it leaves is a `state`
note - `rigger note <project> --kind state` - which rigger files in the sitting
that is open, so the sitting's diary says it under **Где стоит.**, beside the
work that followed. The report then asks rigger for the open sitting's draft
and says where the line went:

| Last line | When |
| --- | --- |
| `In the diary of the sitting open since …` | A sitting is open, and its draft holds the line |
| `No sitting is open, …` | The line is in the hub's state block and in no diary: `rigger session start <project>` before `lyrn stage` puts it beside the work |
| `This rigger keeps state lines apart …` | A sitting is open, and rigger is older than 0.47.0, which first put state lines in a sitting's diary |

Without rigger, or for a repository its record does not know, nothing is
recorded and the report says so.

## As JSON

```console
$ lyrn stage --json
```

One JSON document and nothing else on stdout, from the same findings as the
report. The line in rigger's record is still written: that is what the command
is for, and `record` says what came of it.

```json
{
  "path": "~/word-count",
  "name": "word-count",
  "stage": {
    "project": "word-count",
    "version": "v0.2.0",
    "title": "Counting by lines",
    "tasks": [{ "id": 41, "title": "`word-count --lines`" }]
  },
  "release": {
    "tag": "v0.1.0",
    "day": "2026-10-19",
    "commit": "25bd80d…",
    "since": [],
    "ci": { "commit": "25bd80d…", "verdict": "green", "jobs": [] }
  },
  "branch": { "name": "main", "upstream": "origin/main", "ahead": 0, "behind": 0 },
  "tree": { "changed": 0, "untracked": 0 },
  "stack": { "updated": "2026-10-19", "days_ago": 0, "due": false, "due_on": "2026-10-26", "skipped_by": null },
  "doctor": { "failed": [], "to_look_at": ["mark"], "passed": 12, "not_applicable": 0 },
  "check": { "failed": [], "to_look_at": [], "passed": 7, "not_applicable": 0 },
  "in_the_way": [{ "code": "stack_due", "text": "the stack is due: …" }],
  "record": {
    "state": "noted",
    "project": "word-count",
    "line": "Stage v0.2.0 began at 25bd80d; …",
    "diary": { "state": "sitting", "since": "2026-10-20T09:14:00Z" }
  }
}
```

- **stage** is `null` when rigger's record has no stage for the project, and
  `{ "error": "…" }` when rigger could not be read. **release** is `null`
  before the first version tag, and its **ci** is `null` off GitHub.
- **in_the_way** lists what stands in the way of the first commit, each with a
  `code` to match on - `stage_behind_git`, `no_stage`, `release_ci_not_green`,
  `tree_not_clean`, `unpushed_commits`, `behind_upstream`, `stack_due`,
  `shopfront_disagrees` - and the sentence the report says. Empty means
  nothing does.
- **record** has a `state` of `noted`, `unknown_repository`, `not_read` or
  `failed`; the last two carry an `error`. When it is `noted`, the `diary`'s
  state is `sitting` (with `since`), `no_sitting`, `apart` or `not_read`, the
  same four answers as the table above.
