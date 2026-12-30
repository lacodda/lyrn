# ADR 0018: One static archive for every Linux

- Status: accepted
- Date: 2026-12-30

## Context

The release workflow of the `cli`, `workspace` and `plugin` forms, and lyrn's
own, built for `x86_64-unknown-linux-gnu` on `ubuntu-latest`. A program linked
so asks for the C library of the machine that built it: it does not start on
Ubuntu 22.04 or Debian 12, whose glibc is older, nor on Alpine, which has none.
The installer copied it into place and said "Installed" all the same, because
nothing on the way ever started it. A project of the line shipped so for dozens
of releases before anybody tried it on another Linux.

An older runner would move the floor and not take it away: GitHub retires a
runner a few years after its Ubuntu, and Alpine stays out for good. An archive
per C library would put a question to the installer, the npm wrapper, Homebrew
and the reader of the release page that none of them needs to be asked.

## Decision

One archive for Linux, linked statically against musl:
`x86_64-unknown-linux-musl`. The name says how it is linked, as Rust's own
target does, and takes the place of the glibc archive on the release page
rather than standing beside it.

The release workflow installs `musl-tools`, because a crate that brings C code
(`aws-lc-rs`, `zstd`, bundled SQLite) needs a compiler for musl; Rust alone does
not. The add-ons of the forms link into it as they are: the keyring speaks to
the Secret Service through `zbus`, which is Rust, and self-update's TLS is
`rustls`.

The installers start the program once, under the name `<name>.new`, before it
takes the place of the one that is there. One that does not start is removed,
nothing else is touched, and the message names `cargo install` as the way to
build one that fits.

CI builds lyrn's archive as the release does and starts it on Ubuntu 22.04,
Debian 12, Fedora and Alpine, and does the same for a project of the `cli` form
with every combination of add-ons.

## Consequences

- An installer of an older release asks for the archive of its own release, so
  nothing published before breaks. What reads the newest release from outside -
  a Homebrew tap, a script with the name written in - has to know the new name.
- musl's allocator is slower than glibc's under many threads. For a command
  that runs for a moment it is not felt; a program that is, brings its own
  allocator.
- A dependency that is a shared library of its own - ONNX Runtime, a system
  webview - cannot be linked so. Such a program builds against glibc on an older
  runner on purpose, and `lyrn check` warns only about a glibc build made on the
  newest one.
- `lyrn upgrade` does not touch a project's release workflow and installers:
  they are the project's own. `lyrn check` says what is behind.
