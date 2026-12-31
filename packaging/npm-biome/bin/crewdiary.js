#!/usr/bin/env node
// crewdiary metapackage shim (biome-shape): the real binary ships in
// a platform package via optionalDependencies. No postinstall
// download, so --ignore-scripts and pnpm installs still work.
const fs = require("fs");
const path = require("path");
const { spawnSync } = require("child_process");
const VERSION = require("../package.json").version;

function platformPackage() {
  const p = process.platform, a = process.arch;
  if (p === "darwin" && a === "arm64") return "@crewdiary/cli-darwin-arm64";
  if (p === "darwin" && a === "x64") return "@crewdiary/cli-darwin-x64";
  if (p === "win32" && a === "x64") return "@crewdiary/cli-win32-x64";
  if (p === "linux" && a === "arm64") return "@crewdiary/cli-linux-arm64";
  if (p === "linux" && a === "x64") {
    const musl = fs.existsSync("/etc/alpine-release");
    return musl ? "@crewdiary/cli-linux-x64-musl" : "@crewdiary/cli-linux-x64";
  }
  return null;
}

function resolveBinary() {
  if (process.env.CREWDIARY_BINARY) return process.env.CREWDIARY_BINARY;
  const pkg = platformPackage();
  if (!pkg) {
    console.error(`crewdiary: no ready-made app for ${process.platform}/${process.arch} yet.`);
    console.error("Other ways in: https://github.com/XplosiveSkull/crewdiary/releases");
    console.error("or, for developers: cargo install crewdiary");
    process.exit(1);
  }
  let pkgJson;
  try {
    pkgJson = require.resolve(pkg + "/package.json");
  } catch {
    console.error(`crewdiary: the app package for your computer (${pkg}) did not install.`);
    console.error("This usually means optional dependencies were skipped. Fix:");
    console.error("  npm install -g crewdiary --include=optional");
    console.error("or download the app: https://github.com/XplosiveSkull/crewdiary/releases");
    process.exit(1);
  }
  const meta = require(pkgJson);
  if (meta.version !== VERSION) {
    console.error(`crewdiary: version mismatch (launcher ${VERSION}, app ${meta.version}).`);
    console.error("Fix: npm install -g crewdiary@latest --include=optional");
    process.exit(1);
  }
  const exe = path.join(path.dirname(pkgJson), process.platform === "win32" ? "crewdiary.exe" : "crewdiary");
  if (!fs.existsSync(exe)) {
    console.error(`crewdiary: app binary missing inside ${pkg}. Please report this on GitHub.`);
    process.exit(1);
  }
  return exe;
}

const exe = resolveBinary();
const r = spawnSync(exe, process.argv.slice(2), { stdio: "inherit" });
process.exit(r.status === null ? 1 : r.status);
