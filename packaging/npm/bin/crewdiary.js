#!/usr/bin/env node
// crewdiary npm shim: downloads the matching ready-made binary from
// GitHub Releases once, verifies its SHA-256 checksum, caches it in
// ~/.crewdiary/bin, then runs it.
// One command for non-coders:  npx crewdiary setup
// Note: package.json postinstall runs `--download-only || true` so a
// failed pre-download never breaks `npm install`; first real run
// retries here and reports clearly if it still fails.
const crypto = require("crypto");
const fs = require("fs");
const os = require("os");
const path = require("path");
const https = require("https");
const { spawnSync, execFileSync } = require("child_process");

const VERSION = require("../package.json").version;
const REPO = "XplosiveSkull/crewdiary";

function asset() {
  const p = process.platform, a = process.arch;
  if (p === "win32" && a === "x64") return { file: "crewdiary-windows-x86_64.zip", exe: "crewdiary.exe" };
  if (p === "darwin" && a === "arm64") return { file: "crewdiary-macos-arm64.tar.gz", exe: "crewdiary" };
  if (p === "darwin" && a === "x64") return { file: "crewdiary-macos-x86_64.tar.gz", exe: "crewdiary" };
  if (p === "linux" && a === "x64") return { file: "crewdiary-linux-x86_64.tar.gz", exe: "crewdiary" };
  return null;
}

function cacheDir() {
  const home = process.env.CREWDIARY_HOME || path.join(os.homedir(), ".crewdiary");
  return path.join(home, "bin", VERSION);
}

function download(url, dest) {
  return new Promise((resolve, reject) => {
    https.get(url, { headers: { "User-Agent": "crewdiary-npm" } }, (res) => {
      if (res.statusCode >= 300 && res.statusCode < 400 && res.headers.location) {
        return download(res.headers.location, dest).then(resolve, reject);
      }
      if (res.statusCode !== 200) return reject(new Error(`download failed: HTTP ${res.statusCode}`));
      const out = fs.createWriteStream(dest);
      res.pipe(out);
      out.on("finish", () => out.close(resolve));
      out.on("error", reject);
    }).on("error", reject);
  });
}

function sha256File(file) {
  return new Promise((resolve, reject) => {
    const hash = crypto.createHash("sha256");
    const stream = fs.createReadStream(file);
    stream.on("data", (chunk) => hash.update(chunk));
    stream.on("end", () => resolve(hash.digest("hex")));
    stream.on("error", reject);
  });
}

async function verifyChecksumFile(archive, assetFile, expectedRaw) {
  const expected = String(expectedRaw || "").trim().split(/\s+/)[0].toLowerCase();
  const actual = await sha256File(archive);
  if (!expected || expected !== actual) {
    fs.rmSync(archive, { force: true });
    throw new Error(
      `checksum mismatch for ${assetFile} — refusing to install ` +
      `(expected ${expected || "?"}, got ${actual})`
    );
  }
}

async function verifyChecksum(archive, assetFile, baseUrl) {
  const sumPath = `${archive}.sha256`;
  await download(`${baseUrl}/${assetFile}.sha256`, sumPath);
  const expected = fs.readFileSync(sumPath, "utf8");
  fs.rmSync(sumPath, { force: true });
  await verifyChecksumFile(archive, assetFile, expected);
}

async function ensureBinary() {
  if (process.env.CREWDIARY_BINARY) return process.env.CREWDIARY_BINARY;
  const a = asset();
  if (!a) throw new Error(`no ready-made crewdiary for ${process.platform}/${process.arch} yet — try: cargo install crewdiary`);
  const dir = cacheDir();
  const exe = path.join(dir, a.exe);
  if (fs.existsSync(exe)) return exe;
  fs.mkdirSync(dir, { recursive: true });
  const archive = path.join(dir, a.file);
  const baseUrl = `https://github.com/${REPO}/releases/download/v${VERSION}`;
  console.error(`crewdiary: downloading ${a.file} (one time)…`);
  await download(`${baseUrl}/${a.file}`, archive);
  await verifyChecksum(archive, a.file, baseUrl);
  console.error("crewdiary: checksum verified");
  if (a.file.endsWith(".zip")) {
    execFileSync("powershell", ["-NoProfile", "-Command",
      `Expand-Archive -Force '${archive}' '${dir}'`], { stdio: "inherit" });
  } else {
    execFileSync("tar", ["-xzf", archive, "-C", dir], { stdio: "inherit" });
  }
  fs.rmSync(archive, { force: true });
  if (!fs.existsSync(exe)) throw new Error("download finished but the app was not inside — please report this on GitHub");
  if (process.platform !== "win32") fs.chmodSync(exe, 0o755);
  return exe;
}

if (require.main === module) (async () => {
  const args = process.argv.slice(2);
  try {
    const exe = await ensureBinary();
    if (args[0] === "--download-only") return;
    const r = spawnSync(exe, args, { stdio: "inherit" });
    process.exit(r.status === null ? 1 : r.status);
  } catch (e) {
    console.error(`crewdiary: ${e.message}`);
    console.error("Other ways in: download the app from https://github.com/XplosiveSkull/crewdiary/releases");
    console.error("or, for developers: cargo install crewdiary");
    process.exit(1);
  }
})();

module.exports = { asset, sha256File, verifyChecksumFile };
