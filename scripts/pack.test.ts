// SPDX-FileCopyrightText: 2026 4rtofl
//
// SPDX-License-Identifier: MPL-2.0

// How release.ts apply writes the version (cargo.ts), what native.ts asks of a build, what pack.ts builds and
// check-release.ts accepts, and how open.ts opens an archive, in a copy of this repository's sources with stand-ins for
// the programs: node --test scripts/*.test.ts
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { after, test } from "node:test";
import { installerVersion, readCargoVersion, ROOT, writeCargoVersion, writeLockVersion, writeVersion } from "./cargo.ts";
import { appProblems, check, plistString } from "./check-release.ts";
import { APP, glibcVersions, linuxProblems, MAC_RELEASE_SECRETS, macSigning, nativeFile, RELEASE_TARGETS, SOURCE_FILE, SOURCES, sourceHash } from "./native.ts";
import { OPENED, open, programIn } from "./open.ts";
import { archiveName, MANIFEST, outDir, pack, readManifest, readZip, sha256, zip } from "./pack.ts";

const dir = fs.mkdtempSync(path.join(os.tmpdir(), "installer-pack-"));
after(() => fs.rmSync(dir, { recursive: true, force: true }));

let roots = 0;

/** An Info.plist as macos/scripts/bundle.sh writes it. */
function infoPlist(version: string, identifier = "org.4rtofl.gasho-installer"): string {
  return `<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0">
<dict>
  <key>CFBundleIdentifier</key>
  <string>${identifier}</string>
  <key>CFBundleShortVersionString</key>
  <string>${version}</string>
  <key>CFBundleVersion</key>
  <string>${version}</string>
</dict>
</plist>
`;
}

/** The entries of Gasho Installer.app's zip, signed and (with `stapled`) notarized. */
function appEntries(version: string, stapled = true): { name: string; data: Buffer; mode: number }[] {
  const e = (rel: string, data: string, mode = 0o644) => ({ name: `${APP}/${rel}`, data: Buffer.from(data), mode });
  return [
    e("Contents/Info.plist", infoPlist(version)),
    e("Contents/MacOS/gasho-installer", "the program for darwin-arm64\n".repeat(100), 0o755),
    e("Contents/_CodeSignature/CodeResources", "<plist/>\n"),
    ...(stapled ? [e("Contents/CodeResources", "ticket\n")] : []),
  ];
}

/** A copy of the sources at the version 1.8.0, with a stand-in built for `platforms`. */
function source(platforms = Object.keys(RELEASE_TARGETS), stapled = true): string {
  const root = path.join(dir, `root-${roots++}`);
  for (const s of SOURCES) fs.cpSync(path.join(ROOT, s), path.join(root, s), { recursive: true });
  writeVersion("1.8.0", root);
  for (const platform of platforms) {
    const native = path.join(root, "native", platform);
    fs.mkdirSync(native, { recursive: true });
    const data = platform.startsWith("darwin-") ? zip(appEntries("1.8.0", stapled)) : Buffer.from(`the program for ${platform}\n`.repeat(100));
    fs.writeFileSync(path.join(native, nativeFile(platform)), data);
    fs.writeFileSync(path.join(native, SOURCE_FILE), `${sourceHash(root)}\n`);
  }
  return root;
}

test("apply writes the version of gasho-installer only, in Cargo.toml and Cargo.lock", () => {
  const root = path.join(dir, "apply");
  fs.mkdirSync(root);
  for (const f of ["Cargo.toml", "Cargo.lock"]) fs.copyFileSync(path.join(ROOT, f), path.join(root, f));
  writeVersion("1.8.3", root);
  assert.equal(installerVersion(root), "1.8.3");

  const lines = (file: string) => ({ before: fs.readFileSync(path.join(ROOT, file), "utf8").split("\n"), now: fs.readFileSync(path.join(root, file), "utf8").split("\n") });
  const changedLines = ({ before, now }: { before: string[]; now: string[] }) => before.flatMap((line, i) => (line === now[i] ? [] : [i]));
  const toml = lines("Cargo.toml");
  const tomlChanged = changedLines(toml);
  assert.equal(tomlChanged.length, 1);
  assert.equal(toml.now[tomlChanged[0]], 'version = "1.8.3"');

  const lock = lines("Cargo.lock");
  assert.equal(lock.now.length, lock.before.length);
  const lockChanged = changedLines(lock);
  assert.deepEqual(lockChanged.map((i) => [lock.now[i - 1], lock.now[i]]), [['name = "gasho-installer"', 'version = "1.8.3"']]);
});

