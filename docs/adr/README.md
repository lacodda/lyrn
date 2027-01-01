# Architecture decisions

One file per decision, numbered, newest last. A decision that replaces an
earlier one says so; the earlier one is marked superseded rather than deleted.

| # | Decision | Status |
| --- | --- | --- |
| [0001](0001-one-stack.md) | One stack, assembled to the end | Accepted |
| [0002](0002-no-telemetry.md) | No telemetry | Accepted; network access superseded by [0015](0015-what-lyrn-sends-over-the-network-and-the-token-it-uses.md) |
| [0003](0003-addons-not-defaults.md) | Optional pieces are add-ons, not defaults | Accepted |
| [0004](0004-service-not-two-forms.md) | One service form, not two | Accepted |
| [0005](0005-forms-are-placed-by-rule.md) | A derived form places its files by rule, not by list | Accepted |
| [0006](0006-mono-not-vite-lib.md) | One monorepo form, not a standalone library form | Accepted |
| [0007](0007-a-form-that-adds.md) | A form that adds to a repository never replaces a file | Accepted |
| [0008](0008-templates-from-outside.md) | A template from outside is used at a tag whose CI passed | Accepted |
| [0009](0009-the-hygiene-is-written-once.md) | What every repository carries is written once | Accepted |
| [0010](0010-dependabot-is-off.md) | Dependabot is off on purpose | Accepted |
| [0011](0011-lyrn-draws-the-mark.md) | lyrn draws the mark, with the line's font inside it | Accepted |
| [0012](0012-the-mark-in-lyrn-toml-says-what-assets-holds.md) | The mark in lyrn.toml says what assets/ holds | Accepted |
| [0013](0013-a-dowel-block-is-not-an-add-on.md) | A dowel block is not an add-on | Accepted |
| [0014](0014-one-check-for-a-release-tag.md) | One check for a release tag | Accepted |
| [0015](0015-what-lyrn-sends-over-the-network-and-the-token-it-uses.md) | What lyrn sends over the network, and the token it uses | Accepted |
| [0016](0016-turnout-reads-turnout-json-itself.md) | turnout reads turnout.json itself | Accepted |
| [0017](0017-adopt-writes-what-new-writes-but-the-form-s-own.md) | adopt writes what new writes, but the form's own | Accepted |
| [0018](0018-one-static-archive-for-every-linux.md) | One static archive for every Linux | Accepted |
| [0019](0019-a-release-in-one-pass-of-ci.md) | A release in one pass of ci.yml | Accepted |
