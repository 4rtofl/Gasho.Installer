// SPDX-FileCopyrightText: 2026 4rtofl
//
// SPDX-License-Identifier: MPL-2.0

// Has the program of a release replace itself, on the machine it is for, as its own update does after 「更新する」 made
// the new version ready (src/self_update.rs), from the archives of pack.ts:
//
//   1. a new version that opens its window (the archive again) takes the place of the one in, and removes it
//   2. one that does not (a program that ends at once and, on macOS, one that hangs) gives the place back to the one
//      before, which opens again
//
// 「更新する」 itself, which fetches the release and starts this, needs a person to press it. release.yml's open job runs
// this after open.ts, on a runner of each machine.
//
//   node scripts/self-update.ts <platform> [dir]     dir: dist/release by default
import { spawnSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { APP, RELEASE_TARGETS } from "./native.ts";
import { programIn, TIMEOUT_MS, unpack } from "./open.ts";
import { archiveName, OUT, programName } from "./pack.ts";

/** The folder of an update beside the installer, and that of the new version in it (WORK and NEW of src/self_update.rs). */
const WORK = ".gasho-installer-update";
const NEW = "new";

/** What tells a program from another with the same bytes, wherever it is moved: its file. */
function fileOf(program: string): bigint {
  return fs.statSync(program, { bigint: true }).ino;
}

/**
 * What the new version does. One that hangs, which takes a minute, is only for macOS: there the installer looks for it with
 * ps, and must not end itself. tests/self_update.rs has one that is ended as a child.
 */
type Does = "opens" | "ends" | "hangs";
const WHAT: Record<Does, string> = {
  opens: "a new version takes its place and opens",
  ends: "a new version that ends without a window gives its place back",
  hangs: "a new version that hangs without a window gives its place back",
};

/** Puts a program without a window in the place of `program`: one that ends at once, or hangs. */
function breakProgram(program: string, does: Does): void {
  fs.rmSync(program);
  if (process.platform === "win32") fs.copyFileSync(path.join(process.env.SystemRoot ?? "C:\\Windows", "System32", "where.exe"), program);
  else fs.writeFileSync(program, `#!/bin/sh\n${does === "hangs" ? "exec sleep 90" : "exit 1"}\n`, { mode: 0o755 });
}

/**
 * Has the installer in `into` replaced by the one of `archive`, which `does` so, and gives what is wrong with how it went:
 * nothing when it went as it should.
 */
async function replace(platform: string, archive: string, into: string, does: Does): Promise<string[]> {
  const broken = does !== "opens";
  const installed = path.join(into, platform.startsWith("darwin-") ? APP : programName(platform));
  const program = programIn(platform, into);
  const work = path.join(into, WORK);
  const staged = path.join(work, NEW);
  fs.mkdirSync(staged, { recursive: true });
  unpack(platform, archive, staged);
  if (broken) breakProgram(programIn(platform, staged), does);
  const [before, after] = [fileOf(program), fileOf(programIn(platform, staged))];

  // The version opened at the end removes the folder of the update, and then quits.
  const ran = spawnSync(program, ["--replace", installed, "9.9.9"], {
    env: { ...process.env, GASHO_INSTALLER_QUIT_WHEN_OPEN: "1", GASHO_INSTALLER_CONFIG: path.join(into, "settings", "installer.json") },
    encoding: "utf8",
    timeout: TIMEOUT_MS,
  });
  process.stdout.write(`${ran.stdout ?? ""}${ran.stderr ?? ""}`);
  const asked = Date.now();
  while (fs.existsSync(work) && Date.now() - asked < TIMEOUT_MS) await new Promise((resolve) => setTimeout(resolve, 200));

  const problems: string[] = [];
  const code = broken ? 1 : 0;
  if (ran.status !== code) problems.push(`it ended with ${ran.error?.message ?? ran.status ?? ran.signal}, not ${code}`);
  if (!fs.existsSync(program)) problems.push("no installer is in its place");
  else if (fileOf(program) !== (broken ? before : after)) problems.push(broken ? "the version before is not back in its place" : "the new version is not in its place");
  if (fs.existsSync(work)) problems.push(`the version opened did not remove ${WORK}`);
  return problems;
}

if (import.meta.main) {
  const platform = process.argv[2];
  if (platform === undefined || !RELEASE_TARGETS[platform]) {
    console.error(`usage: node scripts/self-update.ts ${Object.keys(RELEASE_TARGETS).join(" | ")} [dir]`);
    process.exit(2);
  }
  const archive = path.join(path.resolve(process.argv[3] ?? OUT), archiveName(platform));
  const into = fs.mkdtempSync(path.join(os.tmpdir(), "gasho-installer-self-update-"));
  let failed = false;
  try {
    unpack(platform, archive, into);
    for (const does of ["opens", "ends", ...(platform.startsWith("darwin-") ? ["hangs"] : [])] as Does[]) {
      const what = WHAT[does];
      const problems = await replace(platform, archive, into, does);
      failed ||= problems.length > 0;
      console.log(problems.length > 0 ? `✗ ${platform}: ${what}: ${problems.join("; ")}` : `✓ ${platform}: ${what}`);
    }
  } finally {
    // On Windows, a program that is just ending is still in use.
    fs.rmSync(into, { recursive: true, force: true, maxRetries: 20, retryDelay: 500 });
  }
  if (failed) process.exit(1);
}