test("the version is read and written in a Cargo.toml and Cargo.lock with CRLF, which stay CRLF", () => {
  const crlf = (f: string) => fs.readFileSync(path.join(ROOT, f), "utf8").replace(/\r?\n/g, "\r\n");
  const toml = crlf("Cargo.toml");
  const lock = crlf("Cargo.lock");
  assert.equal(readCargoVersion(toml), installerVersion());
  const tomlNow = writeCargoVersion(toml, "1.8.3");
  assert.equal(readCargoVersion(tomlNow), "1.8.3");
  const lockNow = writeLockVersion(lock, "1.8.3");
  assert.match(lockNow, /name = "gasho-installer"\r\nversion = "1\.8\.3"\r\n/);
  assert.ok(!/[^\r]\n/.test(tomlNow) && !/[^\r]\n/.test(lockNow), "a line end lost its CR");
});

test("a Cargo.toml without [package], or a Cargo.lock without gasho-installer, is refused", () => {
  assert.throws(() => readCargoVersion('[workspace]\nmembers = []\n'), /no \[package\]/);
  assert.throws(() => writeCargoVersion('[package]\nname = "gasho-installer"\n', "1.0.0"), /no version/);
  assert.throws(() => writeLockVersion('[[package]]\nname = "gpui"\nversion = "0.3.0"\n', "1.0.0"), /no package gasho-installer/);
});

test("pack builds the archives and manifest.json; check-release accepts them", () => {
  const root = source();
  const manifest = pack(root);
  const out = outDir(root);
  assert.equal(manifest.version, "1.8.0");
  assert.deepEqual(Object.keys(manifest.platforms).sort(), Object.keys(RELEASE_TARGETS).sort());
  assert.deepEqual(readManifest(out), manifest);
  assert.equal(archiveName("darwin-arm64"), "gasho-installer-darwin-arm64.zip");
  assert.equal(archiveName("linux-x64"), "gasho-installer-linux-x64.tar.gz");
  assert.equal(archiveName("windows-x64"), "gasho-installer-windows-x64.zip");
  for (const [platform, p] of Object.entries(manifest.platforms)) {
    assert.equal(p.file, archiveName(platform));
    assert.equal(p.sha256, sha256(path.join(out, p.file)));
    assert.equal(p.size, fs.statSync(path.join(out, p.file)).size);
  }
  // macOS's zip is put there as native.ts made it on macOS.
  assert.deepEqual(fs.readFileSync(path.join(out, archiveName("darwin-arm64"))), fs.readFileSync(path.join(root, "native/darwin-arm64/app.zip")));
  const exe = readZip(fs.readFileSync(path.join(out, archiveName("windows-x64"))));
  assert.deepEqual(exe.map((e) => [e.name, e.mode]), [["gasho-installer.exe", 0o100755]]);
  assert.deepEqual(check(out, root, true), []);

  // The same files give the same bytes: the zips everywhere, and the .tar.gz where GNU tar packs it (the release and CI).
  const again = pack(root);
  if (/GNU tar/.test(execFileSync("tar", ["--version"], { encoding: "utf8" }))) assert.deepEqual(again, manifest);
  else assert.deepEqual(again.platforms["windows-x64"], manifest.platforms["windows-x64"]);
});

test("check-release finds what is wrong", () => {
  const root = source();
  pack(root);
  const out = outDir(root);
  const manifestPath = path.join(out, MANIFEST);
  const manifest = readManifest(out);
  fs.appendFileSync(path.join(out, archiveName("linux-x64")), "x");
  delete manifest.platforms["windows-x64"];
  fs.writeFileSync(manifestPath, JSON.stringify({ ...manifest, version: "1.8.1" }));
  const problems = check(out, root, true);
  assert.ok(problems.some((p) => /says 1\.8\.1, not 1\.8\.0/.test(p)), problems.join("\n"));
  assert.ok(problems.some((p) => /no archive for windows-x64/.test(p)), problems.join("\n"));
  assert.ok(problems.some((p) => /linux-x64: .* bytes, manifest\.json says/.test(p)), problems.join("\n"));
});

