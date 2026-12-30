// Downloads the binary matching this package version from GitHub Releases.
// Shared by install.js (postinstall, where lifecycle scripts are allowed) and
// run.js (first-run fallback: npm v12 skips install scripts by default).
const fs = require("fs");
const https = require("https");
const path = require("path");
const { spawnSync } = require("child_process");

const pkg = require("./package.json");
const REPO = "{{ repo }}";
// The wrapper can be patched independently of the binary: an explicit
// binary field pins the release tag, otherwise it follows the version.
const TAG = (pkg["{{ name }}"] && pkg["{{ name }}"].binary) || `v${pkg.version}`;

const TARGETS = {
  "win32-x64": ["x86_64-pc-windows-msvc", "zip"],
  "linux-x64": ["x86_64-unknown-linux-musl", "tar.gz"],
  "darwin-arm64": ["aarch64-apple-darwin", "tar.gz"],
};

const exe = process.platform === "win32" ? "{{ name }}.exe" : "{{ name }}";
const exePath = path.join(__dirname, exe);

function download(url, file, redirects, done) {
  if (redirects > 5) return done(new Error("too many redirects"));
  https
    .get(url, { headers: { "user-agent": "{{ name }}-npm" } }, (res) => {
      if (res.statusCode >= 300 && res.statusCode < 400 && res.headers.location) {
        res.resume();
        return download(res.headers.location, file, redirects + 1, done);
      }
      if (res.statusCode !== 200) {
        res.resume();
        return done(new Error(`HTTP ${res.statusCode} for ${url}`));
      }
      const out = fs.createWriteStream(file);
      res.pipe(out);
      out.on("finish", () => out.close(done));
      out.on("error", done);
    })
    .on("error", done);
}

function install(done) {
  const key = `${process.platform}-${process.arch}`;
  const entry = TARGETS[key];
  if (!entry) {
    console.error(`{{ name }}: no prebuilt binary for ${key}; install with: cargo install {{ name }}`);
    process.exit(1);
  }
  const [target, ext] = entry;
  const name = `{{ name }}-${TAG}-${target}`;
  const url = `https://github.com/${REPO}/releases/download/${TAG}/${name}.${ext}`;
  const archive = path.join(__dirname, `archive.${ext}`);

  console.log(`{{ name }}: downloading ${url}`);
  download(url, archive, 0, (err) => {
    if (err) {
      console.error(`{{ name }}: download failed: ${err.message}`);
      process.exit(1);
    }
    // Windows' own tar, by its full path: the first one on the PATH may be the
    // GNU tar of Git Bash, which reads no zip, and Expand-Archive of a Windows
    // PowerShell started from PowerShell 7 fails and says it did not.
    const tar = ext === "zip" ? path.join(process.env.SystemRoot, "System32", "tar.exe") : "tar";
    const result = spawnSync(tar, ["-xf", `archive.${ext}`], { cwd: __dirname, stdio: "inherit" });
    if (result.status !== 0) {
      console.error("{{ name }}: cannot extract the archive");
      process.exit(1);
    }
    fs.renameSync(path.join(__dirname, name, exe), exePath);
    fs.rmSync(path.join(__dirname, name), { recursive: true, force: true });
    fs.rmSync(archive, { force: true });
    if (process.platform !== "win32") {
      fs.chmodSync(exePath, 0o755);
    }
    console.log(`{{ name }}: installed {{ name }} ${TAG}`);
    done();
  });
}

module.exports = { install, exePath };
