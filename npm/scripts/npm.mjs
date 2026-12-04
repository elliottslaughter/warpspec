#!/usr/bin/env node
// @ts-check
// Versions, stages, checks and publishes the warpspec npm packages, with no dependencies
// beyond Node 18 or newer, npm, cargo, tar and (for prepare's Windows archive) unzip
//
//   node npm/scripts/npm.mjs version X.Y.Z          set the crates' and every package's version
//   node npm/scripts/npm.mjs check-versions [vX.Y.Z] the packages agree with the crates (and tag)
//   node npm/scripts/npm.mjs stage TARGET DIR       copy DIR's warpspec and tla-gpu-gen (.exe on
//                                                    Windows) into
//                                                    TARGET's package, plus the license files
//   node npm/scripts/npm.mjs prepare vX.Y.Z         stage every target from that GitHub release
//   node npm/scripts/npm.mjs smoke [--cache-dir D]  pack, install and run the host's packages
//   node npm/scripts/npm.mjs publish [--dry-run]    publish what prepare staged, skipping
//                                                    versions npm already has

import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "../..");
const PACKAGES = path.join(ROOT, "npm/packages");
const MAIN = "warpspec";
// the platform packages live under a scope, since npm's spam check refuses some unscoped names
const SCOPE = "@warpspec";
const REPO = "praveenperera/warpspec";
const BINARIES = ["warpspec", "tla-gpu-gen"];
const LICENSES = ["LICENSE", "THIRD_PARTY_LICENSES.md"];
const PREPARED = path.join(PACKAGES, ".prepared.json");

/**
 * Release targets, matching release.yml: the package directory each one fills, its archive's
 * extension, its executables' suffix and the executable format `checkFormat` expects
 * @typedef {{ dir: string, archive: "tar.gz" | "zip", exe: string, format: string }} Target
 * @type {Record<string, Target>}
 */
const TARGETS = {
  "x86_64-unknown-linux-gnu": { dir: "linux-x64-gnu", archive: "tar.gz", exe: "", format: "linux-x86_64" },
  "aarch64-unknown-linux-gnu": { dir: "linux-arm64-gnu", archive: "tar.gz", exe: "", format: "linux-aarch64" },
  "aarch64-apple-darwin": { dir: "darwin-arm64", archive: "tar.gz", exe: "", format: "macos-arm64" },
  "x86_64-apple-darwin": { dir: "darwin-x64", archive: "tar.gz", exe: "", format: "macos-x86_64" },
  "x86_64-pc-windows-msvc": { dir: "win32-x64-msvc", archive: "zip", exe: ".exe", format: "windows-x86_64" },
};

/** `target`'s settings, failing on a target the release doesn't build */
function target(/** @type {string | undefined} */ name) {
  const t = name && Object.hasOwn(TARGETS, name) ? TARGETS[name] : undefined;
  if (!t) die(`expected a target, one of ${Object.keys(TARGETS).join(", ")}, not ${name || "nothing"}`);
  return t;
}

const WINDOWS = process.platform === "win32";

/** @param {string} msg @returns {never} */
function die(msg) {
  console.error(`npm.mjs: ${msg}`);
  process.exit(1);
}

/**
 * spawnSync, except that on Windows npm, npx and other .cmd scripts, which only a shell runs,
 * go through cmd.exe with every argument quoted
 * @template {import("node:child_process").SpawnSyncOptions} O
 * @param {string} cmd @param {string[]} args @param {O} opts
 */