test("pack refuses a program built from another source, and a release without every machine", () => {
  const root = source();
  fs.appendFileSync(path.join(root, "src/main.rs"), "// changed\n");
  assert.throws(() => pack(root), /built from another source/);

  const some = source(["linux-x64"]);
  const before = process.env.GASHO_NATIVE_REQUIRED;
  process.env.GASHO_NATIVE_REQUIRED = "1";
  try {
    assert.throws(() => pack(some), /no gasho-installer built for darwin-arm64, windows-x64/);
  } finally {
    if (before === undefined) delete process.env.GASHO_NATIVE_REQUIRED;
    else process.env.GASHO_NATIVE_REQUIRED = before;
  }
  assert.deepEqual(Object.keys(pack(some).platforms), ["linux-x64"]);
});

test("a draft's trial leaves out darwin-arm64 alone: pack and check-release still want the others", () => {
  const before = { required: process.env.GASHO_NATIVE_REQUIRED, without: process.env.GASHO_INSTALLER_WITHOUT };
  const set = (name: string, value: string | undefined) => (value === undefined ? delete process.env[name] : (process.env[name] = value));
  const draft = source(["linux-x64", "windows-x64"]);
  const some = source(["linux-x64"]);
  try {
    process.env.GASHO_NATIVE_REQUIRED = "1";
    process.env.GASHO_INSTALLER_WITHOUT = "darwin-arm64";
    assert.deepEqual(Object.keys(pack(draft).platforms), ["linux-x64", "windows-x64"]);
    assert.deepEqual(check(outDir(draft), draft, false), []);
    assert.throws(() => pack(some), /no gasho-installer built for windows-x64 in/);
    // Empty, as release.yml sets it for a release and for the trial of a pull request that is not a draft.
    process.env.GASHO_INSTALLER_WITHOUT = "";
    assert.deepEqual(check(outDir(draft), draft, false), ["no archive for darwin-arm64"]);
    assert.throws(() => pack(draft), /no gasho-installer built for darwin-arm64 in/);
  } finally {
    set("GASHO_NATIVE_REQUIRED", before.required);
    set("GASHO_INSTALLER_WITHOUT", before.without);
  }
});

test("the app of a release has the ticket of its notarization; a trial's may not", () => {
  const unstapled = appEntries("1.8.0", false);
  assert.deepEqual(appProblems(unstapled, "1.8.0", false), []);
  assert.deepEqual(appProblems(unstapled, "1.8.0", true), [`${APP} has no stapled ticket of the notarization (Contents/CodeResources)`]);
  const root = source(Object.keys(RELEASE_TARGETS), false);
  pack(root);
  assert.deepEqual(check(outDir(root), root, false), []);
  assert.ok(check(outDir(root), root, true).some((p) => /stapled ticket/.test(p)));
});

test("check-release refuses an app with other files beside it, another identifier or version, or no signature", () => {
  const good = appEntries("1.8.0");
  const extra = [...good, { name: `__MACOSX/._${APP}`, data: Buffer.from("x"), mode: 0o644 }];
  assert.match(appProblems(extra, "1.8.0", true).join("\n"), /__MACOSX/);
  assert.match(appProblems(good, "1.8.1", true).join("\n"), /version is 1\.8\.0, not 1\.8\.1/);
  const other = good.map((e) => (e.name.endsWith("Info.plist") ? { ...e, data: Buffer.from(infoPlist("1.8.0", "org.example.other")) } : e));
  assert.match(appProblems(other, "1.8.0", true).join("\n"), /identifier is org\.example\.other/);
  const unsigned = good.filter((e) => !e.name.includes("_CodeSignature"));
  assert.match(appProblems(unsigned, "1.8.0", true).join("\n"), /not signed/);
  const notExecutable = good.map((e) => (e.name.endsWith("MacOS/gasho-installer") ? { ...e, mode: 0o100644 } : e));
  assert.match(appProblems(notExecutable, "1.8.0", true).join("\n"), /not executable/);
  assert.equal(plistString(infoPlist("2.0.0"), "CFBundleVersion"), "2.0.0");
});

