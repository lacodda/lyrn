#!/usr/bin/env node
// `npm create lyrn@latest my-app -- --form cli` runs this: lyrn's `new`, with
// everything after it.
//
// The launcher of the lyrn package does the rest - fetching the binary on the
// first run, waiting out Ctrl+C, ending with the binary's own exit code - so
// it is that launcher, of the exact version this package depends on, that
// runs here, not a second one written again.
process.argv.splice(2, 0, "new");
require("lyrn/run.js");
