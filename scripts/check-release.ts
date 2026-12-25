// SPDX-FileCopyrightText: 2026 4rtofl
//
// SPDX-License-Identifier: MPL-2.0

// Checks the files of a release that pack.ts built (or that were downloaded from one), as what reads them will (as
// Gasho.Senju's scripts/check-release.ts):
//
//   - manifest.json has the version in Cargo.toml, and an archive for each of RELEASE_TARGETS, but for those of
//     GASHO_INSTALLER_WITHOUT (the trial of a draft: native.ts)
//   - each archive is there, with the name, size and SHA-256 manifest.json says
//   - linux-x64's and windows-x64's have the program alone at their top (gasho-installer, executable;
//     gasho-installer.exe)
//   - darwin-arm64's has Gasho Installer.app alone: its Info.plist with the identifier and the version, the program
//     (executable) and the signature, and no __MACOSX folder. With GASHO_INSTALLER_RELEASE=1 (a release), the ticket
//     of the notarization stapled to it too (Contents/CodeResources). That the signature is Developer ID's and holds
//     is checked on macOS, by native.ts (codesign, stapler and spctl, on the zip opened again)
//
//   node scripts/check-release.ts [dir]      dir: dist/release by default
import { execFileSync } from "node:child_process";
import fs from "node:fs";
import path from "node:path";
import { installerVersion } from "./cargo.ts";
import { APP, ROOT, wantedTargets } from "./native.ts";
import { archiveName, MANIFEST, type Manifest, OUT, programName, readManifest, readZip, sha256 } from "./pack.ts";

/** The identifier of Gasho Installer.app (macos/scripts/bundle.sh): it never changes. */
export const IDENTIFIER = "org.4rtofl.gasho-installer";

/** The value of `key` in the text of an XML Info.plist, when it is a string. */
export function plistString(text: string, key: string): string | undefined {
  return new RegExp(`<key>${key.replace(/\./g, "\\.")}</key>\\s*<string>([^<]*)</string>`).exec(text)?.[1];
}

/** What is wrong with the entries of darwin-arm64's zip: nothing when it is empty. */
export function appProblems(entries: { name: string; data: Buffer; mode?: number }[], version: string, notarized: boolean): string[] {
  const problems: string[] = [];
  const others = entries.filter((e) => !e.name.startsWith(`${APP}/`)).map((e) => e.name);
  if (others.length > 0) problems.push(`it has ${others.slice(0, 5).join(", ")} beside ${APP}`);
  const find = (rel: string) => entries.find((e) => e.name === `${APP}/${rel}`);
  const plist = find("Contents/Info.plist");
  if (!plist) {
    problems.push(`${APP} has no Contents/Info.plist`);
  } else {
    const text = plist.data.toString("utf8");
    const id = plistString(text, "CFBundleIdentifier");
    if (id !== IDENTIFIER) problems.push(`${APP}'s identifier is ${id}, not ${IDENTIFIER}`);
    const short = plistString(text, "CFBundleShortVersionString");
    if (short !== version) problems.push(`${APP}'s version is ${short}, not ${version}`);
  }
  const program = find("Contents/MacOS/gasho-installer");
  if (!program) problems.push(`${APP} has no Contents/MacOS/gasho-installer`);
  else if (program.mode !== undefined && (program.mode & 0o111) === 0) problems.push(`${APP}'s gasho-installer is not executable`);
  if (!find("Contents/_CodeSignature/CodeResources")) problems.push(`${APP} is not signed (no Contents/_CodeSignature/CodeResources)`);
  if (notarized && !find("Contents/CodeResources")) problems.push(`${APP} has no stapled ticket of the notarization (Contents/CodeResources)`);
  return problems;
}

/** The names and modes (-rwxr-xr-x) of the entries of a .tar.gz. */
function tarEntries(file: string): { name: string; mode: string }[] {
  const list = (args: string[]) =>
    execFileSync("tar", [...args, file], { encoding: "utf8", stdio: ["ignore", "pipe", "pipe"] }).split("\n").filter(Boolean);
  // The names from the plain list, and the modes from the long one, whose other columns GNU tar and bsdtar (macOS's)
  // write differently.
  const modes = list(["-tvzf"]).map((line) => line.split(/\s+/)[0]);
  return list(["-tzf"]).map((name, i) => ({ name: name.replace(/^\.\//, ""), mode: modes[i] }));
}

/** What is wrong with the release in `dir`, against the source in `root`: nothing when it is empty. */
export function check(dir: string, root = ROOT, notarized = process.env.GASHO_INSTALLER_RELEASE === "1"): string[] {
  const problems: string[] = [];
  let manifest: Manifest;
  try {
    manifest = readManifest(dir);
  } catch (e) {
    return [`${MANIFEST}: ${(e as Error).message}`];
  }
  const want = installerVersion(root);
  if (manifest.version !== want) problems.push(`${MANIFEST} says ${manifest.version}, not ${want}`);
  const platforms = Object.keys(manifest.platforms ?? {}).sort();
  const missing = wantedTargets().filter((p) => !platforms.includes(p));
  if (missing.length > 0) problems.push(`no archive for ${missing.join(", ")}`);

  for (const platform of platforms) {
    const p = manifest.platforms[platform];
    if (p.file !== archiveName(platform)) problems.push(`${platform}: the file is ${p.file}, not ${archiveName(platform)}`);
    const file = path.join(dir, p.file);
    if (!fs.existsSync(file)) {
      problems.push(`${platform}: ${p.file} is not there`);
      continue;
    }
    const size = fs.statSync(file).size;
    const hash = sha256(file);
    if (size !== p.size) problems.push(`${platform}: ${p.file} is ${size} bytes, ${MANIFEST} says ${p.size}`);
    if (hash !== p.sha256) problems.push(`${platform}: ${p.file} has sha256 ${hash}, ${MANIFEST} says ${p.sha256}`);
    try {
      if (platform.startsWith("darwin-")) {
        for (const problem of appProblems(readZip(fs.readFileSync(file)), want, notarized)) problems.push(`${platform}: ${problem}`);
      } else if (p.file.endsWith(".zip")) {
        const names = readZip(fs.readFileSync(file)).map((e) => e.name);
        if (names.join(" ") !== programName(platform)) problems.push(`${platform}: ${p.file} has ${names.join(", ") || "nothing"}, not ${programName(platform)}`);
      } else {
        const entries = tarEntries(file);
        if (entries.map((e) => e.name).join(" ") !== programName(platform)) {
          problems.push(`${platform}: ${p.file} has ${entries.map((e) => e.name).join(", ") || "nothing"}, not ${programName(platform)}`);
        } else if (!/^-rwx/.test(entries[0].mode)) {
          problems.push(`${platform}: ${programName(platform)} in ${p.file} is not executable (${entries[0].mode})`);
        }
      }
    } catch (e) {
      problems.push(`${platform}: ${p.file} cannot be read: ${(e as Error).message.split("\n")[0]}`);
      continue;
    }
    console.log(`${platform}: ${p.file} ${size} bytes, sha256 ${hash}`);
  }
  return problems;
}

if (import.meta.main) {
  const problems = check(path.resolve(process.argv[2] ?? OUT));
  if (problems.length > 0) {
    for (const p of problems) console.error(`✗ ${p}`);
    process.exit(1);
  }
  console.log(`✓ gasho-installer ${installerVersion()}: ${wantedTargets().join(", ")}`);
}
