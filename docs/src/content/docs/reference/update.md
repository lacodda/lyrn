---
title: lyrn update
description: "Put the newest release of lyrn in place of this one, or name the command of the package manager that keeps it."
---

```console
$ lyrn update [OPTIONS]
```

Asks GitHub which release of lyrn is the newest - through the redirect of
`/releases/latest`, which has no quota to spend, as the installers do - and
moves this lyrn on to it in the way that was used to install it.

```console
$ lyrn update
lyrn 2.27.0 is out; this is 2.26.0, in /home/me/.local/bin.
Downloading https://github.com/lacodda/lyrn/releases/download/v2.27.0/lyrn-v2.27.0-x86_64-unknown-linux-musl.tar.gz
Installed lyrn v2.27.0 to /home/me/.local/bin/lyrn
Updated lyrn 2.26.0 to 2.27.0, in /home/me/.local/bin.
```

## Who updates it

| Installed by | What `lyrn update` does |
| --- | --- |
| `tools/install.sh`, `tools/install.ps1`, or a release unpacked by hand | Runs the installer of the newest release into the directory this lyrn runs from |
| npm | Names `npm install --global lyrn@latest` and changes nothing |
| pnpm | Names `pnpm add --global lyrn@latest` and changes nothing |
| npx | Names `npx lyrn@latest`, which runs the newest one |
| cargo | Names `cargo install lyrn --locked` and changes nothing |
| Homebrew | Names `brew upgrade lyrn` and changes nothing |
| Scoop | Names `scoop update lyrn` and changes nothing |
| winget | Names `winget upgrade lacodda.lyrn` and changes nothing |
| A build of the source | Says so: pull the source and build it again |

A package manager keeps a record of what it installed and at which version. A
lyrn swapped behind its back would leave that record saying the old version
is there, and the manager's next update would start from it. So where one of
them keeps lyrn, it is the one to move it on, and `lyrn update` ends with an
error that names its command. Which one keeps lyrn is read from where it runs,
following the link winget and Homebrew start it through.

## The installer's lyrn

The installer of the newest release - not the one this lyrn came with - is
read from that release's tag and run with:

| Variable | Value |
| --- | --- |
| `LYRN_VERSION` | The newest tag |
| `LYRN_INSTALL_DIR` | The directory this lyrn runs from |
| `LYRN_NO_PATH` | `1`: the PATH is left as it is |

On Windows the running `lyrn.exe` steps aside for the new one, and the next
install removes it once it no longer runs. What the installer put in place is
not taken on its word: the lyrn now in the directory has to say it is the
release asked for, or the update ends with an error.

`--quiet` keeps the installer's own lines out, and leaves only the answer.
