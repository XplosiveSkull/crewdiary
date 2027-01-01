#!/usr/bin/env node
// Stamp packaging/npm/package.json version from Cargo.toml so the npm
// shim always downloads the matching v<version> GitHub Release.
// Usage: node packaging/sync-npm-version.js [--check] [repoRoot]
//   --check  exit 1 (no write) if versions differ
const fs = require("fs");
const path = require("path");

const args = process.argv.slice(2);
const check = args.includes("--check");
const root = path.resolve(args.find((a) => !a.startsWith("--")) || path.join(__dirname, ".."));

const cargo = fs.readFileSync(path.join(root, "Cargo.toml"), "utf8");
const match = cargo.match(/^version\s*=\s*"([^"]+)"/m);
if (!match) {
  console.error("sync-npm-version: no version found in Cargo.toml");
  process.exit(1);
}
const cargoVersion = match[1];

const pkgPath = path.join(root, "packaging", "npm", "package.json");
const pkg = JSON.parse(fs.readFileSync(pkgPath, "utf8"));

if (pkg.version === cargoVersion) {
  console.log(`npm version already synced: ${cargoVersion}`);
  process.exit(0);
}
if (check) {
  console.error(`npm version ${pkg.version} != Cargo.toml ${cargoVersion} — run: node packaging/sync-npm-version.js`);
  process.exit(1);
}
pkg.version = cargoVersion;
fs.writeFileSync(pkgPath, JSON.stringify(pkg, null, 2) + "\n");
console.log(`npm version synced: ${cargoVersion}`);