test("a release of macOS needs every secret of Developer ID and the notary service; a trial needs none", () => {
  assert.deepEqual(macSigning({}), { release: false });
  assert.deepEqual(macSigning({ APPLE_DEVELOPER_ID_P12: "x" }), { release: false });
  const all = Object.fromEntries(MAC_RELEASE_SECRETS.map((n) => [n, "set"]));
  assert.deepEqual(macSigning({ ...all, GASHO_INSTALLER_RELEASE: "1" }), { release: true });
  for (const name of MAC_RELEASE_SECRETS) {
    const env = { ...all, [name]: " ", GASHO_INSTALLER_RELEASE: "1" };
    assert.throws(() => macSigning(env), new RegExp(`secrets ${name} are not set: nothing is released`), name);
  }
  // It names what is missing, never what is set.
  assert.throws(
    () => macSigning({ GASHO_INSTALLER_RELEASE: "1", APPLE_TEAM_ID: "SECRETVALUE" }),
    (e: Error) => !e.message.includes("SECRETVALUE") && /APPLE_DEVELOPER_ID_P12, APPLE_DEVELOPER_ID_PASSWORD, APPLE_NOTARY_KEY/.test(e.message),
  );
});

test("the program of linux-x64 needs no glibc newer than Ubuntu 22.04's", () => {
  const objdump = `
0000000000000000      DF *UND*  0000000000000000 (GLIBC_2.2.5) memcpy
0000000000000000      DF *UND*  0000000000000000 (GLIBC_2.34) __libc_start_main
0000000000000000      DF *UND*  0000000000000000 (GLIBC_2.14) memcpy
`;
  assert.deepEqual(glibcVersions(objdump), ["2.2.5", "2.14", "2.34"]);
  assert.deepEqual(linuxProblems(objdump), []);
  assert.deepEqual(linuxProblems(`${objdump}0 DF *UND* 0 (GLIBC_2.39) pidfd_spawn\n`), ["it needs glibc 2.39, newer than 2.35"]);
  assert.deepEqual(linuxProblems(""), ["objdump -T shows no symbol of glibc"]);
});

/**
 * A release's archive of linux-x64 whose gasho-installer is a shell script that does `behaviour` when
 * GASHO_INSTALLER_QUIT_WHEN_OPEN is 1, in a directory of its own.
 */
function linuxRelease(behaviour: string): string {
  const root = path.join(dir, `open-${roots++}`);
  const stage = path.join(root, "stage");
  const out = path.join(root, "release");
  fs.mkdirSync(stage, { recursive: true });
  fs.mkdirSync(out);
  const program = path.join(stage, "gasho-installer");
  fs.writeFileSync(program, `#!/bin/sh\n[ "$GASHO_INSTALLER_QUIT_WHEN_OPEN" = 1 ] || exit 3\n${behaviour}\n`);
  fs.chmodSync(program, 0o755);
  // As pack.ts packs it: the program alone, executable, at the top.
  execFileSync("tar", ["-czf", path.join(out, archiveName("linux-x64")), "-C", stage, "gasho-installer"]);
  return out;
}

test("open unpacks the archive as a person would, and passes when the program says its window opened", { skip: process.platform === "win32" }, async () => {
  const out = linuxRelease(`echo "${OPENED}"`);
  const result = await open("linux-x64", out, { timeoutMs: 10_000 });
  assert.equal(result.ok, true, result.why);
  assert.equal(path.basename(result.program), "gasho-installer");
  assert.equal(programIn("linux-x64", "/x"), path.join("/x", "gasho-installer"));
  assert.equal(programIn("windows-x64", "/x"), path.join("/x", "gasho-installer.exe"));
  assert.equal(programIn("darwin-arm64", "/x"), path.join("/x", APP, "Contents/MacOS/gasho-installer"));
});

test("open fails when the program ends without opening its window, fails, or never says so", { skip: process.platform === "win32" }, async () => {
  const quiet = await open("linux-x64", linuxRelease("exit 0"), { timeoutMs: 10_000 });
  assert.equal(quiet.ok, false);
  assert.match(quiet.why ?? "", /did not say/);
  const failing = await open("linux-x64", linuxRelease(`echo "${OPENED}"; exit 1`), { timeoutMs: 10_000 });
  assert.equal(failing.ok, false);
  assert.match(failing.why ?? "", /exit code 1/);
  const hanging = await open("linux-x64", linuxRelease("sleep 30"), { timeoutMs: 1_000 });
  assert.equal(hanging.ok, false);
  assert.match(hanging.why ?? "", /within 1 s/);
});
