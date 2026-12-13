# ADR 0016: turnout reads turnout.json itself

- Status: accepted
- Date: 2026-12-13

## Context

lyrn 2.21 to 2.26 translated a service's `turnout.json` into turnout's
command line: `app add NAME --path P --port 0 --dist D --command k=v...` to
register it, `app edit` to bring the entry in line on every `lyrn stand up`,
and a path and a target with `--restart`, `--url` and `--health` copied out of
the file's stand. The catalog held a second copy of what the file said. A
changed restart or port reached turnout only through the next `lyrn stand up`,
and a deploy started any other way - `furca release`'s `[post.deploy]`, a
person typing `turnout deploy` - ran the old copy.

turnout 1.5.0 reads the file itself, every time it reads its catalog: a
described app's commands, build directories and gateway variable come from the
file, a path with no restart runs the stand's, and a target with no address or
check answers at the server's host on the stand's port and asks the stand's
health. Values set by hand on a path or a target still win over the file.

lyrn also read the file with every key refused but the ones it knew, and so
refused a file turnout 1.6 wrote and read. turnout publishes the schema of the
file, and refuses a key it does not have, by itself.

## Decision

lyrn says nothing the file says. It registers a project with
`turnout app add --path P` alone, makes a stand's path with `--dir` alone and
its target with `--app`, `--server` and `--path` alone. `lyrn stand up` clears
the restart, address and check that lyrn 2.21 to 2.26 copied onto a path and a
target - recognised by their shape, `STAND_PORT=N <restart>`, the server's host
on a port, a GET of the stand's health path with the default wait - so the
file speaks; anything else on them is somebody's, wins, and is named. lyrn
refuses a turnout older than 1.5.0, by its `--version`, with
`turnout self-update` as the way on: an older turnout would hear no restart
and no check in lyrn's silence.

lyrn reads only the keys it uses - `name` and `stand` - and lets any other
through. Which keys the file may have is turnout's schema, of which lyrn keeps
one copy, `src/turnout.schema.json`: `lyrn doctor`'s `turnout` rule fails a key
the schema does not have and names the ones lyrn leaves to turnout, a test
holds every key lyrn reads to the schema, and the Audit workflow holds the copy
to the one turnout publishes. `lyrn new` writes `$schema` into the service
form's file, so an editor checks it too.

## Consequences

- A change to `turnout.json` is the stand's at the next deploy, however that
  deploy is started; `lyrn stand up` is needed only for a new stand.
- A turnout older than 1.5.0 can no longer put a lyrn service on its stand.
- A key a newer turnout adds is read by turnout at once; lyrn's doctor names
  it until the copy of the schema is taken again, which the Audit workflow asks
  for the week turnout publishes it.
- lyrn no longer needs the server's host to make a target: turnout derives the
  address from the server's URL.