function spawn(cmd, args, opts) {
  if (!WINDOWS || !/^(npm|npx)$|\.cmd$/i.test(cmd)) return spawnSync(cmd, args, opts);
  const quote = (/** @type {string} */ a) => {
    // cmd.exe expands % and ends a quoted argument at ", even inside quotes
    if (/["%]/.test(a)) die(`cannot pass ${a} through cmd.exe`);
    return `"${a}"`;
  };
  // a quoted "npm" makes npm.cmd's %~dp0 the current directory, so a bare name stays bare; a
  // quoted path with its .cmd extension resolves as it should
  const command = /^[\w-]+$/.test(cmd) ? cmd : quote(cmd);
  return spawnSync([command, ...args.map(quote)].join(" "), [], { ...opts, shell: true });
}

/**
 * Runs a command, failing on a non-zero exit
 * @param {string} cmd @param {string[]} args @param {import("node:child_process").SpawnSyncOptions} [opts]
 */
function run(cmd, args, opts = {}) {
  const res = spawn(cmd, args, { stdio: "inherit", ...opts });
  if (res.error) die(`${cmd}: ${res.error.message}`);
  if (res.status !== 0) die(`${cmd} ${args.join(" ")} exited ${res.status ?? res.signal}`);
  return res;
}

/** @param {string} cmd @param {string[]} args @param {import("node:child_process").SpawnSyncOptions} [opts] */
function output(cmd, args, opts = {}) {
  return String(run(cmd, args, { stdio: ["ignore", "pipe", "inherit"], ...opts }).stdout);
}

/** @param {string} file */
function readJson(file) {
  return JSON.parse(fs.readFileSync(file, "utf8"));
}

/** @param {string} file @param {unknown} value */
function writeJson(file, value) {
  fs.writeFileSync(file, `${JSON.stringify(value, null, 2)}\n`);
}

/** @param {string} file */
function sha256(file) {
  return createHash("sha256").update(fs.readFileSync(file)).digest("hex");
}

/** @param {string} dir */
function manifestPath(dir) {
  return path.join(PACKAGES, dir, "package.json");
}

const platformDirs = () => Object.values(TARGETS).map((t) => t.dir);

/** The npm name of the platform package in `npm/packages/<dir>` */
const platformPackage = (/** @type {string} */ dir) => `${SCOPE}/${dir}`;

/** `vX.Y.Z` or `X.Y.Z` as `X.Y.Z` */
function parseVersion(/** @type {string | undefined} */ v) {
  const version = (v || "").replace(/^v/, "");
  if (!/^\d+\.\d+\.\d+(-[0-9A-Za-z.-]+)?$/.test(version)) {
    die(`${v || "(none)"} is not a version such as 0.2.0 or v0.2.0`);
  }
  return version;
}

/** The workspace crates' versions, as cargo reads them */
function crateVersions() {
  const meta = JSON.parse(
    output("cargo", ["metadata", "--no-deps", "--format-version", "1", "--locked"], { cwd: ROOT })
  );
  /** @type {Record<string, string>} */
  const out = {};
  for (const p of meta.packages) out[p.name] = p.version;
  return out;
}

/** Every mismatch between the crates, the packages and `want` */
function versionProblems(/** @type {string} */ want) {
  const problems = [];
  const crates = crateVersions();
  // cargo metadata --locked accepts a lockfile whose workspace entries are stale
  const lock = fs.readFileSync(path.join(ROOT, "Cargo.lock"), "utf8");
  for (const name of BINARIES) {
    if (crates[name] !== want) problems.push(`crate ${name} is ${crates[name] ?? "missing"}`);
    const locked = lock.match(new RegExp(`\\n\\[\\[package\\]\\]\\nname = "${name}"\\nversion = "([^"]*)"`));
    if (!locked || locked[1] !== want) {
      problems.push(`Cargo.lock has ${name} at ${locked ? locked[1] : "no version"}`);
    }
  }
  for (const dir of platformDirs()) {
    const pkg = readJson(manifestPath(dir));
    if (pkg.name !== platformPackage(dir)) problems.push(`${dir}/package.json is named ${pkg.name}`);
    if (pkg.version !== want) problems.push(`${pkg.name} is ${pkg.version}`);
  }
  const main = readJson(manifestPath(MAIN));
  if (main.version !== want) problems.push(`${MAIN} is ${main.version}`);
  const deps = main.optionalDependencies || {};
  const expected = platformDirs().map(platformPackage);
  for (const name of expected) {
    if (deps[name] !== want) problems.push(`${MAIN} depends on ${name}@${deps[name] ?? "nothing"}`);
  }
  for (const name of Object.keys(deps)) {
    if (!expected.includes(name)) problems.push(`${MAIN} depends on ${name}, which no target builds`);
  }
  if (main.dependencies && Object.keys(main.dependencies).length) {
    problems.push(`${MAIN} has runtime dependencies; its shim needs none`);
  }
  return problems;
}

function checkVersions(/** @type {string | undefined} */ tag) {
  const want = tag ? parseVersion(tag) : readJson(manifestPath(MAIN)).version;
  const problems = versionProblems(want);
  if (problems.length) {
    die(
      `expected ${want} everywhere:\n  ${problems.join("\n  ")}\nrun: node npm/scripts/npm.mjs version ${want}`
    );
  }
  console.log(`warpspec crates and npm packages are all ${want}`);
}

function setVersion(/** @type {string | undefined} */ v) {
  const version = parseVersion(v);
  const cargoToml = path.join(ROOT, "Cargo.toml");
  const text = fs.readFileSync(cargoToml, "utf8");
  // only the [workspace.package] table's version, which every crate inherits
  const updated = text.replace(
    /(\[workspace\.package\][^[]*?\nversion\s*=\s*")[^"]*(")/,
    `$1${version}$2`
  );
  if (updated === text && !text.includes(`version = "${version}"`)) {
    die("found no version in Cargo.toml's [workspace.package]");
  }
  const lockFile = path.join(ROOT, "Cargo.lock");
  const lock = fs.readFileSync(lockFile, "utf8");
  const xtaskManifest = path.join(ROOT, "xtask", "Cargo.toml");
  const xtaskLockFile = path.join(ROOT, "xtask", "Cargo.lock");
  const xtaskLock = fs.readFileSync(xtaskLockFile, "utf8");
  fs.writeFileSync(cargoToml, updated);
  // a failure puts Cargo.toml and both lockfiles back so nothing is left half bumped
  const restore = (/** @type {string} */ why) => {
    fs.writeFileSync(cargoToml, text);
    fs.writeFileSync(lockFile, lock);
    fs.writeFileSync(xtaskLockFile, xtaskLock);
    die(`${why}; Cargo.toml and the lockfiles are unchanged`);
  };
  // rewrites only the workspace crates' entries in Cargo.lock, offline when the registry
  // cache allows it
  if (!cargoOfflineFirst(["update", "--workspace"])) restore("cargo update --workspace failed");
  // xtask is its own workspace whose lockfile pins the root crates it uses by path, so
  // resolving it refreshes those entries and keeps CI's `cargo metadata --locked` passing
  if (!cargoOfflineFirst(["metadata", "--format-version", "1", "--manifest-path", xtaskManifest])) {
    restore("cargo metadata on xtask failed");
  }

  for (const dir of [MAIN, ...platformDirs()]) {
    const pkg = readJson(manifestPath(dir));
    pkg.version = version;
    if (pkg.optionalDependencies) {
      for (const name of Object.keys(pkg.optionalDependencies)) {
        pkg.optionalDependencies[name] = version;
      }
    }
    writeJson(manifestPath(dir), pkg);
  }
  checkVersions(version);
}

/** Runs cargo offline when the registry cache allows it, else online; true on success */
function cargoOfflineFirst(/** @type {string[]} */ args) {
  const offline = spawnSync("cargo", [...args, "--offline"], { cwd: ROOT, stdio: "ignore" });
  if (offline.status === 0) return true;
  return spawnSync("cargo", args, { cwd: ROOT, stdio: ["ignore", "ignore", "inherit"] }).status === 0;
}

/** Copies the license files into a package */
function stageLicenses(/** @type {string} */ dir) {
  for (const f of LICENSES) fs.copyFileSync(path.join(ROOT, f), path.join(PACKAGES, dir, f));
}

/** Copies `from`'s binaries into `name`'s package, returning their checksums by binary */
function stage(/** @type {string | undefined} */ name, /** @type {string | undefined} */ from) {
  const { dir, exe } = target(name);
  if (!from) die("stage needs the directory holding warpspec and tla-gpu-gen");
  /** @type {Record<string, string>} */
  const sums = {};
  for (const bin of BINARIES) {
    const src = path.join(from, bin + exe);
    if (!fs.statSync(src, { throwIfNoEntry: false })?.isFile()) die(`no ${bin + exe} in ${from}`);
    const dest = path.join(PACKAGES, dir, bin + exe);
    fs.rmSync(dest, { force: true });
    fs.copyFileSync(src, dest);
    fs.chmodSync(dest, 0o755);
    sums[bin] = sha256(dest);
  }
  stageLicenses(dir);
  stageLicenses(MAIN);
  console.log(`staged ${name} into npm/packages/${dir}`);
  return sums;
}

/** The release target this machine runs, if any */
function hostTarget() {
  const key = `${process.platform}-${process.arch}`;
  return /** @type {Record<string, string>} */ ({
    "linux-x64": "x86_64-unknown-linux-gnu",
    "linux-arm64": "aarch64-unknown-linux-gnu",
    "darwin-arm64": "aarch64-apple-darwin",
    "darwin-x64": "x86_64-apple-darwin",
    "win32-x64": "x86_64-pc-windows-msvc",
  })[key];
}

/** @param {string} url */
async function download(url) {
  const res = await fetch(url, { redirect: "follow" });
  if (!res.ok) die(`GET ${url}: HTTP ${res.status}`);
  return Buffer.from(await res.arrayBuffer());
}

async function prepare(/** @type {string | undefined} */ tag) {
  if (!tag) die("prepare needs the release tag, such as v0.2.0");
  const version = parseVersion(tag);
  checkVersions(tag);
  const tmp = fs.mkdtempSync(path.join(os.tmpdir(), "warpspec-npm-"));
  try {
    const packages = [];
    for (const [name, { dir, archive: ext, exe }] of Object.entries(TARGETS)) {
      const base = `warpspec-${tag}-${name}`;
      const file = `${base}.${ext}`;
      // WARPSPEC_NPM_RELEASES points prepare at a local copy of the releases, for testing
      const releases = process.env.WARPSPEC_NPM_RELEASES || `https://github.com/${REPO}/releases/download`;
      const url = `${releases}/${tag}`;
      console.log(`downloading ${file}`);
      const archive = await download(`${url}/${file}`);
      const sums = (await download(`${url}/${base}.sha256`)).toString("utf8");
      const expected = sums
        .split("\n")
        .map((l) => l.trim().split(/\s+/))
        .find(([, f]) => f === file || f === `*${file}`)?.[0];
      const actual = createHash("sha256").update(archive).digest("hex");
      if (!expected || expected !== actual) {
        die(`checksum mismatch for ${file}: expected ${expected || "nothing"}, got ${actual}`);
      }
      const out = path.join(tmp, name);
      fs.mkdirSync(out);
      fs.writeFileSync(path.join(out, `archive.${ext}`), archive);
      if (ext === "zip") run("unzip", ["-q", "archive.zip"], { cwd: out });
      else run("tar", ["-xzf", "archive.tar.gz"], { cwd: out });
      for (const bin of BINARIES) checkFormat(path.join(out, bin + exe), name);
      const files = stage(name, out);
      packages.push({ target: name, dir, archive_sha256: actual, files });
    }

    // the host's binary must be the release it claims to be
    const host = hostTarget();
    if (host) {
      const bin = path.join(PACKAGES, target(host).dir, `warpspec${target(host).exe}`);
      const reported = output(bin, ["--version"]).trim();
      if (reported !== `warpspec ${version}`) die(`${bin} reports "${reported}", not warpspec ${version}`);
    }
    writeJson(PREPARED, { version, tag, packages });
    console.log(`prepared every package for ${tag}`);
  } finally {
    fs.rmSync(tmp, { recursive: true, force: true });
  }
}

/**
 * Fails unless `file` is an executable for `name`: a manual run publishes without building,
 * so a mislabelled archive would otherwise reach users who can't run it
 * @param {string} file @param {string} name
 */
function checkFormat(file, name) {
  if (!fs.existsSync(file)) die(`the ${name} archive has no ${path.basename(file)}`);
  const want = target(name).format;
  const kind = executableFormat(fs.readFileSync(file));
  if (kind !== want) die(`${file} is ${kind || "not a known executable"}, not ${want} for ${name}`);
}

/** The OS and architecture an executable's header names, if it is one this release ships */
function executableFormat(/** @type {Buffer} */ head) {
  if (head.length < 64) return undefined;
  // ELF e_machine at 18 (little-endian): 62 x86-64, 183 aarch64
  if (head.readUInt32BE(0) === 0x7f454c46) {
    return /** @type {Record<number, string>} */ ({ 62: "linux-x86_64", 183: "linux-aarch64" })[head.readUInt16LE(18)];
  }
  // Mach-O 64-bit, cputype at 4: 0x0100000c arm64, 0x01000007 x86_64
  if (head.readUInt32LE(0) === 0xfeedfacf) {
    return /** @type {Record<number, string>} */ ({ 0x0100000c: "macos-arm64", 0x01000007: "macos-x86_64" })[
      head.readUInt32LE(4)
    ];
  }
  // PE: "MZ", the PE header's offset at 0x3c, then "PE\0\0" and the machine, 0x8664 for x64
  if (head.readUInt16LE(0) === 0x5a4d) {
    const pe = head.readUInt32LE(0x3c);
    if (pe + 6 > head.length || head.readUInt32LE(pe) !== 0x00004550) return undefined;
    return head.readUInt16LE(pe + 4) === 0x8664 ? "windows-x86_64" : undefined;
  }
  return undefined;
}

/** The staged files still match what prepare downloaded for this version */
function verifyPrepared(/** @type {string} */ version) {
  if (!fs.existsSync(PREPARED)) die("nothing is prepared; run prepare with the release tag first");
  const prepared = readJson(PREPARED);
  if (prepared.version !== version) die(`prepared ${prepared.version}, but the packages are ${version}`);
  for (const { dir, exe } of Object.values(TARGETS)) {
    const entry = prepared.packages.find((/** @type {{dir: string}} */ p) => p.dir === dir);
    if (!entry) die(`${dir} was not prepared`);
    for (const bin of BINARIES) {
      const file = path.join(PACKAGES, dir, bin + exe);
      if (!fs.existsSync(file) || sha256(file) !== entry.files[bin]) {
        die(`${file} is not the binary prepare staged; run prepare again`);
      }
    }
  }
  for (const dir of [MAIN, ...platformDirs()]) {
    for (const f of LICENSES) {
      if (!fs.existsSync(path.join(PACKAGES, dir, f))) die(`npm/packages/${dir} has no ${f}`);
    }
  }
}

/** Whether npm already has `name@version` */
function published(/** @type {string} */ name, /** @type {string} */ version) {
  const res = spawn("npm", ["view", `${name}@${version}`, "version"], { encoding: "utf8" });
  // a package without that version prints nothing; one never published is E404
  if (res.status === 0) return res.stdout.trim() !== "";
  if (/E404/.test(res.stderr)) return false;
  return die(`npm view ${name}@${version} failed: ${res.stderr.trim()}`);
}

function publish(/** @type {boolean} */ dryRun) {
  const version = readJson(manifestPath(MAIN)).version;
  checkVersions(version);
  verifyPrepared(version);
  // a prerelease such as 0.2.0-rc.1 goes to the "rc" dist-tag, never "latest"; npm refuses a
  // tag that parses as a version range, so a numeric one such as 0.2.0-1 (or "latest") goes to "next"
  const id = version.split("-")[1]?.split(".")[0];
  const pre = id && (/^[A-Za-z][0-9A-Za-z-]*$/.test(id) && id.toLowerCase() !== "latest" ? id : "next");
  const args = ["publish", "--access", "public", ...(pre ? ["--tag", pre] : []), ...(dryRun ? ["--dry-run"] : [])];

  // the main package last, so it never names a platform package npm lacks
  for (const dir of [...platformDirs(), MAIN]) {
    const name = readJson(manifestPath(dir)).name;
    // a rerun after a partial publish skips what is up already, since npm refuses a version twice
    if (!dryRun && published(name, version)) {
      console.log(`${name}@${version} is already on npm, skipping`);
      continue;
    }
    console.log(`publishing ${name}@${version}`);
    run("npm", args, { cwd: path.join(PACKAGES, dir) });
  }
}

/**
 * Packs the main package and the host's platform package, installs them as npm users would,
 * and checks the skill's example and a violating spec through npx, the shim and a global
 * install
 * @param {string[]} args
 */
function smoke(args) {
  const host = hostTarget();
  if (!host) die(`no release target for ${process.platform} ${process.arch}`);
  const { dir: platformDir, exe } = target(host);
  for (const f of BINARIES) {
    if (!fs.existsSync(path.join(PACKAGES, platformDir, f + exe))) {
      die(`npm/packages/${platformDir} has no ${f + exe}; stage it first`);
    }
  }
  const cacheAt = args.indexOf("--cache-dir");
  const tmp = fs.mkdtempSync(path.join(os.tmpdir(), "warpspec-smoke-"));
  const cache = cacheAt >= 0 ? path.resolve(args[cacheAt + 1]) : path.join(tmp, "cache");

  try {
    const packs = path.join(tmp, "packs");
    fs.mkdirSync(packs);
    /** @param {string} dir */
    const pack = (dir) => {
      const out = JSON.parse(
        output("npm", ["pack", "--json", "--pack-destination", packs], { cwd: path.join(PACKAGES, dir) })
      )[0];
      const files = out.files.map((/** @type {{path: string}} */ f) => f.path);
      for (const f of LICENSES) {
        if (!files.includes(f)) die(`the ${out.name} tarball has no ${f}`);
      }
      return { file: path.join(packs, out.filename), files };
    };
    const main = pack(MAIN);
    const platform = pack(platformDir);
    for (const bin of BINARIES) {
      if (!platform.files.includes(bin + exe)) die(`the ${platformDir} tarball has no ${bin + exe}`);
    }

    // no WARPSPEC_GEN, so warpspec must find the tla-gpu-gen beside it
    const env = { ...process.env, WARPSPEC_NO_GPU: "1" };
    delete env.WARPSPEC_GEN;
    delete env.WARPSPEC_CACHE_DIR;
    // the JIT assertion below checks the default backend, not one the caller picked
    delete env.WARPSPEC_CPU_BACKEND;
    const install = ["--ignore-scripts", "--no-audit", "--no-fund", "--no-save"];

    const project = path.join(tmp, "project");
    fs.mkdirSync(project);
    writeJson(path.join(project, "package.json"), { private: true });
    run("npm", ["install", ...install, main.file, platform.file], { cwd: project, env });
    for (const f of ["skills/warpspec/examples/Lock.tla", "skills/warpspec/examples/Lock.cfg", "cli/tests/specs/Jugs.tla", "cli/tests/specs/Jugs.cfg"]) {
      fs.copyFileSync(path.join(ROOT, f), path.join(project, path.basename(f)));
    }

    const global = path.join(tmp, "global");
    run("npm", ["install", "--global", "--prefix", global, ...install, main.file, platform.file], { env });
    // npm puts a global command's .cmd shim in the prefix itself on Windows
    const globalBin = WINDOWS ? path.join(global, "warpspec.cmd") : path.join(global, "bin", "warpspec");

    /** @type {[string, string[]][]} */
    const launchers = [
      ["npx", ["npx", "--no-install", "warpspec"]],
      ["the shim", [process.execPath, path.join(project, "node_modules/warpspec/bin/warpspec")]],
      ["npm install -g", [globalBin]],
    ];
    for (const [how, [cmd, ...pre]] of launchers) {
      /** @param {string[]} a */
      const ws = (a) =>
        spawn(cmd, [...pre, ...a, "--cache-dir", cache], { cwd: project, env, encoding: "utf8" });

      const lock = ws(["check", "Lock.tla", "--cpu", "--json"]);
      const lockJson = parseReport(how, lock);
      if (
        lock.status !== 0 ||
        lockJson.result !== "ok" ||
        lockJson.stats.distinct !== 20 ||
        lockJson.stats.generated !== 49 ||
        lockJson.stats.depth !== 5 ||
        // the default CPU path must be the Cranelift JIT, not a silent rustc fallback
        lockJson.cpu_backend !== "jit"
      ) {
        die(`${how}: Lock.tla gave exit ${lock.status}: ${lock.stdout}${lock.stderr}`);
      }
      const jugs = ws(["check", "Jugs.tla", "--cpu", "--json"]);
      const jugsJson = parseReport(how, jugs);
      if (jugs.status !== 12 || jugsJson.result !== "violation" || jugsJson.violation.property !== "NotSolved") {
        die(`${how}: Jugs.tla gave exit ${jugs.status}: ${jugs.stdout}${jugs.stderr}`);
      }
      console.log(`${how}: Lock.tla ok on the JIT (20 distinct, 49 generated, depth 5), Jugs.tla exit 12 NotSolved`);
    }

    // without its platform package the shim must say what is missing and how to fix it
    const bare = path.join(tmp, "bare");
    fs.mkdirSync(bare);
    writeJson(path.join(bare, "package.json"), { private: true });
    run("npm", ["install", ...install, "--omit=optional", main.file], { cwd: bare, env });
    const missing = spawnSync(process.execPath, [path.join(bare, "node_modules/warpspec/bin/warpspec"), "--version"], {
      env,
      encoding: "utf8",
    });
    if (missing.status !== 1 || !missing.stderr.includes(`the ${platformPackage(platformDir)} package is not installed`)) {
      die(`a missing platform package gave exit ${missing.status}: ${missing.stderr}`);
    }
    console.log("a missing platform package exits 1 with an install hint");
  } finally {
    fs.rmSync(tmp, { recursive: true, force: true });
  }
}

/** @param {string} how @param {import("node:child_process").SpawnSyncReturns<string>} res */
function parseReport(how, res) {
  try {
    return JSON.parse(res.stdout.trim());
  } catch {
    return die(`${how}: stdout is not one JSON object (exit ${res.status ?? res.signal}):\n${res.stdout}${res.stderr}`);
  }
}

const [cmd, ...rest] = process.argv.slice(2);
switch (cmd) {
  case "version":
    setVersion(rest[0]);
    break;
  case "check-versions":
    checkVersions(rest[0]);
    break;
  case "stage":
    stage(rest[0], rest[1]);
    break;
  case "prepare":
    await prepare(rest[0]);
    break;
  case "smoke":
    smoke(rest);
    break;
  case "publish":
    publish(rest.includes("--dry-run"));
    break;
  default:
    die("usage: npm.mjs version|check-versions|stage|prepare|smoke|publish (see the header)");
}
