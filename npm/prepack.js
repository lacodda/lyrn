// Copies the root README into the package being packed: the lyrn wrapper, or
// create-lyrn, which runs this from its own directory.
//
// The npm page must show the same text as GitHub and crates.io, and npm only
// publishes what sits next to package.json. Doing this in the publish workflow
// instead would mean a manual `npm publish` ships a page with no README at
// all; `prepack` runs for every pack, CI or hand, in the package's directory.
const fs = require("fs");
const path = require("path");

const source = path.join(__dirname, "..", "README.md");
const target = path.join(process.cwd(), "README.md");

fs.copyFileSync(source, target);
const name = require(path.join(process.cwd(), "package.json")).name;
console.log(`${name}: README.md copied from the repository root`);
