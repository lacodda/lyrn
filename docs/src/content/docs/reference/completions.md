---
title: lyrn completions
description: Print the script that completes lyrn's commands, flags and their values in a shell.
---

```console
$ lyrn completions <SHELL>
```

Prints a completion script for one shell - `bash`, `zsh`, `fish`,
`powershell` or `elvish` - written from the same definition `lyrn --help` is
printed from, so it completes every command and flag this lyrn has, and the
values a flag takes from a fixed list: the forms of `--form`, the rules of
`lyrn doctor --explain`, the places of `lyrn open`.

The script is the shell's to load. Write it where the shell looks, once, and
again after updating lyrn:

```console
# bash
$ lyrn completions bash > ~/.local/share/bash-completion/completions/lyrn

# zsh: a directory on $fpath
$ lyrn completions zsh > ~/.zfunc/_lyrn

# fish
$ lyrn completions fish > ~/.config/fish/completions/lyrn.fish
```

PowerShell reads it from the profile:

```console
PS> lyrn completions powershell | Out-String | Invoke-Expression
```

Put that line in `$PROFILE` to have it in every session.

| Argument | What it does |
| --- | --- |
| `<SHELL>` | The shell to complete in: `bash`, `elvish`, `fish`, `powershell`, `zsh` |
