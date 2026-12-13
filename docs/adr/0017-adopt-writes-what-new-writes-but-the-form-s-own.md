# ADR 0017: adopt writes what new writes, but the form's own

- Status: accepted
- Date: 2026-12-13

## Context

`lyrn adopt` brings a repository the files of the standard it lacks, from a
list of its own (`templates::STANDARD`), while `lyrn new` writes every file of
the form. The two drifted apart quietly: `llms.txt`, which every form has
written since lyrn 2.10, was never on adopt's list, because a form's
version linked to a `CONTRIBUTING.md` an adopted repository might not have. A
repository adopted by lyrn 2.22 had its `llms.txt` written by hand, after the
one `lyrn new` writes. Nothing said the list had fallen behind, and nothing
would say so of the next file the standard gained.

The same review found adopt's index of decisions listing a decision it does not
write: the `workspace`, `mono`, `plugin` and `tauri-plugin` forms add a third
decision about the layout they start with, and their index names it, so an
adopted repository's `docs/adr/README.md` linked to a file that was not there.

## Decision

Everything `lyrn new` writes, `lyrn adopt` adds, except the form's own: its
code and manifests, its tools, the release contour, the `CONTRIBUTING.md` that
says its gate and layout, the mark, and the decision about its layout. A test
adopts an empty repository of every form and holds the result to what `new`
writes for it, file by file: a file in neither the standard nor the named list
of the form's own, each entry with why, fails it. `llms.txt` joins the
standard, in its version 2026.12.1.

What adopt adds links only to what the repository will have. A list item or a
table row linking to a file neither there nor added is taken out, with a
heading left empty; a link to a file kept under another name goes to that name.
`llms.txt` links a contributing guide only where there is one, the licence as
`LICENSE.md` where it is kept so, and a log of decisions of the repository's own
where it is; the index lists only the decisions added. A second test reads every
link of every file adopt adds to an empty repository of each form.

Adopt's reckoning is one function, `adopt::plan`, and the doctor repairs from
it: in a lyrn project, a missing file of the standard is a finding of its own
that `--fix` writes back exactly as adopt would. `lyrn upgrade` fits what the
standard writes today the same way, brings `llms.txt` where there is none, and
never merges into one that is there - like `.mailmap`, it is the repository's
own once written - and takes the row of a decision adoption never wrote out of
an index adopted before.

## Consequences

- Every lyrn project without `llms.txt` fails `lyrn doctor`'s `standard` rule
  until `--fix` or `lyrn upgrade` writes it. Product CIs run `lyrn check`, not
  the doctor, so none of them turns red by it.
- A file a form gains has to be placed: in `templates::STANDARD`, or among the
  form's own with a reason. Forgetting is a red test, not a repository adopted
  without it.
- `lyrn doctor --fix` writes files that were not there before, in lyrn projects
  only. A repository without `lyrn.toml` is still `lyrn adopt`'s to bring,
  whole, after showing its tree.
